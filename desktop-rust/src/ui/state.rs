use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use chrono::{Datelike, Duration, NaiveDate};
use qrcode::{EcLevel, QrCode};

use crate::data::models::{ProjectItem, SessionItem, SubtaskItem, TaskItem};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DesktopTab {
    Timer,
    Tasks,
    Reports,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TaskViewFilter {
    Today,
    Planned,
    Completed,
    All,
    Project(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ReportPeriod {
    Daily,
    Weekly,
    Monthly,
    All,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActiveModal {
    Confirmation {
        title: String,
        message: String,
        confirm_label: String,
        destructive: bool,
        action: ConfirmAction,
    },
    SyncReview,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfirmAction {
    DeleteTask(String),
    DeleteProject(String),
    UnpairDevice,
    ResetAllData,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncChoice {
    KeepLocal,
    UseIncoming,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Success,
    Info,
    Warning,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UndoAction {
    RestoreTask(String),
    ReviewSync,
}

#[derive(Debug, Clone)]
pub struct ToastState {
    pub id: u64,
    pub message: String,
    pub kind: ToastKind,
    pub undo: Option<UndoAction>,
    pub created_at: std::time::Instant,
    pub duration_secs: f32,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TasksCacheKey {
    pub data_revision: u64,
    pub filter: TaskViewFilter,
    pub selected_task_id: Option<String>,
}

#[derive(Debug, Clone)]
pub struct CachedTaskRow {
    pub task_index: usize,
    pub id: String,
    pub row_id: gpui::SharedString,
    pub chk_id: gpui::SharedString,
    pub pin_id: gpui::SharedString,
    pub sel_sp_id: gpui::SharedString,
    pub hov_sp_id: gpui::SharedString,
    pub done_sp_id: gpui::SharedString,
    pub pin_trig_id: gpui::SharedString,
    pub title: gpui::SharedString,
    pub dur_label: gpui::SharedString,
    pub meta_text: gpui::SharedString,
    pub dot_light: Option<gpui::Hsla>,
    pub dot_dark: Option<gpui::Hsla>,
    pub completed: bool,
    pub pinned: bool,
}

#[derive(Debug, Clone)]
pub struct CachedTasksView {
    pub key: TasksCacheKey,
    pub today_count: usize,
    pub planned_count: usize,
    pub completed_count: usize,
    pub all_count: usize,
    pub project_counts: Vec<(String, usize)>,
    pub filtered_indices: Vec<usize>,
    pub pinned_rows: Vec<CachedTaskRow>,
    pub unpinned_rows: Vec<CachedTaskRow>,
    pub project_lookup: HashMap<String, (String, String)>,
    pub selected_index: Option<usize>,
    pub selected_subtasks: Vec<SubtaskItem>,
}

#[derive(Debug, Clone)]
pub struct CachedSessionIndex {
    pub data_revision: u64,
    pub date_set: HashSet<NaiveDate>,
    pub by_date: HashMap<NaiveDate, Vec<usize>>,
    pub by_ym: HashMap<(i32, u32), Vec<(NaiveDate, usize)>>,
    pub parsed: Vec<(NaiveDate, usize)>,
    pub best_streak: i32,
    pub earliest_date: Option<NaiveDate>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ReportChartKey {
    pub period: ReportPeriod,
    pub bucket: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ReportCacheKey {
    pub data_revision: u64,
    pub period: ReportPeriod,
    pub offset: i64,
    pub today: NaiveDate,
    pub daily_goal_bits: u32,
}

#[derive(Debug, Clone)]
pub struct ChartCategorySegment {
    pub name: String,
    pub hex_color: String,
    pub mins: i32,
}

#[derive(Debug, Clone)]
pub struct ChartBarSlot {
    pub label: String,
    pub total_mins: i32,
    pub hours_label: String,
    pub tooltip_text: String,
    pub is_current: bool,
    pub drill_down_target: Option<(ReportPeriod, i64)>,
    pub segments: Vec<ChartCategorySegment>,
}

#[derive(Debug, Clone)]
pub struct CachedHeatmapCell {
    pub date: NaiveDate,
    pub cell_mins: i32,
    pub intensity: f32,
    pub tooltip_text: String,
    pub is_today: bool,
    pub is_future: bool,
    pub is_selected: bool,
}

#[derive(Debug, Clone)]
pub struct CachedReportView {
    pub key: ReportCacheKey,
    pub date_range_label: String,
    pub period_summary_subtitle: String,
    pub chart_title: String,
    pub all_time_range_text: Option<String>,
    pub prev_period_summary: Option<String>,
    pub heat_range_label: String,
    pub heat_month_markers: Vec<Option<String>>,
    pub focus_hours_text: String,
    pub sessions_count: usize,
    pub sessions_count_text: String,
    pub avg_daily_text: String,
    pub avg_per_session_text: String,
    pub longest_session_text: String,
    pub streak_text: String,
    pub best_streak_text: String,
    pub daily_goal_pct_text: String,
    pub daily_goal_sub_text: String,
    pub goal_progress_ratio: f32,
    pub min_offset: i64,
    pub chart_max_mins: i32,
    pub goal_mins: i32,
    pub total_cat_mins: i32,
    pub slots: Vec<ChartBarSlot>,
    pub heatmap_rows: Vec<Vec<CachedHeatmapCell>>,
    pub cat_stats: Vec<(String, String, i32)>,
    pub recent_sessions: Vec<(String, String, i32, String)>,
}

pub const LONG_BREAK_INTERVAL_PRESETS: [i32; 4] = [2, 3, 4, 6];
pub const DAILY_GOAL_PRESETS: [f32; 4] = [2.0, 4.0, 6.0, 8.0];
pub const DURATION_PRESETS: [i32; 4] = [15, 25, 45, 60];
pub const SHORT_BREAK_PRESETS: [i32; 4] = [5, 10, 15, 20];
pub const LONG_BREAK_PRESETS: [i32; 4] = [15, 20, 30, 45];
pub const SOUNDSCAPE_OPTIONS: [(&str, &str); 6] = [
    ("none", "Off"),
    ("rain", "Rain"),
    ("forest", "Forest"),
    ("waves", "Waves"),
    ("cafe", "Cafe"),
    ("clock", "Clock"),
];

#[inline]
pub fn daily_goal_matches(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.05
}

pub fn truncate_chars(text: &str, max_chars: usize) -> String {
    let mut chars = text.chars();
    let prefix: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{}...", prefix)
    } else {
        prefix
    }
}

pub fn quantized_drum_font_size(raw: f32) -> f32 {
    (raw.clamp(18.0, 72.0) * 2.0).round() * 0.5
}

pub fn two_digit_label(v: i32) -> Cow<'static, str> {
    static DIGITS: [&str; 60] = [
        "00", "01", "02", "03", "04", "05", "06", "07", "08", "09", "10", "11", "12", "13", "14",
        "15", "16", "17", "18", "19", "20", "21", "22", "23", "24", "25", "26", "27", "28", "29",
        "30", "31", "32", "33", "34", "35", "36", "37", "38", "39", "40", "41", "42", "43", "44",
        "45", "46", "47", "48", "49", "50", "51", "52", "53", "54", "55", "56", "57", "58", "59",
    ];
    if (0..60).contains(&v) {
        Cow::Borrowed(DIGITS[v as usize])
    } else {
        Cow::Owned(format!("{:02}", v.max(0)))
    }
}

pub fn format_hours_compact(mins: i32) -> String {
    if mins <= 0 {
        "0m".to_string()
    } else if mins < 60 {
        format!("{}m", mins)
    } else {
        let h = mins / 60;
        let m = mins % 60;
        if m == 0 {
            format!("{}h", h)
        } else {
            format!("{}h {}m", h, m)
        }
    }
}

pub fn format_count_commas(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (idx, ch) in s.chars().rev().enumerate() {
        if idx > 0 && idx % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out.chars().rev().collect()
}

pub fn format_signed_delta(delta_mins: i32, suffix: &str) -> String {
    if delta_mins > 0 {
        format!("+{} {}", format_hours_compact(delta_mins), suffix)
    } else if delta_mins < 0 {
        format!("\u{2212}{} {}", format_hours_compact(-delta_mins), suffix)
    } else {
        format!("Same as {}", suffix.trim_start_matches("vs "))
    }
}

pub fn daily_chart_title(offset: i64, target: NaiveDate) -> String {
    if offset == 0 {
        "Today's focus".to_string()
    } else {
        format!("Focus on {}", target.format("%a, %b %-d"))
    }
}

pub fn largest_remainder_percentages(values: &[i32]) -> Vec<i32> {
    if values.is_empty() {
        return Vec::new();
    }
    let total: i64 = values.iter().map(|v| (*v).max(0) as i64).sum();
    if total <= 0 {
        return vec![0; values.len()];
    }
    let mut floors = Vec::with_capacity(values.len());
    let mut rems = Vec::with_capacity(values.len());
    for (idx, v) in values.iter().enumerate() {
        let exact = (*v).max(0) as i64 * 100;
        floors.push((exact / total) as i32);
        rems.push((idx, exact % total));
    }
    let mut remaining = 100 - floors.iter().sum::<i32>();
    rems.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    for (idx, _) in rems {
        if remaining <= 0 {
            break;
        }
        floors[idx] += 1;
        remaining -= 1;
    }
    floors
}

/// Computes `(card_height, bar_height)` so `bar_height + overhead_h <= card_height` always holds.
pub fn compute_chart_card_height(
    avail_h: f32,
    overhead_h: f32,
    min_bar_h: f32,
    max_bar_h: f32,
) -> (f32, f32) {
    let card_h = avail_h.max(overhead_h + min_bar_h);
    let bar_h = (card_h - overhead_h).clamp(min_bar_h, max_bar_h).max(0.0);
    (card_h, bar_h)
}

fn srgb_to_linear(c: u8) -> f32 {
    let v = c as f32 / 255.0;
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn relative_luminance(r: u8, g: u8, b: u8) -> f32 {
    0.2126 * srgb_to_linear(r) + 0.7152 * srgb_to_linear(g) + 0.0722 * srgb_to_linear(b)
}

pub fn contrast_ratio_rgb(a: (u8, u8, u8), b: (u8, u8, u8)) -> f32 {
    let l1 = relative_luminance(a.0, a.1, a.2);
    let l2 = relative_luminance(b.0, b.1, b.2);
    let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    (hi + 0.05) / (lo + 0.05)
}

fn parse_hex_rgb(hex: &str) -> (u8, u8, u8) {
    let trimmed = hex.trim().trim_start_matches('#');
    if trimmed.len() >= 6 {
        let r = u8::from_str_radix(&trimmed[0..2], 16).unwrap_or(140);
        let g = u8::from_str_radix(&trimmed[2..4], 16).unwrap_or(134);
        let b = u8::from_str_radix(&trimmed[4..6], 16).unwrap_or(123);
        (r, g, b)
    } else {
        (140, 134, 123)
    }
}

pub fn ensure_contrast_rgb(
    fg_hex: &str,
    bg_rgb: (u8, u8, u8),
    min_ratio: f32,
    is_dark: bool,
) -> (u8, u8, u8) {
    let fg = parse_hex_rgb(fg_hex);
    if contrast_ratio_rgb(fg, bg_rgb) >= min_ratio {
        return fg;
    }
    let target = if is_dark {
        (242_u8, 242_u8, 242_u8)
    } else {
        (20_u8, 20_u8, 20_u8)
    };
    let mut lo = 0.0_f32;
    let mut hi = 1.0_f32;
    let mut best = target;
    for _ in 0..16 {
        let mid = (lo + hi) * 0.5;
        let cand = (
            (fg.0 as f32 + (target.0 as f32 - fg.0 as f32) * mid).round() as u8,
            (fg.1 as f32 + (target.1 as f32 - fg.1 as f32) * mid).round() as u8,
            (fg.2 as f32 + (target.2 as f32 - fg.2 as f32) * mid).round() as u8,
        );
        if contrast_ratio_rgb(cand, bg_rgb) >= min_ratio {
            best = cand;
            hi = mid;
        } else {
            lo = mid;
        }
    }
    best
}

#[inline]
pub fn ensure_contrast_hsla(
    fg_hex: &str,
    bg_rgb: (u8, u8, u8),
    min_ratio: f32,
    is_dark: bool,
) -> gpui::Hsla {
    let (r, g, b) = ensure_contrast_rgb(fg_hex, bg_rgb, min_ratio, is_dark);
    crate::ui::theme::rgba_u8(r, g, b, 255)
}

pub fn ensure_contrast_hex(
    fg_hex: &str,
    bg_rgb: (u8, u8, u8),
    min_ratio: f32,
    is_dark: bool,
) -> String {
    let (r, g, b) = ensure_contrast_rgb(fg_hex, bg_rgb, min_ratio, is_dark);
    format!("#{:02X}{:02X}{:02X}", r, g, b)
}

pub fn compute_report_chart_key(
    period: ReportPeriod,
    offset: i64,
    today: NaiveDate,
) -> ReportChartKey {
    let bucket = match period {
        ReportPeriod::Daily => (today + Duration::days(offset)).num_days_from_ce() as i64,
        ReportPeriod::Weekly => {
            let days_from_mon = today.weekday().num_days_from_monday() as i64;
            let monday = today - Duration::days(days_from_mon) + Duration::weeks(offset);
            monday.num_days_from_ce() as i64
        }
        ReportPeriod::Monthly => {
            let total_months = today.year() * 12 + (today.month() as i32 - 1) + offset as i32;
            total_months as i64
        }
        ReportPeriod::All => 0,
    };
    ReportChartKey { period, bucket }
}

pub fn compute_streak_from_dates(dates: &HashSet<NaiveDate>, today: NaiveDate) -> i32 {
    if dates.is_empty() {
        return 0;
    }
    let mut check = if dates.contains(&today) {
        today
    } else if dates.contains(&(today - Duration::days(1))) {
        today - Duration::days(1)
    } else {
        return 0;
    };
    let mut streak = 0;
    while dates.contains(&check) {
        streak += 1;
        check -= Duration::days(1);
    }
    streak
}

pub fn compute_best_streak_from_dates(dates: &HashSet<NaiveDate>) -> i32 {
    if dates.is_empty() {
        return 0;
    }
    let mut sorted: Vec<NaiveDate> = dates.iter().copied().collect();
    sorted.sort_unstable();
    let mut best = 1i32;
    let mut run = 1i32;
    for pair in sorted.windows(2) {
        if pair[1] == pair[0] + Duration::days(1) {
            run += 1;
            if run > best {
                best = run;
            }
        } else {
            run = 1;
        }
    }
    best
}

pub fn is_task_pinned(priority: &str) -> bool {
    priority.eq_ignore_ascii_case("high") || priority.eq_ignore_ascii_case("pinned")
}

pub fn timer_dropdown_candidates(tasks: &[TaskItem]) -> Vec<&TaskItem> {
    let mut out: Vec<&TaskItem> = tasks
        .iter()
        .filter(|t| !t.is_deleted && !t.completed)
        .collect();
    out.sort_by_key(|t| {
        if is_task_pinned(&t.priority) {
            0u8
        } else {
            1u8
        }
    });
    out
}

pub fn classify_task_schedule(t: &TaskItem, today: chrono::NaiveDate) -> (bool, bool) {
    if t.completed || t.is_deleted {
        return (false, false);
    }
    let st_raw = t.schedule_type.trim();
    let st = if st_raw.is_empty() {
        "today".to_string()
    } else {
        st_raw.to_ascii_lowercase()
    };
    match st.as_str() {
        "today" | "none" | "daily" => (true, false),
        "planned" => (false, true),
        "date" => {
            let today_iso = today.format("%Y-%m-%d").to_string();
            match t.scheduled_date.as_deref().map(str::trim) {
                Some(d) if !d.is_empty() => {
                    if d <= today_iso.as_str() {
                        (true, false)
                    } else {
                        (false, true)
                    }
                }
                _ => (false, false),
            }
        }
        "weekly" => {
            let days: Vec<u32> = t
                .weekly_days_csv
                .as_deref()
                .unwrap_or("")
                .split(',')
                .filter_map(|s| s.trim().parse::<u32>().ok())
                .collect();
            if days.is_empty() {
                (true, false)
            } else {
                let today_dow = today.weekday().num_days_from_sunday();
                if days.contains(&today_dow) {
                    (true, false)
                } else {
                    (false, true)
                }
            }
        }
        _ => (false, false),
    }
}

pub fn build_tasks_view(
    key: TasksCacheKey,
    tasks: &[TaskItem],
    projects: &[ProjectItem],
) -> CachedTasksView {
    const LIGHT_CARD_RGB: (u8, u8, u8) = (250, 250, 250);
    const DARK_CARD_RGB: (u8, u8, u8) = (26, 26, 26);

    let today_date = chrono::Local::now().date_naive();
    let active_projects: Vec<&ProjectItem> = projects.iter().filter(|p| !p.is_deleted).collect();
    let project_lookup: HashMap<String, (String, String)> = active_projects
        .iter()
        .map(|p| (p.id.clone(), (p.name.clone(), p.color.clone())))
        .collect();
    let project_colors: HashMap<&str, (gpui::Hsla, gpui::Hsla)> = active_projects
        .iter()
        .map(|p| {
            (
                p.id.as_str(),
                (
                    ensure_contrast_hsla(&p.color, LIGHT_CARD_RGB, 3.0, false),
                    ensure_contrast_hsla(&p.color, DARK_CARD_RGB, 3.0, true),
                ),
            )
        })
        .collect();

    let mut today_count = 0usize;
    let mut planned_count = 0usize;
    let mut completed_count = 0usize;
    let mut all_count = 0usize;
    let mut proj_map: HashMap<&str, usize> = HashMap::new();
    let mut filtered_indices = Vec::new();
    let mut pinned_rows = Vec::new();
    let mut unpinned_rows = Vec::new();
    let mut selected_index = None;

    for (idx, t) in tasks.iter().enumerate() {
        if t.is_deleted {
            continue;
        }
        if key.selected_task_id.as_deref() == Some(t.id.as_str()) {
            selected_index = Some(idx);
        }
        let (is_today, is_planned) = classify_task_schedule(t, today_date);
        if t.completed {
            completed_count += 1;
        } else {
            all_count += 1;
            if is_today {
                today_count += 1;
            } else if is_planned {
                planned_count += 1;
            }
            if let Some(pid) = t.project_id.as_deref() {
                *proj_map.entry(pid).or_insert(0) += 1;
            }
        }

        let matches = match key.filter {
            TaskViewFilter::Today => is_today,
            TaskViewFilter::Planned => is_planned,
            TaskViewFilter::Completed => t.completed,
            TaskViewFilter::All => !t.completed,
            TaskViewFilter::Project(p_idx) => {
                !t.completed
                    && active_projects
                        .get(p_idx)
                        .is_some_and(|p| t.project_id.as_deref() == Some(p.id.as_str()))
            }
        };
        if matches {
            filtered_indices.push(idx);
            let pinned = !t.completed && is_task_pinned(&t.priority);
            let proj_entry = t
                .project_id
                .as_deref()
                .and_then(|pid| project_lookup.get(pid));
            let (dot_light, dot_dark) = t
                .project_id
                .as_deref()
                .and_then(|pid| project_colors.get(pid).copied())
                .map(|(l, d)| (Some(l), Some(d)))
                .unwrap_or((None, None));
            let meta_str = if t.completed {
                match proj_entry {
                    Some((pname, _)) => format!("{} · Completed", pname),
                    None => "Completed".to_string(),
                }
            } else {
                match proj_entry {
                    Some((pname, _)) => {
                        format!(
                            "{} · {}/{} pomodoros",
                            pname, t.completed_pomos, t.estimated_pomos
                        )
                    }
                    None => format!("{}/{} pomodoros", t.completed_pomos, t.estimated_pomos),
                }
            };
            let tid = &t.id;
            let row = CachedTaskRow {
                task_index: idx,
                id: tid.clone(),
                row_id: gpui::SharedString::from(format!("task-row-{}", tid)),
                chk_id: gpui::SharedString::from(format!("task-chk-{}", tid)),
                pin_id: gpui::SharedString::from(format!("task-pin-{}", tid)),
                sel_sp_id: gpui::SharedString::from(format!("task-row-sel-sp-{}", tid)),
                hov_sp_id: gpui::SharedString::from(format!("task-row-hov-sp-{}", tid)),
                done_sp_id: gpui::SharedString::from(format!("task-row-done-sp-{}", tid)),
                pin_trig_id: gpui::SharedString::from(format!("pin-trig-{}", tid)),
                title: gpui::SharedString::from(t.title.clone()),
                dur_label: gpui::SharedString::from(format!(
                    "{}m",
                    t.duration_minutes.unwrap_or(25)
                )),
                meta_text: gpui::SharedString::from(meta_str),
                dot_light,
                dot_dark,
                completed: t.completed,
                pinned,
            };
            if pinned {
                pinned_rows.push(row);
            } else {
                unpinned_rows.push(row);
            }
        }
    }

    let project_counts: Vec<(String, usize)> = active_projects
        .iter()
        .map(|p| (p.id.clone(), *proj_map.get(p.id.as_str()).unwrap_or(&0)))
        .collect();

    let selected_subtasks = selected_index
        .and_then(|i| tasks.get(i))
        .map(|t| t.get_subtasks())
        .unwrap_or_default();

    CachedTasksView {
        key,
        today_count,
        planned_count,
        completed_count,
        all_count,
        project_counts,
        filtered_indices,
        pinned_rows,
        unpinned_rows,
        project_lookup,
        selected_index,
        selected_subtasks,
    }
}

pub const GENERAL_CATEGORY_HEX: &str = "#808080";
pub const OTHER_CATEGORY_HEX: &str = "#666666";

pub fn aggregate_category_segments_with_lookup(
    sessions: &[&SessionItem],
    project_lookup: &HashMap<&str, (&str, &str)>,
) -> Vec<ChartCategorySegment> {
    let mut totals: HashMap<Option<String>, (String, String, i32)> = HashMap::new();
    for s in sessions {
        let (key_id, name, hex) = match s
            .project_id
            .as_deref()
            .and_then(|pid| project_lookup.get(pid).map(|v| (pid, v)))
        {
            Some((pid, (n, c))) => (Some(pid.to_string()), (*n).to_string(), (*c).to_string()),
            None => (
                None,
                "General".to_string(),
                GENERAL_CATEGORY_HEX.to_string(),
            ),
        };
        let entry = totals.entry(key_id).or_insert((name, hex, 0));
        entry.2 += s.duration;
    }
    let total_mins: i32 = totals.values().map(|(_, _, m)| (*m).max(0)).sum();
    let mut major = Vec::new();
    let mut other_mins = 0i32;

    for (_, (name, hex_color, mins)) in totals {
        if mins <= 0 {
            continue;
        }
        let share = if total_mins > 0 {
            mins as f32 / total_mins as f32
        } else {
            1.0
        };
        if share < 0.04 {
            other_mins += mins;
        } else {
            major.push(ChartCategorySegment {
                name,
                hex_color,
                mins,
            });
        }
    }
    if other_mins > 0 {
        major.push(ChartCategorySegment {
            name: "Other".to_string(),
            hex_color: OTHER_CATEGORY_HEX.to_string(),
            mins: other_mins,
        });
    }
    major.sort_by(|a, b| b.mins.cmp(&a.mins).then_with(|| a.name.cmp(&b.name)));
    major
}

pub fn stack_segment_heights(segments: &[ChartCategorySegment], total_h: f32) -> Vec<f32> {
    let sum: i32 = segments.iter().map(|s| s.mins).sum();
    if sum <= 0 || total_h <= 0.0 {
        return vec![0.0; segments.len()];
    }
    segments
        .iter()
        .map(|s| total_h * (s.mins as f32 / sum as f32))
        .collect()
}

/// Proportional heights with a minimum `min_seg_h` floor per active segment (when `len <= 6`)
/// while guaranteeing the sum never exceeds `total_h`.
pub fn stack_segment_heights_clamped(
    segments: &[ChartCategorySegment],
    total_h: f32,
    min_seg_h: f32,
) -> Vec<f32> {
    let raw = stack_segment_heights(segments, total_h);
    if raw.is_empty() || total_h <= 0.0 || segments.len() > 6 {
        return raw;
    }
    let active_count = raw.iter().filter(|&&h| h > 0.0).count();
    if active_count == 0 {
        return raw;
    }
    let effective_min = min_seg_h.min(total_h / active_count as f32);
    let mut out = raw;
    let mut deficit = 0.0_f32;
    let mut surplus_sum = 0.0_f32;
    for h in &mut out {
        if *h > 0.0 && *h < effective_min {
            deficit += effective_min - *h;
            *h = effective_min;
        } else if *h > effective_min {
            surplus_sum += *h - effective_min;
        }
    }
    if deficit > 0.0 && surplus_sum > 0.0 {
        let take_ratio = (deficit / surplus_sum).min(1.0);
        for h in &mut out {
            if *h > effective_min {
                *h -= (*h - effective_min) * take_ratio;
            }
        }
    }
    out
}

/// Groups a sorted category list into at most `max_rows`, folding any overflow into `"Other"`.
pub fn group_categories_with_limit(
    cats: &[(String, String, i32)],
    max_rows: usize,
) -> Vec<(String, String, i32)> {
    if max_rows == 0 || cats.len() <= max_rows {
        return cats.to_vec();
    }
    let keep = max_rows.saturating_sub(1);
    let mut out: Vec<(String, String, i32)> = cats[..keep].to_vec();
    let other_mins: i32 = cats[keep..].iter().map(|(_, _, m)| *m).sum();
    if other_mins > 0 {
        out.push((
            "Other".to_string(),
            OTHER_CATEGORY_HEX.to_string(),
            other_mins,
        ));
    }
    out
}

/// Parses a task's serialized JSON subtasks list, returning an empty vector on invalid JSON.
pub fn parse_subtasks(json: &str) -> Vec<SubtaskItem> {
    serde_json::from_str(json).unwrap_or_default()
}

pub fn build_session_index(data_revision: u64, sessions: &[SessionItem]) -> CachedSessionIndex {
    let mut date_set = HashSet::new();
    let mut by_date: HashMap<NaiveDate, Vec<usize>> = HashMap::new();
    let mut by_ym: HashMap<(i32, u32), Vec<(NaiveDate, usize)>> = HashMap::new();
    let mut parsed: Vec<(NaiveDate, usize)> = Vec::with_capacity(sessions.len());

    for (idx, s) in sessions.iter().enumerate() {
        if let Ok(d) = NaiveDate::parse_from_str(&s.date_str, "%Y-%m-%d") {
            date_set.insert(d);
            by_date.entry(d).or_default().push(idx);
            by_ym
                .entry((d.year(), d.month()))
                .or_default()
                .push((d, idx));
            parsed.push((d, idx));
        }
    }

    let best_streak = compute_best_streak_from_dates(&date_set);
    let earliest_date = date_set.iter().copied().min();

    CachedSessionIndex {
        data_revision,
        date_set,
        by_date,
        by_ym,
        parsed,
        best_streak,
        earliest_date,
    }
}

pub fn build_report_view(
    key: ReportCacheKey,
    sessions: &[SessionItem],
    projects: &[ProjectItem],
) -> CachedReportView {
    let index = build_session_index(key.data_revision, sessions);
    build_report_view_with_index(key, sessions, projects, &index)
}

pub fn build_report_view_with_index(
    key: ReportCacheKey,
    sessions: &[SessionItem],
    projects: &[ProjectItem],
    index: &CachedSessionIndex,
) -> CachedReportView {
    use chrono::Timelike as _;
    let today = key.today;
    let daily_goal_hours = f32::from_bits(key.daily_goal_bits);
    let project_lookup: HashMap<&str, (&str, &str)> = projects
        .iter()
        .filter(|p| !p.is_deleted)
        .map(|p| (p.id.as_str(), (p.name.as_str(), p.color.as_str())))
        .collect();

    let streak = compute_streak_from_dates(&index.date_set, today);
    let best_streak = index.best_streak;
    let earliest_date = index.earliest_date;

    let mut period_sessions: Vec<(NaiveDate, &SessionItem)> = Vec::new();
    let mut slots: Vec<ChartBarSlot> = Vec::new();
    let date_range_label: String;
    let chart_title: String;
    let mut all_time_range_text: Option<String> = None;
    let mut prev_period_ctx: Option<(i32, NaiveDate, &'static str)> = None;
    #[allow(clippy::needless_late_init)]
    let avg_divisor: f32;
    let heat_end_anchor: NaiveDate;
    let selected_range: Option<(NaiveDate, NaiveDate)>;
    let min_offset: i64;

    match key.period {
        ReportPeriod::Daily => {
            let target = today + Duration::days(key.offset);
            heat_end_anchor = target;
            selected_range = Some((target, target));
            min_offset = earliest_date
                .map(|e| (e - today).num_days().min(0))
                .unwrap_or(0);
            chart_title = daily_chart_title(key.offset, target);
            date_range_label = target.format("%A, %B %-d %Y").to_string();
            let prev_day = target - Duration::days(1);
            let prev_mins: i32 = index
                .by_date
                .get(&prev_day)
                .map(|v| {
                    v.iter()
                        .filter_map(|&i| sessions.get(i))
                        .map(|s| s.duration)
                        .sum()
                })
                .unwrap_or(0);
            let prev_lbl = if key.offset == 0 {
                "vs yesterday"
            } else {
                "vs prior day"
            };
            prev_period_ctx = Some((prev_mins, prev_day, prev_lbl));
            let day_list: Vec<&SessionItem> = index
                .by_date
                .get(&target)
                .map(|v| v.iter().filter_map(|&i| sessions.get(i)).collect())
                .unwrap_or_default();
            for s in &day_list {
                period_sessions.push((target, *s));
            }
            // 12 two-hour distribution buckets (12a, 2a, ..., 10p) from completed_at local hour
            let mut buckets: [Vec<&SessionItem>; 12] = Default::default();
            for s in &day_list {
                let hour = chrono::DateTime::from_timestamp_millis(s.completed_at)
                    .map(|dt| dt.with_timezone(&chrono::Local).hour() as usize)
                    .unwrap_or(12)
                    .min(23);
                buckets[hour / 2].push(*s);
            }
            let now_hour = chrono::Local::now().hour() as usize;
            for (b_idx, b_list) in buckets.iter().enumerate() {
                let start_h = b_idx * 2;
                let lbl = match start_h {
                    0 => "12a".to_string(),
                    12 => "12p".to_string(),
                    h if h < 12 => format!("{}a", h),
                    h => format!("{}p", h - 12),
                };
                let total_mins: i32 = b_list.iter().map(|s| s.duration).sum();
                let is_future_slot = target > today || (target == today && start_h > now_hour);
                let tooltip_text = if is_future_slot && total_mins == 0 {
                    format!(
                        "{} ({:02}:00–{:02}:00): Upcoming",
                        target.format("%b %d"),
                        start_h,
                        (start_h + 2).min(24)
                    )
                } else {
                    format!(
                        "{} ({:02}:00–{:02}:00): {}",
                        target.format("%b %d"),
                        start_h,
                        (start_h + 2).min(24),
                        format_hours_compact(total_mins)
                    )
                };
                let segs = aggregate_category_segments_with_lookup(b_list, &project_lookup);
                slots.push(ChartBarSlot {
                    label: lbl,
                    total_mins,
                    hours_label: format_hours_compact(total_mins),
                    tooltip_text,
                    is_current: target == today && (now_hour / 2) == b_idx,
                    drill_down_target: None,
                    segments: segs,
                });
            }
            avg_divisor = 1.0;
        }
        ReportPeriod::Weekly => {
            let days_from_mon = today.weekday().num_days_from_monday() as i64;
            let monday_this = today - Duration::days(days_from_mon);
            let monday = monday_this + Duration::weeks(key.offset);
            let sunday = monday + Duration::days(6);
            heat_end_anchor = sunday;
            selected_range = Some((monday, sunday));
            chart_title = "Focus this week".to_string();
            min_offset = earliest_date
                .map(|e| {
                    let e_mon = e - Duration::days(e.weekday().num_days_from_monday() as i64);
                    ((e_mon - monday_this).num_days() / 7).min(0)
                })
                .unwrap_or(0);
            date_range_label = if monday.year() != sunday.year() {
                format!(
                    "{} – {}",
                    monday.format("%b %-d, %Y"),
                    sunday.format("%b %-d, %Y")
                )
            } else {
                format!(
                    "{} – {}, {}",
                    monday.format("%b %-d"),
                    sunday.format("%b %-d"),
                    sunday.year()
                )
            };
            let prev_mon = monday - Duration::weeks(1);
            let elapsed_days = if key.offset == 0 {
                ((today - monday).num_days() + 1).clamp(1, 7)
            } else {
                7
            };
            let prev_mins: i32 = (0..elapsed_days)
                .map(|i| {
                    index
                        .by_date
                        .get(&(prev_mon + Duration::days(i)))
                        .map(|v| {
                            v.iter()
                                .filter_map(|&idx| sessions.get(idx))
                                .map(|s| s.duration)
                                .sum::<i32>()
                        })
                        .unwrap_or(0)
                })
                .sum();
            prev_period_ctx = Some((prev_mins, prev_mon + Duration::days(6), "vs last week"));
            for i in 0..7 {
                let d = monday + Duration::days(i);
                let day_list: Vec<&SessionItem> = index
                    .by_date
                    .get(&d)
                    .map(|v| v.iter().filter_map(|&idx| sessions.get(idx)).collect())
                    .unwrap_or_default();
                for s in &day_list {
                    period_sessions.push((d, *s));
                }
                let total_mins: i32 = day_list.iter().map(|s| s.duration).sum();
                let segs = aggregate_category_segments_with_lookup(&day_list, &project_lookup);
                let tooltip_text = if d > today && total_mins == 0 {
                    format!("{}: Upcoming", d.format("%b %d"))
                } else {
                    format!(
                        "{}: {}",
                        d.format("%b %d"),
                        format_hours_compact(total_mins)
                    )
                };
                let drill_down_target = if d <= today {
                    Some((ReportPeriod::Daily, (d - today).num_days()))
                } else {
                    None
                };
                slots.push(ChartBarSlot {
                    label: d.format("%a").to_string(),
                    total_mins,
                    hours_label: format_hours_compact(total_mins),
                    tooltip_text,
                    is_current: d == today,
                    drill_down_target,
                    segments: segs,
                });
            }
            avg_divisor = elapsed_days as f32;
        }
        ReportPeriod::Monthly => {
            let total_m_today = today.year() * 12 + (today.month() as i32 - 1);
            let total_m = total_m_today + key.offset as i32;
            let year = total_m.div_euclid(12);
            let month = (total_m.rem_euclid(12) + 1) as u32;
            let first = NaiveDate::from_ymd_opt(year, month, 1).unwrap_or(today);
            let next_first = if month == 12 {
                NaiveDate::from_ymd_opt(year + 1, 1, 1)
            } else {
                NaiveDate::from_ymd_opt(year, month + 1, 1)
            }
            .unwrap_or(first);
            let days_in_month = (next_first - first).num_days().max(28) as u32;
            let last_of_month =
                NaiveDate::from_ymd_opt(year, month, days_in_month).unwrap_or(first);
            heat_end_anchor = if key.offset == 0 {
                today
            } else {
                last_of_month
            };
            selected_range = Some((first, last_of_month));
            chart_title = "Focus by week".to_string();
            min_offset = earliest_date
                .map(|e| {
                    let e_m = e.year() * 12 + (e.month() as i32 - 1);
                    ((e_m - total_m_today) as i64).min(0)
                })
                .unwrap_or(0);
            date_range_label = first.format("%B %Y").to_string();

            let prev_total_m = total_m - 1;
            let prev_y = prev_total_m.div_euclid(12);
            let prev_m = (prev_total_m.rem_euclid(12) + 1) as u32;
            let prev_end = first - Duration::days(1);
            let prev_mins: i32 = index
                .by_ym
                .get(&(prev_y, prev_m))
                .map(|v| {
                    v.iter()
                        .filter(|&&(d, _)| key.offset != 0 || d.day() <= today.day())
                        .filter_map(|&(_, idx)| sessions.get(idx))
                        .map(|s| s.duration)
                        .sum()
                })
                .unwrap_or(0);
            prev_period_ctx = Some((prev_mins, prev_end, "vs last month"));

            if let Some(month_list) = index.by_ym.get(&(year, month)) {
                period_sessions.reserve(month_list.len());
                for &(d, idx) in month_list {
                    if let Some(s) = sessions.get(idx) {
                        period_sessions.push((d, s));
                    }
                }
            }
            let monday_this = today - Duration::days(today.weekday().num_days_from_monday() as i64);
            for w in 0..4 {
                let start_day = 1 + w * 7;
                let end_day = if w == 3 { days_in_month } else { start_day + 6 };
                let mut week_list = Vec::new();
                for (d, s) in &period_sessions {
                    if d.day() >= start_day && d.day() <= end_day {
                        week_list.push(*s);
                    }
                }
                let total_mins: i32 = week_list.iter().map(|s| s.duration).sum();
                let segs = aggregate_category_segments_with_lookup(&week_list, &project_lookup);
                let first_w_day = NaiveDate::from_ymd_opt(year, month, start_day).unwrap_or(first);
                let bucket_days = if key.offset == 0 {
                    (today.day().min(end_day).saturating_sub(start_day) + 1).max(1)
                } else {
                    (end_day - start_day + 1).max(1)
                };
                let tooltip_text = if first_w_day > today && total_mins == 0 {
                    format!("{} {}–{}: Upcoming", first.format("%b"), start_day, end_day)
                } else if total_mins > 0 {
                    let avg_per_day = (total_mins as f32 / bucket_days as f32).round() as i32;
                    format!(
                        "{} {}–{}: {} ({}/d avg)",
                        first.format("%b"),
                        start_day,
                        end_day,
                        format_hours_compact(total_mins),
                        format_hours_compact(avg_per_day)
                    )
                } else {
                    format!(
                        "{} {}–{}: {}",
                        first.format("%b"),
                        start_day,
                        end_day,
                        format_hours_compact(total_mins)
                    )
                };
                let drill_down_target = if first_w_day <= today {
                    let w_mon = first_w_day
                        - Duration::days(first_w_day.weekday().num_days_from_monday() as i64);
                    Some((
                        ReportPeriod::Weekly,
                        ((w_mon - monday_this).num_days() / 7).min(0),
                    ))
                } else {
                    None
                };
                slots.push(ChartBarSlot {
                    label: format!("{}–{}", start_day, end_day),
                    total_mins,
                    hours_label: format_hours_compact(total_mins),
                    tooltip_text,
                    is_current: year == today.year()
                        && month == today.month()
                        && today.day() >= start_day
                        && today.day() <= end_day,
                    drill_down_target,
                    segments: segs,
                });
            }
            avg_divisor = if year == today.year() && month == today.month() {
                today.day().max(1) as f32
            } else {
                days_in_month as f32
            };
        }
        ReportPeriod::All => {
            heat_end_anchor = today;
            selected_range = None;
            min_offset = 0;
            date_range_label = "All time".to_string();
            chart_title = "Focus by month".to_string();
            let first_lbl = earliest_date
                .map(|d| d.format("%b %-d, %Y").to_string())
                .unwrap_or_else(|| "today".to_string());
            all_time_range_text = Some(format!("All time = {} to today", first_lbl));
            period_sessions.reserve(index.parsed.len());
            for &(d, idx) in &index.parsed {
                if let Some(s) = sessions.get(idx) {
                    period_sessions.push((d, s));
                }
            }
            let total_m_now = today.year() * 12 + (today.month() as i32 - 1);
            for back in (0..6).rev() {
                let m_idx = total_m_now - back;
                let y = m_idx.div_euclid(12);
                let m = (m_idx.rem_euclid(12) + 1) as u32;
                let first = NaiveDate::from_ymd_opt(y, m, 1).unwrap_or(today);
                let m_list: Vec<&SessionItem> = index
                    .by_ym
                    .get(&(y, m))
                    .map(|v| v.iter().filter_map(|&(_, idx)| sessions.get(idx)).collect())
                    .unwrap_or_default();
                let total_mins: i32 = m_list.iter().map(|s| s.duration).sum();
                let segs = aggregate_category_segments_with_lookup(&m_list, &project_lookup);
                slots.push(ChartBarSlot {
                    label: first.format("%b").to_string(),
                    total_mins,
                    hours_label: format_hours_compact(total_mins),
                    tooltip_text: format!(
                        "{}: {}",
                        first.format("%b %Y"),
                        format_hours_compact(total_mins)
                    ),
                    is_current: back == 0,
                    drill_down_target: Some((ReportPeriod::Monthly, -(back as i64))),
                    segments: segs,
                });
            }
            avg_divisor = index.date_set.len().max(1) as f32;
        }
    }

    let total_mins: i32 = period_sessions.iter().map(|(_, s)| s.duration).sum();
    let sessions_count = period_sessions.len();
    let avg_mins = (total_mins as f32 / avg_divisor.max(1.0)).round() as i32;
    let avg_per_session_mins = if sessions_count > 0 {
        (total_mins as f32 / sessions_count as f32).round() as i32
    } else {
        0
    };
    let longest_session_mins = period_sessions
        .iter()
        .map(|(_, s)| s.duration)
        .max()
        .unwrap_or(0);
    let goal_mins = (daily_goal_hours * 60.0).round() as i32;
    let max_slot = slots.iter().map(|s| s.total_mins).max().unwrap_or(0);
    let raw_max = match key.period {
        ReportPeriod::Weekly => max_slot.max(goal_mins),
        ReportPeriod::Daily => max_slot.max(60),
        ReportPeriod::Monthly | ReportPeriod::All => max_slot,
    };
    let chart_max_mins = if raw_max <= 12 {
        15
    } else if raw_max <= 25 {
        30
    } else if raw_max <= 60 {
        60
    } else {
        ((raw_max + 29) / 30) * 30
    };

    // 16x7 GitHub-style horizontal heatmap (16 week columns left->right, Mon–Sun rows top->bottom).
    // Keep the 16-week grid anchored to today whenever the selected period/date falls within
    // the visible 16-week window so clicking any date in the heatmap never shifts the grid.
    let today_end_sunday =
        today + Duration::days((6 - today.weekday().num_days_from_monday()) as i64);
    let today_start_heat = today_end_sunday - Duration::days(111);
    let (start_heat, end_sunday) = if heat_end_anchor >= today_start_heat {
        (today_start_heat, today_end_sunday)
    } else {
        let es = heat_end_anchor
            + Duration::days((6 - heat_end_anchor.weekday().num_days_from_monday()) as i64);
        (es - Duration::days(111), es)
    };
    let heat_range_label =
        if start_heat.year() != end_sunday.year() || end_sunday.year() != today.year() {
            format!(
                "{} – {}",
                start_heat.format("%b %d, %Y"),
                end_sunday.format("%b %d, %Y")
            )
        } else {
            format!(
                "{} – {}",
                start_heat.format("%b %d"),
                end_sunday.format("%b %d")
            )
        };

    let mut raw_cells = Vec::with_capacity(112);
    let mut max_cell_mins_in_grid = 0i32;
    for idx in 0..112 {
        let d = start_heat + Duration::days(idx as i64);
        let is_future = d > today;
        let cell_mins: i32 = if is_future {
            0
        } else {
            index
                .by_date
                .get(&d)
                .map(|list| {
                    list.iter()
                        .filter_map(|&i| sessions.get(i))
                        .map(|s| s.duration)
                        .sum()
                })
                .unwrap_or(0)
        };
        if cell_mins > max_cell_mins_in_grid {
            max_cell_mins_in_grid = cell_mins;
        }
        raw_cells.push((d, cell_mins, d == today, is_future));
    }

    let intensity_denom = goal_mins.max(max_cell_mins_in_grid).max(1) as f32;
    let mut heatmap_rows = Vec::with_capacity(16);
    let mut heat_month_markers = Vec::with_capacity(16);
    let mut prev_col_month: Option<u32> = None;

    for w in 0..16 {
        let mut week_col = Vec::with_capacity(7);
        let col_monday = raw_cells[w * 7].0;
        let col_marker = if prev_col_month != Some(col_monday.month()) {
            prev_col_month = Some(col_monday.month());
            Some(col_monday.format("%b").to_string())
        } else {
            None
        };
        for d_idx in 0..7 {
            let (d, cell_mins, is_today, is_future) = raw_cells[w * 7 + d_idx];
            let intensity = if cell_mins > 0 {
                (cell_mins as f32 / intensity_denom).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let tooltip_text = if is_future {
                format!("{}: Upcoming", d.format("%a, %b %d"))
            } else {
                format!(
                    "{}: {}",
                    d.format("%a, %b %d"),
                    format_hours_compact(cell_mins)
                )
            };
            let is_selected = selected_range.is_some_and(|(s, e)| d >= s && d <= e && !is_future);
            week_col.push(CachedHeatmapCell {
                date: d,
                cell_mins,
                intensity,
                tooltip_text,
                is_today,
                is_future,
                is_selected,
            });
        }
        heat_month_markers.push(col_marker);
        heatmap_rows.push(week_col);
    }

    // Group categories by Project ID (None -> "General") so same-named projects never collide
    let mut cat_totals: HashMap<Option<String>, (String, String, i32)> = HashMap::new();
    for (_, s) in &period_sessions {
        let (key_id, name, hex) = match s
            .project_id
            .as_deref()
            .and_then(|pid| project_lookup.get(pid).map(|v| (pid, v)))
        {
            Some((pid, (n, c))) => (Some(pid.to_string()), (*n).to_string(), (*c).to_string()),
            None => (
                None,
                "General".to_string(),
                GENERAL_CATEGORY_HEX.to_string(),
            ),
        };
        let entry = cat_totals.entry(key_id).or_insert((name, hex, 0));
        entry.2 += s.duration;
    }
    let mut cat_stats: Vec<(String, String, i32)> = cat_totals.into_values().collect();
    cat_stats.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.0.cmp(&b.0)));
    let total_cat_mins: i32 = cat_stats.iter().map(|(_, _, m)| (*m).max(0)).sum();

    let active_days_in_period = period_sessions
        .iter()
        .map(|(d, _)| *d)
        .collect::<HashSet<_>>()
        .len();
    let expected_period_goal_mins = (avg_divisor.max(1.0) * goal_mins.max(1) as f32).max(1.0);
    let goal_progress_ratio = if key.period == ReportPeriod::All || goal_mins <= 0 {
        0.0
    } else if key.period == ReportPeriod::Daily {
        (total_mins as f32 / goal_mins as f32).clamp(0.0, 1.0)
    } else {
        (total_mins as f32 / expected_period_goal_mins).clamp(0.0, 1.0)
    };
    let daily_goal_pct = if goal_mins > 0 {
        ((total_mins as f32 / goal_mins as f32) * 100.0).round() as i32
    } else {
        0
    };
    let daily_goal_pct_text = if goal_mins > 0 {
        format!("{}%", daily_goal_pct)
    } else {
        "—".to_string()
    };
    let daily_goal_sub_text = if goal_mins <= 0 {
        "No goal set".to_string()
    } else if total_mins >= goal_mins {
        format!("{} target met", format_hours_compact(goal_mins))
    } else if total_mins == 0 {
        format!("{} target", format_hours_compact(goal_mins))
    } else {
        format!(
            "{} left of {}",
            format_hours_compact(goal_mins - total_mins),
            format_hours_compact(goal_mins)
        )
    };
    let best_streak_text = if best_streak > 0 {
        format!("Best {}d", best_streak)
    } else {
        "Start today".to_string()
    };
    let period_summary_subtitle = match key.period {
        ReportPeriod::Daily => {
            if goal_mins > 0 {
                format!(
                    "{} of {} goal",
                    format_hours_compact(total_mins),
                    format_hours_compact(goal_mins)
                )
            } else if sessions_count == 1 {
                "1 session".to_string()
            } else {
                format!("{} sessions", format_count_commas(sessions_count))
            }
        }
        ReportPeriod::All => {
            let day_word = if active_days_in_period == 1 {
                "active day"
            } else {
                "active days"
            };
            format!(
                "{} {}",
                format_count_commas(active_days_in_period),
                day_word
            )
        }
        ReportPeriod::Weekly | ReportPeriod::Monthly => {
            let goal_pct = if goal_mins > 0 {
                ((total_mins as f32 / expected_period_goal_mins) * 100.0).round() as i32
            } else {
                0
            };
            let day_word = if active_days_in_period == 1 {
                "active day"
            } else {
                "active days"
            };
            if goal_mins > 0 {
                format!(
                    "{} {} \u{00B7} {}% of goal",
                    active_days_in_period, day_word, goal_pct
                )
            } else {
                format!("{} {}", active_days_in_period, day_word)
            }
        }
    };
    let prev_period_summary = prev_period_ctx.and_then(|(prev_mins, prev_end, suffix)| {
        if prev_mins > 0 || (total_mins > 0 && earliest_date.is_some_and(|e| e <= prev_end)) {
            Some(format_signed_delta(total_mins - prev_mins, suffix))
        } else if earliest_date.is_some_and(|e| e <= prev_end) {
            let zero_lbl = match key.period {
                ReportPeriod::Daily => {
                    if key.offset == 0 {
                        "0m yesterday"
                    } else {
                        "0m prior day"
                    }
                }
                ReportPeriod::Weekly => "0m last week",
                ReportPeriod::Monthly => "0m last month",
                ReportPeriod::All => "All time",
            };
            Some(zero_lbl.to_string())
        } else {
            None
        }
    });

    // O(N) partial selection when > 50 sessions instead of O(N log N) full-history sort
    let mut sorted_recent = period_sessions;
    let cmp_desc = |a: &(NaiveDate, &SessionItem), b: &(NaiveDate, &SessionItem)| {
        b.0.cmp(&a.0)
            .then_with(|| b.1.completed_at.cmp(&a.1.completed_at))
    };
    if sorted_recent.len() > 50 {
        sorted_recent.select_nth_unstable_by(49, cmp_desc);
        sorted_recent.truncate(50);
    }
    sorted_recent.sort_by(cmp_desc);
    let recent_sessions: Vec<(String, String, i32, String)> = sorted_recent
        .into_iter()
        .map(|(d, s)| {
            let (name, hex) = match s
                .project_id
                .as_deref()
                .and_then(|pid| project_lookup.get(pid))
            {
                Some((n, c)) => ((*n).to_string(), (*c).to_string()),
                None => ("General".to_string(), GENERAL_CATEGORY_HEX.to_string()),
            };
            let time_span = chrono::DateTime::from_timestamp_millis(s.completed_at)
                .map(|end_utc| {
                    let end_local = end_utc.with_timezone(&chrono::Local);
                    if s.duration > 0 {
                        let start_local = end_local - Duration::minutes(s.duration as i64);
                        format!(
                            "{}–{}",
                            start_local.format("%H:%M"),
                            end_local.format("%H:%M")
                        )
                    } else {
                        end_local.format("%H:%M").to_string()
                    }
                })
                .unwrap_or_default();
            let date_part = if d.year() == today.year() {
                d.format("%a, %b %d").to_string()
            } else {
                d.format("%a, %b %d, %Y").to_string()
            };
            let date_time_lbl = if key.period == ReportPeriod::Daily && !time_span.is_empty() {
                time_span
            } else if time_span.is_empty() {
                date_part
            } else {
                format!("{}, {}", date_part, time_span)
            };
            (name, hex, s.duration, date_time_lbl)
        })
        .collect();

    CachedReportView {
        key,
        date_range_label,
        period_summary_subtitle,
        chart_title,
        all_time_range_text,
        prev_period_summary,
        heat_range_label,
        heat_month_markers,
        focus_hours_text: format_hours_compact(total_mins),
        sessions_count,
        sessions_count_text: format_count_commas(sessions_count),
        avg_daily_text: format_hours_compact(avg_mins),
        avg_per_session_text: format_hours_compact(avg_per_session_mins),
        longest_session_text: format_hours_compact(longest_session_mins),
        streak_text: format!("{}d", streak),
        best_streak_text,
        daily_goal_pct_text,
        daily_goal_sub_text,
        goal_progress_ratio,
        min_offset,
        chart_max_mins,
        goal_mins,
        total_cat_mins,
        slots,
        heatmap_rows,
        cat_stats,
        recent_sessions,
    }
}

pub fn build_qr_render_image(payload: &str) -> Option<Arc<gpui::RenderImage>> {
    let code = QrCode::with_error_correction_level(payload.as_bytes(), EcLevel::M).ok()?;
    let width = code.width();
    let quiet = 2usize;
    let total = width + quiet * 2;
    let scale = (112 / total).max(2);
    let img_px = total * scale;
    let mut bgra = vec![255u8; img_px * img_px * 4];
    for y in 0..total {
        for x in 0..total {
            let dark = if x >= quiet && y >= quiet && x < quiet + width && y < quiet + width {
                code[(x - quiet, y - quiet)] == qrcode::Color::Dark
            } else {
                false
            };
            let v = if dark { 20u8 } else { 255u8 };
            for sy in 0..scale {
                for sx in 0..scale {
                    let px_idx = ((y * scale + sy) * img_px + (x * scale + sx)) * 4;
                    bgra[px_idx] = v;
                    bgra[px_idx + 1] = v;
                    bgra[px_idx + 2] = v;
                    bgra[px_idx + 3] = 255;
                }
            }
        }
    }
    let frame = image::Frame::new(image::RgbaImage::from_raw(
        img_px as u32,
        img_px as u32,
        bgra,
    )?);
    Some(Arc::new(gpui::RenderImage::new(vec![frame])))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_task(id: &str, title: &str, completed: bool, deleted: bool) -> TaskItem {
        TaskItem {
            id: id.to_string(),
            title: title.to_string(),
            project_id: None,
            completed,
            estimated_pomos: 1,
            completed_pomos: 0,
            priority: "medium".to_string(),
            schedule_type: "today".to_string(),
            scheduled_date: None,
            weekly_days_csv: None,
            subtasks_json: "[]".to_string(),
            created_at: 1,
            duration_minutes: None,
            updated_at: 1,
            is_deleted: deleted,
        }
    }

    #[test]
    fn test_timer_dropdown_candidates() {
        let tasks = vec![
            mk_task("1", "Active", false, false),
            mk_task("2", "Done", true, false),
            mk_task("3", "Deleted", false, true),
        ];
        let cands = timer_dropdown_candidates(&tasks);
        assert_eq!(cands.len(), 1);
        assert_eq!(cands[0].id, "1");
    }

    #[test]
    fn test_settings_interval_and_goal_presets() {
        assert_eq!(LONG_BREAK_INTERVAL_PRESETS, [2, 3, 4, 6]);
        assert_eq!(SHORT_BREAK_PRESETS, [5, 10, 15, 20]);
        assert_eq!(LONG_BREAK_PRESETS, [15, 20, 30, 45]);
        assert!(daily_goal_matches(4.0, 4.0));
        assert!(!daily_goal_matches(4.0, 6.0));
    }

    #[test]
    fn test_quantized_drum_font_size_and_two_digit_label() {
        assert_eq!(quantized_drum_font_size(53.3), 53.5);
        assert_eq!(two_digit_label(0), "00");
        assert_eq!(two_digit_label(59), "59");
    }

    #[test]
    fn test_report_chart_key_suppresses_replay_within_same_week() {
        let mon = NaiveDate::from_ymd_opt(2026, 11, 16).unwrap();
        let tue = NaiveDate::from_ymd_opt(2026, 11, 17).unwrap();
        assert_eq!(
            compute_report_chart_key(ReportPeriod::Weekly, 0, mon),
            compute_report_chart_key(ReportPeriod::Weekly, 0, tue)
        );
    }

    #[test]
    fn test_aggregate_category_segments_and_stacking() {
        let p = ProjectItem {
            id: "p1".to_string(),
            name: "Deep Work".to_string(),
            color: "#0088FF".to_string(),
            icon: "folder".to_string(),
            pomodoros: 0,
            updated_at: 1,
            is_deleted: false,
        };
        let s1 = SessionItem {
            id: "s1".to_string(),
            duration: 60,
            date_str: "2026-11-16".to_string(),
            completed_at: 10,
            project_id: Some("p1".to_string()),
        };
        let s2 = SessionItem {
            id: "s2".to_string(),
            duration: 30,
            date_str: "2026-11-16".to_string(),
            completed_at: 20,
            project_id: None,
        };
        let mut lookup = HashMap::new();
        lookup.insert(p.id.as_str(), (p.name.as_str(), p.color.as_str()));
        let segs = aggregate_category_segments_with_lookup(&[&s1, &s2], &lookup);
        assert_eq!(segs.len(), 2);
        assert_eq!(segs[0].name, "Deep Work");
        let heights = stack_segment_heights(&segs, 90.0);
        assert!((heights[0] - 60.0).abs() < 0.1);
        assert!((heights[1] - 30.0).abs() < 0.1);
    }

    #[test]
    fn test_build_tasks_view_counts_filters_and_subtasks() {
        let mut t1 = mk_task("t1", "Task 1", false, false);
        t1.subtasks_json = r#"[{"id":"s1","title":"Sub","completed":false}]"#.to_string();
        let t2 = mk_task("t2", "Task 2", true, false);
        let key = TasksCacheKey {
            data_revision: 1,
            filter: TaskViewFilter::Today,
            selected_task_id: Some("t1".to_string()),
        };
        let view = build_tasks_view(key, &[t1, t2], &[]);
        assert_eq!(view.today_count, 1);
        assert_eq!(view.completed_count, 1);
        assert_eq!(view.filtered_indices, vec![0]);
        assert_eq!(view.selected_subtasks.len(), 1);
    }

    #[test]
    fn test_build_report_view_kpis_slots_heatmap_and_categories() {
        let today = NaiveDate::from_ymd_opt(2026, 11, 16).unwrap();
        let s1 = SessionItem {
            id: "s1".to_string(),
            duration: 90,
            date_str: "2026-11-16".to_string(),
            completed_at: 100,
            project_id: None,
        };
        let key = ReportCacheKey {
            data_revision: 1,
            period: ReportPeriod::Weekly,
            offset: 0,
            today,
            daily_goal_bits: 4.0_f32.to_bits(),
        };
        let report = build_report_view(key, &[s1], &[]);
        assert_eq!(report.focus_hours_text, "1h 30m");
        assert_eq!(report.sessions_count_text, "1");
        assert_eq!(report.avg_daily_text, "1h 30m");
        assert_eq!(report.heatmap_rows.len(), 16);
        // 2026-11-16 is a Monday -> last week column (15), weekday row 0
        assert_eq!(report.heatmap_rows[15][0].cell_mins, 90);
        assert!(report.heatmap_rows[15][0].is_today);
        assert!(!report.heatmap_rows[15][0].is_future);
        assert!(report.heatmap_rows[15][1].is_future);
        assert_eq!(report.total_cat_mins, 90);
    }

    #[test]
    fn test_format_hours_compact_boundaries() {
        assert_eq!(format_hours_compact(-5), "0m");
        assert_eq!(format_hours_compact(0), "0m");
        assert_eq!(format_hours_compact(59), "59m");
        assert_eq!(format_hours_compact(60), "1h");
        assert_eq!(format_hours_compact(61), "1h 1m");
        assert_eq!(format_hours_compact(105), "1h 45m");
        assert_eq!(format_hours_compact(120), "2h");
    }

    #[test]
    fn test_stack_segment_heights_clamped_min_and_sum_cap() {
        let segs = vec![
            ChartCategorySegment {
                name: "Big".to_string(),
                hex_color: "#111111".to_string(),
                mins: 200,
            },
            ChartCategorySegment {
                name: "Tiny".to_string(),
                hex_color: "#222222".to_string(),
                mins: 1,
            },
        ];
        let heights = stack_segment_heights_clamped(&segs, 40.0, 2.0);
        assert!(heights[1] >= 2.0 - 1e-3);
        let sum: f32 = heights.iter().sum();
        assert!((sum - 40.0).abs() < 0.05);
    }

    #[test]
    fn test_heatmap_range_label_for_past_monthly_offset() {
        let today = NaiveDate::from_ymd_opt(2026, 11, 17).unwrap();
        let key = ReportCacheKey {
            data_revision: 1,
            period: ReportPeriod::Monthly,
            offset: -1,
            today,
            daily_goal_bits: 4.0_f32.to_bits(),
        };
        let report = build_report_view(key, &[], &[]);
        assert_eq!(report.date_range_label, "October 2026");
        // October 2026 falls within the last 16 weeks of Nov 17, so the heatmap stays stationary
        assert_eq!(report.heat_range_label, "Aug 03 – Nov 22");
        assert!(report.heat_month_markers[0].is_some());
        let oct_selected = report
            .heatmap_rows
            .iter()
            .flatten()
            .filter(|c| c.date.month() == 10)
            .all(|c| c.is_selected);
        assert!(oct_selected);

        // Navigating older than 16 weeks ago (offset = -4 -> July 2026) shifts the heatmap window
        let key_old = ReportCacheKey {
            data_revision: 1,
            period: ReportPeriod::Monthly,
            offset: -4,
            today,
            daily_goal_bits: 4.0_f32.to_bits(),
        };
        let report_old = build_report_view(key_old, &[], &[]);
        assert_eq!(report_old.date_range_label, "July 2026");
        assert_eq!(report_old.heat_range_label, "Apr 13 – Aug 02");
    }

    #[test]
    fn test_weekly_average_divisor_current_vs_past() {
        // Wednesday 2026-11-18: elapsed days in current week = 3 (Mon, Tue, Wed)
        let wed = NaiveDate::from_ymd_opt(2026, 11, 18).unwrap();
        let s_cur = SessionItem {
            id: "s1".to_string(),
            duration: 90,
            date_str: "2026-11-16".to_string(),
            completed_at: 100,
            project_id: None,
        };
        let cur_report = build_report_view(
            ReportCacheKey {
                data_revision: 1,
                period: ReportPeriod::Weekly,
                offset: 0,
                today: wed,
                daily_goal_bits: 4.0_f32.to_bits(),
            },
            &[s_cur],
            &[],
        );
        // 90 / 3 = 30m
        assert_eq!(cur_report.avg_daily_text, "30m");

        // Past week divides by 7
        let s_past = SessionItem {
            id: "s2".to_string(),
            duration: 140,
            date_str: "2026-11-10".to_string(),
            completed_at: 100,
            project_id: None,
        };
        let past_report = build_report_view(
            ReportCacheKey {
                data_revision: 1,
                period: ReportPeriod::Weekly,
                offset: -1,
                today: wed,
                daily_goal_bits: 4.0_f32.to_bits(),
            },
            &[s_past],
            &[],
        );
        // 140 / 7 = 20m
        assert_eq!(past_report.avg_daily_text, "20m");
    }

    #[test]
    fn test_category_grouping_into_other_agrees() {
        let cats = vec![
            ("A".to_string(), "#111111".to_string(), 100),
            ("B".to_string(), "#222222".to_string(), 80),
            ("C".to_string(), "#333333".to_string(), 60),
            ("D".to_string(), "#444444".to_string(), 40),
            ("E".to_string(), "#555555".to_string(), 20),
        ];
        let grouped = group_categories_with_limit(&cats, 3);
        assert_eq!(grouped.len(), 3);
        assert_eq!(grouped[2].0, "Other");
        assert_eq!(grouped[2].2, 120);
        let sum: i32 = grouped.iter().map(|(_, _, m)| *m).sum();
        assert_eq!(sum, 300);
    }

    #[test]
    fn test_heatmap_intensity_scaling_goal_zero_and_above_goal() {
        let today = NaiveDate::from_ymd_opt(2026, 11, 16).unwrap();
        let s1 = SessionItem {
            id: "s1".to_string(),
            duration: 120,
            date_str: "2026-11-16".to_string(),
            completed_at: 100,
            project_id: None,
        };
        let s2 = SessionItem {
            id: "s2".to_string(),
            duration: 240,
            date_str: "2026-11-15".to_string(),
            completed_at: 90,
            project_id: None,
        };
        // Goal = 0 -> falls back to max cell (240m): 120m = 0.5, 240m = 1.0
        let rep_zero = build_report_view(
            ReportCacheKey {
                data_revision: 1,
                period: ReportPeriod::Weekly,
                offset: 0,
                today,
                daily_goal_bits: 0.0_f32.to_bits(),
            },
            &[s1.clone(), s2.clone()],
            &[],
        );
        assert!((rep_zero.heatmap_rows[15][0].intensity - 0.5).abs() < 0.01);
        assert!((rep_zero.heatmap_rows[14][6].intensity - 1.0).abs() < 0.01);

        // Goal = 1h (60m), both days above goal -> max cell (240m) scales them distinctly
        let rep_above = build_report_view(
            ReportCacheKey {
                data_revision: 1,
                period: ReportPeriod::Weekly,
                offset: 0,
                today,
                daily_goal_bits: 1.0_f32.to_bits(),
            },
            &[s1, s2],
            &[],
        );
        assert!(rep_above.heatmap_rows[14][6].intensity > rep_above.heatmap_rows[15][0].intensity);
    }

    #[test]
    fn test_largest_remainder_percentages_sum_to_100() {
        for dist in [
            vec![1, 1, 1],
            vec![33, 33, 34],
            vec![10, 20, 30, 41],
            vec![50, 25, 13, 12],
            vec![7, 3, 2, 1],
        ] {
            let pcts = largest_remainder_percentages(&dist);
            assert_eq!(pcts.iter().sum::<i32>(), 100, "failed for {:?}", dist);
        }
        assert_eq!(largest_remainder_percentages(&[0, 0]), vec![0, 0]);
        assert_eq!(format_count_commas(10_727), "10,727");
        assert_eq!(format_hours_compact(100 * 60), "100h");
    }

    #[test]
    fn test_classify_task_schedule() {
        // 2026-11-16 is a Monday -> num_days_from_sunday() == 1
        let today = NaiveDate::from_ymd_opt(2026, 11, 16).unwrap();

        for st in ["today", "none", "daily", "TODAY", ""] {
            let mut t = mk_task("1", "t", false, false);
            t.schedule_type = st.to_string();
            assert_eq!(
                classify_task_schedule(&t, today),
                (true, false),
                "expected Today for schedule_type={st:?}"
            );
        }

        let mut planned = mk_task("2", "p", false, false);
        planned.schedule_type = "planned".to_string();
        assert_eq!(classify_task_schedule(&planned, today), (false, true));

        let mut date_today = mk_task("3", "dt", false, false);
        date_today.schedule_type = "date".to_string();
        date_today.scheduled_date = Some("2026-11-16".to_string());
        assert_eq!(classify_task_schedule(&date_today, today), (true, false));

        let mut date_past = mk_task("4", "dp", false, false);
        date_past.schedule_type = "date".to_string();
        date_past.scheduled_date = Some("2026-11-15".to_string());
        assert_eq!(classify_task_schedule(&date_past, today), (true, false));

        let mut date_future = mk_task("5", "df", false, false);
        date_future.schedule_type = "date".to_string();
        date_future.scheduled_date = Some("2026-11-17".to_string());
        assert_eq!(classify_task_schedule(&date_future, today), (false, true));

        let mut weekly_match = mk_task("6", "wm", false, false);
        weekly_match.schedule_type = "weekly".to_string();
        weekly_match.weekly_days_csv = Some("1,3,5".to_string());
        assert_eq!(classify_task_schedule(&weekly_match, today), (true, false));

        let mut weekly_other = mk_task("7", "wo", false, false);
        weekly_other.schedule_type = "weekly".to_string();
        weekly_other.weekly_days_csv = Some("0,2".to_string());
        assert_eq!(classify_task_schedule(&weekly_other, today), (false, true));

        let mut weekly_empty = mk_task("8", "we", false, false);
        weekly_empty.schedule_type = "weekly".to_string();
        weekly_empty.weekly_days_csv = Some("".to_string());
        assert_eq!(classify_task_schedule(&weekly_empty, today), (true, false));
    }

    #[test]
    fn test_upcoming_tooltip_for_future_bars_and_cells() {
        let mon = NaiveDate::from_ymd_opt(2026, 11, 16).unwrap();
        let rep = build_report_view(
            ReportCacheKey {
                data_revision: 1,
                period: ReportPeriod::Weekly,
                offset: 0,
                today: mon,
                daily_goal_bits: 4.0_f32.to_bits(),
            },
            &[],
            &[],
        );
        // Sunday Nov 22 is future relative to Monday Nov 16
        assert!(rep.slots[6].tooltip_text.ends_with("Upcoming"));
        assert!(rep.heatmap_rows[15][6].tooltip_text.ends_with("Upcoming"));
    }

    #[test]
    fn test_daily_chart_title_offset_zero_vs_past() {
        let mon = NaiveDate::from_ymd_opt(2026, 11, 16).unwrap();
        assert_eq!(daily_chart_title(0, mon), "Today's focus");
        assert_eq!(daily_chart_title(-1, mon), "Focus on Mon, Nov 16");
    }

    #[test]
    fn test_compute_chart_card_height_invariants() {
        for avail in [160.0_f32, 208.0, 256.0, 400.0] {
            let overhead = 110.0_f32;
            let (card_h, bar_h) = compute_chart_card_height(avail, overhead, 64.0, 200.0);
            assert!(bar_h >= 0.0);
            assert!(bar_h + overhead <= card_h + 0.01);
        }
    }

    #[test]
    fn test_ensure_contrast_hex_ratio() {
        let dark_bg = (28_u8, 26_u8, 24_u8);
        let adjusted_dark = ensure_contrast_hex("#2E331F", dark_bg, 3.0, true);
        let rgb_d = parse_hex_rgb(&adjusted_dark);
        assert!(contrast_ratio_rgb(rgb_d, dark_bg) >= 3.0);

        let light_bg = (245_u8, 242_u8, 236_u8);
        let adjusted_light = ensure_contrast_hex("#E5E0D5", light_bg, 3.0, false);
        let rgb_l = parse_hex_rgb(&adjusted_light);
        assert!(contrast_ratio_rgb(rgb_l, light_bg) >= 3.0);
    }

    #[test]
    fn test_signed_delta_prev_period_summary() {
        assert_eq!(
            format_signed_delta(80, "vs last week"),
            "+1h 20m vs last week"
        );
        assert_eq!(
            format_signed_delta(-193, "vs last week"),
            "\u{2212}3h 13m vs last week"
        );
        assert_eq!(format_signed_delta(0, "vs last week"), "Same as last week");
    }

    #[test]
    fn test_recent_sessions_sorted_by_date_then_completed_at_desc() {
        let sun = NaiveDate::from_ymd_opt(2026, 7, 26).unwrap();
        let s_mon_high_ts = SessionItem {
            id: "s1".to_string(),
            duration: 25,
            date_str: "2026-07-20".to_string(),
            completed_at: 9_999_999_999_999,
            project_id: None,
        };
        let s_sun_early = SessionItem {
            id: "s2".to_string(),
            duration: 50,
            date_str: "2026-07-26".to_string(),
            completed_at: 100,
            project_id: None,
        };
        let s_sun_late = SessionItem {
            id: "s3".to_string(),
            duration: 45,
            date_str: "2026-07-26".to_string(),
            completed_at: 200,
            project_id: None,
        };
        let rep = build_report_view(
            ReportCacheKey {
                data_revision: 1,
                period: ReportPeriod::Weekly,
                offset: 0,
                today: sun,
                daily_goal_bits: 4.0_f32.to_bits(),
            },
            &[s_mon_high_ts, s_sun_early, s_sun_late],
            &[],
        );
        assert_eq!(rep.recent_sessions.len(), 3);
        assert_eq!(rep.recent_sessions[0].2, 45);
        assert_eq!(rep.recent_sessions[1].2, 50);
        assert_eq!(rep.recent_sessions[2].2, 25);
        assert!(rep.recent_sessions[0].3.starts_with("Sun, Jul 26"));
        assert_eq!(rep.date_range_label, "Jul 20 – Jul 26, 2026");
    }

    #[test]
    fn test_pace_matched_prev_period_summary_and_zero_prev_with_history() {
        // Today is Tue Nov 17, 2026 (2 elapsed days in current week: Mon Nov 16, Tue Nov 17).
        // Last week has 60m on Mon Nov 9 and 300m on Fri Nov 13.
        let tue = NaiveDate::from_ymd_opt(2026, 11, 17).unwrap();
        let s_cur = SessionItem {
            id: "c1".to_string(),
            duration: 90,
            date_str: "2026-11-16".to_string(),
            completed_at: 100,
            project_id: None,
        };
        let s_prev_mon = SessionItem {
            id: "p1".to_string(),
            duration: 60,
            date_str: "2026-11-09".to_string(),
            completed_at: 100,
            project_id: None,
        };
        let s_prev_fri = SessionItem {
            id: "p2".to_string(),
            duration: 300,
            date_str: "2026-11-13".to_string(),
            completed_at: 100,
            project_id: None,
        };
        // offset == 0: pace-matched to Mon-Tue of last week (60m), so 90 - 60 = +30m
        let rep_cur = build_report_view(
            ReportCacheKey {
                data_revision: 1,
                period: ReportPeriod::Weekly,
                offset: 0,
                today: tue,
                daily_goal_bits: 4.0_f32.to_bits(),
            },
            &[s_cur.clone(), s_prev_mon, s_prev_fri],
            &[],
        );
        assert_eq!(
            rep_cur.prev_period_summary.as_deref(),
            Some("+30m vs last week")
        );

        // If prev week had 0m, but user has earlier history (Oct 1), still show +1h 30m vs last week
        let s_old = SessionItem {
            id: "old".to_string(),
            duration: 45,
            date_str: "2026-10-01".to_string(),
            completed_at: 50,
            project_id: None,
        };
        let rep_zero_prev = build_report_view(
            ReportCacheKey {
                data_revision: 1,
                period: ReportPeriod::Weekly,
                offset: 0,
                today: tue,
                daily_goal_bits: 4.0_f32.to_bits(),
            },
            &[s_cur, s_old],
            &[],
        );
        assert_eq!(
            rep_zero_prev.prev_period_summary.as_deref(),
            Some("+1h 30m vs last week")
        );
    }

    #[test]
    fn test_drill_down_targets_and_monthly_avg_tooltip() {
        let wed = NaiveDate::from_ymd_opt(2026, 11, 18).unwrap();
        let s_nov1 = SessionItem {
            id: "m1".to_string(),
            duration: 70,
            date_str: "2026-11-01".to_string(),
            completed_at: 100,
            project_id: None,
        };
        let weekly = build_report_view(
            ReportCacheKey {
                data_revision: 1,
                period: ReportPeriod::Weekly,
                offset: 0,
                today: wed,
                daily_goal_bits: 4.0_f32.to_bits(),
            },
            &[],
            &[],
        );
        // Monday Nov 16 -> Daily offset -2; Sunday Nov 22 (future) -> None
        assert_eq!(
            weekly.slots[0].drill_down_target,
            Some((ReportPeriod::Daily, -2))
        );
        assert_eq!(weekly.slots[6].drill_down_target, None);

        let monthly = build_report_view(
            ReportCacheKey {
                data_revision: 1,
                period: ReportPeriod::Monthly,
                offset: 0,
                today: wed,
                daily_goal_bits: 4.0_f32.to_bits(),
            },
            &[s_nov1],
            &[],
        );
        // Nov 1-7 has 70m across 7 days -> 10m/d avg
        assert!(monthly.slots[0].tooltip_text.contains("/d avg)"));
        assert!(matches!(
            monthly.slots[0].drill_down_target,
            Some((ReportPeriod::Weekly, _))
        ));

        let all = build_report_view(
            ReportCacheKey {
                data_revision: 1,
                period: ReportPeriod::All,
                offset: 0,
                today: wed,
                daily_goal_bits: 4.0_f32.to_bits(),
            },
            &[],
            &[],
        );
        assert_eq!(
            all.slots[0].drill_down_target,
            Some((ReportPeriod::Monthly, -5))
        );
        assert_eq!(
            all.slots[5].drill_down_target,
            Some((ReportPeriod::Monthly, 0))
        );
    }

    #[test]
    fn test_soundscape_options_match_bundled_audio() {
        let ids: Vec<&str> = SOUNDSCAPE_OPTIONS.iter().map(|(id, _)| *id).collect();
        for expected in ["none", "rain", "forest", "waves", "cafe", "clock"] {
            assert!(ids.contains(&expected), "missing soundscape {}", expected);
        }
        assert!(!ids.contains(&"white_noise"));
    }

    #[test]
    fn test_daily_goal_best_streak_and_zero_history_labels() {
        let today = NaiveDate::from_ymd_opt(2026, 11, 28).unwrap();
        let history = [
            SessionItem {
                id: "h1".to_string(),
                duration: 60,
                date_str: "2026-11-10".to_string(),
                completed_at: 1_794_300_000_000,
                project_id: None,
            },
            SessionItem {
                id: "h2".to_string(),
                duration: 60,
                date_str: "2026-11-11".to_string(),
                completed_at: 1_794_386_400_000,
                project_id: None,
            },
            SessionItem {
                id: "h3".to_string(),
                duration: 60,
                date_str: "2026-11-12".to_string(),
                completed_at: 1_794_472_800_000,
                project_id: None,
            },
        ];
        let rep = build_report_view(
            ReportCacheKey {
                data_revision: 1,
                period: ReportPeriod::Daily,
                offset: 0,
                today,
                daily_goal_bits: 4.0_f32.to_bits(),
            },
            &history,
            &[],
        );
        assert_eq!(rep.period_summary_subtitle, "0m of 4h goal");
        assert_eq!(rep.prev_period_summary.as_deref(), Some("0m yesterday"));
        assert_eq!(rep.daily_goal_pct_text, "0%");
        assert_eq!(rep.daily_goal_sub_text, "4h target");
        assert_eq!(rep.best_streak_text, "Best 3d");
        assert_eq!(rep.chart_max_mins, 60);
    }
}
