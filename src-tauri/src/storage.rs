mod search;

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result};
use chrono::{DateTime, Local, NaiveDate, TimeZone};
use parking_lot::Mutex;
use rusqlite::{
    Connection, OptionalExtension, Row, params, params_from_iter,
    types::{Type, Value},
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::library::{LibraryFilter, LibraryItem, LibraryItemPatch};
use crate::transcribe::count_words;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranscriptionRecord {
    pub id: String,
    pub timestamp: DateTime<Local>,
    /// The final text (cleaned if LLM was used, otherwise raw)
    pub text: String,
    /// The raw transcription before LLM cleanup (if applicable)
    #[serde(default)]
    pub raw_text: Option<String>,
    #[serde(default)]
    pub selected_text: Option<String>,
    #[serde(default)]
    pub edit_instruction: Option<String>,
    /// The question this dictation answered, instead of being pasted.
    #[serde(default)]
    pub question: Option<String>,
    /// Who asked `question`.
    #[serde(default)]
    pub question_client: Option<String>,
    /// The action this dictation ran instead of being pasted.
    #[serde(default)]
    pub action: Option<String>,
    pub audio_path: String,
    #[serde(default)]
    pub audio_available: bool,
    pub status: TranscriptionStatus,
    pub error_message: Option<String>,
    /// Whether LLM cleanup was applied
    #[serde(default)]
    pub llm_cleaned: bool,
    #[serde(default)]
    pub speech_model: String,
    #[serde(default)]
    pub llm_model: Option<String>,
    #[serde(default)]
    pub word_count: u32,
    #[serde(default)]
    pub audio_duration_seconds: f32,
    #[serde(default)]
    pub synced: bool,
    #[serde(default)]
    pub mode_id: Option<String>,
    #[serde(default)]
    pub mode_name: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct LifetimeStats {
    pub words: u64,
    pub duration_ms: u64,
    pub dictations: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DictationActivity {
    pub days: Vec<DictationDay>,
    pub current_streak: u32,
    pub best_streak: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DictationDay {
    pub day: String,
    pub count: u64,
    pub words: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TodayDictationStats {
    pub count: u64,
    pub words: u64,
    pub audio_seconds: f64,
    pub longest_words: u64,
    pub longest_audio_seconds: f64,
    pub llm_cleaned_count: u64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TranscriptionSort {
    Relevance,
    Recent,
    Oldest,
    Longest,
    Shortest,
}

#[derive(Debug, Clone, Serialize)]
pub struct TranscriptionListItem {
    id: String,
    timestamp: DateTime<Local>,
    text: String,
    has_raw_text: bool,
    audio_available: bool,
    status: TranscriptionStatus,
    llm_cleaned: bool,
    speech_model: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    selected_text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    edit_instruction: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    question: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    question_client: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error_message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    llm_model: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    mode_name: Option<String>,
}

impl From<TranscriptionRecord> for TranscriptionListItem {
    fn from(record: TranscriptionRecord) -> Self {
        Self {
            id: record.id,
            timestamp: record.timestamp,
            text: record.text,
            has_raw_text: record.raw_text.is_some_and(|text| !text.is_empty()),
            audio_available: record.audio_available,
            status: record.status,
            llm_cleaned: record.llm_cleaned,
            speech_model: record.speech_model,
            selected_text: record.selected_text,
            edit_instruction: record.edit_instruction,
            question: record.question,
            question_client: record.question_client,
            error_message: record.error_message,
            llm_model: record.llm_model,
            mode_name: record.mode_name,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TranscriptionPage {
    pub items: Vec<TranscriptionListItem>,
    pub total_count: Option<usize>,
    pub previous_timestamp: Option<DateTime<Local>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum TranscriptionStatus {
    Success,
    Error,
}

impl TranscriptionStatus {
    fn as_str(&self) -> &'static str {
        match self {
            Self::Success => "success",
            Self::Error => "error",
        }
    }

    fn from_str(value: &str) -> std::result::Result<Self, &'static str> {
        match value.to_ascii_lowercase().as_str() {
            "success" => Ok(Self::Success),
            "error" => Ok(Self::Error),
            _ => Err("Unknown transcription status"),
        }
    }
}

pub struct StorageManager {
    connection: Arc<Mutex<Connection>>,
    library_root: PathBuf,
}

#[derive(Debug, Clone)]
pub struct TranscriptionMetadata {
    pub selected_text: Option<String>,
    pub edit_instruction: Option<String>,
    pub question: Option<String>,
    pub question_client: Option<String>,
    pub action: Option<String>,
    pub speech_model: String,
    pub llm_model: Option<String>,
    pub word_count: u32,
    pub audio_duration_seconds: f32,
    pub synced: bool,
    pub mode_id: Option<String>,
    pub mode_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportedTranscription {
    pub text: String,
    pub timestamp_ms: i64,
}

impl Default for TranscriptionMetadata {
    fn default() -> Self {
        Self {
            selected_text: None,
            edit_instruction: None,
            question: None,
            question_client: None,
            action: None,
            speech_model: String::new(),
            llm_model: None,
            word_count: 0,
            audio_duration_seconds: 0.0,
            synced: false,
            mode_id: None,
            mode_name: None,
        }
    }
}

impl StorageManager {
    pub fn new(db_path: PathBuf) -> Result<Self> {
        if let Some(parent) = db_path.parent() {
            fs::create_dir_all(parent).with_context(|| {
                format!("Failed to create storage directory at {}", parent.display())
            })?;
        }

        let connection = Connection::open(&db_path).with_context(|| {
            format!(
                "Failed to open transcription database at {}",
                db_path.display()
            )
        })?;

        Self::configure_connection(&connection)?;
        Self::apply_migrations(&connection)?;
        search::install(&connection)?;

        let library_root = db_path
            .parent()
            .map(|parent| parent.join("library"))
            .unwrap_or_else(|| PathBuf::from("library"));

        Ok(Self {
            connection: Arc::new(Mutex::new(connection)),
            library_root,
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn save_transcription(
        &self,
        text: String,
        audio_path: String,
        status: TranscriptionStatus,
        error_message: Option<String>,
        metadata: TranscriptionMetadata,
        id_override: Option<String>,
        timestamp_override: Option<DateTime<Local>>,
    ) -> Result<TranscriptionRecord> {
        self.save_record(
            text,
            None,
            audio_path,
            status,
            error_message,
            metadata,
            id_override,
            timestamp_override,
        )
    }

    pub fn save_transcription_with_cleanup(
        &self,
        raw_text: String,
        cleaned_text: String,
        audio_path: String,
        metadata: TranscriptionMetadata,
        id_override: Option<String>,
        timestamp_override: Option<DateTime<Local>>,
    ) -> Result<TranscriptionRecord> {
        self.save_record(
            cleaned_text,
            Some(raw_text),
            audio_path,
            TranscriptionStatus::Success,
            None,
            metadata,
            id_override,
            timestamp_override,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn save_record(
        &self,
        text: String,
        raw_text: Option<String>,
        audio_path: String,
        status: TranscriptionStatus,
        error_message: Option<String>,
        metadata: TranscriptionMetadata,
        id_override: Option<String>,
        timestamp_override: Option<DateTime<Local>>,
    ) -> Result<TranscriptionRecord> {
        let record = TranscriptionRecord {
            id: id_override.unwrap_or_else(|| Uuid::new_v4().to_string()),
            timestamp: timestamp_override.unwrap_or_else(Local::now),
            text,
            llm_cleaned: raw_text.is_some(),
            raw_text,
            audio_available: !audio_path.is_empty(),
            audio_path,
            status,
            error_message,
            speech_model: metadata.speech_model,
            llm_model: metadata.llm_model,
            word_count: metadata.word_count,
            audio_duration_seconds: metadata.audio_duration_seconds,
            synced: metadata.synced,
            mode_id: metadata.mode_id,
            mode_name: metadata.mode_name,
            selected_text: metadata.selected_text,
            edit_instruction: metadata.edit_instruction,
            question: metadata.question,
            question_client: metadata.question_client,
            action: metadata.action,
        };

        let conn = self.connection.lock();
        Self::insert_record(&conn, &record)?;
        if matches!(record.status, TranscriptionStatus::Success) {
            Self::record_dictation(&conn, record.word_count, record.audio_duration_seconds)?;
        }
        Ok(record)
    }

    pub fn import_transcriptions(&self, items: &[ImportedTranscription]) -> Result<usize> {
        let mut conn = self.connection.lock();
        let tx = conn.transaction()?;

        let mut added = 0usize;
        let mut existing_at = tx.prepare("SELECT text FROM transcriptions WHERE timestamp = ?1")?;
        let mut seen: HashSet<(i64, String)> = HashSet::new();
        for item in items {
            let text = item.text.trim();
            if text.is_empty() {
                continue;
            }
            let timestamp = Local
                .timestamp_millis_opt(item.timestamp_ms)
                .single()
                .unwrap_or_else(Local::now);
            let ts_ms = timestamp.timestamp_millis();
            if !seen.insert((ts_ms, text.to_string())) {
                continue;
            }
            let mut rows = existing_at.query(params![ts_ms])?;
            let mut duplicate = false;
            while let Some(row) = rows.next()? {
                if row.get::<_, String>(0)?.trim() == text {
                    duplicate = true;
                    break;
                }
            }
            if duplicate {
                continue;
            }
            let record = TranscriptionRecord {
                id: Uuid::new_v4().to_string(),
                timestamp,
                text: text.to_string(),
                raw_text: None,
                audio_path: String::new(),
                audio_available: false,
                status: TranscriptionStatus::Success,
                error_message: None,
                llm_cleaned: false,
                selected_text: None,
                edit_instruction: None,
                question: None,
                question_client: None,
                action: None,
                speech_model: String::new(),
                llm_model: None,
                word_count: count_words(text),
                audio_duration_seconds: 0.0,
                synced: false,
                mode_id: None,
                mode_name: None,
            };
            Self::insert_record(&tx, &record)?;
            added += 1;
        }
        drop(existing_at);
        tx.commit()?;
        Ok(added)
    }

    pub fn update_with_llm_cleanup(
        &self,
        id: &str,
        cleaned_text: String,
        llm_model: Option<String>,
    ) -> Result<Option<TranscriptionRecord>> {
        let conn = self.connection.lock();
        Self::apply_llm_cleanup(&conn, id, &cleaned_text, llm_model.as_deref())
    }

    pub fn revert_to_raw(&self, id: &str) -> Result<Option<TranscriptionRecord>> {
        let conn = self.connection.lock();
        Self::revert_to_raw_internal(&conn, id)
    }

    pub fn update_transcription_result(
        &self,
        id: &str,
        text: String,
        raw_text: Option<String>,
        status: TranscriptionStatus,
        error_message: Option<String>,
        metadata: TranscriptionMetadata,
    ) -> Result<Option<TranscriptionRecord>> {
        let conn = self.connection.lock();
        let Some(existing) = Self::get_record(&conn, id)? else {
            return Ok(None);
        };
        let was_success = matches!(existing.status, TranscriptionStatus::Success);
        let new_word_count = metadata.word_count;
        let new_duration = metadata.audio_duration_seconds;

        conn.execute(
            "UPDATE transcriptions SET
                text = ?1,
                raw_text = ?2,
                status = ?3,
                error_message = ?4,
                llm_cleaned = ?5,
                speech_model = ?6,
                llm_model = ?7,
                word_count = ?8,
                audio_duration_seconds = ?9,
                synced = ?10,
                mode_id = ?11,
                mode_name = ?12
             WHERE id = ?13",
            params![
                text,
                raw_text,
                status.as_str(),
                error_message,
                raw_text.is_some(),
                metadata.speech_model,
                metadata.llm_model,
                metadata.word_count,
                metadata.audio_duration_seconds,
                metadata.synced,
                metadata.mode_id,
                metadata.mode_name,
                id,
            ],
        )?;

        if !was_success && matches!(status, TranscriptionStatus::Success) {
            Self::record_dictation(&conn, new_word_count, new_duration)?;
        }

        Self::get_record(&conn, id)
    }

    pub fn get_transcriptions_page(
        &self,
        search: Option<(&str, bool)>,
        after_ms: Option<i64>,
        before_ms: Option<i64>,
        sort: TranscriptionSort,
        limit: usize,
        offset: usize,
    ) -> Result<TranscriptionPage> {
        let conn = self.connection.lock();
        let search = search
            .map(|(s, typos)| (s.trim(), typos))
            .filter(|(s, _)| !s.is_empty());
        let mut conditions = Vec::new();
        let mut values = Vec::new();

        if let Some((search, typos)) = search {
            conditions.push("history_score(?1, text, raw_text, ?2) IS NOT NULL");
            values.push(Value::Text(search.to_owned()));
            values.push(Value::Integer(typos.into()));
            if let Some(pattern) = search::candidates(&conn, search, typos)? {
                conditions
                    .push("rowid IN (SELECT rowid FROM history_fts WHERE history_fts MATCH ?)");
                values.push(Value::Text(pattern));
            }
        }
        if let Some(after_ms) = after_ms {
            conditions.push("timestamp >= ?");
            values.push(Value::Integer(after_ms));
        }
        if let Some(before_ms) = before_ms {
            conditions.push("timestamp < ?");
            values.push(Value::Integer(before_ms));
        }

        let where_clause = if conditions.is_empty() {
            String::new()
        } else {
            format!(" WHERE {}", conditions.join(" AND "))
        };
        let order_clause = match sort {
            TranscriptionSort::Relevance
                if search.is_some_and(|(s, typos)| typos || s.contains(char::is_whitespace)) =>
            {
                "history_score(?1, text, raw_text, ?2) DESC, timestamp DESC, id DESC"
            }
            TranscriptionSort::Relevance | TranscriptionSort::Recent => "timestamp DESC, id DESC",
            TranscriptionSort::Oldest => "timestamp ASC, id ASC",
            TranscriptionSort::Longest => "word_count DESC, timestamp DESC, id DESC",
            TranscriptionSort::Shortest => "word_count ASC, timestamp DESC, id DESC",
        };
        let query_offset = offset.saturating_sub(1);
        let includes_previous = offset > 0;
        let fetch_limit = limit.saturating_add(usize::from(includes_previous));

        let query = format!(
            "SELECT id, timestamp, text, raw_text, audio_path, status, error_message, llm_cleaned,
                    speech_model, llm_model, word_count, audio_duration_seconds, synced, mode_id, mode_name, selected_text, edit_instruction, question, question_client, action
             FROM transcriptions{where_clause}
             ORDER BY {order_clause}
             LIMIT ? OFFSET ?"
        );
        let total_count = if offset == 0 {
            let count_query = format!("SELECT COUNT(*) FROM transcriptions{where_clause}");
            Some(
                conn.query_row(&count_query, params_from_iter(values.clone()), |row| {
                    row.get::<_, i64>(0).map(|count| count.max(0) as usize)
                })?,
            )
        } else {
            None
        };
        values.push(Value::Integer(fetch_limit as i64));
        values.push(Value::Integer(query_offset as i64));
        let mut records = {
            let mut stmt = conn.prepare(&query)?;
            stmt.query_map(params_from_iter(values), Self::record_from_row)?
                .collect::<rusqlite::Result<Vec<_>>>()?
        };
        let previous_timestamp = if includes_previous {
            records.first().map(|record| record.timestamp)
        } else {
            None
        };
        if includes_previous && !records.is_empty() {
            records.remove(0);
        }
        Self::resolve_audio_availability(&mut records);

        Ok(TranscriptionPage {
            items: records
                .into_iter()
                .map(TranscriptionListItem::from)
                .collect(),
            total_count,
            previous_timestamp,
        })
    }

    pub fn get_recent_transcriptions(&self, limit: usize) -> Result<Vec<TranscriptionRecord>> {
        self.get_recent_transcriptions_page(limit, 0)
    }

    pub fn get_recent_transcriptions_page(
        &self,
        limit: usize,
        offset: usize,
    ) -> Result<Vec<TranscriptionRecord>> {
        if limit == 0 {
            return Ok(Vec::new());
        }

        let mut records = {
            let conn = self.connection.lock();
            let mut stmt = conn.prepare(
                "SELECT id, timestamp, text, raw_text, audio_path, status, error_message, llm_cleaned,
                        speech_model, llm_model, word_count, audio_duration_seconds, synced, mode_id, mode_name, selected_text, edit_instruction, question, question_client, action
                 FROM transcriptions
                 WHERE status = ?1 AND text <> ''
                 ORDER BY timestamp DESC, id DESC
                 LIMIT ?2 OFFSET ?3",
            )?;

            stmt.query_map(
                params![
                    TranscriptionStatus::Success.as_str(),
                    limit as i64,
                    offset as i64
                ],
                Self::record_from_row,
            )?
            .collect::<rusqlite::Result<Vec<_>>>()?
        };

        Self::resolve_audio_availability(&mut records);
        Ok(records)
    }

    pub fn search_transcriptions(
        &self,
        needle: &str,
        limit: usize,
    ) -> Result<Vec<TranscriptionRecord>> {
        if limit == 0 {
            return Ok(Vec::new());
        }

        let escaped = needle
            .replace('\\', "\\\\")
            .replace('%', "\\%")
            .replace('_', "\\_");
        let pattern = format!("%{escaped}%");
        let mut records = {
            let conn = self.connection.lock();
            let mut stmt = conn.prepare(
                "SELECT id, timestamp, text, raw_text, audio_path, status, error_message, llm_cleaned,
                        speech_model, llm_model, word_count, audio_duration_seconds, synced, mode_id, mode_name, selected_text, edit_instruction, question, question_client, action
                 FROM transcriptions
                 WHERE status = ?1 AND text <> ''
                   AND (text LIKE ?2 ESCAPE '\\' OR raw_text LIKE ?2 ESCAPE '\\')
                 ORDER BY timestamp DESC
                 LIMIT ?3",
            )?;

            stmt.query_map(
                params![TranscriptionStatus::Success.as_str(), pattern, limit as i64],
                Self::record_from_row,
            )?
            .collect::<rusqlite::Result<Vec<_>>>()?
        };

        Self::resolve_audio_availability(&mut records);
        Ok(records)
    }

    pub fn lifetime_stats(&self) -> Result<LifetimeStats> {
        let conn = self.connection.lock();
        let stats = conn
            .query_row(
                "SELECT words, duration_ms, dictations FROM lifetime_stats WHERE id = 1",
                [],
                |row| {
                    Ok(LifetimeStats {
                        words: row.get::<_, i64>(0)?.max(0) as u64,
                        duration_ms: row.get::<_, i64>(1)?.max(0) as u64,
                        dictations: row.get::<_, i64>(2)?.max(0) as u64,
                    })
                },
            )
            .optional()?;
        Ok(stats.unwrap_or_default())
    }

    pub fn today_dictation_stats(&self, start_ms: i64, end_ms: i64) -> Result<TodayDictationStats> {
        let conn = self.connection.lock();
        conn.query_row(
            "SELECT COUNT(*),
                    COALESCE(SUM(word_count), 0),
                    COALESCE(SUM(audio_duration_seconds), 0),
                    COALESCE(MAX(word_count), 0),
                    COALESCE(MAX(audio_duration_seconds), 0),
                    COALESCE(SUM(llm_cleaned), 0)
             FROM transcriptions
             WHERE status = 'success' AND timestamp >= ?1 AND timestamp < ?2",
            params![start_ms, end_ms],
            |row| {
                Ok(TodayDictationStats {
                    count: row.get::<_, i64>(0)?.max(0) as u64,
                    words: row.get::<_, i64>(1)?.max(0) as u64,
                    audio_seconds: row.get::<_, f64>(2)?.max(0.0),
                    longest_words: row.get::<_, i64>(3)?.max(0) as u64,
                    longest_audio_seconds: row.get::<_, f64>(4)?.max(0.0),
                    llm_cleaned_count: row.get::<_, i64>(5)?.max(0) as u64,
                })
            },
        )
        .map_err(Into::into)
    }

    // Grouped in SQLite's localtime so a day boundary matches the user's clock.
    pub fn dictation_activity(&self, start_ms: i64) -> Result<DictationActivity> {
        let conn = self.connection.lock();
        let mut stmt = conn.prepare(
            "SELECT date(timestamp / 1000, 'unixepoch', 'localtime') AS day,
                    COUNT(*),
                    COALESCE(SUM(word_count), 0)
             FROM transcriptions
             WHERE status = 'success' AND timestamp >= ?1
             GROUP BY day
             ORDER BY day",
        )?;
        let rows = stmt.query_map(params![start_ms], |row| {
            Ok(DictationDay {
                day: row.get::<_, String>(0)?,
                count: row.get::<_, i64>(1)?.max(0) as u64,
                words: row.get::<_, i64>(2)?.max(0) as u64,
            })
        })?;
        let days = rows.collect::<rusqlite::Result<Vec<_>>>()?;
        let (current_streak, best_streak) = Self::streaks(&conn, Local::now().date_naive())?;
        Ok(DictationActivity {
            days,
            current_streak,
            best_streak,
        })
    }

    fn streaks(conn: &Connection, today: NaiveDate) -> Result<(u32, u32)> {
        let mut stmt =
            conn.prepare("SELECT day FROM dictation_days WHERE day <= ?1 ORDER BY day")?;
        let days = stmt.query_map([today.to_string()], |row| row.get::<_, String>(0))?;
        let mut next_day = None;
        let mut run = 0;
        let mut best = 0;
        for day in days {
            let day = day?.parse::<NaiveDate>()?;
            run = if next_day == Some(day) { run + 1 } else { 1 };
            best = best.max(run);
            next_day = day.succ_opt();
        }
        let current = if next_day.is_some_and(|day| day >= today) {
            run
        } else {
            0
        };
        Ok((current, best))
    }

    fn record_dictation(
        conn: &Connection,
        word_count: u32,
        audio_duration_seconds: f32,
    ) -> Result<()> {
        let duration_ms = (audio_duration_seconds.max(0.0) * 1000.0).round() as i64;
        conn.execute(
            "UPDATE lifetime_stats
                SET words = words + ?1,
                    duration_ms = duration_ms + ?2,
                    dictations = dictations + 1
                WHERE id = 1",
            params![word_count as i64, duration_ms],
        )?;
        Ok(())
    }

    /// None when there is no such entry. Otherwise the audio path to remove, or
    /// None when another entry still uses that audio.
    pub fn delete(&self, id: &str) -> Result<Option<Option<String>>> {
        let conn = self.connection.lock();
        let record = Self::get_record(&conn, id)?;
        let Some(record) = record else {
            return Ok(None);
        };
        conn.execute("DELETE FROM transcriptions WHERE id = ?1", params![id])?;
        // Failed retries from older versions saved a second entry for the same
        // audio, so keep the file while another entry still uses it.
        let shared: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM transcriptions WHERE audio_path = ?1)",
            params![record.audio_path],
            |row| row.get(0),
        )?;
        Ok(Some((!shared).then_some(record.audio_path)))
    }

    pub fn count_prunable_before(&self, cutoff_millis: i64) -> Result<u32> {
        let conn = self.connection.lock();
        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM transcriptions WHERE timestamp <= ?1",
            params![cutoff_millis],
            |row| row.get(0),
        )?;
        Ok(count.max(0) as u32)
    }

    /// Deletes the entries up to the cutoff and returns how many went, with the
    /// audio paths no remaining entry uses.
    fn prune_before(&self, cutoff_millis: i64) -> Result<(u32, Vec<String>)> {
        let conn = self.connection.lock();
        let mut stmt = conn.prepare(
            "SELECT audio_path FROM transcriptions WHERE timestamp <= ?1
             EXCEPT
             SELECT audio_path FROM transcriptions WHERE timestamp > ?1",
        )?;
        let audio_paths: Vec<String> = stmt
            .query_map(params![cutoff_millis], |row| row.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        drop(stmt);
        let count = conn.execute(
            "DELETE FROM transcriptions WHERE timestamp <= ?1",
            params![cutoff_millis],
        )?;
        Ok((count as u32, audio_paths))
    }

    pub fn prune_before_and_remove_files(&self, cutoff_millis: i64) -> Result<u32> {
        let (count, audio_paths) = self.prune_before(cutoff_millis)?;
        for audio_path in audio_paths {
            let path = PathBuf::from(audio_path);
            if path.exists() {
                let _ = fs::remove_file(path);
            }
        }
        Ok(count)
    }

    pub fn get_by_id(&self, id: &str) -> Option<TranscriptionRecord> {
        let conn = self.connection.lock();
        match Self::get_record(&conn, id) {
            Ok(record) => record,
            Err(err) => {
                tracing::error!("Failed to read transcription {id}: {err}");
                None
            }
        }
    }

    fn insert_record(conn: &Connection, record: &TranscriptionRecord) -> Result<()> {
        let timestamp = record.timestamp.timestamp_millis();
        conn.execute(
            "INSERT INTO transcriptions (
                id,
                timestamp,
                text,
                raw_text,
                audio_path,
                status,
                error_message,
                llm_cleaned,
                speech_model,
                llm_model,
                word_count,
                audio_duration_seconds,
                synced,
                mode_id,
                mode_name, selected_text, edit_instruction, question, question_client, action
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20)",
            params![
                record.id,
                timestamp,
                record.text,
                record.raw_text,
                record.audio_path,
                record.status.as_str(),
                record.error_message,
                if record.llm_cleaned { 1 } else { 0 },
                record.speech_model,
                record.llm_model,
                record.word_count as i64,
                record.audio_duration_seconds as f64,
                if record.synced { 1 } else { 0 },
                record.mode_id,
                record.mode_name,
                record.selected_text,
                record.edit_instruction,
                record.question,
                record.question_client,
                record.action,
            ],
        )?;
        Ok(())
    }

    fn apply_llm_cleanup(
        conn: &Connection,
        id: &str,
        cleaned_text: &str,
        llm_model: Option<&str>,
    ) -> Result<Option<TranscriptionRecord>> {
        if let Some(mut record) = Self::get_record(conn, id)? {
            if record.raw_text.is_none() {
                record.raw_text = Some(record.text.clone());
            }
            record.text = cleaned_text.to_string();
            record.llm_cleaned = true;
            record.llm_model = llm_model.map(|value| value.to_string());
            record.word_count = count_words(&record.text);
            record.synced = false;

            conn.execute(
                "UPDATE transcriptions
                 SET text = ?1, raw_text = ?2, llm_cleaned = 1, llm_model = ?3, word_count = ?4, synced = 0
                 WHERE id = ?5",
                params![
                    record.text,
                    record.raw_text,
                    record.llm_model,
                    record.word_count as i64,
                    id
                ],
            )?;

            Ok(Some(record))
        } else {
            Ok(None)
        }
    }

    fn revert_to_raw_internal(conn: &Connection, id: &str) -> Result<Option<TranscriptionRecord>> {
        if let Some(mut record) = Self::get_record(conn, id)?
            && let Some(raw) = record.raw_text.take()
        {
            record.text = raw;
            record.llm_cleaned = false;
            record.word_count = count_words(&record.text);
            record.llm_model = None;
            record.synced = false;
            conn.execute(
                    "UPDATE transcriptions
                     SET text = ?1, raw_text = NULL, llm_cleaned = 0, llm_model = NULL, word_count = ?2, synced = 0
                     WHERE id = ?3",
                    params![record.text, record.word_count as i64, id],
                )?;
            return Ok(Some(record));
        }
        Ok(None)
    }

    fn get_record(conn: &Connection, id: &str) -> Result<Option<TranscriptionRecord>> {
        let mut record = conn
            .query_row(
                "SELECT id, timestamp, text, raw_text, audio_path, status, error_message, llm_cleaned,
                        speech_model, llm_model, word_count, audio_duration_seconds, synced, mode_id, mode_name, selected_text, edit_instruction, question, question_client, action
                 FROM transcriptions WHERE id = ?1",
                params![id],
                Self::record_from_row,
            )
            .optional()?;
        if let Some(record) = record.as_mut() {
            Self::resolve_audio_availability(std::slice::from_mut(record));
        }
        Ok(record)
    }

    fn resolve_audio_availability(records: &mut [TranscriptionRecord]) {
        #[cfg(target_os = "macos")]
        use crate::platform::macos::file_names;

        let mut directories = HashMap::new();
        #[cfg(target_os = "macos")]
        let page_size = records.len();
        for record in records {
            let path = std::path::Path::new(&record.audio_path);
            let (Some(parent), Some(file_name)) = (path.parent(), path.file_name()) else {
                record.audio_available = !record.audio_path.is_empty() && path.exists();
                continue;
            };

            let list = || {
                fs::read_dir(parent).map_or_default(|entries| {
                    entries
                        .flatten()
                        .map(|entry| entry.file_name())
                        .collect::<HashSet<_>>()
                })
            };
            let names = directories.entry(parent).or_insert_with(|| {
                #[cfg(target_os = "macos")]
                if file_names::prefer_direct_lookup(parent, page_size) {
                    return None;
                }
                Some(list())
            });
            #[cfg(target_os = "macos")]
            if names.is_none()
                && let Some(found) = file_names::has_exact_name(path)
            {
                record.audio_available = found;
                continue;
            }
            record.audio_available = names.get_or_insert_with(list).contains(file_name);
        }
    }

    fn record_from_row(row: &Row<'_>) -> rusqlite::Result<TranscriptionRecord> {
        let timestamp_ms: i64 = row.get("timestamp")?;
        let timestamp = Local
            .timestamp_millis_opt(timestamp_ms)
            .single()
            .ok_or_else(|| {
                rusqlite::Error::FromSqlConversionFailure(
                    0,
                    Type::Integer,
                    Box::new(io::Error::new(
                        io::ErrorKind::InvalidData,
                        format!("Invalid timestamp stored in database: {timestamp_ms}"),
                    )) as Box<dyn std::error::Error + Send + Sync + 'static>,
                )
            })?;

        let status_value: String = row.get("status")?;
        let status = TranscriptionStatus::from_str(&status_value).map_err(|err| {
            rusqlite::Error::FromSqlConversionFailure(
                0,
                Type::Text,
                Box::new(io::Error::new(io::ErrorKind::InvalidData, err.to_string()))
                    as Box<dyn std::error::Error + Send + Sync + 'static>,
            )
        })?;

        Ok(TranscriptionRecord {
            id: row.get("id")?,
            timestamp,
            text: row.get("text")?,
            raw_text: row.get("raw_text")?,
            selected_text: row.get("selected_text")?,
            edit_instruction: row.get("edit_instruction")?,
            question: row.get("question")?,
            question_client: row.get("question_client")?,
            action: row.get("action")?,
            audio_path: row.get("audio_path")?,
            // Filled in by resolve_audio_availability after the query.
            audio_available: false,
            status,
            error_message: row.get("error_message")?,
            llm_cleaned: row.get::<_, i64>("llm_cleaned")? == 1,
            speech_model: row.get("speech_model")?,
            llm_model: row.get("llm_model")?,
            word_count: row.get::<_, i64>("word_count")? as u32,
            audio_duration_seconds: row.get::<_, f64>("audio_duration_seconds")? as f32,
            synced: row.get::<_, i64>("synced").unwrap_or(0) == 1,
            mode_id: row.get("mode_id").unwrap_or(None),
            mode_name: row.get("mode_name").unwrap_or(None),
        })
    }

    fn configure_connection(conn: &Connection) -> Result<()> {
        conn.busy_timeout(Duration::from_secs(2))?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;\nPRAGMA synchronous = NORMAL;\nPRAGMA foreign_keys = ON;",
        )?;
        Ok(())
    }

    fn apply_migrations(conn: &Connection) -> Result<()> {
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS transcriptions (
                id TEXT PRIMARY KEY,
                timestamp INTEGER NOT NULL,
                text TEXT NOT NULL,
                raw_text TEXT NULL,
                audio_path TEXT NOT NULL,
                status TEXT NOT NULL,
                error_message TEXT NULL,
                llm_cleaned INTEGER NOT NULL DEFAULT 0,
                speech_model TEXT NOT NULL DEFAULT '',
                llm_model TEXT NULL,
                word_count INTEGER NOT NULL DEFAULT 0,
                audio_duration_seconds REAL NOT NULL DEFAULT 0,
                synced INTEGER NOT NULL DEFAULT 0,
                mode_id TEXT NULL,
                mode_name TEXT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_transcriptions_timestamp ON transcriptions(timestamp);
            CREATE INDEX IF NOT EXISTS idx_transcriptions_status_timestamp ON transcriptions(status, timestamp DESC);
            DROP INDEX IF EXISTS idx_transcriptions_status;
            CREATE INDEX IF NOT EXISTS idx_transcriptions_speech_model ON transcriptions(speech_model);

            CREATE TABLE IF NOT EXISTS library_items (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                audio_path TEXT NOT NULL,
                source_path TEXT NOT NULL DEFAULT '',
                store_original INTEGER NOT NULL DEFAULT 0,
                status TEXT NOT NULL DEFAULT 'pending',
                progress REAL DEFAULT 0,
                error_message TEXT,
                transcript TEXT,
                segments TEXT,
                words TEXT,
                duration_seconds REAL NOT NULL,
                file_size_bytes INTEGER NOT NULL,
                original_format TEXT NOT NULL,
                created_at TEXT NOT NULL,
                transcribed_at TEXT,
                tags TEXT NOT NULL DEFAULT '[]',
                llm_cleanup_enabled INTEGER NOT NULL DEFAULT 0,
                speech_model TEXT NOT NULL,
                show_timestamps INTEGER NOT NULL DEFAULT 0,
                detect_speakers INTEGER NOT NULL DEFAULT 0,
                kind TEXT NOT NULL DEFAULT 'import',
                speakers TEXT
            );
            CREATE INDEX IF NOT EXISTS idx_library_items_created_at ON library_items(created_at DESC);
            CREATE INDEX IF NOT EXISTS idx_library_items_status ON library_items(status);

            CREATE TABLE IF NOT EXISTS lifetime_stats (
                id INTEGER PRIMARY KEY CHECK (id = 1),
                words INTEGER NOT NULL DEFAULT 0,
                duration_ms INTEGER NOT NULL DEFAULT 0,
                dictations INTEGER NOT NULL DEFAULT 0
            );",
        )?;

        Self::ensure_column(
            conn,
            "library_items",
            "words",
            "ALTER TABLE library_items ADD COLUMN words TEXT",
        )?;
        Self::ensure_column(
            conn,
            "library_items",
            "kind",
            "ALTER TABLE library_items ADD COLUMN kind TEXT NOT NULL DEFAULT 'import'",
        )?;
        Self::ensure_column(
            conn,
            "library_items",
            "speakers",
            "ALTER TABLE library_items ADD COLUMN speakers TEXT",
        )?;
        Self::ensure_column(
            conn,
            "library_items",
            "detect_speakers",
            "ALTER TABLE library_items ADD COLUMN detect_speakers INTEGER NOT NULL DEFAULT 0",
        )?;
        Self::ensure_column(
            conn,
            "library_items",
            "secondary_audio_path",
            "ALTER TABLE library_items ADD COLUMN secondary_audio_path TEXT",
        )?;
        Self::ensure_column(
            conn,
            "library_items",
            "sources",
            "ALTER TABLE library_items ADD COLUMN sources TEXT",
        )?;
        Self::ensure_column(
            conn,
            "library_items",
            "bookmarks",
            "ALTER TABLE library_items ADD COLUMN bookmarks TEXT",
        )?;
        Self::ensure_column(
            conn,
            "library_items",
            "transcript_edited",
            "ALTER TABLE library_items ADD COLUMN transcript_edited INTEGER NOT NULL DEFAULT 0",
        )?;
        Self::ensure_column(
            conn,
            "library_items",
            "previous_transcript",
            "ALTER TABLE library_items ADD COLUMN previous_transcript TEXT",
        )?;
        Self::ensure_column(
            conn,
            "library_items",
            "deleted",
            "ALTER TABLE library_items ADD COLUMN deleted INTEGER NOT NULL DEFAULT 0",
        )?;

        Self::ensure_column(
            conn,
            "transcriptions",
            "selected_text",
            "ALTER TABLE transcriptions ADD COLUMN selected_text TEXT",
        )?;
        Self::ensure_column(
            conn,
            "transcriptions",
            "edit_instruction",
            "ALTER TABLE transcriptions ADD COLUMN edit_instruction TEXT",
        )?;
        Self::ensure_column(
            conn,
            "transcriptions",
            "question",
            "ALTER TABLE transcriptions ADD COLUMN question TEXT",
        )?;
        Self::ensure_column(
            conn,
            "transcriptions",
            "question_client",
            "ALTER TABLE transcriptions ADD COLUMN question_client TEXT",
        )?;
        Self::ensure_column(
            conn,
            "transcriptions",
            "action",
            "ALTER TABLE transcriptions ADD COLUMN action TEXT",
        )?;

        // Like lifetime totals, an active day survives deletion of its transcripts.
        if !conn.table_exists(None, "dictation_days")? {
            let tx = conn.unchecked_transaction()?;
            tx.execute_batch(
                "CREATE TABLE dictation_days (day TEXT PRIMARY KEY) WITHOUT ROWID;
                 INSERT OR IGNORE INTO dictation_days
                 SELECT date(timestamp / 1000, 'unixepoch', 'localtime')
                 FROM transcriptions WHERE status = 'success';

                 CREATE TRIGGER dictation_day_insert AFTER INSERT ON transcriptions
                 WHEN NEW.status = 'success' BEGIN
                     INSERT OR IGNORE INTO dictation_days VALUES (date(NEW.timestamp / 1000, 'unixepoch', 'localtime'));
                 END;
                 CREATE TRIGGER dictation_day_retry AFTER UPDATE OF status ON transcriptions
                 WHEN OLD.status <> 'success' AND NEW.status = 'success' BEGIN
                     INSERT OR IGNORE INTO dictation_days VALUES (date(NEW.timestamp / 1000, 'unixepoch', 'localtime'));
                 END;",
            )?;
            tx.commit()?;
        }

        let stats_seeded: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM lifetime_stats WHERE id = 1)",
            [],
            |row| row.get(0),
        )?;
        if !stats_seeded {
            conn.execute(
                "INSERT INTO lifetime_stats (id, words, duration_ms, dictations)
                 SELECT 1,
                        COALESCE(SUM(word_count), 0),
                        COALESCE(SUM(CAST(ROUND(audio_duration_seconds * 1000) AS INTEGER)), 0),
                        COUNT(*)
                 FROM transcriptions
                 WHERE status = 'success'",
                [],
            )?;
        }

        Ok(())
    }

    fn ensure_column(conn: &Connection, table: &str, column: &str, add_sql: &str) -> Result<()> {
        if !Self::column_exists(conn, table, column)? {
            conn.execute(add_sql, [])?;
        }
        Ok(())
    }

    fn column_exists(conn: &Connection, table: &str, column: &str) -> Result<bool> {
        let query = format!("PRAGMA table_info({table})");
        let mut stmt = conn.prepare(&query)?;
        let mut rows = stmt.query([])?;
        while let Some(row) = rows.next()? {
            let name: String = row.get("name")?;
            if name == column {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

impl StorageManager {
    pub fn insert_library_item(&self, item: LibraryItem) -> Result<LibraryItem> {
        let conn = self.connection.lock();
        crate::library::repo::insert_library_item(&conn, item)
    }

    /// Refuses writes on this connection, for readers like `glimpse mcp`.
    pub fn set_query_only(&self) -> Result<()> {
        self.connection
            .lock()
            .pragma_update(None, "query_only", true)
            .context("Failed to make the database read-only")
    }

    pub fn get_library_item(&self, id: &str) -> Result<Option<LibraryItem>> {
        let conn = self.connection.lock();
        crate::library::repo::get_library_item(&conn, &self.library_root, id)
    }

    pub fn get_library_items_page(
        &self,
        filter: LibraryFilter,
        limit: usize,
        offset: usize,
    ) -> Result<(Vec<LibraryItem>, bool)> {
        let conn = self.connection.lock();
        crate::library::repo::query_library_page(
            &conn,
            &self.library_root,
            crate::library::repo::PageContent::Full,
            filter,
            limit,
            offset,
        )
    }

    pub fn get_library_export_page(
        &self,
        limit: usize,
        offset: usize,
        include_segments: bool,
    ) -> Result<(Vec<LibraryItem>, bool)> {
        crate::library::repo::query_library_page(
            &self.connection.lock(),
            &self.library_root,
            crate::library::repo::PageContent::Export { include_segments },
            LibraryFilter::default(),
            limit,
            offset,
        )
    }

    pub fn get_library_list_page(
        &self,
        filter: LibraryFilter,
        limit: usize,
        offset: usize,
    ) -> Result<crate::library::LibraryItemsPage> {
        let conn = self.connection.lock();
        crate::library::repo::get_library_list_page(
            &conn,
            &self.library_root,
            filter,
            limit,
            offset,
        )
    }

    pub fn get_recoverable_library_items(&self) -> Result<Vec<LibraryItem>> {
        let conn = self.connection.lock();
        crate::library::repo::get_recoverable_library_items(&conn, &self.library_root)
    }

    pub fn mark_library_item_cancelling(&self, id: &str) -> Result<bool> {
        let conn = self.connection.lock();
        crate::library::repo::mark_library_item_cancelling(&conn, id)
    }

    pub fn update_library_item(
        &self,
        id: &str,
        patch: LibraryItemPatch,
    ) -> Result<Option<LibraryItem>> {
        let mut conn = self.connection.lock();
        crate::library::repo::update_library_item(&mut conn, &self.library_root, id, patch)
    }

    /// Applies the patch only while `unchanged` holds for the stored item; None otherwise.
    pub fn update_library_item_if(
        &self,
        id: &str,
        patch: LibraryItemPatch,
        unchanged: impl FnOnce(&LibraryItem) -> bool,
    ) -> Result<Option<LibraryItem>> {
        let mut conn = self.connection.lock();
        match crate::library::repo::get_library_item(&conn, &self.library_root, id)? {
            Some(current) if unchanged(&current) => {
                crate::library::repo::update_library_item(&mut conn, &self.library_root, id, patch)
            }
            _ => Ok(None),
        }
    }

    pub fn get_previous_library_transcript(
        &self,
        id: &str,
    ) -> Result<Option<crate::library::PreviousTranscript>> {
        let conn = self.connection.lock();
        crate::library::repo::get_previous_transcript(&conn, id)
    }

    pub fn delete_library_item(&self, id: &str) -> Result<bool> {
        let conn = self.connection.lock();
        crate::library::repo::delete_library_item(&conn, id)
    }

    pub fn restore_library_item(&self, id: &str) -> Result<bool> {
        let conn = self.connection.lock();
        crate::library::repo::restore_library_item(&conn, id)
    }

    pub fn get_deleted_library_items(&self) -> Result<Vec<LibraryItem>> {
        let conn = self.connection.lock();
        crate::library::repo::get_deleted_library_items(&conn, &self.library_root)
    }

    pub fn purge_library_item(&self, id: &str) -> Result<()> {
        let conn = self.connection.lock();
        crate::library::repo::purge_library_item(&conn, id)
    }

    pub fn get_library_folders(&self) -> Result<Vec<String>> {
        crate::library::folders::list_folders(&self.library_root)
    }

    pub fn create_library_folder(&self, name: &str) -> Result<String> {
        crate::library::folders::create_folder(&self.library_root, name)
    }

    pub fn move_library_item(&self, id: &str, folder: Option<&str>) -> Result<()> {
        let mut conn = self.connection.lock();
        crate::library::folders::move_item(&mut conn, &self.library_root, id, folder)
    }

    pub fn rename_library_folder(&self, from: &str, to: &str) -> Result<String> {
        let mut conn = self.connection.lock();
        crate::library::folders::rename_folder(&mut conn, &self.library_root, from, to)
    }

    pub fn delete_library_folder(&self, name: &str) -> Result<()> {
        let mut conn = self.connection.lock();
        crate::library::folders::delete_folder(&mut conn, &self.library_root, name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streaks_survive_manual_deletion_and_auto_delete() -> Result<()> {
        let storage = StorageManager::new(":memory:".into())?;
        let today = Local::now().date_naive();
        let save = |day: NaiveDate, status| {
            storage.save_transcription(
                "note".into(),
                String::new(),
                status,
                None,
                TranscriptionMetadata::default(),
                None,
                Some(
                    day.and_hms_opt(12, 0, 0)
                        .unwrap()
                        .and_local_timezone(Local)
                        .unwrap(),
                ),
            )
        };
        let yesterday = today.pred_opt().unwrap();
        let retry = save(yesterday, TranscriptionStatus::Error)?;
        save(today, TranscriptionStatus::Success)?;
        save(today, TranscriptionStatus::Success)?;
        assert_eq!(storage.dictation_activity(0)?.best_streak, 1);
        storage.update_transcription_result(
            &retry.id,
            "note".into(),
            None,
            TranscriptionStatus::Success,
            None,
            TranscriptionMetadata::default(),
        )?;
        storage.delete(&retry.id)?;
        assert_eq!(storage.prune_before_and_remove_files(i64::MAX)?, 2);
        let activity = storage.dictation_activity(0)?;
        assert!(activity.days.is_empty());
        assert_eq!((activity.current_streak, activity.best_streak), (2, 2));
        assert_eq!(storage.lifetime_stats()?.dictations, 3);
        Ok(())
    }

    #[test]
    fn streaks_backfill_history_beyond_the_chart_and_expire_after_a_missed_day() -> Result<()> {
        let conn = Connection::open_in_memory()?;
        StorageManager::apply_migrations(&conn)?;
        conn.execute_batch(
            "DROP TRIGGER dictation_day_insert;
             DROP TRIGGER dictation_day_retry;
             DROP TABLE dictation_days;
             WITH days(day) AS (VALUES ('2020-03-01'), ('2020-02-28'), ('2020-02-29'))
             INSERT INTO transcriptions (id, timestamp, text, audio_path, status)
             SELECT day, unixepoch(day || ' 12:00', 'utc') * 1000, '', '', 'success' FROM days;",
        )?;
        StorageManager::apply_migrations(&conn)?;
        let day = |d| NaiveDate::from_ymd_opt(2020, 3, d).unwrap();
        assert_eq!(StorageManager::streaks(&conn, day(1))?, (3, 3));
        assert_eq!(StorageManager::streaks(&conn, day(2))?, (3, 3));
        assert_eq!(StorageManager::streaks(&conn, day(3))?, (0, 3));
        assert_eq!(
            StorageManager::streaks(&conn, Local::now().date_naive())?,
            (0, 3)
        );
        Ok(())
    }

    #[test]
    fn cleanup_removes_expired_audio_only_after_its_last_use() {
        let root = std::env::temp_dir().join(format!("glimpse-cleanup-{}", Uuid::new_v4()));
        let storage = StorageManager::new(root.join("transcriptions.db")).unwrap();
        let shared = root.join("shared.wav");
        let expired = root.join("expired.wav");
        let boundary = root.join("boundary.wav");
        for path in [&shared, &expired, &boundary] {
            fs::write(path, b"audio").unwrap();
        }
        for (time, path) in [
            (1, &shared),
            (2, &expired),
            (3, &expired),
            (4, &boundary),
            (5, &shared),
        ] {
            storage
                .save_transcription(
                    "note".into(),
                    path.display().to_string(),
                    TranscriptionStatus::Success,
                    None,
                    TranscriptionMetadata::default(),
                    Some(time.to_string()),
                    Some(Local.timestamp_millis_opt(time).unwrap()),
                )
                .unwrap();
        }

        assert_eq!(storage.prune_before_and_remove_files(4).unwrap(), 4);
        let remaining = storage.get_recent_transcriptions(5).unwrap();
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].id, "5");
        assert!(shared.exists());
        assert!(!expired.exists());
        assert!(!boundary.exists());
        assert_eq!(storage.prune_before_and_remove_files(5).unwrap(), 1);
        assert!(!shared.exists());

        drop(storage);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn transcription_pages_filter_sort_and_aggregate() {
        let root = std::env::temp_dir().join(format!("glimpse-storage-test-{}", Uuid::new_v4()));
        let storage = StorageManager::new(root.join("transcriptions.db")).unwrap();
        let first = Local.with_ymd_and_hms(2026, 7, 13, 9, 0, 0).unwrap();
        let second = Local.with_ymd_and_hms(2026, 7, 13, 10, 0, 0).unwrap();
        let third = Local.with_ymd_and_hms(2026, 7, 14, 9, 0, 0).unwrap();

        for (text, timestamp, word_count, status) in [
            ("short note", first, 2, TranscriptionStatus::Success),
            (
                "a much longer searchable note",
                second,
                5,
                TranscriptionStatus::Success,
            ),
            ("failed note", third, 0, TranscriptionStatus::Error),
        ] {
            storage
                .save_transcription(
                    text.to_string(),
                    String::new(),
                    status,
                    None,
                    TranscriptionMetadata {
                        word_count,
                        ..Default::default()
                    },
                    None,
                    Some(timestamp),
                )
                .unwrap();
        }

        let recent = storage
            .get_transcriptions_page(None, None, None, TranscriptionSort::Recent, 2, 0)
            .unwrap();
        assert_eq!(recent.total_count, Some(3));
        assert_eq!(recent.previous_timestamp, None);
        assert_eq!(recent.items[0].text, "failed note");

        let next = storage
            .get_transcriptions_page(None, None, None, TranscriptionSort::Recent, 1, 1)
            .unwrap();
        assert_eq!(next.total_count, None);
        assert_eq!(next.previous_timestamp, Some(third));
        assert_eq!(next.items[0].text, "a much longer searchable note");

        let longest = storage
            .get_transcriptions_page(None, None, None, TranscriptionSort::Longest, 3, 0)
            .unwrap();
        assert_eq!(longest.items[0].text, "a much longer searchable note");

        let search = storage
            .get_transcriptions_page(
                Some(("searchable", true)),
                None,
                None,
                TranscriptionSort::Recent,
                10,
                0,
            )
            .unwrap();
        assert_eq!(search.items.len(), 1);

        let stats = storage
            .today_dictation_stats(first.timestamp_millis(), third.timestamp_millis())
            .unwrap();
        assert_eq!(stats.count, 2);
        assert_eq!(stats.words, 7);
        assert_eq!(stats.longest_words, 5);

        drop(storage);
        fs::remove_dir_all(root).unwrap();
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn audio_lookup_matches_directory_entries_for_small_and_large_folders() {
        use crate::platform::macos::file_names::prefer_direct_lookup;
        use std::os::unix::fs::symlink;

        let root = std::env::temp_dir().join(format!("glimpse-audio-{}", Uuid::new_v4()));
        let storage = StorageManager::new(root.join("transcriptions.db")).unwrap();
        let dir = root.join("audio");
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("Audio.wav"), b"audio").unwrap();
        fs::write(dir.join("会議.wav"), b"audio").unwrap();
        symlink("missing.wav", dir.join("broken.wav")).unwrap();

        let paths = [
            "Audio.wav",
            "audio.wav",
            "会議.wav",
            "missing.wav",
            "broken.wav",
        ];
        for name in paths {
            storage
                .save_transcription(
                    name.to_string(),
                    dir.join(name).display().to_string(),
                    TranscriptionStatus::Success,
                    None,
                    TranscriptionMetadata::default(),
                    None,
                    None,
                )
                .unwrap();
        }

        for direct in [false, true] {
            if direct {
                for i in 0..50 {
                    fs::write(dir.join(i.to_string()), []).unwrap();
                }
            }
            assert_eq!(prefer_direct_lookup(&dir, paths.len()), direct);
            let entries: HashSet<_> = fs::read_dir(&dir)
                .unwrap()
                .map(|entry| entry.unwrap().file_name())
                .collect();
            let rows = storage.get_recent_transcriptions(paths.len()).unwrap();
            assert_eq!(rows.len(), paths.len());
            for row in rows {
                let name = std::ffi::OsStr::new(&row.text);
                assert_eq!(row.audio_available, entries.contains(name), "{name:?}");
            }
        }
        drop(storage);
        fs::remove_dir_all(root).unwrap();
    }
}
