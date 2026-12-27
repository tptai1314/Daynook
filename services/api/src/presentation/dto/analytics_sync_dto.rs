use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use uuid::Uuid;

use crate::domain::analytics::{
    AnalyticsOverview, AnalyticsRange, PeriodDelta, PeriodMetrics, WeekdayPerformance,
};
use crate::domain::sync::{
    FeedbackCategory, FeedbackSubmission, NotificationStatus, SyncAction, SyncEntityChange,
    SyncOperationInput, SyncPullResult, SyncPushResult, TutorialModuleChapter,
};

#[derive(Debug, Deserialize)]
pub struct AnalyticsOverviewQuery {
    pub range: String,
    pub today: NaiveDate,
}

#[derive(Debug, Serialize)]
pub struct AnalyticsOverviewResponse {
    pub range: AnalyticsRange,
    pub current_period: PeriodMetrics,
    pub previous_period: PeriodMetrics,
    pub delta_pct: PeriodDelta,
    pub weekday_performance: Vec<WeekdayPerformance>,
    pub best_weekday: Option<String>,
}

impl From<AnalyticsOverview> for AnalyticsOverviewResponse {
    fn from(v: AnalyticsOverview) -> Self {
        Self {
            range: v.range,
            current_period: v.current_period,
            previous_period: v.previous_period,
            delta_pct: v.delta_pct,
            weekday_performance: v.weekday_performance,
            best_weekday: v.best_weekday,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct SyncOperationDto {
    pub op_id: Uuid,
    pub entity_type: String,
    pub entity_id: Uuid,
    pub action: SyncAction,
    #[serde(default)]
    pub changed_fields: Map<String, Value>,
    pub client_updated_at: DateTime<Utc>,
}

impl From<SyncOperationDto> for SyncOperationInput {
    fn from(d: SyncOperationDto) -> Self {
        Self {
            op_id: d.op_id,
            entity_type: d.entity_type,
            entity_id: d.entity_id,
            action: d.action,
            changed_fields: d.changed_fields,
            client_updated_at: d.client_updated_at,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct SyncPushRequest {
    pub operations: Vec<SyncOperationDto>,
}

#[derive(Debug, Serialize)]
pub struct SyncPushResponse {
    pub latest_seq: i64,
    pub applied_op_ids: Vec<Uuid>,
    pub merged_entities: Vec<SyncEntityChange>,
}

impl From<SyncPushResult> for SyncPushResponse {
    fn from(r: SyncPushResult) -> Self {
        Self {
            latest_seq: r.latest_seq,
            applied_op_ids: r.applied_op_ids,
            merged_entities: r.merged_entities,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct SyncPullQuery {
    pub since_seq: i64,
}

#[derive(Debug, Serialize)]
pub struct SyncPullResponse {
    pub latest_seq: i64,
    pub changes: Vec<SyncEntityChange>,
}

impl From<SyncPullResult> for SyncPullResponse {
    fn from(r: SyncPullResult) -> Self {
        Self {
            latest_seq: r.latest_seq,
            changes: r.changes,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct SubmitFeedbackRequest {
    pub category: FeedbackCategory,
    pub subject: String,
    pub message: String,
    #[serde(default)]
    pub client_context: Value,
}

#[derive(Debug, Serialize)]
pub struct FeedbackSubmissionDto {
    pub id: Uuid,
    pub category: FeedbackCategory,
    pub subject: String,
    pub notification_status: NotificationStatus,
    pub created_at: DateTime<Utc>,
}

impl From<FeedbackSubmission> for FeedbackSubmissionDto {
    fn from(f: FeedbackSubmission) -> Self {
        Self {
            id: f.id,
            category: f.category,
            subject: f.subject,
            notification_status: f.notification_status,
            created_at: f.created_at,
        }
    }
}

pub type TutorialChapterDto = TutorialModuleChapter;
