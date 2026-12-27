use std::sync::Arc;

use uuid::Uuid;

use crate::domain::audio::{
    validate_and_normalize_youtube_url, validate_audio_custom_title, AudioCatalogView,
    AudioSourceType, FavoriteAudio,
};
use crate::domain::clock::{Clock, SystemClock};
use crate::domain::error::DomainError;
use crate::service::ports::AudioRepository;

#[derive(Debug, Clone)]
pub struct AddFavoriteAudioInput {
    pub source_type: AudioSourceType,
    pub audio_track_id: Option<Uuid>,
    pub youtube_url: Option<String>,
    pub custom_title: String,
}

pub struct AudioService {
    repo: Arc<dyn AudioRepository>,
    clock: Arc<dyn Clock>,
}

impl AudioService {
    pub fn new(repo: Arc<dyn AudioRepository>) -> Self {
        Self::with_clock(repo, Arc::new(SystemClock))
    }

    pub fn with_clock(repo: Arc<dyn AudioRepository>, clock: Arc<dyn Clock>) -> Self {
        Self { repo, clock }
    }

    pub async fn get_catalog(&self, user_id: Uuid) -> Result<AudioCatalogView, DomainError> {
        let (tracks, favorites) = tokio::try_join!(
            self.repo.list_builtin_tracks(),
            self.repo.list_favorite_audios(user_id),
        )?;
        Ok(AudioCatalogView { tracks, favorites })
    }

    pub async fn add_favorite(
        &self,
        user_id: Uuid,
        input: AddFavoriteAudioInput,
    ) -> Result<FavoriteAudio, DomainError> {
        let custom_title = validate_audio_custom_title(&input.custom_title)?;

        let (audio_track_id, youtube_url) = match input.source_type {
            AudioSourceType::Builtin => {
                let Some(track_id) = input.audio_track_id else {
                    return Err(DomainError::single_field(
                        "audio_track_id",
                        "Cần chọn mã bài hát tích hợp để lưu yêu thích.",
                    ));
                };
                let found = self.repo.find_builtin_track_by_id(track_id).await?;
                if found.is_none() {
                    return Err(DomainError::NotFound(
                        "Không tìm thấy bài hát tích hợp này.".to_string(),
                    ));
                }
                (Some(track_id), None)
            }
            AudioSourceType::Youtube => {
                let raw_url = input.youtube_url.as_deref().unwrap_or("");
                let canonical = validate_and_normalize_youtube_url(raw_url)?;
                (None, Some(canonical))
            }
        };

        let now = self.clock.now_utc();
        let favorite = FavoriteAudio {
            id: Uuid::now_v7(),
            user_id,
            source_type: input.source_type,
            audio_track_id,
            youtube_url,
            custom_title,
            created_at: now,
            updated_at: now,
            deleted_at: None,
        };

        self.repo.create_favorite_audio(&favorite).await
    }

    pub async fn remove_favorite(
        &self,
        user_id: Uuid,
        favorite_id: Uuid,
    ) -> Result<(), DomainError> {
        let removed = self
            .repo
            .soft_delete_favorite_audio(user_id, favorite_id, self.clock.now_utc())
            .await?;
        if !removed {
            return Err(DomainError::NotFound(
                "Không tìm thấy bài hát yêu thích để xóa.".to_string(),
            ));
        }
        Ok(())
    }
}
