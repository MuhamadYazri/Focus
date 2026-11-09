use std::sync::Arc;
use tokio::sync::RwLock;
use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use tower::ServiceExt;
use serde_json::json;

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

