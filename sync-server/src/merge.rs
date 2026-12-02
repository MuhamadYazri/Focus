use std::collections::HashMap;

use crate::models::{DesktopSettings, ProjectItem, SessionItem, SyncPacket, TaskItem};

#[derive(Debug, Clone)]
pub struct MergedServerState {
    pub tasks: Vec<TaskItem>,
    pub projects: Vec<ProjectItem>,
    pub sessions: Vec<SessionItem>,
    pub settings: Option<DesktopSettings>,
    pub changed_tasks: Vec<TaskItem>,
    pub changed_projects: Vec<ProjectItem>,
    pub added_sessions: Vec<SessionItem>,
    pub settings_changed: bool,
    pub changed: bool,
}

fn tasks_semantically_equal(a: &TaskItem, b: &TaskItem) -> bool {
    a.id == b.id
        && a.title == b.title
        && a.project_id == b.project_id
        && a.completed == b.completed
        && a.estimated_pomos == b.estimated_pomos
        && a.completed_pomos == b.completed_pomos
        && a.priority.eq_ignore_ascii_case(&b.priority)
        && a.schedule_type == b.schedule_type
        && a.scheduled_date == b.scheduled_date
        && a.weekly_days_csv == b.weekly_days_csv
        && a.subtasks_json == b.subtasks_json
        && a.created_at == b.created_at
        && a.duration_minutes == b.duration_minutes
        && a.updated_at == b.updated_at
        && a.is_deleted == b.is_deleted
}

fn shared_settings_equal(a: &DesktopSettings, b: &DesktopSettings) -> bool {
    a.work_duration == b.work_duration
        && a.short_break_duration == b.short_break_duration
        && a.long_break_duration == b.long_break_duration
        && a.auto_start_breaks == b.auto_start_breaks
        && a.auto_start_pomodoros == b.auto_start_pomodoros
        && a.long_break_interval == b.long_break_interval
        && a.strict_mode == b.strict_mode
        && a.soundscape == b.soundscape
        && (a.sound_volume - b.sound_volume).abs() < 1e-4
        && (a.daily_goal_hours - b.daily_goal_hours).abs() < 1e-4
}

/// Merges an incoming client `SyncPacket` into the current server state using
/// Last-Write-Wins (`updated_at`) for tasks/projects/settings with tombstone
/// preservation, and append-only set union by `id` for sessions.
pub fn merge_packet(
    existing_tasks: &[TaskItem],
    existing_projects: &[ProjectItem],
    existing_sessions: &[SessionItem],
    existing_settings: Option<&DesktopSettings>,
    incoming: SyncPacket,
) -> MergedServerState {
    let mut task_map: HashMap<String, TaskItem> = existing_tasks
        .iter()
        .cloned()
        .map(|t| (t.id.clone(), t))
        .collect();
    let mut changed_tasks = Vec::new();

    for mut remote in incoming.tasks {
        remote.priority = remote.priority.trim().to_ascii_lowercase();
        match task_map.get(&remote.id) {
            Some(local) if remote.updated_at < local.updated_at => {}
            Some(local)
                if remote.updated_at == local.updated_at
                    && tasks_semantically_equal(local, &remote) => {}
            Some(local)
                if remote.updated_at == local.updated_at
                    && local.is_deleted
                    && !remote.is_deleted => {}
            _ => {
                changed_tasks.push(remote.clone());
                task_map.insert(remote.id.clone(), remote);
            }
        }
    }
    let mut tasks: Vec<TaskItem> = task_map.into_values().collect();
    tasks.sort_by(|a, b| {
        a.created_at
            .cmp(&b.created_at)
            .then_with(|| a.id.cmp(&b.id))
    });

    let mut project_map: HashMap<String, ProjectItem> = existing_projects
        .iter()
        .cloned()
        .map(|p| (p.id.clone(), p))
        .collect();
    let mut changed_projects = Vec::new();

    for remote in incoming.projects {
        match project_map.get(&remote.id) {
            Some(local) if remote.updated_at < local.updated_at => {}
            Some(local) if remote.updated_at == local.updated_at && *local == remote => {}
            Some(local)
                if remote.updated_at == local.updated_at
                    && local.is_deleted
                    && !remote.is_deleted => {}
            _ => {
                changed_projects.push(remote.clone());
                project_map.insert(remote.id.clone(), remote);
            }
        }
    }
    let mut projects: Vec<ProjectItem> = project_map.into_values().collect();
    projects.sort_by(|a, b| a.id.cmp(&b.id));

    let mut session_map: HashMap<String, SessionItem> = existing_sessions
        .iter()
        .cloned()
        .map(|s| (s.id.clone(), s))
        .collect();
    let mut added_sessions = Vec::new();

    for remote in incoming.sessions {
        if !session_map.contains_key(&remote.id) {
            added_sessions.push(remote.clone());
            session_map.insert(remote.id.clone(), remote);
        }
    }
    let mut sessions: Vec<SessionItem> = session_map.into_values().collect();
    sessions.sort_by_key(|s| s.completed_at);

    let (settings, settings_changed) = match (existing_settings, incoming.settings) {
        (None, Some(remote)) => (Some(remote), true),
        (Some(local), Some(remote)) if remote.updated_at > local.updated_at => {
            if shared_settings_equal(local, &remote) {
                (Some(local.clone()), false)
            } else {
                (Some(remote), true)
            }
        }
        (Some(local), _) => (Some(local.clone()), false),
        (None, None) => (None, false),
    };

    let changed = !changed_tasks.is_empty()
        || !changed_projects.is_empty()
        || !added_sessions.is_empty()
        || settings_changed;

    MergedServerState {
        tasks,
        projects,
        sessions,
        settings,
        changed_tasks,
        changed_projects,
        added_sessions,
        settings_changed,
        changed,
    }
}
