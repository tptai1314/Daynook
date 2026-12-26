use async_trait::async_trait;
use lettre::message::header::ContentType;
use lettre::transport::smtp::authentication::Credentials;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};

use crate::config::SmtpConfig;
use crate::domain::error::DomainError;
use crate::service::ports::EmailNotifier;

/// Optional SMTP email notifier powered by `lettre`.
/// Operates as a graceful no-op when `SMTP_HOST` is not configured.
pub struct SmtpEmailNotifier {
    config: Option<SmtpConfig>,
}

impl SmtpEmailNotifier {
    pub fn new(config: Option<SmtpConfig>) -> Self {
        Self { config }
    }

    async fn send_plain_text(
        &self,
        recipient: &str,
        subject: &str,
        body: String,
    ) -> Result<(), DomainError> {
        let Some(cfg) = &self.config else {
            tracing::info!(
                subject = subject,
                "SMTP chưa được cấu hình — bỏ qua gửi email (graceful no-op)"
            );
            return Ok(());
        };

        let from_mailbox = cfg.from.parse().map_err(|e| {
            DomainError::Infrastructure(format!("SMTP_FROM mailbox invalid: {e}"))
        })?;
        let to_mailbox = recipient.parse().map_err(|e| {
            DomainError::Infrastructure(format!("Recipient mailbox invalid: {e}"))
        })?;

        let email = Message::builder()
            .from(from_mailbox)
            .to(to_mailbox)
            .subject(subject)
            .header(ContentType::TEXT_PLAIN)
            .body(body)
            .map_err(|e| DomainError::Infrastructure(format!("Email build failed: {e}")))?;

        let mut builder = AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&cfg.host)
            .port(cfg.port);

        if let (Some(username), Some(password)) = (&cfg.username, &cfg.password) {
            builder = builder.credentials(Credentials::new(username.clone(), password.clone()));
        }

        let mailer = builder.build();
        mailer
            .send(email)
            .await
            .map_err(|e| DomainError::Infrastructure(format!("SMTP send failed: {e}")))?;

        Ok(())
    }
}

#[async_trait]
impl EmailNotifier for SmtpEmailNotifier {
    async fn send_password_reset_email(
        &self,
        recipient_email: &str,
        reset_link: &str,
    ) -> Result<(), DomainError> {
        let body = format!(
            "Xin chào,\n\nBạn vừa yêu cầu đặt lại mật khẩu tài khoản Daynook.\n\
            Vui lòng mở liên kết sau trong vòng 30 phút để tạo mật khẩu mới:\n\n\
            {reset_link}\n\n\
            Nếu bạn không thực hiện yêu cầu này, hãy bỏ qua email này.\n\n— Đội ngũ Daynook"
        );

        self.send_plain_text(
            recipient_email,
            "Daynook — Yêu cầu đặt lại mật khẩu",
            body,
        )
        .await
    }

    async fn send_feedback_notification(
        &self,
        category: &str,
        subject: &str,
        message: &str,
        user_email: &str,
    ) -> Result<(), DomainError> {
        let Some(cfg) = &self.config else {
            return Ok(());
        };

        let body = format!(
            "Loại phản hồi: {category}\nTừ tài khoản: {user_email}\nTiêu đề: {subject}\n\nNội dung:\n{message}"
        );
        self.send_plain_text(
            &cfg.from,
            &format!("[Daynook {category}] {subject}"),
            body,
        )
        .await
    }
}
