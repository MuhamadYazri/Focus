use std::sync::Arc;

use axum::{
    extract::Request,
    http::{header, StatusCode},
    middleware::{self, Next},
    response::Response,
    routing::{get, post},
    Json, Router,
};
use serde_json::json;
use tokio::sync::RwLock;

use focus_desktop::data::{
    cloud_sync::{CloudSyncState, CloudSyncStatus},
    models::{now_ms, DesktopSettings, SessionItem, SyncPacket, SyncStateItem, TaskItem},
    storage::DesktopStorage,
};

fn make_storage(dir: &std::path::Path) -> Arc<RwLock<DesktopStorage>> {
    let mut st = DesktopStorage::with_dir(dir.to_path_buf());
    st.settings.is_dark_theme = true;
    st.settings.always_on_top = true;
    st.save_settings(st.settings.clone());
    Arc::new(RwLock::new(st))
}

#[tokio::test]
async fn test_offline_mutation_queues_cloud_dirty_and_clears_when_server_reachable() {
    let tmp = std::env::temp_dir().join(format!("focus_cloud_test_{}", now_ms()));
    let _ = std::fs::create_dir_all(&tmp);
    let storage = make_storage(&tmp);

    // Pick a closed local port to simulate offline / unreachable server
    let closed_listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = closed_listener.local_addr().unwrap().port();
    drop(closed_listener);

    let base_url = format!("http://127.0.0.1:{port}");
    {
        let mut st = storage.write().await;
        st.save_sync_state(SyncStateItem {
            cloud_server_url: Some(base_url.clone()),
            cloud_api_token: Some("test-secret".to_string()),
            cloud_sync_enabled: true,
            ..Default::default()
        });
    }

    let (cloud, _rx) = CloudSyncState::new(
        storage.clone(),
        "desktop-test-1".to_string(),
        "Desktop Test".to_string(),
    );

    // Local mutation while offline must set cloud_dirty = true
    {
        let mut st = storage.write().await;
        st.save_tasks(vec![TaskItem {
            id: "t-local".to_string(),
            title: "Offline task".to_string(),
            project_id: None,
            completed: false,
            estimated_pomos: 2,
            completed_pomos: 0,
            priority: "medium".to_string(),
            schedule_type: "today".to_string(),
            scheduled_date: None,
            weekly_days_csv: None,
            subtasks_json: "[]".to_string(),
            created_at: 1000,
            duration_minutes: Some(25),
            updated_at: 2000,
            is_deleted: false,
        }]);
        assert!(st.sync_state.cloud_dirty);
    }

    // Attempting sync while server is down keeps cloud_dirty = true and sets OfflineQueued
    let offline_res = cloud.sync_now_async().await;
    assert!(offline_res.is_err());
    assert_eq!(cloud.status_snapshot(), CloudSyncStatus::OfflineQueued);
    assert!(storage.read().await.sync_state.cloud_dirty);

    // Now start a mock cloud server on the same port
    async fn auth_mw(req: Request, next: Next) -> Result<Response, StatusCode> {
        let ok = req
            .headers()
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            == Some("Bearer test-secret");
        if ok {
            Ok(next.run(req).await)
        } else {
            Err(StatusCode::UNAUTHORIZED)
        }
    }

    async fn exchange_handler(Json(pkt): Json<SyncPacket>) -> Json<serde_json::Value> {
        let mut tasks = pkt.tasks;
        tasks.push(TaskItem {
            id: "t-remote".to_string(),
            title: "From Phone".to_string(),
            project_id: None,
            completed: false,
            estimated_pomos: 1,
            completed_pomos: 0,
            priority: "medium".to_string(),
            schedule_type: "today".to_string(),
            scheduled_date: None,
            weekly_days_csv: None,
            subtasks_json: "[]".to_string(),
            created_at: 1500,
            duration_minutes: Some(25),
            updated_at: 3000,
            is_deleted: false,
        });
        let sessions = vec![SessionItem {
            id: "s-remote".to_string(),
            duration: 25,
            date_str: "2026-12-01".to_string(),
            completed_at: 3000,
            project_id: None,
        }];
        let settings = DesktopSettings {
            work_duration: 50,
            is_dark_theme: false,
            always_on_top: false,
            updated_at: now_ms() + 10_000,
            ..Default::default()
        };

        Json(json!({
            "status": "ok",
            "serverRev": 7,
            "timestamp": now_ms(),
            "tasks": tasks,
            "projects": pkt.projects,
            "sessions": sessions,
            "settings": settings,
        }))
    }

    let app = Router::new()
        .route(
            "/api/sync/status",
            get(|| async { Json(json!({"status":"ok","serverRev":7})) }),
        )
        .route("/api/sync/exchange", post(exchange_handler))
        .route_layer(middleware::from_fn(auth_mw));

    let listener = tokio::net::TcpListener::bind(format!("127.0.0.1:{port}"))
        .await
        .unwrap();
    let srv_handle = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });

    let rev = cloud.sync_now_async().await.expect("sync should succeed");
    assert_eq!(rev, 7);
    assert_eq!(cloud.status_snapshot(), CloudSyncStatus::Synced);

    let st = storage.read().await;
    assert!(!st.sync_state.cloud_dirty);
    assert_eq!(st.sync_state.cloud_last_server_rev, 7);
    assert!(st.tasks.iter().any(|t| t.id == "t-local"));
    assert!(st.tasks.iter().any(|t| t.id == "t-remote"));
    assert!(st.sessions.iter().any(|s| s.id == "s-remote"));
    // Device-local settings must be preserved, shared work_duration updated
    assert_eq!(st.settings.work_duration, 50);
    assert!(st.settings.is_dark_theme);
    assert!(st.settings.always_on_top);

    srv_handle.abort();
    let _ = std::fs::remove_dir_all(&tmp);
}
