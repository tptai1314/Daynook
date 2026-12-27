use std::time::Duration;

use async_trait::async_trait;
use serde_json::json;

use crate::domain::error::DomainError;
use crate::domain::sync::{FeedbackSubmission, NotificationStatus};
use crate::service::ports::FeedbackNotifier;

/// Optional outbound HTTP webhook forwarder for feedback/bug reports.
/// Configured via `FEEDBACK_WEBHOOK_URL`; safely degrades to `Skipped` or `Failed`
/// so DB-first persistence is never disrupted.
pub struct WebhookFeedbackNotifier {
    webhook_url: Option<String>,
    client: reqwest::Client,
}

impl WebhookFeedbackNotifier {
    pub fn new(webhook_url: Option<String>) -> Self {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(5))
            .build()
            .unwrap_or_default();
        Self {
            webhook_url: webhook_url.filter(|u| !u.trim().is_empty()),
            client,
        }
    }
}

#[async_trait]
impl FeedbackNotifier for WebhookFeedbackNotifier {
    async fn notify_feedback(
        &self,
        submission: &FeedbackSubmission,
    ) -> Result<NotificationStatus, DomainError> {
        let Some(url) = &self.webhook_url else {
            return Ok(NotificationStatus::Skipped);
        };

        let payload = json!({
            "id": submission.id,
            "category": submission.category.as_str(),
            "subject": submission.subject,
            "message": submission.message,
            "created_at": submission.created_at,
        });

        match self.client.post(url).json(&payload).send().await {
            Ok(resp) if resp.status().is_success() => Ok(NotificationStatus::Sent),
            Ok(resp) => {
                tracing::warn!(
                    status = resp.status().as_u16(),
                    submission_id = %submission.id,
                    "Webhook phản hồi trả mã lỗi không thành công"
                );
                Ok(NotificationStatus::Failed)
            }
            Err(err) => {
                tracing::warn!(
                    error = %err,
                    submission_id = %submission.id,
                    "Không thể gửi webhook thông báo phản hồi"
                );
                Ok(NotificationStatus::Failed)
            }
        }
    }
}
