# Focus-Native: Rust Desktop Migration & Hybrid Sync Blueprint

This guide documents how to migrate the `:desktop` module from **Kotlin Compose Multiplatform (JVM)** to a featherweight **Native Rust Desktop Application**, while keeping the **Android (`:app`) Kotlin + Jetpack Compose** client 100% unchanged and fully compatible via P2P local sync and existing on-disk JSON data.

---

## 1. Architecture Overview & Compatibility Guarantee

Because Focus-Native's synchronization and local persistence are defined by clean wire and disk contracts, migrating Desktop to Rust requires **zero changes** to the Android app (`MobileSyncClient.kt`) and **zero data loss** for existing Desktop users:

1. **Zero-Migration Disk Compatibility (`DesktopStorage`)**:
   - The Rust client reads and writes the exact same JSON files (`tasks.json`, `projects.json`, `sessions.json`, `settings.json`, `sync_state.json`) in `~/.local/share/focus` (Linux), `%APPDATA%\Focus` (Windows), and `~/Library/Application Support/Focus` (macOS).
2. **1:1 P2P Wire Compatibility (`Port 54321`)**:
   - Exposes the exact same QR pairing URI (`focus://pair?ip=...&port=54321&token=...&name=...&id=...`).
   - Exposes the exact same 4 HTTP/SSE endpoints (`GET /api/sync/status`, `POST /api/sync/pair`, `POST /api/sync/exchange`, `GET /api/sync/events`).

```mermaid
flowchart LR
    subgraph Android["Android (:app) — Unchanged Kotlin/Compose"]
        AUI["Jetpack Compose (120 FPS)"]
        ADB["Room SQLite v4 + DataStore"]
        ASC["MobileSyncClient.kt (HTTP + SSE)"]
    end

    subgraph RustDesktop["Desktop (:desktop-rust) — Native Rust Binary (~12 MB)"]
        RUI["GPU UI (Iced / GPUI / Slint / Tauri v2)"]
        RAX["Axum + Tokio Server (:54321)"]
        RME["Rust LWW SyncMergeEngine"]
        RFS["Atomic JSON Storage (~/.local/share/focus)"]
        RAU["Rodio / Kira Audio + Tray Icon"]
    end

    ASC <-->|"1. POST /api/sync/pair & /exchange"| RAX
    RAX -->|"2. SSE event: change / ping"| ASC
    RAX <--> RME
    RME <--> RFS
```

---

## 2. Recommended Rust Crate Stack (`Cargo.toml`)

Create a new directory `desktop-rust/` at the repository root with the following `Cargo.toml`:

```toml
[package]
name = "focus-desktop"
version = "1.0.2"
edition = "2021"

[dependencies]
# Async Runtime & HTTP / SSE Sync Server (Replaces DesktopSyncServer.kt)
tokio = { version = "1.40", features = ["full"] }
axum = { version = "0.7", features = ["macros"] }
tokio-stream = { version = "0.1", features = ["sync"] }
tower-http = { version = "0.5", features = ["cors"] }
local-ip-address = "0.6"
hostname = "0.4"

# Serialization & Models (Replaces SyncModels.kt & Models.kt)
serde = { version = "1.0", features = ["derive"] }
serde_json = "1.0"
uuid = { version = "1.10", features = ["v4"] }
rand = "0.8"

# OS Paths, System Tray, Notifications & QR Code
dirs = "5.0"
qrcode = "0.14"
image = "0.25"
tray-icon = "0.19"
notify-rust = "4.11"

# Audio Engine (Replaces DesktopSoundEngine.kt)
rodio = { version = "0.19", features = ["vorbis", "wav"] }

# UI Framework (Choose Option A: Iced for pure Rust GPU UI, or Tauri v2)
iced = { version = "0.13", features = ["tokio", "canvas", "svg", "image"] }
```

---

## 3. Target Directory Structure

```text
desktop-rust/
├── Cargo.toml
├── assets/
│   ├── fonts/
│   │   ├── clash_display_bold.ttf
│   │   └── styro_black.ttf
│   └── audio/
│       ├── rain.ogg        # Can reuse Android's compressed .ogg files directly!
│       ├── forest.ogg
│       ├── waves.ogg
│       ├── cafe.ogg
│       └── clock.ogg
└── src/
    ├── main.rs             # Window, System Tray, and Tokio runtime bootstrap
    ├── data/
    │   ├── models.rs       # 1:1 camelCase JSON structs matching Kotlin
    │   ├── storage.rs      # Atomic read/write to ~/.local/share/focus/*.json
    │   ├── merge.rs        # Last-Write-Wins (LWW) SyncMergeEngine
    │   └── sync_server.rs  # Axum HTTP + SSE server on port 54321
    ├── service/
    │   ├── timer.rs        # Drift-compensated countdown & session logger
    │   └── audio.rs        # Gapless loop playback + synthesized zen chime
    └── ui/
        ├── theme.rs        # Paper & Ink palette (#ECECE8 / #121211)
        ├── timer_view.rs   # 2-tier Clash Display rolling digits
        ├── tasks_view.rs   # Editorial tasks list & quick entry
        ├── reports_view.rs # 7D capsule chart & KPIs
        └── profile_view.rs # Settings, Soundscapes & QR Pairing Modal
```

---

## 4. Step-by-Step Implementation Specification

### Step 1: 1:1 Wire-Compatible Data Models (`src/data/models.rs`)
Use `#[serde(rename_all = "camelCase")]` so every JSON field matches `SyncModels.kt` and `MobileSyncClient.kt` down to the exact character:

```rust
use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskItem {
    pub id: String,
    pub title: String,
    pub project_id: Option<String>,
    #[serde(default)]
    pub completed: bool,
    #[serde(default = "default_one")]
    pub estimated_pomos: i32,
    #[serde(default)]
    pub completed_pomos: i32,
    #[serde(default = "default_priority")]
    pub priority: String,
    #[serde(default = "default_schedule")]
    pub schedule_type: String,
    pub scheduled_date: Option<String>,
    pub weekly_days_csv: Option<String>,
    #[serde(default = "default_subtasks")]
    pub subtasks_json: String,
    #[serde(default = "now_ms")]
    pub created_at: i64,
    pub duration_minutes: Option<i32>,
    #[serde(default = "now_ms")]
    pub updated_at: i64,
    #[serde(default)]
    pub is_deleted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectItem {
    pub id: String,
    pub name: String,
    #[serde(default = "default_color")]
    pub color: String,
    #[serde(default = "default_icon")]
    pub icon: String,
    #[serde(default)]
    pub pomodoros: i32,
    #[serde(default = "now_ms")]
    pub updated_at: i64,
    #[serde(default)]
    pub is_deleted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionItem {
    pub id: String,
    pub duration: i32,
    pub date_str: String,
    #[serde(default = "now_ms")]
    pub completed_at: i64,
    pub project_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DesktopSettings {
    #[serde(default = "default_work")]
    pub work_duration: i32,
    #[serde(default = "default_short")]
    pub short_break_duration: i32,
    #[serde(default = "default_long")]
    pub long_break_duration: i32,
    #[serde(default)]
    pub auto_start_breaks: bool,
    #[serde(default)]
    pub auto_start_pomodoros: bool,
    #[serde(default = "default_interval")]
    pub long_break_interval: i32,
    #[serde(default)]
    pub strict_mode: bool,
    #[serde(default = "default_soundscape")]
    pub soundscape: String,
    #[serde(default = "default_volume")]
    pub sound_volume: f32,
    #[serde(default)]
    pub is_dark_theme: bool,
    #[serde(default = "now_ms")]
    pub updated_at: i64,
}

impl Default for DesktopSettings {
    fn default() -> Self {
        Self {
            work_duration: 25,
            short_break_duration: 5,
            long_break_duration: 15,
            auto_start_breaks: false,
            auto_start_pomodoros: false,
            long_break_interval: 4,
            strict_mode: false,
            soundscape: "none".into(),
            sound_volume: 0.6,
            is_dark_theme: false,
            updated_at: now_ms(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncStateItem {
    pub paired_device_name: Option<String>,
    pub paired_device_id: Option<String>,
    pub paired_client_ip: Option<String>,
    pub last_sync_time: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncPacket {
    pub device_id: String,
    pub device_name: String,
    pub timestamp: i64,
    #[serde(default)]
    pub tasks: Vec<TaskItem>,
    #[serde(default)]
    pub projects: Vec<ProjectItem>,
    #[serde(default)]
    pub sessions: Vec<SessionItem>,
    pub settings: Option<DesktopSettings>,
}

fn default_one() -> i32 { 1 }
fn default_priority() -> String { "medium".into() }
fn default_schedule() -> String { "today".into() }
fn default_subtasks() -> String { "[]".into() }
fn default_color() -> String { "#111111".into() }
fn default_icon() -> String { "folder".into() }
fn default_work() -> i32 { 25 }
fn default_short() -> i32 { 5 }
fn default_long() -> i32 { 15 }
fn default_interval() -> i32 { 4 }
fn default_soundscape() -> String { "none".into() }
fn default_volume() -> f32 { 0.6 }
```

---

### Step 2: Last-Write-Wins Merge Engine (`src/data/merge.rs`)
Port `SyncMergeEngine.kt` directly so concurrent edits, soft deletes (`is_deleted`), and completed sessions merge identically:

```rust
use std::collections::HashMap;
use crate::data::models::*;

pub struct MergeResult {
    pub merged_tasks: Vec<TaskItem>,
    pub merged_projects: Vec<ProjectItem>,
    pub merged_sessions: Vec<SessionItem>,
    pub merged_settings: DesktopSettings,
}

pub fn merge_sync_packet(
    local_tasks: &[TaskItem],
    local_projects: &[ProjectItem],
    local_sessions: &[SessionItem],
    local_settings: &DesktopSettings,
    incoming: SyncPacket,
) -> MergeResult {
    // 1. Merge Tasks (LWW on updated_at)
    let mut task_map: HashMap<String, TaskItem> = local_tasks
        .iter()
        .cloned()
        .map(|t| (t.id.clone(), t))
        .collect();

    for remote in incoming.tasks {
        match task_map.get(&remote.id) {
            Some(local) if remote.updated_at <= local.updated_at => {}
            _ => {
                task_map.insert(remote.id.clone(), remote);
            }
        }
    }
    let merged_tasks: Vec<TaskItem> = task_map.into_values().collect();

    // 2. Merge Projects (LWW on updated_at)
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

    // 4. Merge Settings (Newer updated_at wins)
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
```

---

### Step 3: Axum HTTP + SSE Sync Server (`src/data/sync_server.rs`)
Replaces `DesktopSyncServer.kt` on port `54321`, supporting instant `<5ms` Server-Sent Events (`event: ready`, `event: ping`, `event: change`) to `MobileSyncClient.kt`:

```rust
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
    merge::merge_sync_packet,
    models::{now_ms, SyncPacket, SyncStateItem},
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
    pub fn get_lan_ip() -> String {
        local_ip_address::local_ip()
            .map(|ip| ip.to_string())
            .unwrap_or_else(|_| "127.0.0.1".to_string())
    }

    pub fn get_pairing_qr_payload(&self) -> String {
        let ip = Self::get_lan_ip();
        format!(
            "focus://pair?ip={}&port={}&token={}&name={}&id={}",
            ip, self.port, self.pairing_token, self.device_name, self.device_id
        )
    }

    pub fn broadcast_change(&self) {
        let msg = json!({ "timestamp": now_ms() }).to_string();
        let _ = self.sse_tx.send(msg);
    }
}

pub async fn start_sync_server(state: Arc<SyncServerState>) {
    let app = Router::new()
        .route("/api/sync/status", get(handle_status))
        .route("/api/sync/pair", post(handle_pair))
        .route("/api/sync/exchange", post(handle_exchange))
        .route("/api/sync/events", get(handle_sse))
        .with_state(state.clone());

    let addr = SocketAddr::from(([0, 0, 0, 0], state.port));
    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await
    .unwrap();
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
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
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
        storage.save_sync_state(SyncStateItem {
            paired_device_name: Some(remote_name.to_string()),
            paired_device_id: Some(remote_id.to_string()),
            paired_client_ip: Some(addr.ip().to_string()),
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
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    State(state): State<Arc<SyncServerState>>,
    Json(incoming): Json<SyncPacket>,
) -> (StatusCode, Json<SyncPacket>) {
    let mut storage = state.storage.write().await;

    let merged = merge_sync_packet(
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

    storage.save_sync_state(SyncStateItem {
        paired_device_name: Some(incoming.device_name),
        paired_device_id: Some(incoming.device_id),
        paired_client_ip: Some(addr.ip().to_string()),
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

    // Send initial `event: ready` immediately, followed by live `event: change` events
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
```

---

### Step 4: Native Audio Engine (`src/service/audio.rs`)
Unlike Java Sound (`javax.sound.sampled`) which requires uncompressed 16-bit PCM `.wav` files, Rust's `rodio` decodes the exact same compressed Vorbis `.ogg` files used by Android (`app/src/main/res/raw/*.ogg`), reducing the Desktop binary size by **~35 MB**:

* **Ambient Loops (`rain`, `forest`, `waves`, `cafe`, `clock`)**: Wrap the `.ogg` decoder in `rodio::Source::repeat_infinite()` and control gain via `rodio::Sink::set_volume(volume)`.
* **Harmonic Completion Chime**: Implement a custom `rodio::Source` iterator generating the 9-note harmonic vibraphone sine waves (`528 Hz`, `660 Hz`, `792 Hz`, `1056 Hz`, etc.) with exponential decay—zero external audio assets required.

---

## 5. Migration Execution Checklist

- [ ] **Phase 1: Core & Headless Sync Verification**
  1. Initialize `desktop-rust/` with `cargo init`.
  2. Implement `models.rs`, `storage.rs`, `merge.rs`, and `sync_server.rs`.
  3. Run `cargo test` with the 4 test cases from `SyncMergeEngineTest.kt` (LWW task conflict, soft-delete tombstones, session union deduplication, QR URI format).
  4. Start the headless Rust server (`cargo run`), open the existing Android app (`:app`), scan the QR code or connect to port `54321`, and verify `<50ms` two-way sync.
- [ ] **Phase 2: Timer, Audio & System Tray**
  1. Symlink or copy `app/src/main/res/raw/*.ogg` into `desktop-rust/assets/audio/`.
  2. Implement `audio.rs` (`rodio`) and `timer.rs` (1s ticker with wall-clock timestamp drift compensation).
  3. Wire `tray-icon` and `notify-rust` so closing the main window hides to the system tray and updates the tooltip/menu live (`▶ 24:59 - Focus`).
- [ ] **Phase 3: Swiss Brutalist GPU UI**
  1. Load `clash_display_bold.ttf` and `styro_black.ttf` from `desktop/src/main/resources/font/`.
  2. Build the 4 tabs (`Timer`, `Tasks`, `Reports`, `Settings & Sync`) using the Paper & Ink color tokens (`#ECECE8` Light / `#121211` Dark).
- [ ] **Phase 4: Packaging & Retirement of `:desktop` JVM**
  1. Package native installers via `cargo-bundle` / `cargo-deb` / `AppImage` (producing a ~10–14 MB native binary with ~15–25 MB RAM usage).
  2. Remove `:desktop` from `settings.gradle` once parity is verified.
