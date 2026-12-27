use std::collections::HashSet;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::domain::error::DomainError;

pub const TODAY_BLOCKS: &[&str] = &["up_next", "tasks", "daily_note"];
pub const HABITS_BLOCKS: &[&str] = &["summary", "grid", "charts"];
pub const WEEKLY_BLOCKS: &[&str] = &["header", "days", "progress"];
pub const YEARLY_BLOCKS: &[&str] = &["vision", "ring", "months"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AestheticMode {
    #[serde(rename = "hand-drawn")]
    HandDrawn,
    #[serde(rename = "basic")]
    Basic,
}

impl AestheticMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::HandDrawn => "hand-drawn",
            Self::Basic => "basic",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        match raw.trim() {
            "hand-drawn" => Ok(Self::HandDrawn),
            "basic" => Ok(Self::Basic),
            _ => Err(DomainError::single_field(
                "aesthetic_mode",
                "Chế độ thẩm mỹ không hợp lệ (chỉ hỗ trợ 'hand-drawn' hoặc 'basic').",
            )),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ColorPalette {
    #[serde(rename = "bamboo-green")]
    BambooGreen,
    #[serde(rename = "pastel-blossom")]
    PastelBlossom,
    #[serde(rename = "minimal-mono")]
    MinimalMono,
    #[serde(rename = "warm-latte")]
    WarmLatte,
    #[serde(rename = "ocean-mist")]
    OceanMist,
    #[serde(rename = "sunset-clay")]
    SunsetClay,
    #[serde(rename = "lavender-dusk")]
    LavenderDusk,
    #[serde(rename = "forest-moss")]
    ForestMoss,
    #[serde(rename = "nordic-slate")]
    NordicSlate,
    #[serde(rename = "honey-ochre")]
    HoneyOchre,
}

impl ColorPalette {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::BambooGreen => "bamboo-green",
            Self::PastelBlossom => "pastel-blossom",
            Self::MinimalMono => "minimal-mono",
            Self::WarmLatte => "warm-latte",
            Self::OceanMist => "ocean-mist",
            Self::SunsetClay => "sunset-clay",
            Self::LavenderDusk => "lavender-dusk",
            Self::ForestMoss => "forest-moss",
            Self::NordicSlate => "nordic-slate",
            Self::HoneyOchre => "honey-ochre",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        match raw.trim() {
            "bamboo-green" => Ok(Self::BambooGreen),
            "pastel-blossom" => Ok(Self::PastelBlossom),
            "minimal-mono" => Ok(Self::MinimalMono),
            "warm-latte" => Ok(Self::WarmLatte),
            "ocean-mist" => Ok(Self::OceanMist),
            "sunset-clay" => Ok(Self::SunsetClay),
            "lavender-dusk" => Ok(Self::LavenderDusk),
            "forest-moss" => Ok(Self::ForestMoss),
            "nordic-slate" => Ok(Self::NordicSlate),
            "honey-ochre" => Ok(Self::HoneyOchre),
            _ => Err(DomainError::single_field(
                "color_palette",
                "Bảng màu không nằm trong 10 chủ đề được hỗ trợ.",
            )),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeMode {
    #[serde(rename = "light")]
    Light,
    #[serde(rename = "pure-dark")]
    PureDark,
}

impl ThemeMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::PureDark => "pure-dark",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        match raw.trim() {
            "light" => Ok(Self::Light),
            "pure-dark" => Ok(Self::PureDark),
            _ => Err(DomainError::single_field(
                "theme_mode",
                "Chế độ nền không hợp lệ (chỉ hỗ trợ 'light' hoặc 'pure-dark').",
            )),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlockOrders {
    pub today: Vec<String>,
    pub habits: Vec<String>,
    pub weekly: Vec<String>,
    pub yearly: Vec<String>,
}

impl Default for BlockOrders {
    fn default() -> Self {
        Self {
            today: TODAY_BLOCKS.iter().map(|s| (*s).to_string()).collect(),
            habits: HABITS_BLOCKS.iter().map(|s| (*s).to_string()).collect(),
            weekly: WEEKLY_BLOCKS.iter().map(|s| (*s).to_string()).collect(),
            yearly: YEARLY_BLOCKS.iter().map(|s| (*s).to_string()).collect(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserPreferences {
    pub user_id: Uuid,
    pub aesthetic_mode: AestheticMode,
    pub color_palette: ColorPalette,
    pub theme_mode: ThemeMode,
    pub block_orders: BlockOrders,
    pub pomodoro_alarm_volume: i16,
    pub goal_group_by_area: bool,
    pub updated_at: DateTime<Utc>,
}

impl UserPreferences {
    pub fn default_for(user_id: Uuid, now: DateTime<Utc>) -> Self {
        Self {
            user_id,
            aesthetic_mode: AestheticMode::HandDrawn,
            color_palette: ColorPalette::BambooGreen,
            theme_mode: ThemeMode::Light,
            block_orders: BlockOrders::default(),
            pomodoro_alarm_volume: 80,
            goal_group_by_area: true,
            updated_at: now,
        }
    }
}

pub fn validate_alarm_volume(volume: i16) -> Result<i16, DomainError> {
    if !(0..=100).contains(&volume) {
        return Err(DomainError::single_field(
            "pomodoro_alarm_volume",
            "Âm lượng chuông Pomodoro phải nằm trong khoảng từ 0 đến 100.",
        ));
    }
    Ok(volume)
}

fn validate_screen_order(
    screen: &str,
    order: &[String],
    allowed: &[&str],
) -> Result<Vec<String>, DomainError> {
    let allowed_set: HashSet<&str> = allowed.iter().copied().collect();
    let mut seen = HashSet::new();
    let mut cleaned = Vec::with_capacity(allowed.len());

    for raw in order {
        let key = raw.trim();
        if !allowed_set.contains(key) {
            return Err(DomainError::single_field(
                format!("block_orders.{screen}"),
                format!("Khối '{key}' không hợp lệ cho màn hình {screen}."),
            ));
        }
        if !seen.insert(key.to_string()) {
            return Err(DomainError::single_field(
                format!("block_orders.{screen}"),
                format!("Thứ tự khối màn hình {screen} chứa phần tử bị trùng lặp."),
            ));
        }
        cleaned.push(key.to_string());
    }

    // Append any canonical block omitted by an older client version
    for &canonical in allowed {
        if !seen.contains(canonical) {
            cleaned.push(canonical.to_string());
        }
    }

    Ok(cleaned)
}

pub fn validate_block_orders(orders: &BlockOrders) -> Result<BlockOrders, DomainError> {
    Ok(BlockOrders {
        today: validate_screen_order("today", &orders.today, TODAY_BLOCKS)?,
        habits: validate_screen_order("habits", &orders.habits, HABITS_BLOCKS)?,
        weekly: validate_screen_order("weekly", &orders.weekly, WEEKLY_BLOCKS)?,
        yearly: validate_screen_order("yearly", &orders.yearly, YEARLY_BLOCKS)?,
    })
}
