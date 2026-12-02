use crate::data::models::{
    now_ms, DesktopSettings, ProjectItem, SessionItem, SyncBaseline, SyncChoice, SyncDiffItemView,
    SyncPacket, SyncSection, SyncSideSummary, TaskItem,
};
use std::collections::{BTreeSet, HashMap, HashSet};

#[derive(Debug, Clone, PartialEq)]
pub struct MergeResult {
    pub merged_tasks: Vec<TaskItem>,
    pub merged_projects: Vec<ProjectItem>,
    pub merged_sessions: Vec<SessionItem>,
    pub merged_settings: DesktopSettings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingDiffField {
    WorkDuration,
    ShortBreakDuration,
    LongBreakDuration,
    LongBreakInterval,
    DailyGoalHours,
    AutoStartBreaks,
    AutoStartPomodoros,
    StrictMode,
    Soundscape,
    SoundVolume,
}

impl SettingDiffField {
    const ALL: [SettingDiffField; 10] = [
        SettingDiffField::WorkDuration,
        SettingDiffField::ShortBreakDuration,
        SettingDiffField::LongBreakDuration,
        SettingDiffField::LongBreakInterval,
        SettingDiffField::DailyGoalHours,
        SettingDiffField::AutoStartBreaks,
        SettingDiffField::AutoStartPomodoros,
        SettingDiffField::StrictMode,
        SettingDiffField::Soundscape,
        SettingDiffField::SoundVolume,
    ];

    fn key(self) -> &'static str {
        match self {
            SettingDiffField::WorkDuration => "setting:workDuration",
            SettingDiffField::ShortBreakDuration => "setting:shortBreakDuration",
            SettingDiffField::LongBreakDuration => "setting:longBreakDuration",
            SettingDiffField::LongBreakInterval => "setting:longBreakInterval",
            SettingDiffField::DailyGoalHours => "setting:dailyGoalHours",
            SettingDiffField::AutoStartBreaks => "setting:autoStartBreaks",
            SettingDiffField::AutoStartPomodoros => "setting:autoStartPomodoros",
            SettingDiffField::StrictMode => "setting:strictMode",
            SettingDiffField::Soundscape => "setting:soundscape",
            SettingDiffField::SoundVolume => "setting:soundVolume",
        }
    }

    fn title(self) -> &'static str {
        match self {
            SettingDiffField::WorkDuration => "Focus duration",
            SettingDiffField::ShortBreakDuration => "Short break",
            SettingDiffField::LongBreakDuration => "Long break",
            SettingDiffField::LongBreakInterval => "Long break after",
            SettingDiffField::DailyGoalHours => "Daily goal",
            SettingDiffField::AutoStartBreaks => "Auto-start breaks",
            SettingDiffField::AutoStartPomodoros => "Auto-start pomodoros",
            SettingDiffField::StrictMode => "Strict mode",
            SettingDiffField::Soundscape => "Soundscape",
            SettingDiffField::SoundVolume => "Sound volume",
        }
    }

    fn format_value(self, s: &DesktopSettings) -> String {
        match self {
            SettingDiffField::WorkDuration => format!("{}m", s.work_duration),
            SettingDiffField::ShortBreakDuration => format!("{}m", s.short_break_duration),
            SettingDiffField::LongBreakDuration => format!("{}m", s.long_break_duration),
            SettingDiffField::LongBreakInterval => format!("{} sessions", s.long_break_interval),
            SettingDiffField::DailyGoalHours => format!("{:.1}h", s.daily_goal_hours),
            SettingDiffField::AutoStartBreaks => {
                if s.auto_start_breaks { "On" } else { "Off" }.to_string()
            }
            SettingDiffField::AutoStartPomodoros => {
                if s.auto_start_pomodoros { "On" } else { "Off" }.to_string()
            }
            SettingDiffField::StrictMode => if s.strict_mode { "On" } else { "Off" }.to_string(),
            SettingDiffField::Soundscape => {
                let trimmed = s.soundscape.trim();
                let mut chars = trimmed.chars();
                match chars.next() {
                    Some(c) => format!("{}{}", c.to_uppercase(), chars.as_str().to_lowercase()),
                    None => "None".to_string(),
                }
            }
            SettingDiffField::SoundVolume => {
                format!("{}%", (s.sound_volume * 100.0).round() as i32)
            }
        }
    }

    fn values_equal(self, a: &DesktopSettings, b: &DesktopSettings) -> bool {
        match self {
            SettingDiffField::WorkDuration => a.work_duration == b.work_duration,
            SettingDiffField::ShortBreakDuration => {
                a.short_break_duration == b.short_break_duration
            }
            SettingDiffField::LongBreakDuration => a.long_break_duration == b.long_break_duration,
            SettingDiffField::LongBreakInterval => a.long_break_interval == b.long_break_interval,
            SettingDiffField::DailyGoalHours => {
                (a.daily_goal_hours - b.daily_goal_hours).abs() < 0.05
            }
            SettingDiffField::AutoStartBreaks => a.auto_start_breaks == b.auto_start_breaks,
            SettingDiffField::AutoStartPomodoros => {
                a.auto_start_pomodoros == b.auto_start_pomodoros
            }
            SettingDiffField::StrictMode => a.strict_mode == b.strict_mode,
            SettingDiffField::Soundscape => a.soundscape.eq_ignore_ascii_case(&b.soundscape),
            SettingDiffField::SoundVolume => {
                ((a.sound_volume * 100.0).round() - (b.sound_volume * 100.0).round()).abs() <= 1.0
            }
        }
    }

    fn apply_from(self, target: &mut DesktopSettings, source: &DesktopSettings) {
        match self {
            SettingDiffField::WorkDuration => target.work_duration = source.work_duration,
            SettingDiffField::ShortBreakDuration => {
                target.short_break_duration = source.short_break_duration
            }
            SettingDiffField::LongBreakDuration => {
                target.long_break_duration = source.long_break_duration
            }
            SettingDiffField::LongBreakInterval => {
                target.long_break_interval = source.long_break_interval
            }
            SettingDiffField::DailyGoalHours => target.daily_goal_hours = source.daily_goal_hours,
            SettingDiffField::AutoStartBreaks => {
                target.auto_start_breaks = source.auto_start_breaks
            }
            SettingDiffField::AutoStartPomodoros => {
                target.auto_start_pomodoros = source.auto_start_pomodoros
            }
            SettingDiffField::StrictMode => target.strict_mode = source.strict_mode,
            SettingDiffField::Soundscape => target.soundscape = source.soundscape.clone(),
            SettingDiffField::SoundVolume => target.sound_volume = source.sound_volume,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
#[allow(clippy::large_enum_variant)]
pub enum SyncDiffPayload {
    Task {
        id: String,
        desktop: Option<TaskItem>,
        android: Option<TaskItem>,
    },
    Project {
        id: String,
        desktop: Option<ProjectItem>,
        android: Option<ProjectItem>,
    },
    Session {
        id: String,
        desktop: Option<SessionItem>,
        android: Option<SessionItem>,
    },
    Setting {
        field: SettingDiffField,
        desktop_settings: DesktopSettings,
        android_settings: DesktopSettings,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct SyncDiffItemPlan {
    pub view: SyncDiffItemView,
    pub payload: SyncDiffPayload,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SyncPlan {
    pub base_tasks: Vec<TaskItem>,
    pub base_projects: Vec<ProjectItem>,
    pub base_sessions: Vec<SessionItem>,
    pub base_settings: DesktopSettings,
    pub auto_add_count: usize,
    pub diffs: Vec<SyncDiffItemPlan>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EntryDisposition {
    BothInactive,
    BothActive,
    AutoKeepDesktop,
    AutoKeepAndroid,
    ConflictOrDeletion,
}

pub struct SyncMergeEngine;

impl SyncMergeEngine {
    pub fn merge(
        local_tasks: &[TaskItem],
        local_projects: &[ProjectItem],
        local_sessions: &[SessionItem],
        local_settings: &DesktopSettings,
        incoming: SyncPacket,
    ) -> MergeResult {
        // 1. Merge Tasks (Last-Write-Wins on updatedAt)
        let mut task_map: HashMap<String, TaskItem> = local_tasks
            .iter()
            .cloned()
            .map(|t| (t.id.clone(), t))
            .collect();

        for remote in incoming.tasks {
            match task_map.get(&remote.id) {
                Some(local) if remote.updated_at <= local.updated_at => {
                    // Local is newer or equal; keep local
                }
                _ => {
                    task_map.insert(remote.id.clone(), remote);
                }
            }
        }
        let merged_tasks: Vec<TaskItem> = task_map.into_values().collect();

        // 2. Merge Projects (Last-Write-Wins on updatedAt)
        let mut project_map: HashMap<String, ProjectItem> = local_projects
            .iter()
            .cloned()
            .map(|p| (p.id.clone(), p))
            .collect();

        for remote in incoming.projects {
            match project_map.get(&remote.id) {
                Some(local) if remote.updated_at <= local.updated_at => {}
                _ => {
                    project_map.insert(remote.id.clone(), remote);
                }
            }
        }
        let merged_projects: Vec<ProjectItem> = project_map.into_values().collect();

        // 3. Merge Sessions (Set Union by id, sorted by completed_at)
        let mut session_map: HashMap<String, SessionItem> = local_sessions
            .iter()
            .cloned()
            .map(|s| (s.id.clone(), s))
            .collect();

        for remote in incoming.sessions {
            session_map.entry(remote.id.clone()).or_insert(remote);
        }
        let mut merged_sessions: Vec<SessionItem> = session_map.into_values().collect();
        merged_sessions.sort_by_key(|s| s.completed_at);

        // 4. Merge Settings (Newer updatedAt wins)
        let merged_settings = match incoming.settings {
            Some(mut remote_settings) if remote_settings.updated_at > local_settings.updated_at => {
                remote_settings.is_dark_theme = local_settings.is_dark_theme;
                remote_settings.always_on_top = local_settings.always_on_top;
                remote_settings
            }
            _ => local_settings.clone(),
        };

        MergeResult {
            merged_tasks,
            merged_projects,
            merged_sessions,
            merged_settings,
        }
    }

    fn classify_entry(
        has_baseline: bool,
        in_base: bool,
        d_exists: bool,
        d_deleted: bool,
        a_exists: bool,
        a_deleted: bool,
    ) -> EntryDisposition {
        let d_active = d_exists && !d_deleted;
        let a_active = a_exists && !a_deleted;
        if !d_active && !a_active {
            return EntryDisposition::BothInactive;
        }
        if d_active && a_active {
            return EntryDisposition::BothActive;
        }
        if has_baseline && !in_base && !d_deleted && !a_deleted {
            if d_active {
                EntryDisposition::AutoKeepDesktop
            } else {
                EntryDisposition::AutoKeepAndroid
            }
        } else {
            EntryDisposition::ConflictOrDeletion
        }
    }

    fn norm_opt_str(s: &Option<String>) -> Option<&str> {
        s.as_deref()
            .map(str::trim)
            .filter(|t| !t.is_empty() && *t != "null")
    }

    fn norm_project_ref<'a>(
        proj: &'a Option<String>,
        active_proj_ids: &HashSet<&str>,
    ) -> Option<&'a str> {
        match Self::norm_opt_str(proj) {
            None => None,
            Some("proj-1") if !active_proj_ids.contains("proj-1") => None,
            Some(id) => Some(id),
        }
    }

    fn norm_priority(raw: &str) -> String {
        match raw.trim().to_lowercase().as_str() {
            "p1" | "high" => "high".to_string(),
            "p2" | "medium" | "med" => "medium".to_string(),
            "p3" | "low" => "low".to_string(),
            "" | "none" | "normal" => "normal".to_string(),
            other => other.to_string(),
        }
    }

    fn tasks_semantically_equal(
        a: &TaskItem,
        b: &TaskItem,
        active_proj_ids: &HashSet<&str>,
    ) -> bool {
        a.title.trim() == b.title.trim()
            && Self::norm_project_ref(&a.project_id, active_proj_ids)
                == Self::norm_project_ref(&b.project_id, active_proj_ids)
            && a.completed == b.completed
            && a.estimated_pomos == b.estimated_pomos
            && a.completed_pomos == b.completed_pomos
            && Self::norm_priority(&a.priority) == Self::norm_priority(&b.priority)
            && a.schedule_type
                .trim()
                .eq_ignore_ascii_case(b.schedule_type.trim())
            && Self::norm_opt_str(&a.scheduled_date) == Self::norm_opt_str(&b.scheduled_date)
            && Self::norm_opt_str(&a.weekly_days_csv) == Self::norm_opt_str(&b.weekly_days_csv)
            && a.get_subtasks() == b.get_subtasks()
            && a.duration_minutes == b.duration_minutes
            && a.is_deleted == b.is_deleted
    }

    fn projects_semantically_equal(a: &ProjectItem, b: &ProjectItem) -> bool {
        a.name.trim() == b.name.trim()
            && a.color.trim().eq_ignore_ascii_case(b.color.trim())
            && a.icon.trim() == b.icon.trim()
            && a.pomodoros == b.pomodoros
            && a.is_deleted == b.is_deleted
    }

    fn sessions_semantically_equal(
        a: &SessionItem,
        b: &SessionItem,
        active_proj_ids: &HashSet<&str>,
    ) -> bool {
        a.duration == b.duration
            && a.date_str.trim() == b.date_str.trim()
            && Self::norm_project_ref(&a.project_id, active_proj_ids)
                == Self::norm_project_ref(&b.project_id, active_proj_ids)
    }

    fn format_task_detail(t: &TaskItem) -> String {
        let mut parts = Vec::new();
        parts.push(if t.completed { "Done" } else { "Active" }.to_string());
        if let Some(m) = t.duration_minutes {
            parts.push(format!("{}m", m));
        }
        parts.push(format!("{}/{} pomos", t.completed_pomos, t.estimated_pomos));
        let prio = Self::norm_priority(&t.priority);
        if prio == "high" {
            parts.push("High".to_string());
        }
        parts.join(" · ")
    }

    fn absent_side_summary(
        device_label: &str,
        other_title: &str,
        explicit_deleted: bool,
        was_in_base: bool,
    ) -> SyncSideSummary {
        if explicit_deleted || was_in_base {
            SyncSideSummary {
                exists: false,
                is_deleted: true,
                label: format!("Deleted ({})", other_title),
                detail: format!("Removed on {}", device_label),
            }
        } else {
            SyncSideSummary {
                exists: false,
                is_deleted: false,
                label: format!("Not on {}", device_label),
                detail: "Keep absent".to_string(),
            }
        }
    }

    pub fn compute_sync_plan(
        baseline: &SyncBaseline,
        desktop_tasks: &[TaskItem],
        desktop_projects: &[ProjectItem],
        desktop_sessions: &[SessionItem],
        desktop_settings: &DesktopSettings,
        incoming: SyncPacket,
        incoming_has_daily_goal: bool,
    ) -> SyncPlan {
        let has_baseline = baseline.has_baseline;
        let mut base_tasks = Vec::new();
        let mut base_projects = Vec::new();
        let mut base_sessions = Vec::new();
        let mut diffs = Vec::new();
        let mut auto_add_count = 0usize;

        let active_proj_ids: HashSet<&str> = desktop_projects
            .iter()
            .filter(|p| !p.is_deleted)
            .map(|p| p.id.as_str())
            .chain(
                incoming
                    .projects
                    .iter()
                    .filter(|p| !p.is_deleted)
                    .map(|p| p.id.as_str()),
            )
            .chain(
                baseline
                    .projects
                    .iter()
                    .filter(|p| !p.is_deleted)
                    .map(|p| p.id.as_str()),
            )
            .collect();

        // ── 1. Tasks ──
        let b_tasks: HashMap<&str, &TaskItem> =
            baseline.tasks.iter().map(|t| (t.id.as_str(), t)).collect();
        let d_tasks: HashMap<&str, &TaskItem> =
            desktop_tasks.iter().map(|t| (t.id.as_str(), t)).collect();
        let a_tasks: HashMap<&str, &TaskItem> =
            incoming.tasks.iter().map(|t| (t.id.as_str(), t)).collect();

        let task_ids: BTreeSet<&str> = b_tasks
            .keys()
            .chain(d_tasks.keys())
            .chain(a_tasks.keys())
            .copied()
            .collect();

        for id in task_ids {
            let b = b_tasks.get(id).copied();
            let d = d_tasks.get(id).copied();
            let a = a_tasks.get(id).copied();
            let in_base = b.is_some_and(|t| !t.is_deleted);
            let d_del = d.is_some_and(|t| t.is_deleted);
            let a_del = a.is_some_and(|t| t.is_deleted);

            match Self::classify_entry(
                has_baseline,
                in_base,
                d.is_some(),
                d_del,
                a.is_some(),
                a_del,
            ) {
                EntryDisposition::BothInactive => {
                    if let Some(tomb) = match (d, a) {
                        (Some(dt), Some(at)) => Some(if dt.updated_at >= at.updated_at {
                            dt
                        } else {
                            at
                        }),
                        (Some(dt), None) => Some(dt),
                        (None, Some(at)) => Some(at),
                        (None, None) => None,
                    } {
                        base_tasks.push((*tomb).clone());
                    }
                }
                EntryDisposition::AutoKeepDesktop => {
                    if let Some(dt) = d {
                        base_tasks.push((*dt).clone());
                        auto_add_count += 1;
                    }
                }
                EntryDisposition::AutoKeepAndroid => {
                    if let Some(at) = a {
                        base_tasks.push((*at).clone());
                        auto_add_count += 1;
                    }
                }
                EntryDisposition::BothActive => {
                    let dt = d.expect("desktop task present");
                    let at = a.expect("android task present");
                    if Self::tasks_semantically_equal(dt, at, &active_proj_ids) {
                        base_tasks.push((*dt).clone());
                    } else {
                        diffs.push(SyncDiffItemPlan {
                            view: SyncDiffItemView {
                                key: format!("task:{}", id),
                                section: SyncSection::Tasks,
                                title: dt.title.clone(),
                                desktop: SyncSideSummary {
                                    exists: true,
                                    is_deleted: false,
                                    label: dt.title.clone(),
                                    detail: Self::format_task_detail(dt),
                                },
                                android: SyncSideSummary {
                                    exists: true,
                                    is_deleted: false,
                                    label: at.title.clone(),
                                    detail: Self::format_task_detail(at),
                                },
                            },
                            payload: SyncDiffPayload::Task {
                                id: id.to_string(),
                                desktop: Some(dt.clone()),
                                android: Some(at.clone()),
                            },
                        });
                    }
                }
                EntryDisposition::ConflictOrDeletion => {
                    let display_title = d
                        .filter(|t| !t.is_deleted)
                        .or_else(|| a.filter(|t| !t.is_deleted))
                        .or(b)
                        .map(|t| t.title.clone())
                        .unwrap_or_else(|| id.to_string());
                    let desktop_summary = match d {
                        Some(dt) if !dt.is_deleted => SyncSideSummary {
                            exists: true,
                            is_deleted: false,
                            label: dt.title.clone(),
                            detail: Self::format_task_detail(dt),
                        },
                        _ => Self::absent_side_summary("Desktop", &display_title, d_del, in_base),
                    };
                    let android_summary = match a {
                        Some(at) if !at.is_deleted => SyncSideSummary {
                            exists: true,
                            is_deleted: false,
                            label: at.title.clone(),
                            detail: Self::format_task_detail(at),
                        },
                        _ => Self::absent_side_summary("Android", &display_title, a_del, in_base),
                    };
                    diffs.push(SyncDiffItemPlan {
                        view: SyncDiffItemView {
                            key: format!("task:{}", id),
                            section: SyncSection::Tasks,
                            title: display_title,
                            desktop: desktop_summary,
                            android: android_summary,
                        },
                        payload: SyncDiffPayload::Task {
                            id: id.to_string(),
                            desktop: d.cloned(),
                            android: a.cloned(),
                        },
                    });
                }
            }
        }

        // ── 2. Projects ──
        let b_projects: HashMap<&str, &ProjectItem> = baseline
            .projects
            .iter()
            .map(|p| (p.id.as_str(), p))
            .collect();
        let d_projects: HashMap<&str, &ProjectItem> = desktop_projects
            .iter()
            .map(|p| (p.id.as_str(), p))
            .collect();
        let a_projects: HashMap<&str, &ProjectItem> = incoming
            .projects
            .iter()
            .map(|p| (p.id.as_str(), p))
            .collect();

        let project_ids: BTreeSet<&str> = b_projects
            .keys()
            .chain(d_projects.keys())
            .chain(a_projects.keys())
            .copied()
            .collect();

        for id in project_ids {
            let b = b_projects.get(id).copied();
            let d = d_projects.get(id).copied();
            let a = a_projects.get(id).copied();
            let in_base = b.is_some_and(|p| !p.is_deleted);
            let d_del = d.is_some_and(|p| p.is_deleted);
            let a_del = a.is_some_and(|p| p.is_deleted);

            match Self::classify_entry(
                has_baseline,
                in_base,
                d.is_some(),
                d_del,
                a.is_some(),
                a_del,
            ) {
                EntryDisposition::BothInactive => {
                    if let Some(tomb) = match (d, a) {
                        (Some(dp), Some(ap)) => Some(if dp.updated_at >= ap.updated_at {
                            dp
                        } else {
                            ap
                        }),
                        (Some(dp), None) => Some(dp),
                        (None, Some(ap)) => Some(ap),
                        (None, None) => None,
                    } {
                        base_projects.push((*tomb).clone());
                    }
                }
                EntryDisposition::AutoKeepDesktop => {
                    if let Some(dp) = d {
                        base_projects.push((*dp).clone());
                        auto_add_count += 1;
                    }
                }
                EntryDisposition::AutoKeepAndroid => {
                    if let Some(ap) = a {
                        base_projects.push((*ap).clone());
                        auto_add_count += 1;
                    }
                }
                EntryDisposition::BothActive => {
                    let dp = d.expect("desktop project present");
                    let ap = a.expect("android project present");
                    if Self::projects_semantically_equal(dp, ap) {
                        base_projects.push((*dp).clone());
                    } else {
                        diffs.push(SyncDiffItemPlan {
                            view: SyncDiffItemView {
                                key: format!("project:{}", id),
                                section: SyncSection::Projects,
                                title: dp.name.clone(),
                                desktop: SyncSideSummary {
                                    exists: true,
                                    is_deleted: false,
                                    label: dp.name.clone(),
                                    detail: format!("{} · {} pomos", dp.color, dp.pomodoros),
                                },
                                android: SyncSideSummary {
                                    exists: true,
                                    is_deleted: false,
                                    label: ap.name.clone(),
                                    detail: format!("{} · {} pomos", ap.color, ap.pomodoros),
                                },
                            },
                            payload: SyncDiffPayload::Project {
                                id: id.to_string(),
                                desktop: Some(dp.clone()),
                                android: Some(ap.clone()),
                            },
                        });
                    }
                }
                EntryDisposition::ConflictOrDeletion => {
                    let display_name = d
                        .filter(|p| !p.is_deleted)
                        .or_else(|| a.filter(|p| !p.is_deleted))
                        .or(b)
                        .map(|p| p.name.clone())
                        .unwrap_or_else(|| id.to_string());
                    let desktop_summary = match d {
                        Some(dp) if !dp.is_deleted => SyncSideSummary {
                            exists: true,
                            is_deleted: false,
                            label: dp.name.clone(),
                            detail: format!("{} · {} pomos", dp.color, dp.pomodoros),
                        },
                        _ => Self::absent_side_summary("Desktop", &display_name, d_del, in_base),
                    };
                    let android_summary = match a {
                        Some(ap) if !ap.is_deleted => SyncSideSummary {
                            exists: true,
                            is_deleted: false,
                            label: ap.name.clone(),
                            detail: format!("{} · {} pomos", ap.color, ap.pomodoros),
                        },
                        _ => Self::absent_side_summary("Android", &display_name, a_del, in_base),
                    };
                    diffs.push(SyncDiffItemPlan {
                        view: SyncDiffItemView {
                            key: format!("project:{}", id),
                            section: SyncSection::Projects,
                            title: display_name,
                            desktop: desktop_summary,
                            android: android_summary,
                        },
                        payload: SyncDiffPayload::Project {
                            id: id.to_string(),
                            desktop: d.cloned(),
                            android: a.cloned(),
                        },
                    });
                }
            }
        }

        // ── 3. Sessions ──
        let b_sessions: HashMap<&str, &SessionItem> = baseline
            .sessions
            .iter()
            .map(|s| (s.id.as_str(), s))
            .collect();
        let d_sessions: HashMap<&str, &SessionItem> = desktop_sessions
            .iter()
            .map(|s| (s.id.as_str(), s))
            .collect();
        let a_sessions: HashMap<&str, &SessionItem> = incoming
            .sessions
            .iter()
            .map(|s| (s.id.as_str(), s))
            .collect();

        let proj_name_map: HashMap<&str, &str> = desktop_projects
            .iter()
            .chain(incoming.projects.iter())
            .filter(|p| !p.is_deleted)
            .map(|p| (p.id.as_str(), p.name.as_str()))
            .collect();

        let session_ids: BTreeSet<&str> = b_sessions
            .keys()
            .chain(d_sessions.keys())
            .chain(a_sessions.keys())
            .copied()
            .collect();

        for id in session_ids {
            let b = b_sessions.get(id).copied();
            let d = d_sessions.get(id).copied();
            let a = a_sessions.get(id).copied();
            let in_base = b.is_some();

            match Self::classify_entry(
                has_baseline,
                in_base,
                d.is_some(),
                false,
                a.is_some(),
                false,
            ) {
                EntryDisposition::BothInactive => {}
                EntryDisposition::AutoKeepDesktop => {
                    if let Some(ds) = d {
                        base_sessions.push((*ds).clone());
                        auto_add_count += 1;
                    }
                }
                EntryDisposition::AutoKeepAndroid => {
                    if let Some(rs) = a {
                        base_sessions.push((*rs).clone());
                        auto_add_count += 1;
                    }
                }
                EntryDisposition::BothActive => {
                    let ds = d.expect("desktop session present");
                    let rs = a.expect("android session present");
                    if Self::sessions_semantically_equal(ds, rs, &active_proj_ids) {
                        base_sessions.push((*ds).clone());
                    } else {
                        let proj_label = ds
                            .project_id
                            .as_deref()
                            .and_then(|pid| proj_name_map.get(pid).copied())
                            .unwrap_or("General");
                        diffs.push(SyncDiffItemPlan {
                            view: SyncDiffItemView {
                                key: format!("session:{}", id),
                                section: SyncSection::Sessions,
                                title: format!("{} · {}", proj_label, ds.date_str),
                                desktop: SyncSideSummary {
                                    exists: true,
                                    is_deleted: false,
                                    label: format!("{}m focus", ds.duration),
                                    detail: ds.date_str.clone(),
                                },
                                android: SyncSideSummary {
                                    exists: true,
                                    is_deleted: false,
                                    label: format!("{}m focus", rs.duration),
                                    detail: rs.date_str.clone(),
                                },
                            },
                            payload: SyncDiffPayload::Session {
                                id: id.to_string(),
                                desktop: Some(ds.clone()),
                                android: Some(rs.clone()),
                            },
                        });
                    }
                }
                EntryDisposition::ConflictOrDeletion => {
                    let ref_sess = d.or(a).or(b).expect("at least one session");
                    let proj_label = ref_sess
                        .project_id
                        .as_deref()
                        .and_then(|pid| proj_name_map.get(pid).copied())
                        .unwrap_or("General");
                    let title = format!(
                        "{} · {}m ({})",
                        proj_label, ref_sess.duration, ref_sess.date_str
                    );
                    let desktop_summary = match d {
                        Some(ds) => SyncSideSummary {
                            exists: true,
                            is_deleted: false,
                            label: format!("{}m focus", ds.duration),
                            detail: format!("{} · {}", proj_label, ds.date_str),
                        },
                        None => Self::absent_side_summary("Desktop", &title, false, in_base),
                    };
                    let android_summary = match a {
                        Some(rs) => SyncSideSummary {
                            exists: true,
                            is_deleted: false,
                            label: format!("{}m focus", rs.duration),
                            detail: format!("{} · {}", proj_label, rs.date_str),
                        },
                        None => Self::absent_side_summary("Android", &title, false, in_base),
                    };
                    diffs.push(SyncDiffItemPlan {
                        view: SyncDiffItemView {
                            key: format!("session:{}", id),
                            section: SyncSection::Sessions,
                            title,
                            desktop: desktop_summary,
                            android: android_summary,
                        },
                        payload: SyncDiffPayload::Session {
                            id: id.to_string(),
                            desktop: d.cloned(),
                            android: a.cloned(),
                        },
                    });
                }
            }
        }

        // ── 4. Settings ──
        let mut base_settings = desktop_settings.clone();
        if let Some(mut a_set) = incoming.settings {
            a_set.is_dark_theme = desktop_settings.is_dark_theme;
            a_set.always_on_top = desktop_settings.always_on_top;
            if !incoming_has_daily_goal {
                a_set.daily_goal_hours = desktop_settings.daily_goal_hours;
            }
            let b_set = if has_baseline {
                baseline.settings.as_ref()
            } else {
                None
            };

            for field in SettingDiffField::ALL {
                if field == SettingDiffField::DailyGoalHours && !incoming_has_daily_goal {
                    continue;
                }
                if field.values_equal(desktop_settings, &a_set) {
                    continue;
                }
                // Fast-forward cleanly only when baseline exists and one side is untouched
                if let Some(base) = b_set {
                    let d_unchanged = field.values_equal(desktop_settings, base);
                    let a_unchanged = field.values_equal(&a_set, base);
                    if d_unchanged && !a_unchanged {
                        field.apply_from(&mut base_settings, &a_set);
                        auto_add_count += 1;
                        continue;
                    }
                    if a_unchanged && !d_unchanged {
                        auto_add_count += 1;
                        continue;
                    }
                }

                diffs.push(SyncDiffItemPlan {
                    view: SyncDiffItemView {
                        key: field.key().to_string(),
                        section: SyncSection::Settings,
                        title: field.title().to_string(),
                        desktop: SyncSideSummary {
                            exists: true,
                            is_deleted: false,
                            label: field.format_value(desktop_settings),
                            detail: field.title().to_string(),
                        },
                        android: SyncSideSummary {
                            exists: true,
                            is_deleted: false,
                            label: field.format_value(&a_set),
                            detail: field.title().to_string(),
                        },
                    },
                    payload: SyncDiffPayload::Setting {
                        field,
                        desktop_settings: desktop_settings.clone(),
                        android_settings: a_set.clone(),
                    },
                });
            }
        }

        // Sort deterministically by section order then title/key
        diffs.sort_by_key(|d| {
            let sec_ord = match d.view.section {
                SyncSection::Tasks => 0_u8,
                SyncSection::Projects => 1,
                SyncSection::Sessions => 2,
                SyncSection::Settings => 3,
            };
            (sec_ord, d.view.title.to_lowercase(), d.view.key.clone())
        });

        base_sessions.sort_by_key(|s| s.completed_at);

        SyncPlan {
            base_tasks,
            base_projects,
            base_sessions,
            base_settings,
            auto_add_count,
            diffs,
        }
    }

    fn resolve_soft_deletable<T: Clone>(
        desktop: Option<&T>,
        android: Option<&T>,
        choice: SyncChoice,
        finalize: impl FnOnce(&mut T, bool),
    ) -> T {
        let (primary, fallback) = match choice {
            SyncChoice::Desktop => (desktop, android),
            SyncChoice::Android => (android, desktop),
        };
        if let Some(item) = primary {
            let mut copy = item.clone();
            finalize(&mut copy, false);
            copy
        } else {
            let mut copy = fallback.expect("at least one side exists").clone();
            finalize(&mut copy, true);
            copy
        }
    }

    pub fn resolve_sync_plan(
        plan: &SyncPlan,
        choices: &HashMap<String, SyncChoice>,
        commit_ts: i64,
    ) -> Result<MergeResult, String> {
        let mut merged_tasks = plan.base_tasks.clone();
        let mut merged_projects = plan.base_projects.clone();
        let mut merged_sessions = plan.base_sessions.clone();
        let mut merged_settings = plan.base_settings.clone();

        for diff in &plan.diffs {
            let Some(&choice) = choices.get(&diff.view.key) else {
                return Err(format!("Missing selection for '{}'", diff.view.title));
            };

            match &diff.payload {
                SyncDiffPayload::Task {
                    desktop, android, ..
                } => {
                    merged_tasks.push(Self::resolve_soft_deletable(
                        desktop.as_ref(),
                        android.as_ref(),
                        choice,
                        |t, force_deleted| {
                            if force_deleted {
                                t.is_deleted = true;
                            }
                            t.updated_at = commit_ts;
                        },
                    ));
                }
                SyncDiffPayload::Project {
                    desktop, android, ..
                } => {
                    merged_projects.push(Self::resolve_soft_deletable(
                        desktop.as_ref(),
                        android.as_ref(),
                        choice,
                        |p, force_deleted| {
                            if force_deleted {
                                p.is_deleted = true;
                            }
                            p.updated_at = commit_ts;
                        },
                    ));
                }
                SyncDiffPayload::Session {
                    desktop, android, ..
                } => {
                    let picked = match choice {
                        SyncChoice::Desktop => desktop.as_ref(),
                        SyncChoice::Android => android.as_ref(),
                    };
                    if let Some(s) = picked {
                        merged_sessions.push(s.clone());
                    }
                }
                SyncDiffPayload::Setting {
                    field,
                    desktop_settings,
                    android_settings,
                } => {
                    let src = match choice {
                        SyncChoice::Desktop => desktop_settings,
                        SyncChoice::Android => android_settings,
                    };
                    field.apply_from(&mut merged_settings, src);
                }
            }
        }

        merged_sessions.sort_by_key(|s| s.completed_at);
        if !plan.diffs.is_empty() || plan.auto_add_count > 0 {
            merged_settings.updated_at = commit_ts.max(now_ms());
        }

        Ok(MergeResult {
            merged_tasks,
            merged_projects,
            merged_sessions,
            merged_settings,
        })
    }

    pub fn build_baseline(merged: &MergeResult, synced_at: i64) -> SyncBaseline {
        SyncBaseline {
            has_baseline: true,
            last_synced_at: synced_at,
            tasks: merged
                .merged_tasks
                .iter()
                .filter(|t| !t.is_deleted)
                .cloned()
                .collect(),
            projects: merged
                .merged_projects
                .iter()
                .filter(|p| !p.is_deleted)
                .cloned()
                .collect(),
            sessions: merged.merged_sessions.clone(),
            settings: Some(merged.merged_settings.clone()),
        }
    }
}

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;

    #[test]
    fn test_two_way_task_merge_with_timestamps() {
        let t1 = TaskItem {
            id: "1".into(),
            title: "Write Code".into(),
            project_id: None,
            completed: false,
            estimated_pomos: 1,
            completed_pomos: 0,
            priority: "medium".into(),
            schedule_type: "today".into(),
            scheduled_date: None,
            weekly_days_csv: None,
            subtasks_json: "[]".into(),
            created_at: 1000,
            duration_minutes: None,
            updated_at: 1000,
            is_deleted: false,
        };

        let t2 = TaskItem {
            id: "2".into(),
            title: "Read Docs".into(),
            project_id: None,
            completed: false,
            estimated_pomos: 1,
            completed_pomos: 0,
            priority: "medium".into(),
            schedule_type: "today".into(),
            scheduled_date: None,
            weekly_days_csv: None,
            subtasks_json: "[]".into(),
            created_at: 1000,
            duration_minutes: None,
            updated_at: 1000,
            is_deleted: false,
        };

        let incoming_t1 = TaskItem {
            id: "1".into(),
            title: "Write Code".into(),
            project_id: None,
            completed: true,
            estimated_pomos: 1,
            completed_pomos: 0,
            priority: "medium".into(),
            schedule_type: "today".into(),
            scheduled_date: None,
            weekly_days_csv: None,
            subtasks_json: "[]".into(),
            created_at: 1000,
            duration_minutes: None,
            updated_at: 2000,
            is_deleted: false,
        };

        let incoming_t3 = TaskItem {
            id: "3".into(),
            title: "Design UI".into(),
            project_id: None,
            completed: false,
            estimated_pomos: 1,
            completed_pomos: 0,
            priority: "medium".into(),
            schedule_type: "today".into(),
            scheduled_date: None,
            weekly_days_csv: None,
            subtasks_json: "[]".into(),
            created_at: 1500,
            duration_minutes: None,
            updated_at: 1500,
            is_deleted: false,
        };

        let packet = SyncPacket {
            device_id: "mobile".into(),
            device_name: "Phone".into(),
            timestamp: 2000,
            tasks: vec![incoming_t1, incoming_t3],
            projects: vec![],
            sessions: vec![],
            settings: None,
        };

        let result =
            SyncMergeEngine::merge(&[t1, t2], &[], &[], &DesktopSettings::default(), packet);

        assert_eq!(result.merged_tasks.len(), 3);
        let merged_t1 = result.merged_tasks.iter().find(|t| t.id == "1").unwrap();
        assert!(merged_t1.completed);
        assert_eq!(merged_t1.updated_at, 2000);

        assert!(result.merged_tasks.iter().any(|t| t.id == "2"));
        assert!(result.merged_tasks.iter().any(|t| t.id == "3"));
    }

    #[test]
    fn test_tombstone_soft_delete_preserved() {
        let local_task = TaskItem {
            id: "1".into(),
            title: "Task".into(),
            project_id: None,
            completed: false,
            estimated_pomos: 1,
            completed_pomos: 0,
            priority: "medium".into(),
            schedule_type: "today".into(),
            scheduled_date: None,
            weekly_days_csv: None,
            subtasks_json: "[]".into(),
            created_at: 1000,
            duration_minutes: None,
            updated_at: 1000,
            is_deleted: false,
        };

        let deleted_task = TaskItem {
            id: "1".into(),
            title: "Task".into(),
            project_id: None,
            completed: false,
            estimated_pomos: 1,
            completed_pomos: 0,
            priority: "medium".into(),
            schedule_type: "today".into(),
            scheduled_date: None,
            weekly_days_csv: None,
            subtasks_json: "[]".into(),
            created_at: 1000,
            duration_minutes: None,
            updated_at: 2000,
            is_deleted: true,
        };

        let packet = SyncPacket {
            device_id: "mobile".into(),
            device_name: "Phone".into(),
            timestamp: 2000,
            tasks: vec![deleted_task],
            projects: vec![],
            sessions: vec![],
            settings: None,
        };

        let result =
            SyncMergeEngine::merge(&[local_task], &[], &[], &DesktopSettings::default(), packet);

        let merged = result.merged_tasks.iter().find(|t| t.id == "1").unwrap();
        assert!(merged.is_deleted);
        assert_eq!(merged.updated_at, 2000);
    }

    #[test]
    fn test_session_union_deduplication() {
        let s1 = SessionItem {
            id: "s1".into(),
            duration: 25,
            date_str: "2026-11-07".into(),
            completed_at: 1000,
            project_id: None,
        };
        let s2 = SessionItem {
            id: "s2".into(),
            duration: 25,
            date_str: "2026-11-07".into(),
            completed_at: 2000,
            project_id: None,
        };
        let s3 = SessionItem {
            id: "s3".into(),
            duration: 50,
            date_str: "2026-11-07".into(),
            completed_at: 3000,
            project_id: None,
        };

        let packet = SyncPacket {
            device_id: "mobile".into(),
            device_name: "Phone".into(),
            timestamp: 3000,
            tasks: vec![],
            projects: vec![],
            sessions: vec![s1.clone(), s3.clone()],
            settings: None,
        };

        let result =
            SyncMergeEngine::merge(&[], &[], &[s1, s2], &DesktopSettings::default(), packet);

        assert_eq!(result.merged_sessions.len(), 3);
        let ids: Vec<&str> = result
            .merged_sessions
            .iter()
            .map(|s| s.id.as_str())
            .collect();
        assert!(ids.contains(&"s1"));
        assert!(ids.contains(&"s2"));
        assert!(ids.contains(&"s3"));
        assert_eq!(result.merged_sessions[0].completed_at, 1000);
        assert_eq!(result.merged_sessions[1].completed_at, 2000);
        assert_eq!(result.merged_sessions[2].completed_at, 3000);
    }

    #[test]
    fn test_settings_merge_preserves_desktop_dark_theme() {
        let mut local_settings = DesktopSettings::default();
        local_settings.is_dark_theme = true;
        local_settings.updated_at = 1000;

        let mut remote_settings = DesktopSettings::default();
        remote_settings.is_dark_theme = false; // Mobile defaults or doesn't have it
        remote_settings.work_duration = 30;
        remote_settings.updated_at = 2000;

        let packet = SyncPacket {
            device_id: "mobile".into(),
            device_name: "Phone".into(),
            timestamp: 2000,
            tasks: vec![],
            projects: vec![],
            sessions: vec![],
            settings: Some(remote_settings),
        };

        let result = SyncMergeEngine::merge(&[], &[], &[], &local_settings, packet);
        assert_eq!(result.merged_settings.work_duration, 30);
        assert!(result.merged_settings.is_dark_theme);
    }

    fn mk_task(id: &str, title: &str, completed: bool, is_deleted: bool) -> TaskItem {
        TaskItem {
            id: id.into(),
            title: title.into(),
            project_id: None,
            completed,
            estimated_pomos: 1,
            completed_pomos: 0,
            priority: "medium".into(),
            schedule_type: "today".into(),
            scheduled_date: None,
            weekly_days_csv: None,
            subtasks_json: "[]".into(),
            created_at: 1000,
            duration_minutes: None,
            updated_at: 1000,
            is_deleted,
        }
    }

    #[test]
    fn test_compute_sync_plan_auto_adds_new_while_flagging_deletions_and_conflicts() {
        let base_del = mk_task("t_del", "Old Deleted Task", false, false);
        let base_conf = mk_task("t_conf", "Conflict Task", false, false);
        let base_same = mk_task("t_same", "Same Task", false, false);

        let mut base_settings = DesktopSettings::default();
        base_settings.work_duration = 25;
        base_settings.short_break_duration = 5;

        let baseline = SyncBaseline {
            has_baseline: true,
            last_synced_at: 1000,
            tasks: vec![base_del.clone(), base_conf.clone(), base_same.clone()],
            projects: vec![],
            sessions: vec![],
            settings: Some(base_settings.clone()),
        };

        // Desktop: removed t_del from JSON manually, modified t_conf, kept t_same, added s_desktop
        let mut d_conf = base_conf.clone();
        d_conf.title = "Desktop Version".into();
        let mut d_settings = base_settings.clone();
        d_settings.work_duration = 45;
        d_settings.is_dark_theme = true;

        let d_sess = SessionItem {
            id: "s_desktop".into(),
            duration: 25,
            date_str: "2026-11-15".into(),
            completed_at: 5000,
            project_id: None,
        };

        // Android: still has t_del active, modified t_conf, added brand new t_new, fast-forwarded short_break
        let mut a_conf = base_conf;
        a_conf.completed = true;
        let a_new = mk_task("t_new", "Brand New Phone Task", false, false);
        let mut a_settings = base_settings;
        a_settings.work_duration = 15; // Diverged on both!
        a_settings.short_break_duration = 10; // Changed only on Android -> fast-forward

        let packet = SyncPacket {
            device_id: "phone".into(),
            device_name: "Pixel".into(),
            timestamp: 6000,
            tasks: vec![base_del, a_conf, base_same.clone(), a_new.clone()],
            projects: vec![],
            sessions: vec![],
            settings: Some(a_settings),
        };

        let plan = SyncMergeEngine::compute_sync_plan(
            &baseline,
            &[d_conf, base_same],
            &[],
            &[d_sess],
            &d_settings,
            packet,
            true,
        );

        // Pure additions + single-side setting fast-forward applied silently
        assert_eq!(plan.auto_add_count, 3); // t_new + s_desktop + short_break_duration
        assert!(plan.base_tasks.iter().any(|t| t.id == "t_new"));
        assert!(plan.base_tasks.iter().any(|t| t.id == "t_same"));
        assert_eq!(plan.base_sessions.len(), 1);
        assert_eq!(plan.base_settings.short_break_duration, 10);
        assert!(plan.base_settings.is_dark_theme);

        // Conflicts/deletions surfaced in 2-column plan
        let diff_keys: Vec<&str> = plan.diffs.iter().map(|d| d.view.key.as_str()).collect();
        assert_eq!(
            diff_keys,
            vec!["task:t_conf", "task:t_del", "setting:workDuration"]
        );

        let del_diff = plan
            .diffs
            .iter()
            .find(|d| d.view.key == "task:t_del")
            .unwrap();
        assert!(!del_diff.view.desktop.exists);
        assert!(del_diff.view.desktop.is_deleted);
        assert!(del_diff.view.android.exists);
    }

    #[test]
    fn test_compute_sync_plan_without_baseline_flags_missing_items() {
        let android_only = mk_task("t_old", "Deleted Before Baseline", false, false);
        let packet = SyncPacket {
            device_id: "phone".into(),
            device_name: "Pixel".into(),
            timestamp: 2000,
            tasks: vec![android_only],
            projects: vec![],
            sessions: vec![],
            settings: None,
        };

        let plan = SyncMergeEngine::compute_sync_plan(
            &SyncBaseline::default(),
            &[],
            &[],
            &[],
            &DesktopSettings::default(),
            packet,
            false,
        );

        assert_eq!(plan.diffs.len(), 1);
        assert_eq!(plan.diffs[0].view.key, "task:t_old");
        assert!(!plan.diffs[0].view.desktop.exists);
        assert!(plan.diffs[0].view.android.exists);
    }

    #[test]
    fn test_resolve_sync_plan_emits_tombstones_and_builds_clean_baseline() {
        let base_del = mk_task("t_del", "Delete Me", false, false);
        let baseline = SyncBaseline {
            has_baseline: true,
            last_synced_at: 1000,
            tasks: vec![base_del.clone()],
            projects: vec![],
            sessions: vec![],
            settings: Some(DesktopSettings::default()),
        };

        let mut a_settings = DesktopSettings::default();
        a_settings.work_duration = 50;

        let packet = SyncPacket {
            device_id: "phone".into(),
            device_name: "Pixel".into(),
            timestamp: 2000,
            tasks: vec![base_del],
            projects: vec![],
            sessions: vec![],
            settings: Some(a_settings),
        };

        let d_settings = DesktopSettings::default();
        let plan = SyncMergeEngine::compute_sync_plan(
            &baseline,
            &[], // Missing on desktop
            &[],
            &[],
            &d_settings,
            packet.clone(),
            false,
        );

        let mut choices = HashMap::new();
        choices.insert("task:t_del".to_string(), SyncChoice::Desktop);
        // Require all diffs to be resolved
        assert!(SyncMergeEngine::resolve_sync_plan(&plan, &HashMap::new(), 3000).is_err());

        let resolved = SyncMergeEngine::resolve_sync_plan(&plan, &choices, 3000).unwrap();
        let tomb = resolved
            .merged_tasks
            .iter()
            .find(|t| t.id == "t_del")
            .unwrap();
        assert!(tomb.is_deleted);
        assert_eq!(tomb.updated_at, 3000);

        let new_base = SyncMergeEngine::build_baseline(&resolved, 3000);
        assert!(new_base.has_baseline);
        assert!(new_base.tasks.is_empty());

        // Subsequent sync where Android also carries tombstoned task yields zero diffs
        let next_packet = SyncPacket {
            device_id: "phone".into(),
            device_name: "Pixel".into(),
            timestamp: 3000,
            tasks: resolved.merged_tasks.clone(),
            projects: vec![],
            sessions: vec![],
            settings: Some(resolved.merged_settings.clone()),
        };
        let next_plan = SyncMergeEngine::compute_sync_plan(
            &new_base,
            &resolved.merged_tasks,
            &resolved.merged_projects,
            &resolved.merged_sessions,
            &resolved.merged_settings,
            next_packet,
            false,
        );
        assert!(next_plan.diffs.is_empty());
    }
}
