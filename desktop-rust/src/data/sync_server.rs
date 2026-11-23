use axum::{
    extract::{ConnectInfo, State},
    http::StatusCode,
    response::sse::{Event, KeepAlive, Sse},
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    convert::Infallible,
    net::SocketAddr,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex, OnceLock,
    },
    time::Duration,
};
use tokio::sync::{broadcast, RwLock};
use tokio_stream::{wrappers::BroadcastStream, StreamExt};

use crate::data::{
    merge::{SyncMergeEngine, SyncPlan},
    models::{
        now_ms, DesktopSettings, ProjectItem, SessionItem, SyncChoice, SyncDiffItemView,
        SyncPacket, SyncStateItem, TaskItem,
    },
    storage::DesktopStorage,
};

#[derive(Debug, Clone)]
pub struct SseMessage {
    pub event: &'static str,
    pub data: String,
}

#[derive(Debug, Clone)]
pub struct PendingSyncReview {
    pub review_id: String,
    pub desktop_name: String,
    pub android_name: String,
    pub android_device_id: String,
    pub android_client_ip: Option<String>,
    pub plan: SyncPlan,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PendingSyncReviewSnapshot {
    pub review_id: String,
    pub desktop_name: String,
    pub android_name: String,
    pub auto_add_count: usize,
    pub diffs: Vec<SyncDiffItemView>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CommitReviewRequest {
    review_id: Option<String>,
    choices: HashMap<String, SyncChoice>,
}

pub struct SyncServerState {
    pub port: u16,
    pub device_id: String,
    pub device_name: String,
    pub pairing_token: String,
    pub storage: Arc<RwLock<DesktopStorage>>,
    pub sse_tx: broadcast::Sender<SseMessage>,
    is_listening: AtomicBool,
    error_seq: AtomicU64,
    last_error: Mutex<Option<String>>,
    pending_review: Mutex<Option<PendingSyncReview>>,
    pending_resolution: Mutex<Option<SyncPacket>>,
    desktop_awaiting_snapshot: AtomicBool,
    desktop_prompt_seq: AtomicU64,
    review_changed_seq: AtomicU64,
    desktop_sync_ok_seq: AtomicU64,
    ui_waker: OnceLock<Arc<dyn Fn() + Send + Sync>>,
}

impl SyncServerState {
    pub fn new(storage: Arc<RwLock<DesktopStorage>>, port: u16) -> Self {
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
            is_listening: AtomicBool::new(false),
            error_seq: AtomicU64::new(0),
            last_error: Mutex::new(None),
            pending_review: Mutex::new(None),
            pending_resolution: Mutex::new(None),
            desktop_awaiting_snapshot: AtomicBool::new(false),
            desktop_prompt_seq: AtomicU64::new(0),
            review_changed_seq: AtomicU64::new(0),
            desktop_sync_ok_seq: AtomicU64::new(0),
            ui_waker: OnceLock::new(),
        }
    }

    pub fn set_ui_waker(&self, waker: Arc<dyn Fn() + Send + Sync>) {
        let _ = self.ui_waker.set(waker);
    }

    pub fn wake_ui(&self) {
        if let Some(waker) = self.ui_waker.get() {
            waker();
        }
    }

    pub fn is_listening(&self) -> bool {
        self.is_listening.load(Ordering::Relaxed)
    }

    pub fn error_seq(&self) -> u64 {
        self.error_seq.load(Ordering::Relaxed)
    }

    pub fn desktop_prompt_seq(&self) -> u64 {
        self.desktop_prompt_seq.load(Ordering::Relaxed)
    }

    pub fn review_changed_seq(&self) -> u64 {
        self.review_changed_seq.load(Ordering::Relaxed)
    }

    pub fn desktop_sync_ok_seq(&self) -> u64 {
        self.desktop_sync_ok_seq.load(Ordering::Relaxed)
    }

    pub fn has_connected_sse_client(&self) -> bool {
        self.sse_tx.receiver_count() > 0
    }

    pub fn last_error(&self) -> Option<String> {
        self.last_error.lock().ok().and_then(|g| g.clone())
    }

    pub fn set_listening(&self, online: bool) {
        self.is_listening.store(online, Ordering::Relaxed);
        if online {
            if let Ok(mut g) = self.last_error.lock() {
                *g = None;
            }
        }
    }

    pub fn report_error(&self, err: impl Into<String>) {
        self.is_listening.store(false, Ordering::Relaxed);
        if let Ok(mut g) = self.last_error.lock() {
            *g = Some(err.into());
        }
        self.error_seq.fetch_add(1, Ordering::Relaxed);
        self.wake_ui();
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
        let _ = self.sse_tx.send(SseMessage {
            event: "change",
            data: msg,
        });
    }

    /// Asks the currently SSE-connected Android client to push a fresh snapshot for Desktop review.
    /// Returns `false` if no Android client is currently connected to the SSE stream.
    pub fn request_desktop_resync(&self) -> bool {
        if self.sse_tx.receiver_count() == 0 {
            return false;
        }
        self.desktop_awaiting_snapshot.store(true, Ordering::SeqCst);
        let msg = json!({ "timestamp": now_ms() }).to_string();
        let _ = self.sse_tx.send(SseMessage {
            event: "request_snapshot",
            data: msg,
        });
        true
    }

    pub fn pending_review_snapshot(&self) -> Option<PendingSyncReviewSnapshot> {
        self.pending_review.lock().ok().and_then(|guard| {
            guard.as_ref().map(|r| PendingSyncReviewSnapshot {
                review_id: r.review_id.clone(),
                desktop_name: r.desktop_name.clone(),
                android_name: r.android_name.clone(),
                auto_add_count: r.plan.auto_add_count,
                diffs: r.plan.diffs.iter().map(|d| d.view.clone()).collect(),
            })
        })
    }

    pub fn clear_pending_review(&self) {
        if let Ok(mut guard) = self.pending_review.lock() {
            *guard = None;
        }
        if let Ok(mut guard) = self.pending_resolution.lock() {
            *guard = None;
        }
        self.desktop_awaiting_snapshot
            .store(false, Ordering::SeqCst);
        self.review_changed_seq.fetch_add(1, Ordering::Relaxed);
        self.wake_ui();
    }

    pub async fn commit_sync_review(
        &self,
        expected_review_id: Option<&str>,
        choices: HashMap<String, SyncChoice>,
        from_desktop: bool,
    ) -> Result<SyncPacket, (StatusCode, String)> {
        let review = {
            let guard = self.pending_review.lock().map_err(|_| {
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Review lock poisoned".to_string(),
                )
            })?;
            let Some(ref r) = *guard else {
                return Err((StatusCode::NOT_FOUND, "No pending sync review".to_string()));
            };
            if let Some(exp) = expected_review_id {
                if !exp.is_empty() && exp != r.review_id {
                    return Err((
                        StatusCode::CONFLICT,
                        "Sync review has been superseded by newer changes".to_string(),
                    ));
                }
            }
            r.clone()
        };

        let commit_ts = now_ms();
        let resolved = SyncMergeEngine::resolve_sync_plan(&review.plan, &choices, commit_ts)
            .map_err(|e| (StatusCode::BAD_REQUEST, e))?;

        let outgoing = self
            .persist_resolved_state(
                resolved,
                review.android_name.clone(),
                review.android_device_id.clone(),
                review.android_client_ip.clone(),
                commit_ts,
            )
            .await;

        if let Ok(mut guard) = self.pending_review.lock() {
            *guard = None;
        }
        if let Ok(mut guard) = self.pending_resolution.lock() {
            *guard = if from_desktop {
                Some(outgoing.clone())
            } else {
                None
            };
        }
        self.desktop_awaiting_snapshot
            .store(false, Ordering::SeqCst);
        self.review_changed_seq.fetch_add(1, Ordering::Relaxed);

        if from_desktop {
            let _ = self.sse_tx.send(SseMessage {
                event: "resolved",
                data: json!({ "timestamp": commit_ts, "reviewId": review.review_id }).to_string(),
            });
        }
        self.wake_ui();

        Ok(outgoing)
    }

    async fn persist_resolved_state(
        &self,
        resolved: crate::data::merge::MergeResult,
        remote_name: String,
        remote_id: String,
        client_ip: Option<String>,
        sync_ts: i64,
    ) -> SyncPacket {
        let baseline = SyncMergeEngine::build_baseline(&resolved, sync_ts);
        let mut storage = self.storage.write().await;
        storage.save_merged_state(
            resolved.merged_tasks.clone(),
            resolved.merged_projects.clone(),
            resolved.merged_sessions.clone(),
            resolved.merged_settings.clone(),
        );
        storage.save_sync_baseline(baseline);
        let existing_ip = storage.sync_state.paired_client_ip.clone();
        storage.save_sync_state(SyncStateItem {
            paired_device_name: Some(remote_name),
            paired_device_id: Some(remote_id),
            paired_client_ip: client_ip.or(existing_ip),
            last_sync_time: Some(sync_ts),
        });
        drop(storage);
        self.wake_ui();

        SyncPacket {
            device_id: self.device_id.clone(),
            device_name: self.device_name.clone(),
            timestamp: sync_ts,
            tasks: resolved.merged_tasks,
            projects: resolved.merged_projects,
            sessions: resolved.merged_sessions,
            settings: Some(resolved.merged_settings),
        }
    }
}

pub fn create_sync_router(state: Arc<SyncServerState>) -> Router {
    Router::new()
        .route("/api/sync/status", get(handle_status))
        .route("/api/sync/pair", post(handle_pair))
        .route("/api/sync/exchange", post(handle_exchange))
        .route("/api/sync/diff", post(handle_diff))
        .route("/api/sync/commit", post(handle_commit))
        .route("/api/sync/resolution", get(handle_resolution))
        .route("/api/sync/events", get(handle_sse))
        .with_state(state)
}

pub async fn start_sync_server(
    state: Arc<SyncServerState>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let app = create_sync_router(state.clone());
    let addr = SocketAddr::from(([0, 0, 0, 0], state.port));
    let listener = match tokio::net::TcpListener::bind(addr).await {
        Ok(l) => l,
        Err(e) => {
            state.report_error(e.to_string());
            return Err(Box::new(e));
        }
    };
    state.set_listening(true);
    println!(
        "Focus-Desktop Sync Server listening on http://0.0.0.0:{}",
        state.port
    );

    if let Err(e) = axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await
    {
        state.report_error(e.to_string());
        return Err(Box::new(e));
    }

    Ok(())
}

fn parse_sync_packet(raw_body: &Value) -> (SyncPacket, bool) {
    let incoming: SyncPacket = match serde_json::from_value(raw_body.clone()) {
        Ok(packet) => packet,
        Err(err) => {
            eprintln!("[SyncServer] Warning: flexible parse fallback: {}", err);
            let dev_id = raw_body
                .get("deviceId")
                .and_then(|v| v.as_str())
                .unwrap_or("unknown")
                .to_string();
            let dev_name = raw_body
                .get("deviceName")
                .and_then(|v| v.as_str())
                .unwrap_or("Mobile")
                .to_string();
            let tasks: Vec<TaskItem> = raw_body
                .get("tasks")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .unwrap_or_default();
            let projects: Vec<ProjectItem> = raw_body
                .get("projects")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .unwrap_or_default();
            let sessions: Vec<SessionItem> = raw_body
                .get("sessions")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .unwrap_or_default();
            let settings: Option<DesktopSettings> = raw_body
                .get("settings")
                .and_then(|v| serde_json::from_value(v.clone()).ok());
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

    let incoming_has_daily_goal = raw_body
        .get("settings")
        .and_then(|s| s.get("dailyGoalHours"))
        .is_some_and(|v| !v.is_null());

    (incoming, incoming_has_daily_goal)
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
        drop(storage);
        state.wake_ui();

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
    let (incoming, incoming_has_daily_goal) = parse_sync_packet(&raw_body);

    let storage = state.storage.read().await;
    let mut merged = SyncMergeEngine::merge(
        &storage.tasks,
        &storage.projects,
        &storage.sessions,
        &storage.settings,
        incoming.clone(),
    );
    if !incoming_has_daily_goal {
        merged.merged_settings.daily_goal_hours = storage.settings.daily_goal_hours;
    }
    drop(storage);

    let client_ip = client_addr.map(|a| a.0.ip().to_string());
    let outgoing = state
        .persist_resolved_state(
            merged,
            incoming.device_name,
            incoming.device_id,
            client_ip,
            now_ms(),
        )
        .await;

    (StatusCode::OK, Json(outgoing))
}

async fn handle_diff(
    client_addr: Option<ConnectInfo<SocketAddr>>,
    State(state): State<Arc<SyncServerState>>,
    Json(raw_body): Json<Value>,
) -> (StatusCode, Json<Value>) {
    let (incoming, incoming_has_daily_goal) = parse_sync_packet(&raw_body);
    let requested_by_desktop = state
        .desktop_awaiting_snapshot
        .swap(false, Ordering::SeqCst);
    let client_ip = client_addr.map(|a| a.0.ip().to_string());

    let already_connected = {
        let storage = state.storage.read().await;
        storage.sync_baseline.has_baseline
    };

    if already_connected {
        let merged = {
            let storage = state.storage.read().await;
            let mut m = SyncMergeEngine::merge(
                &storage.tasks,
                &storage.projects,
                &storage.sessions,
                &storage.settings,
                incoming.clone(),
            );
            if !incoming_has_daily_goal {
                m.merged_settings.daily_goal_hours = storage.settings.daily_goal_hours;
            }
            m
        };
        let sync_ts = now_ms();
        let outgoing = state
            .persist_resolved_state(
                merged,
                incoming.device_name,
                incoming.device_id,
                client_ip,
                sync_ts,
            )
            .await;

        state.clear_pending_review();
        if requested_by_desktop {
            state.desktop_sync_ok_seq.fetch_add(1, Ordering::Relaxed);
            state.wake_ui();
        }

        return (
            StatusCode::OK,
            Json(json!({
                "status": "applied",
                "autoSyncedCount": 0,
                "packet": outgoing
            })),
        );
    }

    let plan = {
        let storage = state.storage.read().await;
        SyncMergeEngine::compute_sync_plan(
            &storage.sync_baseline,
            &storage.tasks,
            &storage.projects,
            &storage.sessions,
            &storage.settings,
            incoming.clone(),
            incoming_has_daily_goal,
        )
    };

    if plan.diffs.is_empty() {
        let sync_ts = now_ms();
        let resolved =
            SyncMergeEngine::resolve_sync_plan(&plan, &HashMap::new(), sync_ts).expect("no diffs");
        let outgoing = state
            .persist_resolved_state(
                resolved,
                incoming.device_name,
                incoming.device_id,
                client_ip,
                sync_ts,
            )
            .await;

        state.clear_pending_review();
        if requested_by_desktop {
            state.desktop_sync_ok_seq.fetch_add(1, Ordering::Relaxed);
            state.wake_ui();
        }

        return (
            StatusCode::OK,
            Json(json!({
                "status": "applied",
                "autoSyncedCount": plan.auto_add_count,
                "packet": outgoing
            })),
        );
    }

    let review_id = uuid::Uuid::new_v4().to_string();
    let diff_views: Vec<SyncDiffItemView> = plan.diffs.iter().map(|d| d.view.clone()).collect();
    let auto_add_count = plan.auto_add_count;
    let android_name = incoming.device_name.clone();

    if let Ok(mut guard) = state.pending_review.lock() {
        *guard = Some(PendingSyncReview {
            review_id: review_id.clone(),
            desktop_name: state.device_name.clone(),
            android_name: android_name.clone(),
            android_device_id: incoming.device_id.clone(),
            android_client_ip: client_ip.clone(),
            plan,
            created_at: now_ms(),
        });
    }

    // Record connected client's IP without mutating synced domain data
    {
        let mut storage = state.storage.write().await;
        let existing_ip = storage.sync_state.paired_client_ip.clone();
        let last_sync_time = storage.sync_state.last_sync_time;
        storage.save_sync_state(SyncStateItem {
            paired_device_name: Some(android_name.clone()),
            paired_device_id: Some(incoming.device_id),
            paired_client_ip: client_ip.or(existing_ip),
            last_sync_time,
        });
    }

    state.review_changed_seq.fetch_add(1, Ordering::Relaxed);
    if requested_by_desktop {
        state.desktop_prompt_seq.fetch_add(1, Ordering::Relaxed);
    }
    state.wake_ui();

    (
        StatusCode::OK,
        Json(json!({
            "status": "needs_review",
            "reviewId": review_id,
            "desktopName": state.device_name,
            "androidName": android_name,
            "autoAddCount": auto_add_count,
            "diffs": diff_views
        })),
    )
}

async fn handle_commit(
    State(state): State<Arc<SyncServerState>>,
    Json(req): Json<CommitReviewRequest>,
) -> (StatusCode, Json<Value>) {
    match state
        .commit_sync_review(req.review_id.as_deref(), req.choices, false)
        .await
    {
        Ok(packet) => (
            StatusCode::OK,
            Json(json!({
                "status": "applied",
                "packet": packet
            })),
        ),
        Err((status, msg)) => (status, Json(json!({ "error": msg }))),
    }
}

async fn handle_resolution(State(state): State<Arc<SyncServerState>>) -> Json<Value> {
    let taken = state
        .pending_resolution
        .lock()
        .ok()
        .and_then(|mut g| g.take());
    match taken {
        Some(packet) => Json(json!({
            "hasResolution": true,
            "packet": packet
        })),
        None => Json(json!({
            "hasResolution": false
        })),
    }
}

async fn handle_sse(
    State(state): State<Arc<SyncServerState>>,
) -> Sse<impl tokio_stream::Stream<Item = Result<Event, Infallible>>> {
    let rx = state.sse_tx.subscribe();

    // Send initial `event: ready` immediately, followed by live SSE events
    let init_stream = tokio_stream::once(Ok(Event::default().event("ready").data("{}")));
    let change_stream = BroadcastStream::new(rx).filter_map(|msg| match msg {
        Ok(m) => Some(Ok(Event::default().event(m.event).data(m.data))),
        Err(_) => None,
    });

    Sse::new(init_stream.chain(change_stream)).keep_alive(
        KeepAlive::new()
            .interval(Duration::from_secs(15))
            .event(Event::default().event("ping").data("{}")),
    )
}
