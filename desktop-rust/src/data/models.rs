use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

fn default_one() -> i32 {
    1
}
fn default_priority() -> String {
    "medium".to_string()
}
fn default_schedule() -> String {
    "today".to_string()
}
fn default_subtasks() -> String {
    "[]".to_string()
}
fn default_color() -> String {
    "#111111".to_string()
}
fn default_icon() -> String {
    "folder".to_string()
}
fn default_work() -> i32 {
    25
}
fn default_short() -> i32 {
    5
}
fn default_long() -> i32 {
    15
}
fn default_interval() -> i32 {
    4
}
fn default_soundscape() -> String {
    "none".to_string()
}
fn default_volume() -> f32 {
    0.6
}
fn default_daily_goal() -> f32 {
    4.0
}

pub fn deserialize_flexible_i64<'de, D>(deserializer: D) -> Result<i64, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let val = serde_json::Value::deserialize(deserializer)?;
    match val {
        serde_json::Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                Ok(i)
            } else if let Some(f) = n.as_f64() {
                Ok(f as i64)
            } else {
                Ok(now_ms())
            }
        }
        serde_json::Value::String(s) => {
            let trimmed = s.trim();
            if let Ok(i) = trimmed.parse::<i64>() {
                Ok(i)
            } else if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(trimmed) {
                Ok(dt.timestamp_millis())
            } else if let Ok(dt) =
                chrono::NaiveDateTime::parse_from_str(trimmed, "%Y-%m-%d %H:%M:%S")
            {
                Ok(dt.and_utc().timestamp_millis())
            } else {
                Ok(now_ms())
            }
        }
        _ => Ok(now_ms()),
    }
}

pub fn deserialize_flexible_opt_i64<'de, D>(deserializer: D) -> Result<Option<i64>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let val = serde_json::Value::deserialize(deserializer)?;
    match val {
        serde_json::Value::Null => Ok(None),
        serde_json::Value::Number(n) => Ok(n.as_i64().or_else(|| n.as_f64().map(|f| f as i64))),
        serde_json::Value::String(s) => {
            let trimmed = s.trim();
            if trimmed.is_empty() || trimmed == "null" {
                Ok(None)
            } else if let Ok(i) = trimmed.parse::<i64>() {
                Ok(Some(i))
            } else if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(trimmed) {
                Ok(Some(dt.timestamp_millis()))
            } else {
                Ok(Some(now_ms()))
            }
        }
        _ => Ok(None),
    }
}

pub fn deserialize_flexible_i32<'de, D>(deserializer: D) -> Result<i32, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let val = serde_json::Value::deserialize(deserializer)?;
    match val {
        serde_json::Value::Number(n) => Ok(n.as_i64().map(|v| v as i32).unwrap_or(0)),
        serde_json::Value::String(s) => Ok(s.trim().parse::<i32>().unwrap_or(0)),
        serde_json::Value::Bool(b) => Ok(if b { 1 } else { 0 }),
        _ => Ok(0),
    }
}

pub fn deserialize_flexible_estimated_pomos<'de, D>(deserializer: D) -> Result<i32, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let val = deserialize_flexible_i32(deserializer)?;
    if val <= 0 {
        Ok(1)
    } else {
        Ok(val)
    }
}

pub fn deserialize_flexible_opt_i32<'de, D>(deserializer: D) -> Result<Option<i32>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let val = serde_json::Value::deserialize(deserializer)?;
    match val {
        serde_json::Value::Null => Ok(None),
        serde_json::Value::Number(n) => Ok(n.as_i64().map(|v| v as i32)),
        serde_json::Value::String(s) => {
            let trimmed = s.trim();
            if trimmed.is_empty() || trimmed == "null" {
                Ok(None)
            } else {
                Ok(trimmed.parse::<i32>().ok())
            }
        }
        _ => Ok(None),
    }
}

fn parse_flexible_f32<'de, D>(deserializer: D, fallback: f32) -> Result<f32, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let val = serde_json::Value::deserialize(deserializer)?;
    match val {
        serde_json::Value::Number(n) => Ok(n.as_f64().map(|v| v as f32).unwrap_or(fallback)),
        serde_json::Value::String(s) => Ok(s.trim().parse::<f32>().unwrap_or(fallback)),
        _ => Ok(fallback),
    }
}

pub fn deserialize_flexible_volume<'de, D>(deserializer: D) -> Result<f32, D::Error>
where
    D: serde::Deserializer<'de>,
{
    parse_flexible_f32(deserializer, default_volume())
}

pub fn deserialize_flexible_daily_goal<'de, D>(deserializer: D) -> Result<f32, D::Error>
where
    D: serde::Deserializer<'de>,
{
    parse_flexible_f32(deserializer, default_daily_goal())
}

pub fn deserialize_flexible_opt_string<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let val = serde_json::Value::deserialize(deserializer)?;
    match val {
        serde_json::Value::Null => Ok(None),
        serde_json::Value::String(s) => {
            let trimmed = s.trim();
            if trimmed.is_empty() || trimmed == "null" {
                Ok(None)
            } else {
                Ok(Some(trimmed.to_string()))
            }
        }
        serde_json::Value::Number(n) => Ok(Some(n.to_string())),
        serde_json::Value::Bool(b) => Ok(Some(b.to_string())),
        _ => Ok(None),
    }
}

pub fn deserialize_flexible_bool<'de, D>(deserializer: D) -> Result<bool, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let val = serde_json::Value::deserialize(deserializer)?;
    match val {
        serde_json::Value::Bool(b) => Ok(b),
        serde_json::Value::Number(n) => Ok(n.as_i64().map(|v| v != 0).unwrap_or(false)),
        serde_json::Value::String(s) => {
            let lower = s.trim().to_lowercase();
            Ok(lower == "true" || lower == "1")
        }
        _ => Ok(false),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TaskItem {
    pub id: String,
    pub title: String,
    #[serde(
        default,
        deserialize_with = "deserialize_flexible_opt_string",
        skip_serializing_if = "Option::is_none"
    )]
    pub project_id: Option<String>,
    #[serde(default, deserialize_with = "deserialize_flexible_bool")]
    pub completed: bool,
    #[serde(
        default = "default_one",
        deserialize_with = "deserialize_flexible_estimated_pomos"
    )]
    pub estimated_pomos: i32,
    #[serde(default, deserialize_with = "deserialize_flexible_i32")]
    pub completed_pomos: i32,
    #[serde(default = "default_priority")]
    pub priority: String,
    #[serde(default = "default_schedule")]
    pub schedule_type: String,
    #[serde(
        default,
        deserialize_with = "deserialize_flexible_opt_string",
        skip_serializing_if = "Option::is_none"
    )]
    pub scheduled_date: Option<String>,
    #[serde(
        default,
        deserialize_with = "deserialize_flexible_opt_string",
        skip_serializing_if = "Option::is_none"
    )]
    pub weekly_days_csv: Option<String>,
    #[serde(default = "default_subtasks")]
    pub subtasks_json: String,
    #[serde(default = "now_ms", deserialize_with = "deserialize_flexible_i64")]
    pub created_at: i64,
    #[serde(
        default,
        deserialize_with = "deserialize_flexible_opt_i32",
        skip_serializing_if = "Option::is_none"
    )]
    pub duration_minutes: Option<i32>,
    #[serde(default = "now_ms", deserialize_with = "deserialize_flexible_i64")]
    pub updated_at: i64,
    #[serde(default, deserialize_with = "deserialize_flexible_bool")]
    pub is_deleted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SubtaskItem {
    pub id: String,
    pub title: String,
    pub completed: bool,
}

impl TaskItem {
    pub fn get_subtasks(&self) -> Vec<SubtaskItem> {
        if self.subtasks_json.trim().is_empty() || self.subtasks_json == "[]" {
            return Vec::new();
        }
        // Try parsing as Vec<SubtaskItem>
        if let Ok(items) = serde_json::from_str::<Vec<SubtaskItem>>(&self.subtasks_json) {
            return items;
        }
        // Fallback: parse as Vec<String>
        if let Ok(strings) = serde_json::from_str::<Vec<String>>(&self.subtasks_json) {
            return strings
                .into_iter()
                .enumerate()
                .map(|(i, s)| SubtaskItem {
                    id: format!("{}-{}", self.id, i),
                    title: s,
                    completed: false,
                })
                .collect();
        }
        Vec::new()
    }

    pub fn set_subtasks(&mut self, subtasks: &[SubtaskItem]) {
        self.subtasks_json = serde_json::to_string(subtasks).unwrap_or_else(|_| "[]".to_string());
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProjectItem {
    pub id: String,
    pub name: String,
    #[serde(default = "default_color")]
    pub color: String,
    #[serde(default = "default_icon")]
    pub icon: String,
    #[serde(default, deserialize_with = "deserialize_flexible_i32")]
    pub pomodoros: i32,
    #[serde(default = "now_ms", deserialize_with = "deserialize_flexible_i64")]
    pub updated_at: i64,
    #[serde(default, deserialize_with = "deserialize_flexible_bool")]
    pub is_deleted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SessionItem {
    pub id: String,
    #[serde(default, deserialize_with = "deserialize_flexible_i32")]
    pub duration: i32,
    #[serde(default)]
    pub date_str: String,
    #[serde(default = "now_ms", deserialize_with = "deserialize_flexible_i64")]
    pub completed_at: i64,
    #[serde(
        default,
        deserialize_with = "deserialize_flexible_opt_string",
        skip_serializing_if = "Option::is_none"
    )]
    pub project_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DesktopSettings {
    #[serde(
        default = "default_work",
        deserialize_with = "deserialize_flexible_i32"
    )]
    pub work_duration: i32,
    #[serde(
        default = "default_short",
        deserialize_with = "deserialize_flexible_i32"
    )]
    pub short_break_duration: i32,
    #[serde(
        default = "default_long",
        deserialize_with = "deserialize_flexible_i32"
    )]
    pub long_break_duration: i32,
    #[serde(default, deserialize_with = "deserialize_flexible_bool")]
    pub auto_start_breaks: bool,
    #[serde(default, deserialize_with = "deserialize_flexible_bool")]
    pub auto_start_pomodoros: bool,
    #[serde(
        default = "default_interval",
        deserialize_with = "deserialize_flexible_i32"
    )]
    pub long_break_interval: i32,
    #[serde(default, deserialize_with = "deserialize_flexible_bool")]
    pub strict_mode: bool,
    #[serde(default = "default_soundscape")]
    pub soundscape: String,
    #[serde(
        default = "default_volume",
        deserialize_with = "deserialize_flexible_volume"
    )]
    pub sound_volume: f32,
    #[serde(default, deserialize_with = "deserialize_flexible_bool")]
    pub is_dark_theme: bool,
    #[serde(default, deserialize_with = "deserialize_flexible_bool")]
    pub always_on_top: bool,
    #[serde(
        default = "default_daily_goal",
        deserialize_with = "deserialize_flexible_daily_goal"
    )]
    pub daily_goal_hours: f32,
    #[serde(default, deserialize_with = "deserialize_flexible_i64")]
    pub updated_at: i64,
}

impl Default for DesktopSettings {
    fn default() -> Self {
        Self {
            work_duration: 25,
            short_break_duration: 5,
            long_break_duration: 15,
            auto_start_breaks: false,
            auto_start_pomodoros: false,
            long_break_interval: 4,
            strict_mode: false,
            soundscape: "none".to_string(),
            sound_volume: 0.6,
            is_dark_theme: false,
            always_on_top: false,
            daily_goal_hours: 4.0,
            updated_at: now_ms(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SyncStateItem {
    #[serde(
        default,
        deserialize_with = "deserialize_flexible_opt_string",
        skip_serializing_if = "Option::is_none"
    )]
    pub paired_device_name: Option<String>,
    #[serde(
        default,
        deserialize_with = "deserialize_flexible_opt_string",
        skip_serializing_if = "Option::is_none"
    )]
    pub paired_device_id: Option<String>,
    #[serde(
        default,
        deserialize_with = "deserialize_flexible_opt_string",
        skip_serializing_if = "Option::is_none"
    )]
    pub paired_client_ip: Option<String>,
    #[serde(
        default,
        deserialize_with = "deserialize_flexible_opt_i64",
        skip_serializing_if = "Option::is_none"
    )]
    pub last_sync_time: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SyncPacket {
    #[serde(default)]
    pub device_id: String,
    #[serde(default)]
    pub device_name: String,
    #[serde(default = "now_ms", deserialize_with = "deserialize_flexible_i64")]
    pub timestamp: i64,
    #[serde(default)]
    pub tasks: Vec<TaskItem>,
    #[serde(default)]
    pub projects: Vec<ProjectItem>,
    #[serde(default)]
    pub sessions: Vec<SessionItem>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settings: Option<DesktopSettings>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SyncBaseline {
    #[serde(default)]
    pub has_baseline: bool,
    #[serde(default)]
    pub last_synced_at: i64,
    #[serde(default)]
    pub tasks: Vec<TaskItem>,
    #[serde(default)]
    pub projects: Vec<ProjectItem>,
    #[serde(default)]
    pub sessions: Vec<SessionItem>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settings: Option<DesktopSettings>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum SyncChoice {
    Desktop,
    Android,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub enum SyncSection {
    Tasks,
    Projects,
    Sessions,
    Settings,
}

impl SyncSection {
    pub fn display_name(self) -> &'static str {
        match self {
            SyncSection::Tasks => "Tasks",
            SyncSection::Projects => "Projects",
            SyncSection::Sessions => "Sessions",
            SyncSection::Settings => "Settings",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SyncSideSummary {
    pub exists: bool,
    pub is_deleted: bool,
    pub label: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SyncDiffItemView {
    pub key: String,
    pub section: SyncSection,
    pub title: String,
    pub desktop: SyncSideSummary,
    pub android: SyncSideSummary,
}
