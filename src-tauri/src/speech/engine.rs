#[cfg(target_os = "windows")]
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use anyhow::Result;
use glimpse_speech::TimestampGranularity;
use glimpse_speech::service::{
    AudioInput, CancelToken, SpeechConfig, SpeechService, TranscribeRequest,
};
use parking_lot::{Condvar, Mutex};

use crate::{
    analytics::{self, Activity},
    model_manager::{self, ReadyModel},
    transcription_api::{TranscriptionSuccess, normalize_transcript},
};

const IDLE_TIMEOUT: Duration = Duration::from_secs(5 * 60);

type LoadingListener = Box<dyn Fn(Option<&str>) + Send + Sync>;

pub(super) enum Warmup {
    Load,
    CompileEncoder,
}

pub struct LocalTranscriber {
    on_loading: LoadingListener,
    service: SpeechService,
    last_used: Mutex<Option<Instant>>,
    idle_wait: Condvar,
    warm_in_flight: Mutex<Option<(String, Warmup)>>,
    // Held for the duration of a live dictation session so batch transcriptions
    // (library, non-streaming dictation) can't interleave on the shared model
    // runtime and clobber the streaming transcript buffer.
    exclusive: Mutex<()>,
    // A dictation can wait on `exclusive` behind a load it didn't start.
    loading: Mutex<Option<String>>,
    last_load: Mutex<Option<(Instant, Instant)>>,
}

impl LocalTranscriber {
    pub fn new(model_cache_dir: std::path::PathBuf, on_loading: LoadingListener) -> Self {
        Self {
            on_loading,
            service: SpeechService::new(SpeechConfig {
                resolver: crate::model_manager::local_resolver(model_cache_dir.clone()),
                model_cache_dir,
                loose_paths: false,
            }),
            last_used: Mutex::new(None),
            idle_wait: Condvar::new(),
            warm_in_flight: Mutex::new(None),
            exclusive: Mutex::new(()),
            loading: Mutex::new(None),
            last_load: Mutex::new(None),
        }
    }

    pub fn start_idle_monitor(self: &Arc<Self>) {
        let transcriber = Arc::clone(self);
        std::thread::spawn(move || {
            let mut last_used = transcriber.last_used.lock();

            loop {
                while last_used.is_none() {
                    transcriber.idle_wait.wait(&mut last_used);
                }

                let Some(last_seen) = *last_used else {
                    continue;
                };
                let wait_for = IDLE_TIMEOUT.saturating_sub(last_seen.elapsed());

                if wait_for.is_zero() {
                    drop(last_used);
                    transcriber.check_idle_unload();
                    last_used = transcriber.last_used.lock();
                    continue;
                }

                transcriber.idle_wait.wait_for(&mut last_used, wait_for);
            }
        });
    }

    fn check_idle_unload(&self) {
        if !self.service.is_loaded() {
            *self.last_used.lock() = None;
            return;
        }

        // Decided under `exclusive` so a use that ends while waiting for it counts.
        let _exclusive = self.exclusive.lock();
        let should_unload = self
            .last_used
            .lock()
            .map(|last| last.elapsed() >= IDLE_TIMEOUT)
            .unwrap_or(false);

        if should_unload {
            tracing::info!(
                "[LocalTranscriber] Unloading model after {} seconds of inactivity",
                IDLE_TIMEOUT.as_secs()
            );
            self.service.unload();
            *self.last_used.lock() = None;
        }
    }

    fn touch(&self) {
        let mut last_used = self.last_used.lock();
        *last_used = Some(Instant::now());
        self.idle_wait.notify_one();
    }

    pub fn preload_and_warm(&self, model: &ReadyModel) -> Result<()> {
        let _exclusive = self.exclusive.lock();
        self.warm_locked(model)
    }

    // Caller must hold `exclusive` (directly or via a streaming session).
    fn warm_locked(&self, model: &ReadyModel) -> Result<()> {
        check_cpu()?;
        let was_loaded = self.loaded_model_id().as_deref() == Some(model.key.as_str());
        let started = Instant::now();
        let previous_activity = analytics::activity();
        if !was_loaded {
            analytics::set_activity(Activity::ModelLoading);
            self.set_loading(Some(&model.key));
        }
        let result = self.service.preload_and_warm(&model.key);
        self.end_load(was_loaded, started, result.is_ok());
        // A dictation step that started meanwhile keeps its own activity.
        if analytics::activity() == Activity::ModelLoading {
            analytics::set_activity(previous_activity);
        }
        result?;
        tracing::info!(
            "[LocalTranscriber] warm {} took {:.2}s (was_loaded={})",
            model.key,
            started.elapsed().as_secs_f32(),
            was_loaded
        );
        self.touch();
        Ok(())
    }

    pub(super) fn preload_and_warm_if_needed(
        &self,
        model: &ReadyModel,
        warmup: Warmup,
    ) -> Result<()> {
        if self.loaded_model_id().as_deref() == Some(model.key.as_str()) {
            self.touch();
            return Ok(());
        }

        {
            let mut warm_in_flight = self.warm_in_flight.lock();
            if warm_in_flight.is_some() {
                return Ok(());
            }
            *warm_in_flight = Some((model.key.clone(), warmup));
        }

        let result = self.preload_and_warm(model);
        *self.warm_in_flight.lock() = None;
        result
    }

    pub fn is_compiling_encoder(&self) -> bool {
        let Some(model) = self.loading_model() else {
            return false;
        };
        matches!(&*self.warm_in_flight.lock(), Some((key, Warmup::CompileEncoder)) if *key == model)
    }

    fn end_load(&self, was_loaded: bool, started: Instant, succeeded: bool) {
        if !was_loaded {
            *self.last_load.lock() = Some((started, Instant::now()));
            self.set_loading(None);
            crate::native_ui::toast::finish_speech_setup(succeeded);
        }
    }

    fn set_loading(&self, model: Option<&str>) {
        let mut loading = self.loading.lock();
        if loading.as_deref() == model {
            return;
        }
        *loading = model.map(str::to_string);
        (self.on_loading)(model);
    }

    /// Whether a model load is running, whoever started it.
    pub fn is_loading(&self) -> bool {
        self.loading.lock().is_some()
    }

    pub fn loading_model(&self) -> Option<String> {
        self.loading.lock().clone()
    }

    /// When the last model load started and finished.
    pub fn last_load(&self) -> Option<(Instant, Instant)> {
        *self.last_load.lock()
    }

    pub fn loaded_model_id(&self) -> Option<String> {
        self.service.loaded_model_id()
    }

    /// Whether a transcription or load holds the model right now.
    pub fn is_busy(&self) -> bool {
        self.exclusive.is_locked()
    }

    pub fn transcribe(
        &self,
        model: &ReadyModel,
        samples: &[i16],
        sample_rate: u32,
        dictionary: &[String],
        language: Option<&str>,
        cancel: Option<&CancelToken>,
    ) -> Result<TranscriptionSuccess> {
        let result = self.transcribe_internal(
            model,
            samples,
            sample_rate,
            dictionary,
            language,
            None,
            cancel,
        )?;
        Ok(plain_success(model, result))
    }

    /// Like `transcribe`, but returns `None` instead of waiting when the
    /// transcriber is busy or holds another model, so the caller never queues
    /// behind other work or swaps models.
    pub fn try_transcribe_loaded(
        &self,
        model: &ReadyModel,
        samples: &[i16],
        sample_rate: u32,
        dictionary: &[String],
        language: Option<&str>,
    ) -> Option<Result<TranscriptionSuccess>> {
        let _exclusive = self.exclusive.try_lock()?;
        if self.loaded_model_id().as_deref() != Some(model.key.as_str()) {
            return None;
        }
        Some(
            self.transcribe_locked(
                model,
                samples,
                sample_rate,
                dictionary,
                language,
                None,
                None,
            )
            .map(|result| plain_success(model, result)),
        )
    }

    /// Whisper computes word timings in an extra pass, so ask for
    /// `Segment` unless the words are used.
    #[allow(clippy::too_many_arguments)]
    pub fn transcribe_with_segments(
        &self,
        model: &ReadyModel,
        samples: &[i16],
        sample_rate: u32,
        dictionary: &[String],
        language: Option<&str>,
        granularity: TimestampGranularity,
        cancel: Option<&CancelToken>,
    ) -> Result<TranscriptionSuccess> {
        let result = self.transcribe_internal(
            model,
            samples,
            sample_rate,
            dictionary,
            language,
            Some(granularity),
            cancel,
        )?;

        Ok(TranscriptionSuccess {
            transcript: normalize_transcript(&result.text),
            speech_model: Some(model_manager::model_label(&model.key)),
            segments: result.segments,
            words: result.words,
            language: result.language,
            compute: result.compute,
        })
    }

    /// Like `transcribe_with_segments`, but returns `None` instead of waiting
    /// when the transcriber is busy, so the caller never queues ahead of dictation.
    pub fn try_transcribe_with_segments(
        &self,
        model: &ReadyModel,
        samples: &[i16],
        sample_rate: u32,
        dictionary: &[String],
        language: Option<&str>,
        granularity: TimestampGranularity,
    ) -> Option<Result<glimpse_speech::Transcription>> {
        let _exclusive = self.exclusive.try_lock()?;
        Some(self.transcribe_locked(
            model,
            samples,
            sample_rate,
            dictionary,
            language,
            Some(granularity),
            None,
        ))
    }

    #[allow(clippy::too_many_arguments)]
    fn transcribe_internal(
        &self,
        model: &ReadyModel,
        samples: &[i16],
        sample_rate: u32,
        dictionary: &[String],
        language: Option<&str>,
        granularity: Option<TimestampGranularity>,
        cancel: Option<&CancelToken>,
    ) -> Result<glimpse_speech::Transcription> {
        let _exclusive = self.exclusive.lock();
        self.transcribe_locked(
            model,
            samples,
            sample_rate,
            dictionary,
            language,
            granularity,
            cancel,
        )
    }

    // Caller must hold `exclusive`.
    #[allow(clippy::too_many_arguments)]
    fn transcribe_locked(
        &self,
        model: &ReadyModel,
        samples: &[i16],
        sample_rate: u32,
        dictionary: &[String],
        language: Option<&str>,
        granularity: Option<TimestampGranularity>,
        cancel: Option<&CancelToken>,
    ) -> Result<glimpse_speech::Transcription> {
        check_cpu()?;
        let was_loaded = self.loaded_model_id().as_deref() == Some(model.key.as_str());
        let started = Instant::now();
        if !was_loaded {
            self.set_loading(Some(&model.key));
            let loaded = self.service.preload(&model.key);
            self.end_load(false, started, loaded.is_ok());
            loaded?;
        }
        let request = TranscribeRequest {
            audio: AudioInput::PcmI16 {
                samples: samples.to_vec(),
                sample_rate,
            },
            model_id: model.key.clone(),
            language: language.map(str::to_string),
            prompt: None,
            dictionary: dictionary.to_vec(),
            timestamps: granularity.is_some(),
            timestamp_granularity: granularity,
        };
        let response = match cancel {
            Some(cancel) => self.service.transcribe_cancellable(request, cancel),
            None => self.service.transcribe(request),
        }?;
        tracing::info!(
            "[LocalTranscriber] transcribe took {:.2}s (audio {:.2}s, was_loaded={})",
            started.elapsed().as_secs_f32(),
            response.duration_ms as f32 / 1000.0,
            was_loaded
        );
        self.touch();
        Ok(response)
    }

    // Take exclusive use of the transcriber for a live dictation session. Batch
    // transcriptions block until the returned guard drops, so the shared
    // streaming transcript buffer can't be overwritten mid-session.
    pub fn begin_streaming_session(&self) -> StreamingGuard<'_> {
        StreamingGuard {
            _exclusive: self.exclusive.lock(),
            transcriber: self,
        }
    }

    pub fn unload(&self) {
        let _exclusive = self.exclusive.lock();
        self.service.unload();
        let mut last_used = self.last_used.lock();
        *last_used = None;
        self.idle_wait.notify_one();
    }

    /// Shutdown variant that never waits. A live dictation holds `exclusive`
    /// for the whole session, so blocking here freezes the event loop on quit.
    pub fn unload_if_idle(&self) {
        let Some(_exclusive) = self.exclusive.try_lock() else {
            return;
        };
        self.service.unload();
        let mut last_used = self.last_used.lock();
        *last_used = None;
        self.idle_wait.notify_one();
    }
}

/// Exclusive hold on the transcriber for one live dictation session. All
/// streaming calls go through this guard so they share the single held lock;
/// batch transcriptions wait until it drops.
pub struct StreamingGuard<'a> {
    transcriber: &'a LocalTranscriber,
    _exclusive: parking_lot::MutexGuard<'a, ()>,
}

impl StreamingGuard<'_> {
    pub fn warm(&self, model: &ReadyModel) -> Result<()> {
        self.transcriber.warm_locked(model)
    }

    pub fn reset(&self) {
        self.transcriber.service.streaming_reset();
    }

    /// Language and vocabulary for the next streaming session, for engines
    /// that take per-session configuration.
    pub fn configure(
        &self,
        model: &ReadyModel,
        language: Option<String>,
        dictionary: Vec<String>,
    ) -> Result<()> {
        self.transcriber
            .service
            .streaming_configure(&model.key, language, dictionary)?;
        Ok(())
    }

    pub fn transcribe_chunk(&self, model: &ReadyModel, chunk: &[f32]) -> Result<String> {
        let transcript = self
            .transcriber
            .service
            .streaming_transcribe_chunk(&model.key, chunk)?;
        self.transcriber.touch();
        Ok(transcript)
    }

    /// Finalize the stream, read the transcript, and clear for the next session.
    pub fn finish(&self) -> String {
        let transcript = self.transcriber.service.streaming_finalize();
        self.transcriber.service.streaming_reset();
        transcript
    }
}

/// Fails on a processor missing an instruction set the Windows speech engine is
/// built for (AVX2 baseline with FMA, F16C and BMI2), where engine code would
/// end the process.
pub fn check_cpu() -> Result<()> {
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    if !(std::arch::is_x86_feature_detected!("avx")
        && std::arch::is_x86_feature_detected!("avx2")
        && std::arch::is_x86_feature_detected!("fma")
        && std::arch::is_x86_feature_detected!("f16c")
        && std::arch::is_x86_feature_detected!("bmi2"))
    {
        anyhow::bail!("Local speech models can't run on this computer's processor.");
    }
    Ok(())
}

#[cfg(target_os = "windows")]
const CPU_FALLBACK_FILE: &str = "cpu_fallback.txt";
static CPU_FALLBACK: AtomicBool = AtomicBool::new(false);
static CPU_FALLBACK_NOTICE: AtomicBool = AtomicBool::new(false);

/// Why local speech models run on the CPU instead of the GPU, if they do.
pub fn cpu_fallback() -> Option<&'static str> {
    CPU_FALLBACK
        .load(Ordering::Relaxed)
        .then_some("driver_crash")
}

/// After this app version crashed inside a graphics driver, keeps local speech
/// models on the CPU until the app or a graphics driver changes. Reads the
/// crash marker before analytics removes it, and must run before any model
/// loads.
#[cfg(target_os = "windows")]
pub fn choose_compute(crash_marker: &Path) {
    let path = crash_marker.with_file_name(CPU_FALLBACK_FILE);
    let key = format!(
        "version={}\ndriver={}\n",
        env!("CARGO_PKG_VERSION"),
        crate::platform::windows::graphics_drivers()
    );
    let saved = std::fs::read_to_string(&path).unwrap_or_default();
    if !saved.starts_with(&key) {
        let _ = std::fs::remove_file(&path);
        // A crash while already on the CPU doesn't count against the new driver.
        let crashed_in_driver = saved.is_empty()
            && std::fs::read_to_string(crash_marker)
                .is_ok_and(|marker| analytics::crashed_in_driver(&marker));
        if !crashed_in_driver {
            return;
        }
        analytics::write_marker_atomically(&path, &key);
    }
    if let Err(err) = check_cpu().and_then(|()| Ok(glimpse_speech::use_cpu_only()?)) {
        tracing::error!("Failed to keep speech models off the GPU: {err}");
        return;
    }
    tracing::info!("Speech models run on the CPU after a graphics driver crash");
    CPU_FALLBACK.store(true, Ordering::Relaxed);
    CPU_FALLBACK_NOTICE.store(!saved.ends_with("notified\n"), Ordering::Relaxed);
}

/// Tells the user once that local speech models moved to the CPU.
pub fn show_cpu_fallback_notice(app: &tauri::AppHandle<crate::AppRuntime>) -> bool {
    if !CPU_FALLBACK_NOTICE.swap(false, Ordering::Relaxed) {
        return false;
    }
    #[cfg(target_os = "windows")]
    if let Ok(dir) = tauri::Manager::path(app).app_data_dir() {
        let path = dir.join(CPU_FALLBACK_FILE);
        if let Ok(saved) = std::fs::read_to_string(&path) {
            analytics::write_marker_atomically(&path, &format!("{saved}notified\n"));
        }
    }
    crate::toast::emit_toast(
        app,
        crate::toast::Payload {
            toast_type: "warning".to_string(),
            message: crate::toast::native(app, "native.toast.cpu_fallback"),
            duration: Some(10_000),
            ..Default::default()
        },
    );
    true
}

fn plain_success(
    model: &ReadyModel,
    result: glimpse_speech::Transcription,
) -> TranscriptionSuccess {
    TranscriptionSuccess {
        transcript: normalize_transcript(&result.text),
        speech_model: Some(model_manager::model_label(&model.key)),
        segments: None,
        words: None,
        language: result.language,
        compute: result.compute,
    }
}

#[cfg(all(test, target_os = "macos", target_arch = "aarch64"))]
mod parakeet_ane_tests {
    use super::*;

    #[test]
    #[ignore = "requires PARAKEET_ANE_TEST_CACHE, PARAKEET_ANE_TEST_ORIGIN and PARAKEET_ANE_TEST_RECORDINGS"]
    fn installs_and_transcribes_recordings_with_timestamps() -> anyhow::Result<()> {
        let cache = std::path::PathBuf::from(std::env::var("PARAKEET_ANE_TEST_CACHE")?);
        let origin = std::env::var("PARAKEET_ANE_TEST_ORIGIN")?;
        let recordings: serde_json::Value = serde_json::from_slice(&std::fs::read(
            std::env::var("PARAKEET_ANE_TEST_RECORDINGS")?,
        )?)?;
        let mut spec = crate::speech::catalog::install_spec("parakeet_tdt_v3_gguf", true).unwrap();
        for file in &mut spec.files {
            let filename = file.url.rsplit('/').next().unwrap();
            file.url = format!("{origin}/{filename}");
        }
        let manager = glimpse_speech::models::ModelInstallManager::new(cache.clone());
        let runtime = tokio::runtime::Runtime::new()?;
        let status = runtime.block_on(manager.install(&spec, Default::default()))?;
        assert!(status.installed);
        let resolved = manager.resolve(&spec)?;
        let model = ReadyModel {
            key: resolved.id,
            path: resolved.path,
            engine: resolved.engine,
        };
        let transcriber = LocalTranscriber::new(cache, Box::new(|_| {}));
        transcriber.preload_and_warm(&model)?;
        for recording in recordings.as_array().unwrap() {
            let samples = glimpse_speech::audio::read_audio_samples(std::path::Path::new(
                recording["path"].as_str().unwrap(),
            ))
            .map_err(|e| anyhow::anyhow!("{e}"))?;
            let duration = samples.len() as f32 / 16_000.0;
            let pcm: Vec<i16> = samples
                .iter()
                .map(|s| (s.clamp(-1.0, 1.0) * 32767.0) as i16)
                .collect();
            let result = transcriber.transcribe_with_segments(
                &model,
                &pcm,
                16_000,
                &[],
                Some("en"),
                TimestampGranularity::Word,
                None,
            )?;
            assert!(!result.transcript.trim().is_empty());
            assert_eq!(result.speech_model.as_deref(), Some("Parakeet TDT V3"));
            let words = result.words.as_ref().expect("word timestamps");
            assert!(!words.is_empty());
            let mut previous_start = 0.0;
            for word in words {
                assert!(word.start.is_finite() && word.end.is_finite());
                assert!(word.start >= previous_start && word.end >= word.start);
                assert!(
                    word.end <= duration + 0.001,
                    "timestamp {}..{} exceeds audio {}",
                    word.start,
                    word.end,
                    duration
                );
                previous_start = word.start;
            }
            println!(
                "Parakeet ANE: {:.2}s recording, {} timed words",
                duration,
                words.len()
            );
        }
        transcriber.unload();
        transcriber.preload_and_warm(&model)?;
        transcriber.unload();
        let encoder = manager
            .model_dir("parakeet_tdt_v3_gguf")
            .join(&spec.files[1].path);
        let moved = encoder.with_extension("held");
        std::fs::rename(&encoder, &moved)?;
        let missing = manager.resolve(&spec);
        std::fs::rename(&moved, &encoder)?;
        assert!(
            missing.is_err(),
            "missing encoder must not silently use ggml"
        );
        Ok(())
    }
}
