use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::domain::error::DomainError;

pub const MAX_AUDIO_TITLE_LEN: usize = 150;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioCategory {
    Vocals,
    Instrumental,
    Mix,
}

impl AudioCategory {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Vocals => "vocals",
            Self::Instrumental => "instrumental",
            Self::Mix => "mix",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        match raw.trim() {
            "vocals" => Ok(Self::Vocals),
            "instrumental" => Ok(Self::Instrumental),
            "mix" => Ok(Self::Mix),
            _ => Err(DomainError::single_field(
                "category",
                "Danh mục nhạc không hợp lệ (chỉ hỗ trợ 'vocals', 'instrumental' hoặc 'mix').",
            )),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioSourceType {
    Builtin,
    Youtube,
}

impl AudioSourceType {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Builtin => "builtin",
            Self::Youtube => "youtube",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        match raw.trim() {
            "builtin" => Ok(Self::Builtin),
            "youtube" => Ok(Self::Youtube),
            _ => Err(DomainError::single_field(
                "source_type",
                "Nguồn phát không hợp lệ (chỉ hỗ trợ 'builtin' hoặc 'youtube').",
            )),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioTrack {
    pub id: Uuid,
    pub title: String,
    pub artist: String,
    pub category: AudioCategory,
    pub stream_url: String,
    pub duration_seconds: i32,
    pub sort_order: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FavoriteAudio {
    pub id: Uuid,
    pub user_id: Uuid,
    pub source_type: AudioSourceType,
    pub audio_track_id: Option<Uuid>,
    pub youtube_url: Option<String>,
    pub custom_title: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioCatalogView {
    pub tracks: Vec<AudioTrack>,
    pub favorites: Vec<FavoriteAudio>,
}

pub fn validate_audio_custom_title(raw: &str) -> Result<String, DomainError> {
    let trimmed = raw.trim();
    let len = trimmed.chars().count();
    if len == 0 || len > MAX_AUDIO_TITLE_LEN {
        return Err(DomainError::single_field(
            "custom_title",
            format!("Tên bài hát yêu thích phải từ 1 đến {MAX_AUDIO_TITLE_LEN} ký tự."),
        ));
    }
    Ok(trimmed.to_string())
}

fn is_valid_youtube_video_id(id: &str) -> bool {
    id.len() == 11
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Strictly validates a YouTube URL against the allowed hostnames (`youtube.com`,
/// `www.youtube.com`, `m.youtube.com`, `music.youtube.com`, `youtu.be`) over HTTPS
/// and extracts a canonical `https://www.youtube.com/watch?v=<11-char-id>` URL.
pub fn validate_and_normalize_youtube_url(raw: &str) -> Result<String, DomainError> {
    let trimmed = raw.trim();
    let Some(without_scheme) = trimmed.strip_prefix("https://") else {
        return Err(DomainError::single_field(
            "youtube_url",
            "Liên kết YouTube phải bắt đầu bằng https:// và thuộc youtube.com hoặc youtu.be.",
        ));
    };

    if without_scheme.contains(char::is_whitespace) || without_scheme.contains('@') {
        return Err(DomainError::single_field(
            "youtube_url",
            "Liên kết YouTube chứa ký tự không hợp lệ.",
        ));
    }

    let (host_raw, rest) = match without_scheme.find('/') {
        Some(idx) => (&without_scheme[..idx], &without_scheme[idx..]),
        None => {
            return Err(DomainError::single_field(
                "youtube_url",
                "Liên kết YouTube thiếu mã video hợp lệ.",
            ));
        }
    };

    let host = host_raw.to_ascii_lowercase();
    let video_id: Option<&str> = if host == "youtu.be" {
        let path_part = rest.trim_start_matches('/');
        let seg = path_part.split(['?', '#', '/']).next().unwrap_or("");
        Some(seg)
    } else if matches!(
        host.as_str(),
        "youtube.com" | "www.youtube.com" | "m.youtube.com" | "music.youtube.com"
    ) {
        let (path, query_and_frag) = match rest.split_once('?') {
            Some((p, q)) => (p, Some(q)),
            None => (rest.split('#').next().unwrap_or(rest), None),
        };

        if path == "/watch" {
            query_and_frag.and_then(|qf| {
                let query = qf.split('#').next().unwrap_or(qf);
                query.split('&').find_map(|pair| pair.strip_prefix("v="))
            })
        } else if let Some(after_embed) = path.strip_prefix("/embed/") {
            Some(after_embed.split('/').next().unwrap_or(""))
        } else if let Some(after_shorts) = path.strip_prefix("/shorts/") {
            Some(after_shorts.split('/').next().unwrap_or(""))
        } else {
            None
        }
    } else {
        return Err(DomainError::single_field(
            "youtube_url",
            "Chỉ chấp nhận liên kết từ tên miền youtube.com hoặc youtu.be.",
        ));
    };

    let Some(id) = video_id.filter(|v| is_valid_youtube_video_id(v)) else {
        return Err(DomainError::single_field(
            "youtube_url",
            "Không tìm thấy mã video YouTube hợp lệ (11 ký tự) trong liên kết.",
        ));
    };

    Ok(format!("https://www.youtube.com/watch?v={id}"))
}
