use std::collections::HashMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use uuid::Uuid;

use crate::domain::error::DomainError;

pub const MAX_SYNC_PUSH_OPS: usize = 200;
pub const MAX_FEEDBACK_SUBJECT_LEN: usize = 150;
pub const MAX_FEEDBACK_MESSAGE_LEN: usize = 4000;

/// Sync operation action type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SyncAction {
    Upsert,
    Delete,
}

/// Incoming client sync mutation queued offline or on another device.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SyncOperationInput {
    pub op_id: Uuid,
    pub entity_type: String,
    pub entity_id: Uuid,
    pub action: SyncAction,
    pub changed_fields: Map<String, Value>,
    pub client_updated_at: DateTime<Utc>,
}

/// Normalized entity delta returned by `/sync/push` and `/sync/pull`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SyncEntityChange {
    pub entity_type: String,
    pub entity_id: Uuid,
    pub sync_seq: i64,
    pub deleted: bool,
    pub payload: Value,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SyncPushResult {
    pub latest_seq: i64,
    pub applied_op_ids: Vec<Uuid>,
    pub merged_entities: Vec<SyncEntityChange>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SyncPullResult {
    pub latest_seq: i64,
    pub changes: Vec<SyncEntityChange>,
}

/// Result of a pure field-level Last-Write-Wins (LWW) merge preserving all non-conflicting fields.
#[derive(Debug, Clone, PartialEq)]
pub struct FieldMergeOutcome {
    pub merged_fields: Map<String, Value>,
    pub merged_timestamps: HashMap<String, DateTime<Utc>>,
    pub accepted_fields: Vec<String>,
}

/// Pure field-level multi-device merge rule:
/// - Distinct fields edited simultaneously across devices are 100% preserved.
/// - Same field edited concurrently keeps whichever update has the newer `client_updated_at`
///   (tie goes to incoming `>=` so retries remain deterministic).
pub fn merge_field_level(
    existing_fields: &Map<String, Value>,
    existing_timestamps: &HashMap<String, DateTime<Utc>>,
    incoming_fields: &Map<String, Value>,
    client_updated_at: DateTime<Utc>,
) -> FieldMergeOutcome {
    let mut merged_fields = existing_fields.clone();
    let mut merged_timestamps = existing_timestamps.clone();
    let mut accepted_fields = Vec::new();

    for (field, incoming_val) in incoming_fields {
        let should_apply = match existing_timestamps.get(field) {
            None => true,
            Some(existing_ts) => client_updated_at >= *existing_ts,
        };

        if should_apply {
            merged_fields.insert(field.clone(), incoming_val.clone());
            merged_timestamps.insert(field.clone(), client_updated_at);
            accepted_fields.push(field.clone());
        }
    }

    FieldMergeOutcome {
        merged_fields,
        merged_timestamps,
        accepted_fields,
    }
}

pub fn parse_field_timestamps(raw: &Value) -> HashMap<String, DateTime<Utc>> {
    let mut map = HashMap::new();
    let Some(obj) = raw.as_object() else {
        return map;
    };
    for (k, v) in obj {
        if let Some(ts_str) = v.as_str() {
            if let Ok(dt) = DateTime::parse_from_rfc3339(ts_str) {
                map.insert(k.clone(), dt.with_timezone(&Utc));
            }
        }
    }
    map
}

pub fn serialize_field_timestamps(map: &HashMap<String, DateTime<Utc>>) -> Value {
    let mut obj = Map::new();
    for (k, v) in map {
        obj.insert(k.clone(), Value::String(v.to_rfc3339()));
    }
    Value::Object(obj)
}

pub fn validate_entity_type(raw: &str) -> Result<&'static str, DomainError> {
    match raw.trim() {
        "task" => Ok("task"),
        "daily_note" => Ok("daily_note"),
        "weekly_day_note" => Ok("weekly_day_note"),
        "habit_log" => Ok("habit_log"),
        "goal" => Ok("goal"),
        "goal_step" => Ok("goal_step"),
        _ => Err(DomainError::single_field(
            "entity_type",
            "Loại thực thể đồng bộ không được hỗ trợ.",
        )),
    }
}

/// Feedback / bug report category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FeedbackCategory {
    Feedback,
    Bug,
}

impl FeedbackCategory {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Feedback => "feedback",
            Self::Bug => "bug",
        }
    }
}

/// Delivery status of optional outbound notification for a persisted feedback submission.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NotificationStatus {
    Sent,
    Failed,
    Skipped,
}

impl NotificationStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Sent => "sent",
            Self::Failed => "failed",
            Self::Skipped => "skipped",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FeedbackSubmission {
    pub id: Uuid,
    pub user_id: Uuid,
    pub category: FeedbackCategory,
    pub subject: String,
    pub message: String,
    pub client_context: Value,
    pub notification_status: NotificationStatus,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TutorialModuleChapter {
    pub module_code: String,
    pub title: String,
    pub summary: String,
    pub video_url: String,
    pub start_seconds: i32,
    pub duration_seconds: i32,
}

pub fn validate_feedback_input(
    subject: &str,
    message: &str,
) -> Result<(String, String), DomainError> {
    let clean_subject = subject.trim();
    let subj_len = clean_subject.chars().count();
    if subj_len == 0 || subj_len > MAX_FEEDBACK_SUBJECT_LEN {
        return Err(DomainError::single_field(
            "subject",
            format!("Tiêu đề góp ý/báo lỗi phải từ 1 đến {MAX_FEEDBACK_SUBJECT_LEN} ký tự."),
        ));
    }

    let clean_message = message.trim();
    let msg_len = clean_message.chars().count();
    if msg_len == 0 || msg_len > MAX_FEEDBACK_MESSAGE_LEN {
        return Err(DomainError::single_field(
            "message",
            format!("Nội dung mô tả phải từ 1 đến {MAX_FEEDBACK_MESSAGE_LEN} ký tự."),
        ));
    }

    Ok((clean_subject.to_string(), clean_message.to_string()))
}
