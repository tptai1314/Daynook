#![allow(clippy::panic)]

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use daynook_api::domain::audio::{
    validate_and_normalize_youtube_url, AudioCategory, AudioSourceType, AudioTrack, FavoriteAudio,
};
use daynook_api::domain::clock::Clock;
use daynook_api::domain::error::DomainError;
use daynook_api::domain::preferences::{
    AestheticMode, BlockOrders, ColorPalette, ThemeMode, UserPreferences,
};
use daynook_api::service::audio_service::{AddFavoriteAudioInput, AudioService};
use daynook_api::service::ports::{AudioRepository, PreferencesRepository};
use daynook_api::service::preferences_service::{PreferencesService, UpdatePreferencesInput};
use uuid::Uuid;

struct FixedClock(DateTime<Utc>);
impl Clock for FixedClock {
    fn now_utc(&self) -> DateTime<Utc> {
        self.0
    }
}

#[derive(Default)]
struct InMemoryPrefsAudioStore {
    prefs: HashMap<Uuid, UserPreferences>,
    tracks: Vec<AudioTrack>,
    favorites: HashMap<Uuid, FavoriteAudio>,
}

#[derive(Clone, Default)]
struct FakePrefsAudioRepo {
    store: Arc<Mutex<InMemoryPrefsAudioStore>>,
}

#[async_trait]
impl PreferencesRepository for FakePrefsAudioRepo {
    async fn get_preferences(&self, user_id: Uuid) -> Result<Option<UserPreferences>, DomainError> {
        let g = self
            .store
            .lock()
            .map_err(|_| DomainError::Infrastructure("lock".into()))?;
        Ok(g.prefs.get(&user_id).cloned())
    }

    async fn upsert_preferences(
        &self,
        prefs: &UserPreferences,
    ) -> Result<UserPreferences, DomainError> {
        let mut g = self
            .store
            .lock()
            .map_err(|_| DomainError::Infrastructure("lock".into()))?;
        g.prefs.insert(prefs.user_id, prefs.clone());
        Ok(prefs.clone())
    }
}

#[async_trait]
impl AudioRepository for FakePrefsAudioRepo {
    async fn list_builtin_tracks(&self) -> Result<Vec<AudioTrack>, DomainError> {
        let g = self
            .store
            .lock()
            .map_err(|_| DomainError::Infrastructure("lock".into()))?;
        Ok(g.tracks.clone())
    }

    async fn find_builtin_track_by_id(
        &self,
        track_id: Uuid,
    ) -> Result<Option<AudioTrack>, DomainError> {
        let g = self
            .store
            .lock()
            .map_err(|_| DomainError::Infrastructure("lock".into()))?;
        Ok(g.tracks.iter().find(|t| t.id == track_id).cloned())
    }

    async fn list_favorite_audios(&self, user_id: Uuid) -> Result<Vec<FavoriteAudio>, DomainError> {
        let g = self
            .store
            .lock()
            .map_err(|_| DomainError::Infrastructure("lock".into()))?;
        Ok(g.favorites
            .values()
            .filter(|f| f.user_id == user_id && f.deleted_at.is_none())
            .cloned()
            .collect())
    }

    async fn create_favorite_audio(
        &self,
        favorite: &FavoriteAudio,
    ) -> Result<FavoriteAudio, DomainError> {
        let mut g = self
            .store
            .lock()
            .map_err(|_| DomainError::Infrastructure("lock".into()))?;
        g.favorites.insert(favorite.id, favorite.clone());
        Ok(favorite.clone())
    }

    async fn soft_delete_favorite_audio(
        &self,
        user_id: Uuid,
        favorite_id: Uuid,
        deleted_at: DateTime<Utc>,
    ) -> Result<bool, DomainError> {
        let mut g = self
            .store
            .lock()
            .map_err(|_| DomainError::Infrastructure("lock".into()))?;
        let Some(item) = g.favorites.get_mut(&favorite_id) else {
            return Ok(false);
        };
        if item.user_id != user_id || item.deleted_at.is_some() {
            return Ok(false);
        }
        item.deleted_at = Some(deleted_at);
        Ok(true)
    }
}

#[tokio::test]
async fn preferences_validates_aesthetic_10_palettes_theme_block_orders_and_volume() {
    let repo = FakePrefsAudioRepo::default();
    let clock = Arc::new(FixedClock(Utc::now()));
    let service = PreferencesService::with_clock(Arc::new(repo), clock);
    let user_id = Uuid::now_v7();

    // Defaults
    let Ok(initial) = service.get_preferences(user_id).await else {
        panic!("get_preferences failed");
    };
    assert_eq!(initial.aesthetic_mode, AestheticMode::HandDrawn);
    assert_eq!(initial.color_palette, ColorPalette::BambooGreen);
    assert_eq!(initial.theme_mode, ThemeMode::Light);
    assert_eq!(initial.pomodoro_alarm_volume, 80);

    // Valid update across all 4 screens + Pure Dark + Basic + Nordic Slate
    let Ok(updated) = service
        .update_preferences(
            user_id,
            UpdatePreferencesInput {
                aesthetic_mode: Some(AestheticMode::Basic),
                color_palette: Some(ColorPalette::NordicSlate),
                theme_mode: Some(ThemeMode::PureDark),
                block_orders: Some(BlockOrders {
                    today: vec!["daily_note".into(), "up_next".into(), "tasks".into()],
                    habits: vec!["charts".into(), "grid".into(), "summary".into()],
                    weekly: vec!["progress".into(), "days".into(), "header".into()],
                    yearly: vec!["months".into(), "vision".into(), "ring".into()],
                }),
                pomodoro_alarm_volume: Some(45),
                goal_group_by_area: Some(false),
            },
        )
        .await
    else {
        panic!("update_preferences failed");
    };
    assert_eq!(updated.aesthetic_mode, AestheticMode::Basic);
    assert_eq!(updated.color_palette, ColorPalette::NordicSlate);
    assert_eq!(updated.theme_mode, ThemeMode::PureDark);
    assert_eq!(updated.block_orders.today[0], "daily_note");
    assert_eq!(updated.pomodoro_alarm_volume, 45);
    assert!(!updated.goal_group_by_area);

    // Reject out-of-range alarm volume
    let bad_vol = service
        .update_preferences(
            user_id,
            UpdatePreferencesInput {
                pomodoro_alarm_volume: Some(120),
                ..Default::default()
            },
        )
        .await;
    assert!(matches!(bad_vol, Err(DomainError::Validation { .. })));

    // Reject unknown block ID
    let bad_blocks = service
        .update_preferences(
            user_id,
            UpdatePreferencesInput {
                block_orders: Some(BlockOrders {
                    today: vec!["unknown_widget".into()],
                    ..Default::default()
                }),
                ..Default::default()
            },
        )
        .await;
    assert!(matches!(bad_blocks, Err(DomainError::Validation { .. })));
}

#[tokio::test]
async fn youtube_url_allowlist_and_audio_favorites_enforce_strict_validation() {
    // Valid YouTube variants normalize cleanly
    assert_eq!(
        validate_and_normalize_youtube_url("https://www.youtube.com/watch?v=jfKfPfyJRdk&t=10s")
            .ok()
            .as_deref(),
        Some("https://www.youtube.com/watch?v=jfKfPfyJRdk")
    );
    assert_eq!(
        validate_and_normalize_youtube_url("https://youtu.be/jfKfPfyJRdk?si=abc")
            .ok()
            .as_deref(),
        Some("https://www.youtube.com/watch?v=jfKfPfyJRdk")
    );
    assert_eq!(
        validate_and_normalize_youtube_url("https://music.youtube.com/watch?v=5qap5aO4i9A")
            .ok()
            .as_deref(),
        Some("https://www.youtube.com/watch?v=5qap5aO4i9A")
    );

    // Malicious / invalid URLs MUST be rejected
    for bad in [
        "javascript:alert(1)",
        "http://www.youtube.com/watch?v=jfKfPfyJRdk",
        "https://evil.com/watch?v=jfKfPfyJRdk",
        "https://youtube.com.evil.com/watch?v=jfKfPfyJRdk",
        "https://www.youtube.com/watch?v=short",
        "not a url",
    ] {
        assert!(
            validate_and_normalize_youtube_url(bad).is_err(),
            "expected {bad} to be rejected"
        );
    }

    let repo = FakePrefsAudioRepo::default();
    let track_id = Uuid::now_v7();
    {
        let Ok(mut g) = repo.store.lock() else {
            panic!("lock");
        };
        g.tracks.push(AudioTrack {
            id: track_id,
            title: "Mưa Nhẹ Trên Mái Hiên".to_string(),
            artist: "Daynook Ambient".to_string(),
            category: AudioCategory::Instrumental,
            stream_url: "/audio/gentle-rain-porch.mp3".to_string(),
            duration_seconds: 240,
            sort_order: 1,
        });
    }

    let service = AudioService::with_clock(Arc::new(repo), Arc::new(FixedClock(Utc::now())));
    let user_id = Uuid::now_v7();
    let other_user = Uuid::now_v7();

    let Ok(fav_builtin) = service
        .add_favorite(
            user_id,
            AddFavoriteAudioInput {
                source_type: AudioSourceType::Builtin,
                audio_track_id: Some(track_id),
                youtube_url: None,
                custom_title: "Nhạc mưa buổi sáng".to_string(),
            },
        )
        .await
    else {
        panic!("add builtin favorite failed");
    };

    let Ok(fav_yt) = service
        .add_favorite(
            user_id,
            AddFavoriteAudioInput {
                source_type: AudioSourceType::Youtube,
                audio_track_id: None,
                youtube_url: Some("https://youtu.be/jfKfPfyJRdk".to_string()),
                custom_title: "Lofi Girl Live".to_string(),
            },
        )
        .await
    else {
        panic!("add youtube favorite failed");
    };
    assert_eq!(
        fav_yt.youtube_url.as_deref(),
        Some("https://www.youtube.com/watch?v=jfKfPfyJRdk")
    );

    let Ok(catalog) = service.get_catalog(user_id).await else {
        panic!("get_catalog failed");
    };
    assert_eq!(catalog.tracks.len(), 1);
    assert_eq!(catalog.favorites.len(), 2);

    // Another user cannot delete user_id's favorite
    assert!(matches!(
        service.remove_favorite(other_user, fav_builtin.id).await,
        Err(DomainError::NotFound(_))
    ));
    assert!(service.remove_favorite(user_id, fav_builtin.id).await.is_ok());
}
