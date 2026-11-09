use std::collections::HashMap;
use crate::data::models::{DesktopSettings, ProjectItem, SessionItem, SyncPacket, TaskItem};

#[derive(Debug, Clone, PartialEq)]
pub struct MergeResult {
    pub merged_tasks: Vec<TaskItem>,
    pub merged_projects: Vec<ProjectItem>,
    pub merged_sessions: Vec<SessionItem>,
    pub merged_settings: DesktopSettings,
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
            Some(remote_settings) if remote_settings.updated_at > local_settings.updated_at => {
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
}

#[cfg(test)]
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

        let result = SyncMergeEngine::merge(
            &[t1, t2],
            &[],
            &[],
            &DesktopSettings::default(),
            packet,
        );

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

        let result = SyncMergeEngine::merge(
            &[local_task],
            &[],
            &[],
            &DesktopSettings::default(),
            packet,
        );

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

        let result = SyncMergeEngine::merge(
            &[],
            &[],
            &[s1, s2],
            &DesktopSettings::default(),
            packet,
        );

        assert_eq!(result.merged_sessions.len(), 3);
        let ids: Vec<&str> = result.merged_sessions.iter().map(|s| s.id.as_str()).collect();
        assert!(ids.contains(&"s1"));
        assert!(ids.contains(&"s2"));
        assert!(ids.contains(&"s3"));
        assert_eq!(result.merged_sessions[0].completed_at, 1000);
        assert_eq!(result.merged_sessions[1].completed_at, 2000);
        assert_eq!(result.merged_sessions[2].completed_at, 3000);
    }
}
