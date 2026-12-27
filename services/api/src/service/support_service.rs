use std::sync::Arc;

use serde_json::Value;
use uuid::Uuid;

use crate::domain::clock::{Clock, SystemClock};
use crate::domain::error::DomainError;
use crate::domain::sync::{
    validate_feedback_input, FeedbackCategory, FeedbackSubmission, NotificationStatus,
    TutorialModuleChapter,
};
use crate::service::ports::{FeedbackNotifier, SupportRepository};

#[derive(Debug, Clone)]
pub struct SubmitFeedbackInput {
    pub category: FeedbackCategory,
    pub subject: String,
    pub message: String,
    pub client_context: Value,
}

pub struct SupportService {
    support_repo: Arc<dyn SupportRepository>,
    notifier: Option<Arc<dyn FeedbackNotifier>>,
    clock: Arc<dyn Clock>,
}

impl SupportService {
    pub fn new(
        support_repo: Arc<dyn SupportRepository>,
        notifier: Option<Arc<dyn FeedbackNotifier>>,
    ) -> Self {
        Self::with_clock(support_repo, notifier, Arc::new(SystemClock))
    }

    pub fn with_clock(
        support_repo: Arc<dyn SupportRepository>,
        notifier: Option<Arc<dyn FeedbackNotifier>>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            support_repo,
            notifier,
            clock,
        }
    }

    /// Returns the curated module-segmented tutorial video chapters (clicking jumps directly to timestamp).
    pub fn list_tutorial_chapters(&self) -> Vec<TutorialModuleChapter> {
        const GUIDE_VIDEO_URL: &str = "https://www.youtube.com/embed/dQw4w9WgXcQ";
        vec![
            TutorialModuleChapter {
                module_code: "MOD-01".to_string(),
                title: "Hôm nay: Sắp xếp thông minh, Việc con & Việc lặp lại".to_string(),
                summary: "Cách dùng thanh Việc kế tiếp, kéo thả 6 chấm, gom Việc còn tồn và Hoàn tác trong 9 giây.".to_string(),
                video_url: GUIDE_VIDEO_URL.to_string(),
                start_seconds: 0,
                duration_seconds: 150,
            },
            TutorialModuleChapter {
                module_code: "MOD-02".to_string(),
                title: "Mục tiêu & Tầm nhìn: Cân bằng lĩnh vực & Đồng bộ 2 chiều".to_string(),
                summary: "Phân rã mục tiêu tối đa 30 bước, đẩy bước sang Hôm nay 1 chạm và đọc lưới nỗ lực 28 ngày.".to_string(),
                video_url: GUIDE_VIDEO_URL.to_string(),
                start_seconds: 150,
                duration_seconds: 180,
            },
            TutorialModuleChapter {
                module_code: "MOD-03".to_string(),
                title: "Theo dõi thói quen: Tick, Định lượng & Tính công bằng".to_string(),
                summary: "Tích hàng loạt, nhập số mục tiêu Tối thiểu/Tối đa/Đích và đọc biểu đồ tháng.".to_string(),
                video_url: GUIDE_VIDEO_URL.to_string(),
                start_seconds: 330,
                duration_seconds: 165,
            },
            TutorialModuleChapter {
                module_code: "MOD-04".to_string(),
                title: "Kế hoạch Tuần & Năm: Tầm nhìn xuyên suốt".to_string(),
                summary: "Quản lý 7 thẻ ngày trên cùng 1 màn hình, ghi chú ≤ 1.000 ký tự và vòng tiến độ năm.".to_string(),
                video_url: GUIDE_VIDEO_URL.to_string(),
                start_seconds: 495,
                duration_seconds: 170,
            },
            TutorialModuleChapter {
                module_code: "MOD-05".to_string(),
                title: "Tập trung sâu: Pomodoro chạy nền & Nuôi rừng 5 giai đoạn".to_string(),
                summary: "Gắn công việc/mục tiêu, quy tắc ghi nhận ≥ 5 phút và phát triển cây từ Hạt giống tới Khu rừng.".to_string(),
                video_url: GUIDE_VIDEO_URL.to_string(),
                start_seconds: 665,
                duration_seconds: 155,
            },
            TutorialModuleChapter {
                module_code: "MOD-06".to_string(),
                title: "Thống kê đa chu kỳ, Offline & Xuất dữ liệu Excel".to_string(),
                summary: "So sánh năng suất theo 5 khung thời gian, tìm ngày hiệu quả nhất và sao lưu toàn bộ sang .xlsx.".to_string(),
                video_url: GUIDE_VIDEO_URL.to_string(),
                start_seconds: 820,
                duration_seconds: 140,
            },
        ]
    }

    /// DB-first feedback persistence: always saves the submission durably to PostgreSQL first,
    /// then attempts optional outbound webhook/email forwarding. Forwarding errors NEVER fail
    /// the user's submission.
    pub async fn submit_feedback(
        &self,
        user_id: Uuid,
        input: SubmitFeedbackInput,
    ) -> Result<FeedbackSubmission, DomainError> {
        let (subject, message) = validate_feedback_input(&input.subject, &input.message)?;

        let submission = FeedbackSubmission {
            id: Uuid::now_v7(),
            user_id,
            category: input.category,
            subject,
            message,
            client_context: input.client_context,
            notification_status: NotificationStatus::Skipped,
            created_at: self.clock.now_utc(),
        };

        let mut persisted = self.support_repo.create_feedback(&submission).await?;

        if let Some(notifier) = &self.notifier {
            let outcome = match notifier.notify_feedback(&persisted).await {
                Ok(status) => status,
                Err(err) => {
                    tracing::warn!(
                        submission_id = %persisted.id,
                        error = %err,
                        "Chuyển tiếp thông báo góp ý thất bại nhưng bản ghi đã được lưu an toàn trong DB"
                    );
                    NotificationStatus::Failed
                }
            };
            persisted.notification_status = outcome;
            let _ = self
                .support_repo
                .update_feedback_notification_status(persisted.id, outcome)
                .await;
        }

        Ok(persisted)
    }
}
