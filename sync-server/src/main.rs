mod db;
mod merge;
mod models;
mod sse;

use std::convert::Infallible;
use std::sync::Arc;
use std::time::Duration;

use axum::{
    extract::{Request, State},
    http::{header, StatusCode},
    middleware::{self, Next},
    response::{
        sse::{Event, KeepAlive, Sse},
        IntoResponse, Response,
    },
    routing::{get, post},
    Json, Router,
};
use futures::stream::{self, Stream};
use serde_json::json;
use tokio_stream::{wrappers::BroadcastStream, StreamExt as _};
use tower_http::cors::{Any, CorsLayer};

use crate::db::SyncDb;
use crate::models::SyncPacket;
use crate::sse::{SseHub, SseReadyEvent};

#[derive(Clone)]
pub struct AppState {
    pub db: SyncDb,
    pub sse: SseHub,
    pub token: Arc<String>,
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

async fn bearer_auth(
    State(state): State<AppState>,
    req: Request,
    next: Next,
) -> Result<Response, StatusCode> {
    let auth_header = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok());
    let Some(header_val) = auth_header else {
        return Err(StatusCode::UNAUTHORIZED);
    };
    let Some(provided) = header_val.strip_prefix("Bearer ") else {
        return Err(StatusCode::UNAUTHORIZED);
    };
    if !constant_time_eq(provided.as_bytes(), state.token.as_bytes()) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    Ok(next.run(req).await)
}

async fn handle_health() -> impl IntoResponse {
    Json(json!({ "status": "ok" }))
}

async fn handle_status(State(state): State<AppState>) -> impl IntoResponse {
    let db = state.db.clone();
    match tokio::task::spawn_blocking(move || db.status()).await {
        Ok(Ok(st)) => (
            StatusCode::OK,
            Json(json!({
                "status": "ok",
                "serverRev": st.server_rev,
                "taskCount": st.task_count,
                "projectCount": st.project_count,
                "sessionCount": st.session_count,
            })),
        )
            .into_response(),
        Ok(Err(e)) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": e })),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": format!("join error: {e}") })),
        )
            .into_response(),
    }
}

async fn handle_snapshot(State(state): State<AppState>) -> impl IntoResponse {
    let db = state.db.clone();
    match tokio::task::spawn_blocking(move || db.snapshot()).await {
        Ok(Ok(resp)) => (StatusCode::OK, Json(resp)).into_response(),
        Ok(Err(e)) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": e })),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": format!("join error: {e}") })),
        )
            .into_response(),
    }
}

async fn handle_replace(
    State(state): State<AppState>,
    Json(packet): Json<SyncPacket>,
) -> impl IntoResponse {
    let origin_device_id = packet.device_id.clone();
    let db = state.db.clone();
    match tokio::task::spawn_blocking(move || db.replace(packet)).await {
        Ok(Ok(resp)) => {
            state
                .sse
                .publish_change(origin_device_id, resp.server_rev, resp.dataset_epoch);
            (StatusCode::OK, Json(resp)).into_response()
        }
        Ok(Err(e)) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": e })),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": format!("join error: {e}") })),
        )
            .into_response(),
    }
}

async fn handle_exchange(
    State(state): State<AppState>,
    Json(packet): Json<SyncPacket>,
) -> impl IntoResponse {
    let origin_device_id = packet.device_id.clone();
    let db = state.db.clone();
    match tokio::task::spawn_blocking(move || db.exchange(packet)).await {
        Ok(Ok((resp, changed))) => {
            if changed {
                state
                    .sse
                    .publish_change(origin_device_id, resp.server_rev, resp.dataset_epoch);
            }
            (StatusCode::OK, Json(resp)).into_response()
        }
        Ok(Err(e)) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": e })),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": format!("join error: {e}") })),
        )
            .into_response(),
    }
}

async fn handle_events(
    State(state): State<AppState>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let db = state.db.clone();
    let (initial_rev, initial_epoch) =
        tokio::task::spawn_blocking(move || db.current_rev_and_epoch())
            .await
            .ok()
            .and_then(|r| r.ok())
            .unwrap_or((0, 0));
    let ready_payload = serde_json::to_string(&SseReadyEvent {
        server_rev: initial_rev,
        dataset_epoch: initial_epoch,
    })
    .unwrap_or_default();
    let ready_stream = stream::once(async move {
        Ok::<Event, Infallible>(Event::default().event("ready").data(ready_payload))
    });

    let rx = state.sse.subscribe();
    let change_stream = BroadcastStream::new(rx).filter_map(|msg| match msg {
        Ok(evt) => {
            let data = serde_json::to_string(&evt).unwrap_or_default();
            Some(Ok::<Event, Infallible>(
                Event::default().event("change").data(data),
            ))
        }
        Err(_) => None,
    });

    Sse::new(ready_stream.chain(change_stream)).keep_alive(
        KeepAlive::new()
            .interval(Duration::from_secs(25))
            .text("keepalive"),
    )
}

pub fn build_router(state: AppState) -> Router {
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    let protected = Router::new()
        .route("/api/sync/status", get(handle_status))
        .route("/api/sync/snapshot", get(handle_snapshot))
        .route("/api/sync/exchange", post(handle_exchange))
        .route("/api/sync/replace", post(handle_replace))
        .route("/api/sync/events", get(handle_events))
        .route_layer(middleware::from_fn_with_state(state.clone(), bearer_auth));

    Router::new()
        .route("/api/health", get(handle_health))
        .merge(protected)
        .layer(cors)
        .with_state(state)
}

#[tokio::main]
async fn main() {
    let token = std::env::var("FOCUS_SYNC_TOKEN")
        .unwrap_or_default()
        .trim()
        .to_string();
    if token.is_empty() {
        eprintln!("FATAL: FOCUS_SYNC_TOKEN must be set and non-empty.");
        std::process::exit(1);
    }

    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(8080);
    let db_path = std::env::var("DB_PATH")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "/data/focus.db".to_string());

    let db = match SyncDb::open(&db_path) {
        Ok(db) => db,
        Err(e) => {
            eprintln!("FATAL: {e}");
            std::process::exit(1);
        }
    };

    let state = AppState {
        db,
        sse: SseHub::new(),
        token: Arc::new(token),
    };
    let app = build_router(state);

    let addr = format!("0.0.0.0:{port}");
    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .expect("failed to bind sync-server listener");
    println!("focus-sync-server listening on http://{addr} (db={db_path})");

    axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
        .expect("sync-server error");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{DesktopSettings, ProjectItem, SessionItem, TaskItem};
    use axum::body::Body;
    use http_body_util::BodyExt;
    use std::path::Path;
    use tower::ServiceExt;

    fn temp_db_path(name: &str) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("focus_sync_srv_test_{name}_{}", models::now_ms()));
        let _ = std::fs::create_dir_all(&dir);
        dir.join("focus.db")
    }

    fn make_state(db_path: &Path, token: &str) -> AppState {
        AppState {
            db: SyncDb::open(db_path).unwrap(),
            sse: SseHub::new(),
            token: Arc::new(token.to_string()),
        }
    }

    fn sample_task(id: &str, title: &str, updated_at: i64, is_deleted: bool) -> TaskItem {
        TaskItem {
            id: id.to_string(),
            title: title.to_string(),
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
            reminder_time: None,
            updated_at,
            is_deleted,
        }
    }

    #[tokio::test]
    async fn test_health_no_auth_and_sync_requires_bearer() {
        let db_path = temp_db_path("auth");
        let app = build_router(make_state(&db_path, "secret-tok"));

        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/health")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);

        let unauth = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/sync/status")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);

        let wrong = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/sync/status")
                    .header(header::AUTHORIZATION, "Bearer wrong-tok")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(wrong.status(), StatusCode::UNAUTHORIZED);

        let ok = app
            .oneshot(
                Request::builder()
                    .uri("/api/sync/status")
                    .header(header::AUTHORIZATION, "Bearer secret-tok")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ok.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn test_exchange_lww_tombstone_session_union_and_sqlite_persistence() {
        let db_path = temp_db_path("persist");
        let state1 = make_state(&db_path, "tok");
        let app1 = build_router(state1);

        let p1 = SyncPacket {
            device_id: "desktop-1".to_string(),
            device_name: "Desktop".to_string(),
            timestamp: 2000,
            tasks: vec![
                sample_task("t1", "Keep New", 2000, false),
                sample_task("t2", "To Delete", 1000, false),
            ],
            projects: vec![ProjectItem {
                id: "p1".to_string(),
                name: "Work".to_string(),
                color: "#C86D1E".to_string(),
                icon: "folder".to_string(),
                pomodoros: 1,
                updated_at: 1000,
                is_deleted: false,
            }],
            sessions: vec![SessionItem {
                id: "s1".to_string(),
                duration: 25,
                date_str: "2026-12-01".to_string(),
                completed_at: 1500,
                project_id: Some("p1".to_string()),
            }],
            settings: Some(DesktopSettings {
                work_duration: 45,
                short_break_duration: 10,
                long_break_duration: 20,
                auto_start_breaks: true,
                auto_start_pomodoros: false,
                long_break_interval: 4,
                strict_mode: false,
                soundscape: "rain".to_string(),
                sound_volume: 0.7,
                is_dark_theme: true,
                always_on_top: false,
                daily_goal_hours: 5.0,
                updated_at: 2000,
            }),
        };

        let res1 = app1
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/sync/exchange")
                    .header(header::AUTHORIZATION, "Bearer tok")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(serde_json::to_vec(&p1).unwrap()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res1.status(), StatusCode::OK);
        let body1 = res1.into_body().collect().await.unwrap().to_bytes();
        let ex1: crate::models::ExchangeResponse = serde_json::from_slice(&body1).unwrap();
        assert_eq!(ex1.server_rev, 1);

        // Reopen SQLite from disk and send older t1 + tombstone t2 + new session s2
        let state2 = make_state(&db_path, "tok");
        let mut rx = state2.sse.subscribe();
        let app2 = build_router(state2);

        let p2 = SyncPacket {
            device_id: "android-1".to_string(),
            device_name: "Android".to_string(),
            timestamp: 3000,
            tasks: vec![
                sample_task("t1", "Stale Title", 1500, false),
                sample_task("t2", "To Delete", 3000, true),
            ],
            projects: vec![],
            sessions: vec![SessionItem {
                id: "s2".to_string(),
                duration: 45,
                date_str: "2026-12-01".to_string(),
                completed_at: 2500,
                project_id: None,
            }],
            settings: None,
        };

        let res2 = app2
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/sync/exchange")
                    .header(header::AUTHORIZATION, "Bearer tok")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(serde_json::to_vec(&p2).unwrap()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res2.status(), StatusCode::OK);
        let body2 = res2.into_body().collect().await.unwrap().to_bytes();
        let ex2: crate::models::ExchangeResponse = serde_json::from_slice(&body2).unwrap();
        assert_eq!(ex2.server_rev, 2);
        assert_eq!(
            ex2.tasks.iter().find(|t| t.id == "t1").unwrap().title,
            "Keep New"
        );
        assert!(ex2.tasks.iter().find(|t| t.id == "t2").unwrap().is_deleted);
        assert_eq!(ex2.sessions.len(), 2);
        assert_eq!(ex2.settings.unwrap().work_duration, 45);

        let sse_evt = rx.try_recv().expect("expected SSE change broadcast");
        assert_eq!(sse_evt.origin_device_id, "android-1");
        assert_eq!(sse_evt.server_rev, 2);
    }

    #[tokio::test]
    async fn test_snapshot_and_no_ping_pong_on_case_or_local_settings() {
        let db_path = temp_db_path("snapshot_pingpong");
        let state = make_state(&db_path, "tok");
        let mut rx = state.sse.subscribe();
        let app = build_router(state);

        let p1 = SyncPacket {
            device_id: "desktop-1".to_string(),
            device_name: "Desktop".to_string(),
            timestamp: 2000,
            tasks: vec![sample_task("t1", "Focus", 2000, false)],
            projects: vec![],
            sessions: vec![],
            settings: Some(DesktopSettings {
                work_duration: 50,
                short_break_duration: 10,
                long_break_duration: 20,
                auto_start_breaks: true,
                auto_start_pomodoros: false,
                long_break_interval: 4,
                strict_mode: false,
                soundscape: "none".to_string(),
                sound_volume: 0.6,
                is_dark_theme: true,
                always_on_top: true,
                daily_goal_hours: 6.0,
                updated_at: 2000,
            }),
        };

        let res1 = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/sync/exchange")
                    .header(header::AUTHORIZATION, "Bearer tok")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(serde_json::to_vec(&p1).unwrap()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res1.status(), StatusCode::OK);
        let _ = rx.try_recv().expect("initial rev 1 broadcast");

        // Android sends same task with UPPERCASE priority and only device-local settings changed
        let mut t1_upper = sample_task("t1", "Focus", 2000, false);
        t1_upper.priority = "MEDIUM".to_string();
        let p2 = SyncPacket {
            device_id: "android-1".to_string(),
            device_name: "Android".to_string(),
            timestamp: 3000,
            tasks: vec![t1_upper],
            projects: vec![],
            sessions: vec![],
            settings: Some(DesktopSettings {
                work_duration: 50,
                short_break_duration: 10,
                long_break_duration: 20,
                auto_start_breaks: true,
                auto_start_pomodoros: false,
                long_break_interval: 4,
                strict_mode: false,
                soundscape: "none".to_string(),
                sound_volume: 0.6,
                is_dark_theme: false,
                always_on_top: false,
                daily_goal_hours: 6.0,
                updated_at: 3000,
            }),
        };
        let res2 = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/sync/exchange")
                    .header(header::AUTHORIZATION, "Bearer tok")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(serde_json::to_vec(&p2).unwrap()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res2.status(), StatusCode::OK);
        let body2 = res2.into_body().collect().await.unwrap().to_bytes();
        let ex2: crate::models::ExchangeResponse = serde_json::from_slice(&body2).unwrap();
        assert_eq!(
            ex2.server_rev, 1,
            "must not bump rev on priority case or local-only settings"
        );
        assert!(
            rx.try_recv().is_err(),
            "must not emit ping-pong SSE broadcast"
        );

        // GET /api/sync/snapshot returns canonical state
        let snap = app
            .oneshot(
                Request::builder()
                    .method("GET")
                    .uri("/api/sync/snapshot")
                    .header(header::AUTHORIZATION, "Bearer tok")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(snap.status(), StatusCode::OK);
        let snap_body = snap.into_body().collect().await.unwrap().to_bytes();
        let snap_ex: crate::models::ExchangeResponse = serde_json::from_slice(&snap_body).unwrap();
        assert_eq!(snap_ex.server_rev, 1);
        assert_eq!(snap_ex.tasks.len(), 1);
    }

    #[tokio::test]
    async fn test_replace_wipes_old_sessions_and_bumps_dataset_epoch() {
        let db_path = temp_db_path("replace_epoch");
        let state = make_state(&db_path, "tok");
        let mut rx = state.sse.subscribe();
        let app = build_router(state);

        let p1 = SyncPacket {
            device_id: "desktop-1".to_string(),
            device_name: "Desktop".to_string(),
            timestamp: 1000,
            tasks: vec![sample_task("old-t", "Old", 1000, false)],
            projects: vec![],
            sessions: vec![SessionItem {
                id: "old-s".to_string(),
                duration: 25,
                date_str: "2026-12-01".to_string(),
                completed_at: 1000,
                project_id: None,
            }],
            settings: None,
        };
        let _ = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/sync/exchange")
                    .header(header::AUTHORIZATION, "Bearer tok")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(serde_json::to_vec(&p1).unwrap()))
                    .unwrap(),
            )
            .await
            .unwrap();
        let _ = rx.try_recv().unwrap();

        let p_rep = SyncPacket {
            device_id: "android-1".to_string(),
            device_name: "Android".to_string(),
            timestamp: 2000,
            tasks: vec![sample_task("new-t", "Restored", 2000, false)],
            projects: vec![],
            sessions: vec![SessionItem {
                id: "new-s".to_string(),
                duration: 60,
                date_str: "2026-12-02".to_string(),
                completed_at: 2000,
                project_id: None,
            }],
            settings: None,
        };
        let res = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/sync/replace")
                    .header(header::AUTHORIZATION, "Bearer tok")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(serde_json::to_vec(&p_rep).unwrap()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let body = res.into_body().collect().await.unwrap().to_bytes();
        let ex: crate::models::ExchangeResponse = serde_json::from_slice(&body).unwrap();
        assert!(ex.dataset_epoch > 0);
        assert_eq!(ex.tasks.len(), 1);
        assert_eq!(ex.tasks[0].id, "new-t");
        assert_eq!(ex.sessions.len(), 1);
        assert_eq!(ex.sessions[0].id, "new-s");
        let evt = rx.try_recv().expect("expected SSE broadcast on replace");
        assert_eq!(evt.dataset_epoch, ex.dataset_epoch);
    }
}
