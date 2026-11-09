use axum::{
    extract::{ConnectInfo, State},
    http::StatusCode,
    response::sse::{Event, KeepAlive, Sse},
    routing::{get, post},
    Json, Router,
};
use serde_json::{json, Value};
use std::{convert::Infallible, net::SocketAddr, sync::Arc, time::Duration};
use tokio::sync::{broadcast, RwLock};
use tokio_stream::{wrappers::BroadcastStream, StreamExt};

use crate::data::{
    merge::SyncMergeEngine,
    models::{now_ms, DesktopSettings, ProjectItem, SessionItem, SyncPacket, SyncStateItem, TaskItem},
    storage::DesktopStorage,
};

pub struct SyncServerState {
    pub port: u16,
    pub device_id: String,
    pub device_name: String,
    pub pairing_token: String,
    pub storage: Arc<RwLock<DesktopStorage>>,
    pub sse_tx: broadcast::Sender<String>,
}

impl SyncServerState {
    pub fn new(
        storage: Arc<RwLock<DesktopStorage>>,
        port: u16,
    ) -> Self {
        let (sse_tx, _) = broadcast::channel(100);
        let device_id = uuid::Uuid::new_v4().to_string();
        let device_name = Self::get_host_device_name();
        let pairing_token = format!("{:06}", rand::random::<u32>() % 900_000 + 100_000);

        Self {
            port,
            device_id,
            device_name,
            pairing_token,
            storage,
            sse_tx,
        }
    }

    pub fn get_host_device_name() -> String {
        let host = hostname::get()
            .ok()
            .and_then(|h| h.into_string().ok())
            .unwrap_or_else(|| "Desktop".to_string());
        let os = std::env::consts::OS;
        format!("{} ({})", host, os)
    }

    pub fn get_lan_ip() -> String {
        if let Ok(ip) = local_ip_address::local_ip() {
            let s = ip.to_string();
            if s.starts_with("192.168.") || s.starts_with("10.") || s.starts_with("172.") {
                return s;
            }
        }
        "127.0.0.1".to_string()
    }

fn url_encode(input: &str) -> String {
    let mut out = String::new();
    for b in input.bytes() {
        if b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.' || b == b'~' {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

    pub fn get_pairing_qr_payload(&self) -> String {
        let ip = Self::get_lan_ip();
        let encoded_name = Self::url_encode(&self.device_name);
        format!(
            "focus://pair?ip={}&port={}&token={}&name={}&id={}",
            ip, self.port, self.pairing_token, encoded_name, self.device_id
        )
    }

    pub fn broadcast_change(&self) {
        let msg = json!({ "timestamp": now_ms() }).to_string();
        let _ = self.sse_tx.send(msg);
    }
}

pub fn create_sync_router(state: Arc<SyncServerState>) -> Router {
    Router::new()
        .route("/api/sync/status", get(handle_status))
        .route("/api/sync/pair", post(handle_pair))
        .route("/api/sync/exchange", post(handle_exchange))
        .route("/api/sync/events", get(handle_sse))
        .with_state(state)
}

pub async fn start_sync_server(state: Arc<SyncServerState>) -> Result<(), Box<dyn std::error::Error>> {
    let app = create_sync_router(state.clone());
    let addr = SocketAddr::from(([0, 0, 0, 0], state.port));
    let listener = tokio::net::TcpListener::bind(addr).await?;
    println!("Focus-Desktop Sync Server listening on http://0.0.0.0:{}", state.port);

    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await?;

    Ok(())
}

async fn handle_status(State(state): State<Arc<SyncServerState>>) -> Json<Value> {
    Json(json!({
        "status": "online",
        "deviceName": state.device_name,
        "deviceId": state.device_id,
        "port": state.port
    }))
}

async fn handle_pair(
    client_addr: Option<ConnectInfo<SocketAddr>>,
    State(state): State<Arc<SyncServerState>>,
    Json(body): Json<Value>,
) -> (StatusCode, Json<Value>) {
    let token = body.get("token").and_then(|v| v.as_str()).unwrap_or("");
    let remote_id = body.get("deviceId").and_then(|v| v.as_str()).unwrap_or("");
    let remote_name = body
        .get("deviceName")
        .and_then(|v| v.as_str())
        .unwrap_or("Mobile Device");

    let mut storage = state.storage.write().await;
    let already_paired = storage.sync_state.paired_device_id.as_deref() == Some(remote_id);

    if token == state.pairing_token || already_paired {
        let now = now_ms();
        let existing_ip = storage.sync_state.paired_client_ip.clone();
        let client_ip = client_addr.map(|a| a.0.ip().to_string()).or(existing_ip);
        storage.save_sync_state(SyncStateItem {
            paired_device_name: Some(remote_name.to_string()),
            paired_device_id: Some(remote_id.to_string()),
            paired_client_ip: client_ip,
            last_sync_time: Some(now),
        });

        (
            StatusCode::OK,
            Json(json!({
                "paired": true,
                "desktopId": state.device_id,
                "desktopName": state.device_name
            })),
        )
    } else {
        (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "Invalid pairing token" })),
        )
    }
}

async fn handle_exchange(
    client_addr: Option<ConnectInfo<SocketAddr>>,
    State(state): State<Arc<SyncServerState>>,
    Json(raw_body): Json<Value>,
) -> (StatusCode, Json<SyncPacket>) {
    let incoming: SyncPacket = match serde_json::from_value(raw_body.clone()) {
        Ok(packet) => packet,
        Err(err) => {
            eprintln!("[SyncServer] Warning: flexible parse fallback for exchange: {}", err);
            let dev_id = raw_body.get("deviceId").and_then(|v| v.as_str()).unwrap_or("unknown").to_string();
            let dev_name = raw_body.get("deviceName").and_then(|v| v.as_str()).unwrap_or("Mobile").to_string();
            let tasks: Vec<TaskItem> = raw_body.get("tasks").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
            let projects: Vec<ProjectItem> = raw_body.get("projects").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
            let sessions: Vec<SessionItem> = raw_body.get("sessions").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
            let settings: Option<DesktopSettings> = raw_body.get("settings").and_then(|v| serde_json::from_value(v.clone()).ok());
            SyncPacket {
                device_id: dev_id,
                device_name: dev_name,
                timestamp: now_ms(),
                tasks,
                projects,
                sessions,
                settings,
            }
        }
    };

    let mut storage = state.storage.write().await;

    let merged = SyncMergeEngine::merge(
        &storage.tasks,
        &storage.projects,
        &storage.sessions,
        &storage.settings,
        incoming.clone(),
    );

    // Save merged state without firing outgoing broadcast (loop breaker)
    storage.save_merged_state(
        merged.merged_tasks.clone(),
        merged.merged_projects.clone(),
        merged.merged_sessions.clone(),
        merged.merged_settings.clone(),
    );

    let existing_ip = storage.sync_state.paired_client_ip.clone();
    let client_ip = client_addr.map(|a| a.0.ip().to_string()).or(existing_ip);
    storage.save_sync_state(SyncStateItem {
        paired_device_name: Some(incoming.device_name),
        paired_device_id: Some(incoming.device_id),
        paired_client_ip: client_ip,
        last_sync_time: Some(now_ms()),
    });

    let outgoing = SyncPacket {
        device_id: state.device_id.clone(),
        device_name: state.device_name.clone(),
        timestamp: now_ms(),
        tasks: merged.merged_tasks,
        projects: merged.merged_projects,
        sessions: merged.merged_sessions,
        settings: Some(merged.merged_settings),
    };

    (StatusCode::OK, Json(outgoing))
}

async fn handle_sse(
    State(state): State<Arc<SyncServerState>>,
) -> Sse<impl tokio_stream::Stream<Item = Result<Event, Infallible>>> {
    let rx = state.sse_tx.subscribe();

    // Send initial `event: ready` immediately, followed by live `event: change`
    let init_stream = tokio_stream::once(Ok(Event::default().event("ready").data("{}")));
    let change_stream = BroadcastStream::new(rx).filter_map(|msg| match msg {
        Ok(data) => Some(Ok(Event::default().event("change").data(data))),
        Err(_) => None,
    });

    Sse::new(init_stream.chain(change_stream)).keep_alive(
        KeepAlive::new()
            .interval(Duration::from_secs(15))
            .event(Event::default().event("ping").data("{}")),
    )
}
