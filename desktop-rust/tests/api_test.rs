use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use serde_json::json;
use std::sync::Arc;
use tokio::sync::RwLock;
use tower::ServiceExt;

use focus_desktop::data::{
    models::{SyncPacket, TaskItem},
    storage::DesktopStorage,
    sync_server::{create_sync_router, SyncServerState},
};

#[tokio::test]
async fn test_api_status() {
    let tmp_dir = std::env::temp_dir().join("focus_test_api_status");
    let storage = Arc::new(RwLock::new(DesktopStorage::with_dir(tmp_dir)));
    let state = Arc::new(SyncServerState::new(storage, 54321));
    let app = create_sync_router(state);

    let response = app
        .oneshot(
            Request::builder()
                .uri("/api/sync/status")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn test_api_pair_and_exchange() {
    let tmp_dir = std::env::temp_dir().join("focus_test_api_pair");
    let storage = Arc::new(RwLock::new(DesktopStorage::with_dir(tmp_dir)));
    let state = Arc::new(SyncServerState::new(storage.clone(), 54321));
    let token = state.pairing_token.clone();
    let app = create_sync_router(state.clone());

    // 1. Pair with valid token
    let pair_body = json!({
        "token": token,
        "deviceId": "mobile-123",
        "deviceName": "Pixel 8 Pro"
    });

    let pair_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/sync/pair")
                .header("Content-Type", "application/json")
                .body(Body::from(pair_body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(pair_resp.status(), StatusCode::OK);

    // 2. Exchange data
    let task = TaskItem {
        id: "task-mobile-1".to_string(),
        title: "Test Task from Mobile".to_string(),
        project_id: None,
        completed: false,
        estimated_pomos: 2,
        completed_pomos: 0,
        priority: "high".to_string(),
        schedule_type: "today".to_string(),
        scheduled_date: None,
        weekly_days_csv: None,
        subtasks_json: "[]".to_string(),
        created_at: 1000,
        duration_minutes: Some(25),
        updated_at: 1000,
        is_deleted: false,
    };

    let packet = SyncPacket {
        device_id: "mobile-123".to_string(),
        device_name: "Pixel 8 Pro".to_string(),
        timestamp: 1000,
        tasks: vec![task],
        projects: vec![],
        sessions: vec![],
        settings: None,
    };

    let exchange_resp = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/sync/exchange")
                .header("Content-Type", "application/json")
                .body(Body::from(serde_json::to_string(&packet).unwrap()))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(exchange_resp.status(), StatusCode::OK);

    // Check storage has the task merged
    let st = storage.read().await;
    assert_eq!(st.tasks.len(), 1);
    assert_eq!(st.tasks[0].id, "task-mobile-1");
}

#[tokio::test]
async fn test_api_exchange_with_android_iso_and_null_payload() {
    let tmp_dir = std::env::temp_dir().join("focus_test_android_exchange");
    let storage = Arc::new(RwLock::new(DesktopStorage::with_dir(tmp_dir)));
    let state = Arc::new(SyncServerState::new(storage.clone(), 54321));
    let app = create_sync_router(state);

    // Exact payload shape produced by Android MobileSyncClient.kt line 240-290
    let android_payload = json!({
        "deviceId": "android-pixel-123",
        "deviceName": "Pixel 8 Pro (Android)",
        "timestamp": 1731000000000_i64,
        "tasks": [
            {
                "id": "android-task-1",
                "title": "Review Mobile PR",
                "projectId": null,
                "completed": false,
                "estimatedPomos": 2,
                "completedPomos": 0,
                "priority": "high",
                "scheduleType": "today",
                "scheduledDate": null,
                "weeklyDaysCsv": null,
                "subtasksJson": "[]",
                "createdAt": "2026-11-07T16:00:00Z",
                "durationMinutes": null,
                "updatedAt": 1731000000000_i64,
                "isDeleted": false
            }
        ],
        "projects": [
            {
                "id": "android-proj-1",
                "name": "Focus Mobile",
                "color": "#111111",
                "icon": "folder",
                "pomodoros": 3,
                "updatedAt": 1731000000000_i64,
                "isDeleted": false
            }
        ],
        "sessions": [
            {
                "id": "android-sess-1",
                "duration": 25,
                "dateStr": "2026-11-07",
                "completedAt": 1731001500000_i64,
                "projectId": null
            }
        ],
        "settings": {
            "workDuration": 25,
            "shortBreakDuration": 5,
            "longBreakDuration": 15,
            "autoStartBreaks": false,
            "autoStartPomodoros": false,
            "longBreakInterval": 4,
            "strictMode": false,
            "soundscape": "rain",
            "soundVolume": 0.5,
            "isDarkTheme": true,
            "updatedAt": 1731000000000_i64
        }
    });

    let resp = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/sync/exchange")
                .header("Content-Type", "application/json")
                .body(Body::from(android_payload.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();

    // Must return 200 OK without 422 Unprocessable Entity
    assert_eq!(resp.status(), StatusCode::OK);

    let st = storage.read().await;
    assert_eq!(st.tasks.len(), 1);
    assert_eq!(st.tasks[0].id, "android-task-1");
    assert_eq!(st.tasks[0].project_id, None);
    assert!(st.tasks[0].created_at > 0);
}

#[tokio::test]
async fn test_api_exchange_preserves_daily_goal_when_omitted() {
    let tmp_dir = std::env::temp_dir().join("focus_test_daily_goal_preserve");
    let _ = std::fs::remove_dir_all(&tmp_dir);
    let storage = Arc::new(RwLock::new(DesktopStorage::with_dir(tmp_dir.clone())));
    {
        let mut st = storage.write().await;
        let mut initial = st.settings.clone();
        initial.daily_goal_hours = 6.0;
        initial.updated_at = 1_000;
        st.settings = initial;
    }

    let state = Arc::new(SyncServerState::new(storage.clone(), 54321));

    // Newer packet WITHOUT dailyGoalHours must preserve desktop's 6.0
    let legacy_payload = json!({
        "deviceId": "android-legacy",
        "deviceName": "Legacy Android",
        "timestamp": 2_000_000_000_000_i64,
        "tasks": [],
        "projects": [],
        "sessions": [],
        "settings": {
            "workDuration": 30,
            "shortBreakDuration": 5,
            "longBreakDuration": 15,
            "autoStartBreaks": false,
            "autoStartPomodoros": false,
            "longBreakInterval": 4,
            "strictMode": false,
            "soundscape": "none",
            "soundVolume": 0.5,
            "isDarkTheme": false,
            "updatedAt": 2_000_000_000_000_i64
        }
    });

    let resp = create_sync_router(state.clone())
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/sync/exchange")
                .header("Content-Type", "application/json")
                .body(Body::from(legacy_payload.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    {
        let st = storage.read().await;
        assert_eq!(st.settings.work_duration, 30);
        assert!((st.settings.daily_goal_hours - 6.0).abs() < 0.001);
    }

    // Newer packet WITH dailyGoalHours updates it
    let explicit_payload = json!({
        "deviceId": "android-modern",
        "deviceName": "Modern Android",
        "timestamp": 3_000_000_000_000_i64,
        "tasks": [],
        "projects": [],
        "sessions": [],
        "settings": {
            "workDuration": 35,
            "shortBreakDuration": 5,
            "longBreakDuration": 15,
            "autoStartBreaks": false,
            "autoStartPomodoros": false,
            "longBreakInterval": 4,
            "strictMode": false,
            "soundscape": "none",
            "soundVolume": 0.5,
            "isDarkTheme": false,
            "dailyGoalHours": 5.5,
            "updatedAt": 3_000_000_000_000_i64
        }
    });

    let resp2 = create_sync_router(state)
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/sync/exchange")
                .header("Content-Type", "application/json")
                .body(Body::from(explicit_payload.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp2.status(), StatusCode::OK);
    {
        let st = storage.read().await;
        assert_eq!(st.settings.work_duration, 35);
        assert!((st.settings.daily_goal_hours - 5.5).abs() < 0.001);
    }

    let _ = std::fs::remove_dir_all(&tmp_dir);
}

fn make_task(id: &str, title: &str, updated_at: i64) -> TaskItem {
    TaskItem {
        id: id.to_string(),
        title: title.to_string(),
        project_id: None,
        completed: false,
        estimated_pomos: 1,
        completed_pomos: 0,
        priority: "medium".to_string(),
        schedule_type: "TODAY".to_string(),
        scheduled_date: None,
        weekly_days_csv: None,
        subtasks_json: "[]".to_string(),
        created_at: 1000,
        duration_minutes: None,
        updated_at,
        is_deleted: false,
    }
}

fn task_json(id: &str, title: &str, priority: &str, updated_at: i64) -> serde_json::Value {
    json!({
        "id": id,
        "title": title,
        "projectId": null,
        "completed": false,
        "estimatedPomos": 1,
        "completedPomos": 0,
        "priority": priority,
        "scheduleType": "TODAY",
        "scheduledDate": null,
        "weeklyDaysCsv": null,
        "subtasksJson": "[]",
        "createdAt": 1000,
        "durationMinutes": null,
        "updatedAt": updated_at,
        "isDeleted": false
    })
}

#[tokio::test]
async fn test_api_first_connect_reviews_then_already_connected_auto_syncs() {
    let tmp_dir = std::env::temp_dir().join("focus_test_api_diff_commit");
    let _ = std::fs::remove_dir_all(&tmp_dir);
    let storage = Arc::new(RwLock::new(DesktopStorage::with_dir(tmp_dir.clone())));
    {
        let mut st = storage.write().await;
        st.save_projects(vec![]);
        let mut settings = st.settings.clone();
        settings.updated_at = 500;
        st.save_settings(settings);
        st.save_tasks(vec![
            make_task("t-keep", "Keep me", 1000),
            make_task("t-desk-only", "Desktop initial task", 1000),
        ]);
    }

    let state = Arc::new(SyncServerState::new(storage.clone(), 54321));
    let app = create_sync_router(state.clone());

    // 1. First connect (!has_baseline) with differences -> needs_review
    let android_first = json!({
        "deviceId": "android-1",
        "deviceName": "Pixel 8",
        "timestamp": 2000,
        "tasks": [
            task_json("t-keep", "Keep me", "MEDIUM", 1000),
            task_json("t-phone-only", "Phone initial task", "HIGH", 2000)
        ],
        "projects": [],
        "sessions": [],
        "settings": {
            "workDuration": 25,
            "shortBreakDuration": 5,
            "longBreakDuration": 15,
            "autoStartBreaks": false,
            "autoStartPomodoros": false,
            "longBreakInterval": 4,
            "strictMode": false,
            "soundscape": "none",
            "soundVolume": 0.5,
            "isDarkTheme": false,
            "dailyGoalHours": 4.0,
            "updatedAt": 1000
        }
    });

    let diff_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/sync/diff")
                .header("Content-Type", "application/json")
                .body(Body::from(android_first.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(diff_resp.status(), StatusCode::OK);
    let diff_bytes = axum::body::to_bytes(diff_resp.into_body(), usize::MAX)
        .await
        .unwrap();
    let diff_json: serde_json::Value = serde_json::from_slice(&diff_bytes).unwrap();
    assert_eq!(diff_json["status"], "needs_review");
    let diffs = diff_json["diffs"].as_array().unwrap();
    assert!(diffs.iter().any(|d| d["key"] == "task:t-desk-only"));
    assert!(diffs.iter().any(|d| d["key"] == "task:t-phone-only"));

    // Commit first-connect review keeping Desktop's t-desk-only and Android's t-phone-only
    let review_id = diff_json["reviewId"].as_str().unwrap().to_string();
    let mut choices_map = serde_json::Map::new();
    for d in diffs {
        let key = d["key"].as_str().unwrap().to_string();
        let side = if key == "task:t-phone-only" {
            "android"
        } else {
            "desktop"
        };
        choices_map.insert(key, json!(side));
    }
    let commit_body = json!({
        "reviewId": review_id,
        "choices": choices_map
    });
    let commit_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/sync/commit")
                .header("Content-Type", "application/json")
                .body(Body::from(commit_body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(commit_resp.status(), StatusCode::OK);
    let commit_bytes = axum::body::to_bytes(commit_resp.into_body(), usize::MAX)
        .await
        .unwrap();
    let commit_json: serde_json::Value = serde_json::from_slice(&commit_bytes).unwrap();
    assert_eq!(commit_json["status"], "applied");
    {
        let st = storage.read().await;
        assert!(st.sync_baseline.has_baseline);
    }

    // 2. Already connected (has_baseline == true): Desktop soft-deletes t-desk-only
    //    AND Android edits t-keep + settings -> auto-syncs immediately with status == "applied"
    {
        let mut st = storage.write().await;
        let mut tasks = st.tasks.clone();
        if let Some(t) = tasks.iter_mut().find(|t| t.id == "t-desk-only") {
            t.is_deleted = true;
            t.updated_at = 5000;
        }
        st.save_tasks(tasks);
    }

    let newer_ts = focus_desktop::data::models::now_ms() + 60_000;
    let android_changes = json!({
        "deviceId": "android-1",
        "deviceName": "Pixel 8",
        "timestamp": newer_ts,
        "tasks": [
            task_json("t-keep", "Edited on Phone", "HIGH", newer_ts),
            task_json("t-desk-only", "Desktop initial task", "MEDIUM", 1000),
            task_json("t-phone-only", "Phone initial task", "HIGH", 2000)
        ],
        "projects": [],
        "sessions": [],
        "settings": {
            "workDuration": 30,
            "shortBreakDuration": 5,
            "longBreakDuration": 15,
            "autoStartBreaks": false,
            "autoStartPomodoros": false,
            "longBreakInterval": 4,
            "strictMode": false,
            "soundscape": "none",
            "soundVolume": 0.5,
            "isDarkTheme": false,
            "dailyGoalHours": 4.0,
            "updatedAt": newer_ts
        }
    });
    let auto_resp = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/sync/diff")
                .header("Content-Type", "application/json")
                .body(Body::from(android_changes.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(auto_resp.status(), StatusCode::OK);
    let auto_bytes = axum::body::to_bytes(auto_resp.into_body(), usize::MAX)
        .await
        .unwrap();
    let auto_json: serde_json::Value = serde_json::from_slice(&auto_bytes).unwrap();
    assert_eq!(auto_json["status"], "applied");
    let merged_tasks = auto_json["packet"]["tasks"].as_array().unwrap();
    assert!(merged_tasks
        .iter()
        .any(|t| t["id"] == "t-keep" && t["title"] == "Edited on Phone"));
    assert!(merged_tasks
        .iter()
        .any(|t| t["id"] == "t-desk-only" && t["isDeleted"] == true));
    assert_eq!(auto_json["packet"]["settings"]["workDuration"], 30);

    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[tokio::test]
async fn test_api_desktop_commit_queues_resolution_for_android() {
    use focus_desktop::data::models::SyncChoice;
    use std::collections::HashMap;

    let tmp_dir = std::env::temp_dir().join("focus_test_api_desktop_resolution");
    let _ = std::fs::remove_dir_all(&tmp_dir);
    let storage = Arc::new(RwLock::new(DesktopStorage::with_dir(tmp_dir.clone())));
    let settings_json = {
        let mut st = storage.write().await;
        st.save_projects(vec![]);
        st.save_tasks(vec![make_task("t-conf", "Desktop Title", 2000)]);
        serde_json::to_value(&st.settings).unwrap()
    };

    let state = Arc::new(SyncServerState::new(storage.clone(), 54321));
    let app = create_sync_router(state.clone());

    let android_conflict = json!({
        "deviceId": "android-1",
        "deviceName": "Pixel 8",
        "timestamp": 5000,
        "tasks": [
            task_json("t-conf", "Android Title", "MEDIUM", 5000)
        ],
        "projects": [],
        "sessions": [],
        "settings": settings_json
    });

    let diff_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/sync/diff")
                .header("Content-Type", "application/json")
                .body(Body::from(android_conflict.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    let diff_bytes = axum::body::to_bytes(diff_resp.into_body(), usize::MAX)
        .await
        .unwrap();
    let diff_json: serde_json::Value = serde_json::from_slice(&diff_bytes).unwrap();
    assert_eq!(diff_json["status"], "needs_review");
    let review_id = diff_json["reviewId"].as_str().unwrap().to_string();

    // Commit from Desktop side choosing older-timestamp Desktop title explicitly
    let mut choices = HashMap::new();
    choices.insert("task:t-conf".to_string(), SyncChoice::Desktop);
    state
        .commit_sync_review(Some(&review_id), choices, true)
        .await
        .unwrap();

    // First GET /api/sync/resolution returns the resolved packet
    let res1 = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/sync/resolution")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res1.status(), StatusCode::OK);
    let b1 = axum::body::to_bytes(res1.into_body(), usize::MAX)
        .await
        .unwrap();
    let j1: serde_json::Value = serde_json::from_slice(&b1).unwrap();
    assert_eq!(j1["hasResolution"], true);
    let tasks = j1["packet"]["tasks"].as_array().unwrap();
    assert_eq!(tasks[0]["title"], "Desktop Title");

    // Second GET /api/sync/resolution reports consumed
    let res2 = app
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/sync/resolution")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let b2 = axum::body::to_bytes(res2.into_body(), usize::MAX)
        .await
        .unwrap();
    let j2: serde_json::Value = serde_json::from_slice(&b2).unwrap();
    assert_eq!(j2["hasResolution"], false);

    let _ = std::fs::remove_dir_all(&tmp_dir);
}
