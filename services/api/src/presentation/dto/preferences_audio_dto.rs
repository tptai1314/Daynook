use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::domain::audio::{
    AudioCatalogView, AudioCategory, AudioSourceType, AudioTrack, FavoriteAudio,
};
use crate::domain::preferences::{
    AestheticMode, BlockOrders, ColorPalette, ThemeMode, UserPreferences,
};

#[derive(Debug, Deserialize)]
pub struct UpdatePreferencesRequest {
    #[serde(default)]
    pub aesthetic_mode: Option<AestheticMode>,
    #[serde(default)]
    pub color_palette: Option<ColorPalette>,
    #[serde(default)]
    pub theme_mode: Option<ThemeMode>,
    #[serde(default)]
    pub block_orders: Option<BlockOrders>,
    #[serde(default)]
    pub pomodoro_alarm_volume: Option<i16>,
    #[serde(default)]
    pub goal_group_by_area: Option<bool>,
}

#[derive(Debug, Serialize)]
pub struct UserPreferencesDto {
    pub aesthetic_mode: AestheticMode,
    pub color_palette: ColorPalette,
    pub theme_mode: ThemeMode,
    pub block_orders: BlockOrders,
    pub pomodoro_alarm_volume: i16,
    pub goal_group_by_area: bool,
}

impl From<UserPreferences> for UserPreferencesDto {
    fn from(p: UserPreferences) -> Self {
        Self {
            aesthetic_mode: p.aesthetic_mode,
            color_palette: p.color_palette,
            theme_mode: p.theme_mode,
            block_orders: p.block_orders,
            pomodoro_alarm_volume: p.pomodoro_alarm_volume,
            goal_group_by_area: p.goal_group_by_area,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct CreateFavoriteAudioRequest {
    pub source_type: AudioSourceType,
    #[serde(default)]
    pub audio_track_id: Option<Uuid>,
    #[serde(default)]
    pub youtube_url: Option<String>,
    pub custom_title: String,
}

#[derive(Debug, Serialize)]
pub struct AudioTrackDto {
    pub id: Uuid,
    pub title: String,
    pub artist: String,
    pub category: AudioCategory,
    pub stream_url: String,
    pub duration_seconds: i32,
}

impl From<AudioTrack> for AudioTrackDto {
    fn from(t: AudioTrack) -> Self {
        Self {
            id: t.id,
            title: t.title,
            artist: t.artist,
            category: t.category,
            stream_url: t.stream_url,
            duration_seconds: t.duration_seconds,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct FavoriteAudioDto {
    pub id: Uuid,
    pub source_type: AudioSourceType,
    pub audio_track_id: Option<Uuid>,
    pub youtube_url: Option<String>,
    pub custom_title: String,
}

impl From<FavoriteAudio> for FavoriteAudioDto {
    fn from(f: FavoriteAudio) -> Self {
        Self {
            id: f.id,
            source_type: f.source_type,
            audio_track_id: f.audio_track_id,
            youtube_url: f.youtube_url,
            custom_title: f.custom_title,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct AudioCatalogResponse {
    pub tracks: Vec<AudioTrackDto>,
    pub favorites: Vec<FavoriteAudioDto>,
}

impl From<AudioCatalogView> for AudioCatalogResponse {
    fn from(v: AudioCatalogView) -> Self {
        Self {
            tracks: v.tracks.into_iter().map(Into::into).collect(),
            favorites: v.favorites.into_iter().map(Into::into).collect(),
        }
    }
}
