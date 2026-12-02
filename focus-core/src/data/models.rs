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

fn parse_i64_str(s: &str) -> Option<i64> {
    let trimmed = s.trim();
    if let Ok(i) = trimmed.parse::<i64>() {
        Some(i)
    } else if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(trimmed) {
        Some(dt.timestamp_millis())
    } else if let Ok(dt) = chrono::NaiveDateTime::parse_from_str(trimmed, "%Y-%m-%d %H:%M:%S") {
        Some(dt.and_utc().timestamp_millis())
    } else {
        None
    }
}

pub fn deserialize_flexible_i64<'de, D>(deserializer: D) -> Result<i64, D::Error>
where
    D: serde::Deserializer<'de>,
{
    struct FlexI64Visitor;
    impl<'de> serde::de::Visitor<'de> for FlexI64Visitor {
        type Value = i64;
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("an integer or timestamp string")
        }
        fn visit_i64<E: serde::de::Error>(self, v: i64) -> Result<i64, E> {
            Ok(v)
        }
        fn visit_u64<E: serde::de::Error>(self, v: u64) -> Result<i64, E> {
            Ok(v as i64)
        }
        fn visit_f64<E: serde::de::Error>(self, v: f64) -> Result<i64, E> {
            Ok(v as i64)
        }
        fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<i64, E> {
            Ok(parse_i64_str(v).unwrap_or_else(now_ms))
        }
        fn visit_none<E: serde::de::Error>(self) -> Result<i64, E> {
            Ok(now_ms())
        }
        fn visit_unit<E: serde::de::Error>(self) -> Result<i64, E> {
            Ok(now_ms())
        }
        fn visit_bool<E: serde::de::Error>(self, _: bool) -> Result<i64, E> {
            Ok(now_ms())
        }
        fn visit_seq<A: serde::de::SeqAccess<'de>>(self, mut seq: A) -> Result<i64, A::Error> {
            while seq.next_element::<serde::de::IgnoredAny>()?.is_some() {}
            Ok(now_ms())
        }
        fn visit_map<A: serde::de::MapAccess<'de>>(self, mut map: A) -> Result<i64, A::Error> {
            while map
                .next_entry::<serde::de::IgnoredAny, serde::de::IgnoredAny>()?
                .is_some()
            {}
            Ok(now_ms())
        }
    }
    deserializer.deserialize_any(FlexI64Visitor)
}

pub fn deserialize_flexible_opt_i64<'de, D>(deserializer: D) -> Result<Option<i64>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    struct FlexOptI64Visitor;
    impl<'de> serde::de::Visitor<'de> for FlexOptI64Visitor {
        type Value = Option<i64>;
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("an optional integer or timestamp string")
        }
        fn visit_none<E: serde::de::Error>(self) -> Result<Option<i64>, E> {
            Ok(None)
        }
        fn visit_unit<E: serde::de::Error>(self) -> Result<Option<i64>, E> {
            Ok(None)
        }
        fn visit_some<D2: serde::Deserializer<'de>>(
            self,
            deserializer: D2,
        ) -> Result<Option<i64>, D2::Error> {
            deserializer.deserialize_any(self)
        }
        fn visit_i64<E: serde::de::Error>(self, v: i64) -> Result<Option<i64>, E> {
            Ok(Some(v))
        }
        fn visit_u64<E: serde::de::Error>(self, v: u64) -> Result<Option<i64>, E> {
            Ok(Some(v as i64))
        }
        fn visit_f64<E: serde::de::Error>(self, v: f64) -> Result<Option<i64>, E> {
            Ok(Some(v as i64))
        }
        fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<Option<i64>, E> {
            let trimmed = v.trim();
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
        fn visit_bool<E: serde::de::Error>(self, _: bool) -> Result<Option<i64>, E> {
            Ok(None)
        }
        fn visit_seq<A: serde::de::SeqAccess<'de>>(
            self,
            mut seq: A,
        ) -> Result<Option<i64>, A::Error> {
            while seq.next_element::<serde::de::IgnoredAny>()?.is_some() {}
            Ok(None)
        }
        fn visit_map<A: serde::de::MapAccess<'de>>(
            self,
            mut map: A,
        ) -> Result<Option<i64>, A::Error> {
            while map
                .next_entry::<serde::de::IgnoredAny, serde::de::IgnoredAny>()?
                .is_some()
            {}
            Ok(None)
        }
    }
    deserializer.deserialize_any(FlexOptI64Visitor)
}

pub fn deserialize_flexible_i32<'de, D>(deserializer: D) -> Result<i32, D::Error>
where
    D: serde::Deserializer<'de>,
{
    struct FlexI32Visitor;
    impl<'de> serde::de::Visitor<'de> for FlexI32Visitor {
        type Value = i32;
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("an i32, string, or bool")
        }
        fn visit_i64<E: serde::de::Error>(self, v: i64) -> Result<i32, E> {
            Ok(v as i32)
        }
        fn visit_u64<E: serde::de::Error>(self, v: u64) -> Result<i32, E> {
            Ok(v as i32)
        }
        fn visit_f64<E: serde::de::Error>(self, v: f64) -> Result<i32, E> {
            Ok(v as i32)
        }
        fn visit_bool<E: serde::de::Error>(self, v: bool) -> Result<i32, E> {
            Ok(i32::from(v))
        }
        fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<i32, E> {
            Ok(v.trim().parse::<i32>().unwrap_or(0))
        }
        fn visit_none<E: serde::de::Error>(self) -> Result<i32, E> {
            Ok(0)
        }
        fn visit_unit<E: serde::de::Error>(self) -> Result<i32, E> {
            Ok(0)
        }
        fn visit_seq<A: serde::de::SeqAccess<'de>>(self, mut seq: A) -> Result<i32, A::Error> {
            while seq.next_element::<serde::de::IgnoredAny>()?.is_some() {}
            Ok(0)
        }
        fn visit_map<A: serde::de::MapAccess<'de>>(self, mut map: A) -> Result<i32, A::Error> {
            while map
                .next_entry::<serde::de::IgnoredAny, serde::de::IgnoredAny>()?
                .is_some()
            {}
            Ok(0)
        }
    }
    deserializer.deserialize_any(FlexI32Visitor)
}

pub fn deserialize_flexible_estimated_pomos<'de, D>(deserializer: D) -> Result<i32, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let val = deserialize_flexible_i32(deserializer)?;
    Ok(if val <= 0 { 1 } else { val })
}

pub fn deserialize_flexible_opt_i32<'de, D>(deserializer: D) -> Result<Option<i32>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    struct FlexOptI32Visitor;
    impl<'de> serde::de::Visitor<'de> for FlexOptI32Visitor {
        type Value = Option<i32>;
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("an optional i32")
        }
        fn visit_none<E: serde::de::Error>(self) -> Result<Option<i32>, E> {
            Ok(None)
        }
        fn visit_unit<E: serde::de::Error>(self) -> Result<Option<i32>, E> {
            Ok(None)
        }
        fn visit_some<D2: serde::Deserializer<'de>>(
            self,
            deserializer: D2,
        ) -> Result<Option<i32>, D2::Error> {
            deserializer.deserialize_any(self)
        }
        fn visit_i64<E: serde::de::Error>(self, v: i64) -> Result<Option<i32>, E> {
            Ok(Some(v as i32))
        }
        fn visit_u64<E: serde::de::Error>(self, v: u64) -> Result<Option<i32>, E> {
            Ok(Some(v as i32))
        }
        fn visit_f64<E: serde::de::Error>(self, v: f64) -> Result<Option<i32>, E> {
            Ok(Some(v as i32))
        }
        fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<Option<i32>, E> {
            let trimmed = v.trim();
            if trimmed.is_empty() || trimmed == "null" {
                Ok(None)
            } else {
                Ok(trimmed.parse::<i32>().ok())
            }
        }
        fn visit_bool<E: serde::de::Error>(self, _: bool) -> Result<Option<i32>, E> {
            Ok(None)
        }
        fn visit_seq<A: serde::de::SeqAccess<'de>>(
            self,
            mut seq: A,
        ) -> Result<Option<i32>, A::Error> {
            while seq.next_element::<serde::de::IgnoredAny>()?.is_some() {}
            Ok(None)
        }
        fn visit_map<A: serde::de::MapAccess<'de>>(
            self,
            mut map: A,
        ) -> Result<Option<i32>, A::Error> {
            while map
                .next_entry::<serde::de::IgnoredAny, serde::de::IgnoredAny>()?
                .is_some()
            {}
            Ok(None)
        }
    }
    deserializer.deserialize_any(FlexOptI32Visitor)
}

fn parse_flexible_f32<'de, D>(deserializer: D, fallback: f32) -> Result<f32, D::Error>
where
    D: serde::Deserializer<'de>,
{
    struct FlexF32Visitor(f32);
    impl<'de> serde::de::Visitor<'de> for FlexF32Visitor {
        type Value = f32;
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("a float or numeric string")
        }
        fn visit_f64<E: serde::de::Error>(self, v: f64) -> Result<f32, E> {
            Ok(v as f32)
        }
        fn visit_i64<E: serde::de::Error>(self, v: i64) -> Result<f32, E> {
            Ok(v as f32)
        }
        fn visit_u64<E: serde::de::Error>(self, v: u64) -> Result<f32, E> {
            Ok(v as f32)
        }
        fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<f32, E> {
            Ok(v.trim().parse::<f32>().unwrap_or(self.0))
        }
        fn visit_none<E: serde::de::Error>(self) -> Result<f32, E> {
            Ok(self.0)
        }
        fn visit_unit<E: serde::de::Error>(self) -> Result<f32, E> {
            Ok(self.0)
        }
        fn visit_bool<E: serde::de::Error>(self, _: bool) -> Result<f32, E> {
            Ok(self.0)
        }
        fn visit_seq<A: serde::de::SeqAccess<'de>>(self, mut seq: A) -> Result<f32, A::Error> {
            while seq.next_element::<serde::de::IgnoredAny>()?.is_some() {}
            Ok(self.0)
        }
        fn visit_map<A: serde::de::MapAccess<'de>>(self, mut map: A) -> Result<f32, A::Error> {
            while map
                .next_entry::<serde::de::IgnoredAny, serde::de::IgnoredAny>()?
                .is_some()
            {}
            Ok(self.0)
        }
    }
    deserializer.deserialize_any(FlexF32Visitor(fallback))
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
    struct FlexOptStrVisitor;
    impl<'de> serde::de::Visitor<'de> for FlexOptStrVisitor {
        type Value = Option<String>;
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("an optional string or scalar")
        }
        fn visit_none<E: serde::de::Error>(self) -> Result<Option<String>, E> {
            Ok(None)
        }
        fn visit_unit<E: serde::de::Error>(self) -> Result<Option<String>, E> {
            Ok(None)
        }
        fn visit_some<D2: serde::Deserializer<'de>>(
            self,
            deserializer: D2,
        ) -> Result<Option<String>, D2::Error> {
            deserializer.deserialize_any(self)
        }
        fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<Option<String>, E> {
            let trimmed = v.trim();
            if trimmed.is_empty() || trimmed == "null" {
                Ok(None)
            } else {
                Ok(Some(trimmed.to_string()))
            }
        }
        fn visit_i64<E: serde::de::Error>(self, v: i64) -> Result<Option<String>, E> {
            Ok(Some(v.to_string()))
        }
        fn visit_u64<E: serde::de::Error>(self, v: u64) -> Result<Option<String>, E> {
            Ok(Some(v.to_string()))
        }
        fn visit_f64<E: serde::de::Error>(self, v: f64) -> Result<Option<String>, E> {
            Ok(Some(v.to_string()))
        }
        fn visit_bool<E: serde::de::Error>(self, v: bool) -> Result<Option<String>, E> {
            Ok(Some(v.to_string()))
        }
        fn visit_seq<A: serde::de::SeqAccess<'de>>(
            self,
            mut seq: A,
        ) -> Result<Option<String>, A::Error> {
            while seq.next_element::<serde::de::IgnoredAny>()?.is_some() {}
            Ok(None)
        }
        fn visit_map<A: serde::de::MapAccess<'de>>(
            self,
            mut map: A,
        ) -> Result<Option<String>, A::Error> {
            while map
                .next_entry::<serde::de::IgnoredAny, serde::de::IgnoredAny>()?
                .is_some()
            {}
            Ok(None)
        }
    }
    deserializer.deserialize_any(FlexOptStrVisitor)
}

pub fn deserialize_flexible_bool<'de, D>(deserializer: D) -> Result<bool, D::Error>
where
    D: serde::Deserializer<'de>,
{
    struct FlexBoolVisitor;
    impl<'de> serde::de::Visitor<'de> for FlexBoolVisitor {
        type Value = bool;
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("a boolean, number, or string")
        }
        fn visit_bool<E: serde::de::Error>(self, v: bool) -> Result<bool, E> {
            Ok(v)
        }
        fn visit_i64<E: serde::de::Error>(self, v: i64) -> Result<bool, E> {
            Ok(v != 0)
        }
        fn visit_u64<E: serde::de::Error>(self, v: u64) -> Result<bool, E> {
            Ok(v != 0)
        }
        fn visit_f64<E: serde::de::Error>(self, v: f64) -> Result<bool, E> {
            Ok(v != 0.0)
        }
        fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<bool, E> {
            let trimmed = v.trim();
            Ok(trimmed.eq_ignore_ascii_case("true") || trimmed == "1")
        }
        fn visit_none<E: serde::de::Error>(self) -> Result<bool, E> {
            Ok(false)
        }
        fn visit_unit<E: serde::de::Error>(self) -> Result<bool, E> {
            Ok(false)
        }
        fn visit_seq<A: serde::de::SeqAccess<'de>>(self, mut seq: A) -> Result<bool, A::Error> {
            while seq.next_element::<serde::de::IgnoredAny>()?.is_some() {}
            Ok(false)
        }
        fn visit_map<A: serde::de::MapAccess<'de>>(self, mut map: A) -> Result<bool, A::Error> {
            while map
                .next_entry::<serde::de::IgnoredAny, serde::de::IgnoredAny>()?
                .is_some()
            {}
            Ok(false)
        }
    }
    deserializer.deserialize_any(FlexBoolVisitor)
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
    #[serde(
        default,
        deserialize_with = "deserialize_flexible_opt_string",
        skip_serializing_if = "Option::is_none"
    )]
    pub cloud_server_url: Option<String>,
    #[serde(
        default,
        deserialize_with = "deserialize_flexible_opt_string",
        skip_serializing_if = "Option::is_none"
    )]
    pub cloud_api_token: Option<String>,
    #[serde(default, deserialize_with = "deserialize_flexible_bool")]
    pub cloud_sync_enabled: bool,
    #[serde(default, deserialize_with = "deserialize_flexible_bool")]
    pub cloud_dirty: bool,
    #[serde(
        default,
        deserialize_with = "deserialize_flexible_opt_i64",
        skip_serializing_if = "Option::is_none"
    )]
    pub cloud_last_sync_time: Option<i64>,
    #[serde(default)]
    pub cloud_last_server_rev: u64,
    #[serde(default)]
    pub cloud_dataset_epoch: u64,
    #[serde(default, deserialize_with = "deserialize_flexible_bool")]
    pub cloud_pending_replace: bool,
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
