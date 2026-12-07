use crate::data::models::{now_ms, DesktopSettings, ProjectItem, SessionItem, TaskItem};
use crate::data::storage::DesktopStorage;
use serde_json::{json, Map, Value};

#[derive(Debug, Clone)]
pub struct ImportedBackup {
    pub tasks: Vec<TaskItem>,
    pub projects: Vec<ProjectItem>,
    pub sessions: Vec<SessionItem>,
    pub settings: DesktopSettings,
}

fn parse_weekly_days_csv(csv: Option<&str>) -> Vec<i32> {
    csv.unwrap_or("")
        .split(',')
        .filter_map(|s| s.trim().parse::<i32>().ok())
        .collect()
}

fn parse_subtasks_array(raw: &str) -> Vec<Value> {
    serde_json::from_str::<Vec<Value>>(raw).unwrap_or_default()
}

pub fn export_backup_json(storage: &DesktopStorage) -> Result<String, String> {
    let exported_at = chrono::Utc::now().to_rfc3339();

    let projects: Vec<Value> = storage
        .projects
        .iter()
        .filter(|p| !p.is_deleted)
        .map(|p| {
            json!({
                "id": p.id,
                "name": p.name,
                "color": p.color,
                "icon": p.icon,
                "pomodoros": p.pomodoros,
                "updatedAt": p.updated_at,
                "isDeleted": false,
            })
        })
        .collect();

    let tasks: Vec<Value> = storage
        .tasks
        .iter()
        .filter(|t| !t.is_deleted)
        .map(|t| {
            let mut obj = Map::new();
            obj.insert("id".to_string(), json!(t.id));
            obj.insert("title".to_string(), json!(t.title));
            obj.insert("projectId".to_string(), json!(t.project_id));
            obj.insert("estimatedPomos".to_string(), json!(t.estimated_pomos));
            obj.insert("completedPomos".to_string(), json!(t.completed_pomos));
            obj.insert("completed".to_string(), json!(t.completed));
            obj.insert("priority".to_string(), json!(t.priority));
            obj.insert("scheduleType".to_string(), json!(t.schedule_type));
            obj.insert("scheduledDate".to_string(), json!(t.scheduled_date));
            obj.insert(
                "weeklyDays".to_string(),
                json!(parse_weekly_days_csv(t.weekly_days_csv.as_deref())),
            );
            obj.insert(
                "subtasks".to_string(),
                json!(parse_subtasks_array(&t.subtasks_json)),
            );
            obj.insert("createdAt".to_string(), json!(t.created_at));
            obj.insert("updatedAt".to_string(), json!(t.updated_at));
            obj.insert("isDeleted".to_string(), json!(false));
            if let Some(dur) = t.duration_minutes.filter(|&d| d > 0) {
                obj.insert("durationMinutes".to_string(), json!(dur));
            }
            Value::Object(obj)
        })
        .collect();

    let sessions: Vec<Value> = storage
        .sessions
        .iter()
        .map(|s| {
            let completed_iso = chrono::DateTime::from_timestamp_millis(s.completed_at)
                .map(|dt| dt.to_rfc3339())
                .unwrap_or_else(|| s.completed_at.to_string());
            json!({
                "id": s.id,
                "projectId": s.project_id,
                "duration": s.duration,
                "completedAt": completed_iso,
                "dateStr": s.date_str,
            })
        })
        .collect();

    let settings = serde_json::to_value(&storage.settings)
        .map_err(|e| format!("Failed to serialize settings: {}", e))?;

    let root = json!({
        "version": 1,
        "exportedAt": exported_at,
        "projects": projects,
        "tasks": tasks,
        "sessions": sessions,
        "settings": settings,
    });

    serde_json::to_string_pretty(&root).map_err(|e| format!("Failed to format backup JSON: {}", e))
}

fn normalize_task_value(mut obj: Map<String, Value>) -> Result<TaskItem, String> {
    // Accept Android `weeklyDays: [1, 3, 5]` as well as Desktop `weeklyDaysCsv: "1,3,5"`.
    if !obj.contains_key("weeklyDaysCsv") {
        if let Some(Value::Array(arr)) = obj.get("weeklyDays") {
            let csv: Vec<String> = arr
                .iter()
                .filter_map(|v| match v {
                    Value::Number(n) => Some(n.to_string()),
                    Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_string()),
                    _ => None,
                })
                .collect();
            if !csv.is_empty() {
                obj.insert("weeklyDaysCsv".to_string(), Value::String(csv.join(",")));
            }
        }
    }

    // Accept Android `subtasks: [...]` array as well as Desktop `subtasksJson: "[...]"`.
    if !obj.contains_key("subtasksJson") {
        if let Some(sub_val @ Value::Array(_)) = obj.get("subtasks") {
            let encoded = serde_json::to_string(sub_val).unwrap_or_else(|_| "[]".to_string());
            obj.insert("subtasksJson".to_string(), Value::String(encoded));
        }
    }

    let mut task: TaskItem = serde_json::from_value(Value::Object(obj))
        .map_err(|e| format!("Invalid task entry: {}", e))?;
    if task.updated_at == 0 {
        task.updated_at = now_ms();
    }
    Ok(task)
}

pub fn import_backup_json(
    raw: &str,
    current_settings: &DesktopSettings,
) -> Result<ImportedBackup, String> {
    let root: Value = serde_json::from_str(raw).map_err(|e| format!("Invalid JSON file: {}", e))?;
    let root_obj = root
        .as_object()
        .ok_or_else(|| "Backup root must be a JSON object.".to_string())?;

    let version = root_obj.get("version").and_then(|v| v.as_i64());
    if version != Some(1) {
        return Err("Unsupported backup version (expected version 1).".to_string());
    }

    let projects: Vec<ProjectItem> = match root_obj.get("projects") {
        Some(Value::Array(arr)) => arr
            .iter()
            .enumerate()
            .map(|(idx, v)| {
                let mut p: ProjectItem = serde_json::from_value(v.clone())
                    .map_err(|e| format!("Invalid project at index {}: {}", idx, e))?;
                if p.updated_at == 0 {
                    p.updated_at = now_ms();
                }
                Ok(p)
            })
            .collect::<Result<Vec<_>, String>>()?,
        Some(_) => return Err("'projects' must be a JSON array.".to_string()),
        None => Vec::new(),
    };

    let tasks: Vec<TaskItem> = match root_obj.get("tasks") {
        Some(Value::Array(arr)) => arr
            .iter()
            .enumerate()
            .map(|(idx, v)| {
                let obj = v
                    .as_object()
                    .cloned()
                    .ok_or_else(|| format!("Invalid task object at index {}", idx))?;
                normalize_task_value(obj)
            })
            .collect::<Result<Vec<_>, String>>()?,
        Some(_) => return Err("'tasks' must be a JSON array.".to_string()),
        None => Vec::new(),
    };

    let sessions: Vec<SessionItem> = match root_obj.get("sessions") {
        Some(Value::Array(arr)) => arr
            .iter()
            .enumerate()
            .map(|(idx, v)| {
                serde_json::from_value::<SessionItem>(v.clone())
                    .map_err(|e| format!("Invalid session at index {}: {}", idx, e))
            })
            .collect::<Result<Vec<_>, String>>()?,
        Some(_) => return Err("'sessions' must be a JSON array.".to_string()),
        None => Vec::new(),
    };

    let mut settings = match root_obj.get("settings") {
        Some(v @ Value::Object(_)) => serde_json::from_value::<DesktopSettings>(v.clone())
            .map_err(|e| format!("Invalid settings object: {}", e))?,
        Some(_) => return Err("'settings' must be a JSON object.".to_string()),
        None => current_settings.clone(),
    };

    // Preserve Desktop-local UI preferences across imports.
    settings.is_dark_theme = current_settings.is_dark_theme;
    settings.always_on_top = current_settings.always_on_top;
    if settings.updated_at == 0 {
        settings.updated_at = now_ms();
    }

    Ok(ImportedBackup {
        tasks,
        projects,
        sessions,
        settings,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_export_and_import_round_trip_excludes_deleted_and_preserves_local_prefs() {
        let dir = std::env::temp_dir().join(format!("focus-backup-test-{}", uuid::Uuid::new_v4()));
        let _ = std::fs::create_dir_all(&dir);
        let mut storage = DesktopStorage::with_dir(dir.clone());
        storage.projects = vec![
            ProjectItem {
                id: "p1".to_string(),
                name: "Code".to_string(),
                color: "#C86D1E".to_string(),
                icon: "code".to_string(),
                pomodoros: 3,
                updated_at: 1000,
                is_deleted: false,
            },
            ProjectItem {
                id: "p-del".to_string(),
                name: "Deleted".to_string(),
                color: "#000000".to_string(),
                icon: "folder".to_string(),
                pomodoros: 0,
                updated_at: 1000,
                is_deleted: true,
            },
        ];
        storage.tasks = vec![
            TaskItem {
                id: "t1".to_string(),
                title: "Ship backup".to_string(),
                project_id: Some("p1".to_string()),
                completed: false,
                estimated_pomos: 2,
                completed_pomos: 1,
                priority: "high".to_string(),
                schedule_type: "weekly".to_string(),
                scheduled_date: None,
                weekly_days_csv: Some("1,3,5".to_string()),
                subtasks_json: r#"[{"id":"s1","title":"Write tests","completed":true}]"#
                    .to_string(),
                created_at: 1700000000000,
                duration_minutes: Some(45),
                updated_at: 1700000005000,
                is_deleted: false,
            },
            TaskItem {
                id: "t-del".to_string(),
                title: "Gone".to_string(),
                project_id: None,
                completed: false,
                estimated_pomos: 1,
                completed_pomos: 0,
                priority: "medium".to_string(),
                schedule_type: "today".to_string(),
                scheduled_date: None,
                weekly_days_csv: None,
                subtasks_json: "[]".to_string(),
                created_at: 1700000000000,
                duration_minutes: None,
                updated_at: 1700000005000,
                is_deleted: true,
            },
        ];
        storage.sessions = vec![SessionItem {
            id: "s1".to_string(),
            duration: 25,
            date_str: "2026-12-02".to_string(),
            completed_at: 1733126400000,
            project_id: Some("p1".to_string()),
        }];
        storage.settings.work_duration = 50;

        let exported = export_backup_json(&storage).unwrap();
        let parsed_val: Value = serde_json::from_str(&exported).unwrap();
        assert_eq!(parsed_val["version"], 1);
        assert_eq!(parsed_val["tasks"][0]["weeklyDays"], json!([1, 3, 5]));
        assert_eq!(
            parsed_val["tasks"][0]["subtasks"][0]["title"],
            "Write tests"
        );

        let local_prefs = DesktopSettings {
            is_dark_theme: true,
            always_on_top: true,
            ..Default::default()
        };

        let imported = import_backup_json(&exported, &local_prefs).unwrap();
        assert_eq!(imported.projects.len(), 1);
        assert_eq!(imported.projects[0].id, "p1");
        assert_eq!(imported.tasks.len(), 1);
        assert_eq!(imported.tasks[0].weekly_days_csv.as_deref(), Some("1,3,5"));
        assert!(imported.tasks[0].subtasks_json.contains("Write tests"));
        assert_eq!(imported.sessions.len(), 1);
        assert_eq!(imported.sessions[0].completed_at, 1733126400000);
        assert_eq!(imported.settings.work_duration, 50);
        assert!(imported.settings.is_dark_theme);
        assert!(imported.settings.always_on_top);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_import_android_v1_payload() {
        let android_json = r##"{
            "version": 1,
            "exportedAt": "2026-12-02T07:00:00Z",
            "projects": [
                { "id": "p-and", "name": "Reading", "color": "#7A5C38", "icon": "book", "pomodoros": 4 }
            ],
            "tasks": [
                {
                    "id": "t-and",
                    "title": "Read chapter 3",
                    "projectId": "p-and",
                    "estimatedPomos": 2,
                    "completedPomos": 0,
                    "completed": false,
                    "priority": "medium",
                    "scheduleType": "weekly",
                    "scheduledDate": null,
                    "weeklyDays": [0, 6],
                    "subtasks": [{"id": "sub1", "title": "Highlight", "completed": false}],
                    "createdAt": 1733120000000
                }
            ],
            "sessions": [
                {
                    "id": "sess-1",
                    "projectId": "p-and",
                    "duration": 30,
                    "completedAt": "2026-12-02T06:30:00Z",
                    "dateStr": "2026-12-02"
                }
            ],
            "settings": {
                "workDuration": 30,
                "shortBreakDuration": 5,
                "longBreakDuration": 15,
                "longBreakInterval": 4,
                "autoStartBreaks": true,
                "autoStartPomodoros": false,
                "soundscape": "rain",
                "soundVolume": 0.4,
                "dailyGoalHours": 5.0
            }
        }"##;

        let imported = import_backup_json(android_json, &DesktopSettings::default()).unwrap();
        assert_eq!(imported.projects.len(), 1);
        assert_eq!(imported.tasks.len(), 1);
        assert_eq!(imported.tasks[0].weekly_days_csv.as_deref(), Some("0,6"));
        assert!(imported.tasks[0].subtasks_json.contains("Highlight"));
        assert_eq!(imported.sessions.len(), 1);
        assert_eq!(imported.sessions[0].duration, 30);
        assert_eq!(imported.settings.work_duration, 30);
        assert!(imported.settings.auto_start_breaks);
    }
}
