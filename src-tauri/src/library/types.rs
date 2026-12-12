use serde::{Deserialize, Serialize};

pub(crate) const SUPPORTED_AUDIO_FORMATS: &[&str] = &["wav", "mp3", "m4a", "aac", "ogg", "flac"];
pub(crate) const SUPPORTED_VIDEO_FORMATS: &[&str] = &["mp4", "mov", "webm", "mkv"];
pub(crate) const MAX_CHUNK_MINUTES: u32 = crate::speech::PARAKEET_CHUNK_SECONDS / 60;
pub(crate) const CHUNK_OVERLAP_SECONDS: u32 = 5;
pub(crate) const DIRECT_TRANSCRIBE_MINUTES: u32 = MAX_CHUNK_MINUTES;
pub(crate) const TARGET_SAMPLE_RATE: u32 = 16_000;

/// Typed marker error so cancellation survives `anyhow` propagation without
/// re-parsing the message text.
#[derive(Debug)]
pub(crate) struct Cancelled;

impl std::fmt::Display for Cancelled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Transcription cancelled")
    }
}

impl std::error::Error for Cancelled {}

pub(crate) fn cancelled_error() -> anyhow::Error {
    anyhow::Error::new(Cancelled)
}

pub(crate) fn is_cancelled_error(err: &anyhow::Error) -> bool {
    err.downcast_ref::<Cancelled>().is_some()
}

pub(crate) fn is_ffmpeg_error_message(message: &str) -> bool {
    let lower = message.to_lowercase();
    lower.contains("ffmpeg not found")
        || lower.contains("install ffmpeg")
        || lower.contains("ffmpeg is required")
}

pub const EVENT_LIBRARY_PROGRESS: &str = "library:transcription_progress";
pub const EVENT_LIBRARY_COMPLETE: &str = "library:transcription_complete";
pub const EVENT_LIBRARY_ERROR: &str = "library:transcription_error";
pub const EVENT_LIBRARY_ADDED: &str = "library:item_added";
pub const EVENT_LIBRARY_RESTORED: &str = "library:item_restored";
#[cfg(target_os = "macos")]
pub const EVENT_LIBRARY_OPEN_IMPORT: &str = "library:open_import";
#[cfg(target_os = "macos")]
pub const EVENT_LIBRARY_RENDERER_READY: &str = "library:renderer_ready";
pub const EVENT_LIBRARY_IMPORT_PROGRESS: &str = "library:import_progress";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TranscriptSegment {
    pub start_ms: u64,
    pub end_ms: u64,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speaker_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Speaker {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}

pub(crate) fn default_item_kind() -> String {
    "import".to_string()
}

/// Where a Library job's audio came from, as reported in analytics.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobSource {
    Upload,
    Recording,
    Cli,
}

impl JobSource {
    pub fn as_str(self) -> &'static str {
        match self {
            JobSource::Upload => "uploaded_file",
            JobSource::Recording => "recording",
            JobSource::Cli => "cli",
        }
    }

    /// Source for a job rebuilt from a stored item (retry, launch recovery).
    pub(crate) fn of_item(item: &LibraryItem) -> Self {
        if item.kind == "recording" {
            JobSource::Recording
        } else {
            JobSource::Upload
        }
    }
}

/// Which inputs a recording captured. `system_audio` lists app names, or is
/// empty when the whole system was captured.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AudioSources {
    #[serde(default)]
    pub microphone: Option<String>,
    #[serde(default)]
    pub system_audio: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Bookmark {
    pub id: String,
    pub at_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

/// A system-audio stretch attributed to one live speaker during recording.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LiveTurn {
    pub start_ms: u64,
    pub end_ms: u64,
    pub speaker_id: String,
}

/// Live speaker edits and system-track turns, so the final labels keep the edits.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LiveSpeakerHints {
    #[serde(default)]
    pub speakers: Vec<Speaker>,
    #[serde(default)]
    pub turns: Vec<LiveTurn>,
    /// Live speakers another live speaker was merged into.
    #[serde(default)]
    pub merged_into: Vec<String>,
}

/// A finished recording session ready to become a Library item.
pub(crate) struct RecordingOutput {
    pub name: String,
    pub started_at: chrono::DateTime<chrono::Local>,
    pub duration_seconds: f32,
    pub microphone_path: Option<std::path::PathBuf>,
    pub system_path: Option<std::path::PathBuf>,
    pub sources: AudioSources,
    pub bookmarks: Vec<Bookmark>,
    pub live: LiveSpeakerHints,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum LibraryItemStatus {
    Pending,
    Importing { progress: f32 },
    Transcribing { progress: f32 },
    Complete,
    Cancelling,
    Cancelled,
    Error { message: String },
}

impl LibraryItemStatus {
    pub fn as_fields(&self) -> (String, f32, Option<String>) {
        match self {
            Self::Pending => ("pending".to_string(), 0.0, None),
            Self::Importing { progress } => ("importing".to_string(), *progress, None),
            Self::Transcribing { progress } => ("transcribing".to_string(), *progress, None),
            Self::Complete => ("complete".to_string(), 1.0, None),
            Self::Cancelling => ("cancelling".to_string(), 0.0, None),
            Self::Cancelled => ("cancelled".to_string(), 0.0, None),
            Self::Error { message } => ("error".to_string(), 0.0, Some(message.clone())),
        }
    }

    pub fn from_fields(
        status: &str,
        progress: f32,
        error_message: Option<String>,
    ) -> LibraryItemStatus {
        match status {
            "pending" => Self::Pending,
            "importing" => Self::Importing { progress },
            "transcribing" => Self::Transcribing { progress },
            "complete" => Self::Complete,
            "cancelling" => Self::Cancelling,
            "cancelled" => Self::Cancelled,
            "error" => Self::Error {
                message: error_message.unwrap_or_else(|| "Transcription failed".to_string()),
            },
            _ => Self::Error {
                message: "Unknown status".to_string(),
            },
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryItem {
    pub id: String,
    pub name: String,
    /// The Library folder holding the item's files; read from its path.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
    pub audio_path: String,
    pub source_path: String,
    pub store_original: bool,
    pub status: LibraryItemStatus,
    pub transcript: Option<String>,
    /// Set when the user edits the transcript, cleared by a new transcription.
    #[serde(default)]
    pub transcript_edited: bool,
    pub segments: Option<Vec<TranscriptSegment>>,
    pub words: Option<Vec<TranscriptSegment>>,
    pub duration_seconds: f32,
    pub file_size_bytes: u64,
    pub original_format: String,
    pub created_at: String,
    pub transcribed_at: Option<String>,
    pub tags: Vec<String>,
    pub llm_cleanup_enabled: bool,
    pub speech_model: String,
    pub show_timestamps: bool,
    #[serde(default)]
    pub detect_speakers: bool,
    #[serde(default = "default_item_kind")]
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speakers: Option<Vec<Speaker>>,
    /// Second track of a recording (system audio next to the microphone).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secondary_audio_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sources: Option<AudioSources>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bookmarks: Option<Vec<Bookmark>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct LibraryFilter {
    pub search: Option<String>,
    pub status: Option<String>,
    pub tag: Option<String>,
    #[serde(default)]
    pub folder: Option<String>,
    pub since_days: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryItemsPage {
    pub items: Vec<LibraryItem>,
    pub has_more: bool,
    /// A short passage of each transcript, by item id: around the search's
    /// first word, or the opening without a search.
    #[serde(default, skip_serializing_if = "std::collections::HashMap::is_empty")]
    pub snippets: std::collections::HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct LibraryItemPatch {
    pub name: Option<String>,
    pub transcript: Option<String>,
    pub transcript_edited: Option<bool>,
    pub segments: Option<Vec<TranscriptSegment>>,
    pub words: Option<Vec<TranscriptSegment>>,
    pub tags: Option<Vec<String>>,
    pub status: Option<LibraryItemStatus>,
    pub llm_cleanup_enabled: Option<bool>,
    pub speech_model: Option<String>,
    pub transcribed_at: Option<String>,
    pub show_timestamps: Option<bool>,
    pub detect_speakers: Option<bool>,
    pub duration_seconds: Option<f32>,
    pub kind: Option<String>,
    pub speakers: Option<Option<Vec<Speaker>>>,
    pub bookmarks: Option<Vec<Bookmark>>,
    #[serde(skip)]
    pub previous_transcript: Option<Option<PreviousTranscript>>,
}

/// A finished transcript kept while the item is transcribed again, so a quit
/// or crash before the new one is saved can't lose it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreviousTranscript {
    pub transcript: String,
    pub transcript_edited: bool,
    pub segments: Vec<TranscriptSegment>,
    pub speakers: Option<Vec<Speaker>>,
}

impl PreviousTranscript {
    pub(crate) fn of(item: &LibraryItem) -> Option<Self> {
        let transcript = item.transcript.as_deref().filter(|text| !text.is_empty())?;
        item.transcribed_at.as_ref()?;
        Some(Self {
            transcript: transcript.to_string(),
            transcript_edited: item.transcript_edited,
            segments: item.segments.clone().unwrap_or_default(),
            speakers: item.speakers.clone(),
        })
    }

    pub(crate) fn into_patch(self, status: LibraryItemStatus) -> LibraryItemPatch {
        LibraryItemPatch {
            status: Some(status),
            transcript: Some(self.transcript),
            transcript_edited: Some(self.transcript_edited),
            segments: Some(self.segments),
            speakers: Some(self.speakers),
            previous_transcript: Some(None),
            ..Default::default()
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryImportOptions {
    pub store_original: bool,
    pub model_key: String,
    pub llm_cleanup_enabled: bool,
    pub show_timestamps: bool,
    #[serde(default)]
    pub detect_speakers: bool,
    /// The actions whose running scripts asked for it, the innermost first.
    #[serde(skip)]
    pub actions: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryProgressPayload {
    pub id: String,
    pub progress: f32,
    pub current_chunk: u32,
    pub total_chunks: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chunk_text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chunk_segments: Option<Vec<TranscriptSegment>>,
    /// Transcription is done and the diarizer is labeling speakers.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub detecting_speakers: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExportFormat {
    Txt,
    Md,
    Srt,
    Vtt,
}

#[derive(Debug, Clone)]
pub(crate) struct LibraryProgressUpdate {
    pub progress: f32,
    pub current_chunk: u32,
    pub total_chunks: u32,
    pub transcript: Option<String>,
    pub segments: Option<Vec<TranscriptSegment>>,
    pub chunk_text: Option<String>,
    pub chunk_segments: Option<Vec<TranscriptSegment>>,
}

impl LibraryProgressUpdate {
    pub fn with_chunk_counts(progress: f32, current_chunk: u32, total_chunks: u32) -> Self {
        Self {
            progress: progress.min(1.0),
            current_chunk: current_chunk.min(total_chunks),
            total_chunks,
            transcript: None,
            segments: None,
            chunk_text: None,
            chunk_segments: None,
        }
    }
}

#[derive(Debug, Default)]
pub(crate) struct LibraryTranscriptionResult {
    pub transcript: String,
    pub segments: Option<Vec<TranscriptSegment>>,
    pub words: Option<Vec<TranscriptSegment>>,
    pub speech_model: Option<String>,
    pub speakers: Option<Vec<Speaker>>,
    pub compute: Option<&'static str>,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct LibraryCompletePayload {
    pub id: String,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct LibraryErrorPayload {
    pub id: String,
    pub message: String,
    pub cancelled: bool,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct LibraryImportProgressPayload {
    pub id: String,
    pub progress: f32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn statuses_round_trip_through_stored_fields() {
        for status in [
            LibraryItemStatus::Pending,
            LibraryItemStatus::Importing { progress: 0.25 },
            LibraryItemStatus::Transcribing { progress: 0.5 },
            LibraryItemStatus::Complete,
            LibraryItemStatus::Cancelling,
            LibraryItemStatus::Cancelled,
            LibraryItemStatus::Error {
                message: "boom".to_string(),
            },
        ] {
            let (name, progress, message) = status.as_fields();
            let restored = LibraryItemStatus::from_fields(&name, progress, message);
            assert_eq!(restored.as_fields(), status.as_fields());
        }
    }

    #[test]
    fn unknown_or_messageless_errors_get_a_fallback_message() {
        let (_, _, message) = LibraryItemStatus::from_fields("error", 0.0, None).as_fields();
        assert_eq!(message.as_deref(), Some("Transcription failed"));
        let (name, _, message) = LibraryItemStatus::from_fields("paused", 0.3, None).as_fields();
        assert_eq!(name, "error");
        assert_eq!(message.as_deref(), Some("Unknown status"));
    }

    #[test]
    fn status_serializes_with_a_lowercase_type_tag() {
        let json = serde_json::to_value(LibraryItemStatus::Transcribing { progress: 0.5 }).unwrap();
        assert_eq!(
            json,
            serde_json::json!({ "type": "transcribing", "progress": 0.5 })
        );
    }

    #[test]
    fn ffmpeg_errors_are_recognized_case_insensitively() {
        assert!(is_ffmpeg_error_message("FFmpeg not found on PATH"));
        assert!(is_ffmpeg_error_message(
            "Please install FFmpeg to import video"
        ));
        assert!(is_ffmpeg_error_message("ffmpeg is required for .mkv"));
        assert!(!is_ffmpeg_error_message("ffmpeg exited with status 1"));
    }

    #[test]
    fn cancellation_survives_anyhow_context() {
        let err = cancelled_error().context("while transcribing chunk 3");
        assert!(is_cancelled_error(&err));
        assert!(!is_cancelled_error(&anyhow::anyhow!(
            "Transcription cancelled"
        )));
    }

    #[test]
    fn progress_updates_clamp_progress_and_chunk_index() {
        let update = LibraryProgressUpdate::with_chunk_counts(1.5, 7, 4);
        assert_eq!(update.progress, 1.0);
        assert_eq!(update.current_chunk, 4);
        assert_eq!(update.total_chunks, 4);
    }

    #[test]
    fn items_from_older_versions_default_new_fields() {
        let item: LibraryItem = serde_json::from_value(serde_json::json!({
            "id": "id", "name": "n", "audio_path": "", "source_path": "",
            "store_original": false, "status": { "type": "complete" },
            "transcript": null, "segments": null, "words": null,
            "duration_seconds": 1.0, "file_size_bytes": 0, "original_format": "wav",
            "created_at": "", "transcribed_at": null, "tags": [],
            "llm_cleanup_enabled": false, "speech_model": "", "show_timestamps": false
        }))
        .unwrap();
        assert_eq!(item.kind, "import");
        assert!(!item.transcript_edited && !item.detect_speakers);
        assert!(item.speakers.is_none() && item.bookmarks.is_none());
        assert_eq!(JobSource::of_item(&item), JobSource::Upload);
    }
}
