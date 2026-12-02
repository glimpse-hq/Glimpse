// Dictation events: stalls, cancels, language model failures, paste edits.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use glimpse_speech::remote::{RemoteError, RemoteErrorKind};
use serde_json::json;

use super::*;
use crate::settings::{Personality, UserSettings};

// Ids of the personalities every install starts with (see `default_personalities`).
const BUILTIN_PERSONALITIES: &[(&str, &str)] = &[
    ("messaging", "builtin:messaging"),
    ("email", "builtin:email"),
    ("notes", "builtin:notes"),
    ("coding", "builtin:coding"),
];

const LLM_PROVIDERS: &[&str] = &[
    "apple",
    "bonsai",
    "lmstudio",
    "ollama",
    "openai",
    "anthropic",
    "google",
    "xai",
    "groq",
    "cerebras",
    "sambanova",
    "together",
    "openrouter",
    "perplexity",
    "deepseek",
    "fireworks",
    "mistral",
];

/// The configured language model provider as a fixed id; anything not built
/// in is "custom". Never the endpoint or the typed model name.
pub fn llm_provider_kind(settings: &UserSettings) -> &'static str {
    let provider = crate::llm_cleanup::active_provider(settings);
    LLM_PROVIDERS
        .iter()
        .find(|id| **id == provider)
        .copied()
        .unwrap_or("custom")
}

/// The language model a dictation was cleaned with, from its stored
/// "provider:model" label: the local model's size, the provider as a fixed
/// id, or "custom". Never a typed model name.
pub fn llm_model_id(label: &str) -> String {
    let (provider, model) = label.split_once(':').unwrap_or((label, ""));
    match LLM_PROVIDERS.iter().find(|id| **id == provider) {
        Some(&"bonsai") if matches!(model, "2b" | "4b") => format!("bonsai:{model}"),
        Some(id) => (*id).to_string(),
        None => "custom".to_string(),
    }
}

/// "none", "builtin:<id>" for the shipped personalities, or "custom".
pub fn personality_label(personality: Option<&Personality>) -> &'static str {
    let Some(personality) = personality else {
        return "none";
    };
    BUILTIN_PERSONALITIES
        .iter()
        .find(|(id, _)| *id == personality.id)
        .map_or("custom", |(_, label)| *label)
}

/// A language code from the known language table, "auto", or "other".
pub fn language_label(code: &str) -> &'static str {
    let code = code.trim();
    // An empty setting means the model detects the language.
    if code.is_empty() || code.eq_ignore_ascii_case("auto") {
        return "auto";
    }
    let primary = code.split(['-', '_']).next().unwrap_or_default();
    crate::model_language_table::known_language_code(&primary.to_ascii_lowercase())
        .unwrap_or("other")
}

/// Speech engine family for the selected model: whisper, parakeet, nemotron,
/// apple, transcribe, remote, or unknown.
pub fn speech_engine(settings: &UserSettings) -> &'static str {
    if crate::remote_speech::is_configured(settings) {
        return "remote";
    }
    crate::speech::catalog::definition(&settings.local_model)
        .map_or("unknown", crate::speech::catalog::engine_name)
}

/// Milliseconds as a bucket; `none` when the event never happened.
pub fn latency_bucket(ms: Option<u32>) -> &'static str {
    match ms {
        None => "none",
        Some(ms) if ms < 100 => "under_100ms",
        Some(ms) if ms < 300 => "under_300ms",
        Some(ms) if ms < 1000 => "under_1s",
        Some(_) => "over_1s",
    }
}

/// Buckets a recording's RMS level around the too-quiet rejection threshold.
pub fn level_bucket(rms: Option<f32>) -> &'static str {
    let threshold = crate::recorder::MIN_RMS_ENERGY;
    match rms {
        None => "unknown",
        Some(rms) if rms < threshold => "silent",
        Some(rms) if rms < threshold * 10.0 => "low",
        Some(rms) if rms < threshold * 250.0 => "normal",
        Some(_) => "loud",
    }
}

fn llm_failure_reason(err: &RemoteError) -> &'static str {
    let kind = match err.kind {
        RemoteErrorKind::RateLimited => "rate_limited",
        RemoteErrorKind::QuotaExceeded => "quota_exceeded",
        RemoteErrorKind::Unauthorized => "unauthorized",
        RemoteErrorKind::InvalidRequest => "invalid_request",
        RemoteErrorKind::NotFound => "not_found",
        RemoteErrorKind::UpstreamUnavailable => "upstream_unavailable",
        RemoteErrorKind::Other => "other",
    };
    // Without an HTTP status the message is the only hint of timeout vs connect.
    if err.status == 0
        && matches!(
            err.kind,
            RemoteErrorKind::UpstreamUnavailable | RemoteErrorKind::Other
        )
    {
        match classify_failure_reason(&err.message) {
            "unknown" => kind,
            reason => reason,
        }
    } else {
        kind
    }
}

/// Records that the language model step of a dictation failed: cleanup or
/// edit, the provider as a fixed id, a bounded reason, the HTTP status code,
/// and whether the error looked temporary. Never the prompt, text, or endpoint.
pub fn track_llm_failed(
    app: &tauri::AppHandle<AppRuntime>,
    kind: &str,
    provider_kind: &str,
    err: &RemoteError,
    transient: bool,
) {
    capture_event(
        app,
        "llm_failed",
        json!({
            "kind": kind,
            "provider_kind": provider_kind,
            "reason": llm_failure_reason(err),
            "status": (err.status != 0).then_some(err.status),
            "transient": transient,
        }),
    );
}

/// Why the language model step was skipped.
#[derive(Clone, Copy)]
pub enum LlmSkipReason {
    /// The last check found the provider unreachable.
    PreflightUnavailable,
    /// The cleanup model doesn't support the dictation's language.
    UnsupportedLanguage,
}

static SKIPS_REPORTED: [AtomicBool; 4] = [const { AtomicBool::new(false) }; 4];

/// Records, at most once per app session for each kind (cleanup or edit) and
/// reason, that the language model step was skipped.
pub fn track_llm_skipped(app: &tauri::AppHandle<AppRuntime>, kind: &str, reason: LlmSkipReason) {
    let index = usize::from(kind == "edit") * 2 + reason as usize;
    if SKIPS_REPORTED[index].swap(true, Ordering::Relaxed) {
        return;
    }
    let reason = match reason {
        LlmSkipReason::PreflightUnavailable => "preflight_unavailable",
        LlmSkipReason::UnsupportedLanguage => "unsupported_language",
    };
    capture_event(
        app,
        "llm_skipped",
        json!({ "kind": kind, "reason": reason }),
    );
}

/// Records that a dictation was still unfinished well past its expected time:
/// the step it was on, the speech model, local or remote, and the audio
/// length as a bucket. Sent at most once per dictation.
pub fn track_dictation_stalled(
    app: &tauri::AppHandle<AppRuntime>,
    model: &str,
    mode: &str,
    audio_seconds: f32,
) {
    capture_event(
        app,
        "dictation_stalled",
        json!({
            "stage": activity().as_str(),
            "model": model,
            "mode": mode,
            "audio_length": audio_length_bucket(Some(audio_seconds)),
        }),
    );
}

/// Records that you cancelled a dictation: the step it was on (recording,
/// transcribing, or cleanup), how (shortcut or cancel shortcut), the audio length as a
/// bucket, and for a cancel after stopping, how soon after as a bucket.
pub fn track_dictation_cancelled(
    app: &tauri::AppHandle<AppRuntime>,
    stage: &str,
    how: &str,
    audio_seconds: Option<f32>,
    since_stop: Option<Duration>,
) {
    capture_event(
        app,
        "dictation_cancelled",
        json!({
            "stage": stage,
            "how": how,
            "audio_length": audio_length_bucket(audio_seconds),
            "since_stop": since_stop.map(since_stop_bucket),
        }),
    );
}

/// Records that a shortcut press right after stopping was taken as a double
/// press and ignored, with the step it was on and how soon after as a bucket.
pub fn track_cancel_press_ignored(
    app: &tauri::AppHandle<AppRuntime>,
    stage: &str,
    since_stop: Duration,
) {
    capture_event(
        app,
        "cancel_press_ignored",
        json!({ "stage": stage, "since_stop": since_stop_bucket(since_stop) }),
    );
}

fn since_stop_bucket(elapsed: Duration) -> &'static str {
    match elapsed.as_millis() {
        ms if ms < 200 => "under_200ms",
        ms if ms < 500 => "200_to_500ms",
        ms if ms < 1000 => "500ms_to_1s",
        _ => "over_1s",
    }
}

/// Records how much of a pasted dictation you changed in the field shortly
/// after: none, small (up to a tenth of the words), or large, plus the speech
/// model and the language model id if it was cleaned. Only the bucket is
/// sent, never the text.
pub fn track_paste_edited(
    app: &tauri::AppHandle<AppRuntime>,
    edit: &str,
    model: &str,
    llm_model: Option<&str>,
) {
    capture_event(
        app,
        "paste_edited",
        json!({
            "edit": edit,
            "model": model,
            "llm_cleaned": llm_model.is_some(),
            "llm_model": llm_model.map(llm_model_id),
        }),
    );
}

/// Records that inserting a dictation failed, as `transcription_failed` with
/// stage `auto_paste`: speech model, local or remote, a bounded reason, audio
/// duration, and whether accessibility access was granted when last checked.
pub fn track_auto_paste_failed(
    app: &tauri::AppHandle<AppRuntime>,
    mode: &str,
    model: &str,
    reason: impl Into<ErrorDetail>,
    audio_duration_seconds: f32,
    accessibility_granted: Option<bool>,
) {
    let mut props = json!({
        "stage": "auto_paste",
        "mode": mode,
        "model": model,
        "audio_duration_seconds": audio_duration_seconds,
        "audio_source": "microphone",
    });
    if let Some(granted) = accessibility_granted {
        props["accessibility_granted"] = granted.into();
    }
    reason.into().insert_into(&mut props);
    capture_event(app, "transcription_failed", props);
}

/// Records one on-device cleanup model run: task, model, adapter hash,
/// whether it finished and why it stopped, token counts, timings, the
/// output/input word ratio as a bucket, and whether the output equals the
/// input. Never any text.
pub fn track_cleanup_model_run(
    task: &str,
    model: &str,
    run: &crate::cleanup_model::Run,
    input: &str,
) {
    use glimpse_language::bonsai::StopReason;
    let Some(app) = app() else {
        return;
    };
    let generation = &run.generation;
    let stats = &generation.stats;
    let output_words = generation
        .text
        .split_whitespace()
        .filter(|word| !word.starts_with('<'))
        .count();
    let ratio = output_words as f32 / input.split_whitespace().count().max(1) as f32;
    let ratio_bucket = match ratio {
        r if r < 0.5 => "under_0.5",
        r if r < 0.8 => "0.5_0.8",
        r if r <= 1.2 => "0.8_1.2",
        r if r <= 2.0 => "1.2_2",
        _ => "over_2",
    };
    capture_event(
        app,
        "cleanup_model_run",
        json!({
            "task": task,
            "model": model,
            "adapter": run.adapter,
            "state": run.state,
            "finished": generation.stop == StopReason::Eos,
            "stop": match generation.stop {
                StopReason::Eos => "eos",
                StopReason::MaxTokens => "cap",
                StopReason::ContextFull => "context",
                StopReason::Stopped => "early_cancel",
            },
            "unchanged": generation.text == input.trim(),
            "prompt_tokens": stats.prompt_tokens,
            "cached_tokens": stats.cached_tokens,
            "generated_tokens": stats.generated_tokens,
            "prefill_ms": stats.prefill.as_millis() as u64,
            "first_token_ms": stats.first_token.as_millis() as u64,
            "write_ms": stats.decode.as_millis() as u64,
            "ratio_bucket": ratio_bucket,
        }),
    );
}

/// Records the cleanup model's device check: "ok", "wrong_output", "no_end" or
/// "too_slow", and its decode speed.
pub fn track_cleanup_device_check(result: &str, tokens_per_second: f64) {
    let Some(app) = app() else {
        return;
    };
    capture_event(
        app,
        "cleanup_device_check",
        json!({
            "result": result,
            "tokens_per_second": tokens_per_second.round(),
        }),
    );
}

/// Records "Run cleanup", "Retry cleanup" or "Restore original transcript" on a
/// dictation, with the language model id it had been cleaned with, if any.
pub fn track_cleanup_action(
    app: &tauri::AppHandle<AppRuntime>,
    action: &str,
    llm_model: Option<&str>,
) {
    capture_event(
        app,
        "cleanup_action",
        json!({
            "action": action,
            "llm_model": llm_model.map(llm_model_id),
        }),
    );
}

/// Records that the safety checks rejected a cleanup and the raw transcript
/// was kept: the provider as a fixed id, and whether a mode was active.
pub fn track_cleanup_rejected(settings: &UserSettings, mode: bool) {
    let Some(app) = app() else {
        return;
    };
    capture_event(
        app,
        "cleanup_rejected",
        json!({
            "provider": llm_provider_kind(settings),
            "mode": mode,
        }),
    );
}
