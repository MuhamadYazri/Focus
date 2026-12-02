use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use futures::StreamExt;
use serde::{Deserialize, Serialize};
use tokio::sync::{mpsc, watch, Mutex, RwLock};

use crate::data::merge::SyncMergeEngine;
use crate::data::models::{
    now_ms, DesktopSettings, ProjectItem, SessionItem, SyncPacket, TaskItem,
};
use crate::data::storage::DesktopStorage;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloudSyncStatus {
    Disabled,
    Synced,
    Syncing,
    OfflineQueued,
    AuthError,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ExchangeResponse {
    #[allow(dead_code)]
    status: String,
    server_rev: u64,
    #[serde(default)]
    dataset_epoch: u64,
    #[allow(dead_code)]
    timestamp: i64,
    #[serde(default)]
    tasks: Vec<TaskItem>,
    #[serde(default)]
    projects: Vec<ProjectItem>,
    #[serde(default)]
    sessions: Vec<SessionItem>,
    #[serde(default)]
    settings: Option<DesktopSettings>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StatusResponse {
    server_rev: u64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SseChangePayload {
    #[serde(default)]
    origin_device_id: String,
    #[allow(dead_code)]
    #[serde(default)]
    server_rev: u64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SseReadyPayload {
    #[serde(default)]
    server_rev: u64,
    #[serde(default)]
    dataset_epoch: u64,
}

pub struct CloudSyncState {
    pub storage: Arc<RwLock<DesktopStorage>>,
    pub device_id: String,
    pub device_name: String,
    status: std::sync::RwLock<CloudSyncStatus>,
    mutation_seq: AtomicU64,
    trigger_tx: mpsc::UnboundedSender<()>,
    config_tx: watch::Sender<u64>,
    ui_waker: OnceLock<Arc<dyn Fn() + Send + Sync>>,
    sync_mutex: Mutex<()>,
    http_client: reqwest::Client,
    sse_client: reqwest::Client,
}

impl CloudSyncState {
    pub fn new(
        storage: Arc<RwLock<DesktopStorage>>,
        device_id: String,
        device_name: String,
    ) -> (Arc<Self>, mpsc::UnboundedReceiver<()>) {
        let (trigger_tx, trigger_rx) = mpsc::unbounded_channel();
        let (config_tx, _) = watch::channel(0u64);
        let initial_status = storage
            .try_read()
            .ok()
            .map(|st| {
                if st.sync_state.cloud_sync_enabled {
                    if st.sync_state.cloud_dirty {
                        CloudSyncStatus::OfflineQueued
                    } else if st.sync_state.cloud_last_sync_time.is_some() {
                        CloudSyncStatus::Synced
                    } else {
                        CloudSyncStatus::OfflineQueued
                    }
                } else {
                    CloudSyncStatus::Disabled
                }
            })
            .unwrap_or(CloudSyncStatus::Disabled);

        let http_client = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(8))
            .timeout(Duration::from_secs(15))
            .build()
            .unwrap_or_default();
        let sse_client = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .build()
            .unwrap_or_default();

        let state = Arc::new(Self {
            storage,
            device_id,
            device_name,
            status: std::sync::RwLock::new(initial_status),
            mutation_seq: AtomicU64::new(0),
            trigger_tx,
            config_tx,
            ui_waker: OnceLock::new(),
            sync_mutex: Mutex::new(()),
            http_client,
            sse_client,
        });
        (state, trigger_rx)
    }

    pub fn set_ui_waker(&self, waker: Arc<dyn Fn() + Send + Sync>) {
        let _ = self.ui_waker.set(waker);
    }

    fn wake_ui(&self) {
        if let Some(w) = self.ui_waker.get() {
            w();
        }
    }

    pub fn status_snapshot(&self) -> CloudSyncStatus {
        *self.status.read().unwrap_or_else(|e| e.into_inner())
    }

    fn set_status(&self, next: CloudSyncStatus) {
        let mut guard = self.status.write().unwrap_or_else(|e| e.into_inner());
        if *guard != next {
            *guard = next;
            drop(guard);
            self.wake_ui();
        }
    }

    pub fn trigger_sync(&self) {
        self.mutation_seq.fetch_add(1, Ordering::AcqRel);
        let _ = self.trigger_tx.send(());
    }

    pub fn notify_config_changed(&self) {
        let next = self.config_tx.borrow().wrapping_add(1);
        let _ = self.config_tx.send(next);
        let _ = self.trigger_tx.send(());
    }

    pub fn get_cloud_qr_payload(url: &str, token: &str) -> String {
        let clean_url = url.trim().trim_end_matches('/');
        let clean_tok = token.trim();
        format!(
            "focus-cloud://?url={}&token={}",
            percent_encode(clean_url),
            percent_encode(clean_tok)
        )
    }

    pub async fn test_connection(&self, url: &str, token: &str) -> Result<u64, String> {
        let base = url.trim().trim_end_matches('/');
        let tok = token.trim();
        if base.is_empty() || tok.is_empty() {
            return Err("Server URL and API token are required".to_string());
        }
        let endpoint = format!("{base}/api/sync/status");
        let resp = self
            .http_client
            .get(&endpoint)
            .bearer_auth(tok)
            .send()
            .await
            .map_err(|e| format!("Network error: {e}"))?;
        if resp.status() == reqwest::StatusCode::UNAUTHORIZED {
            return Err("Unauthorized (401): check API token".to_string());
        }
        if !resp.status().is_success() {
            return Err(format!("Server returned HTTP {}", resp.status()));
        }
        let parsed: StatusResponse = resp
            .json()
            .await
            .map_err(|e| format!("Invalid status response: {e}"))?;
        Ok(parsed.server_rev)
    }

    pub async fn sync_now_async(&self) -> Result<u64, String> {
        self.sync_inner(false).await
    }

    /// Fast SSE pull: uses read-only `GET /api/sync/snapshot` when there are no local
    /// offline edits (`cloud_dirty == false`), or automatically upgrades to
    /// `POST /api/sync/exchange` whenever `cloud_dirty == true` so offline edits mix
    /// cleanly into the online server state.
    pub async fn pull_or_exchange_async(&self) -> Result<u64, String> {
        self.sync_inner(true).await
    }

    async fn sync_inner(&self, prefer_snapshot_if_clean: bool) -> Result<u64, String> {
        let _lock = self.sync_mutex.lock().await;
        let seq_before = self.mutation_seq.load(Ordering::Acquire);

        let (enabled, url_opt, token_opt, pending_replace, local_epoch, packet_opt) = {
            let st = self.storage.read().await;
            let cfg = &st.sync_state;
            let need_exchange =
                !prefer_snapshot_if_clean || cfg.cloud_dirty || cfg.cloud_pending_replace;
            let packet = if need_exchange {
                Some(SyncPacket {
                    device_id: self.device_id.clone(),
                    device_name: self.device_name.clone(),
                    timestamp: now_ms(),
                    tasks: st.tasks.clone(),
                    projects: st.projects.clone(),
                    sessions: st.sessions.clone(),
                    settings: Some(st.settings.clone()),
                })
            } else {
                None
            };
            (
                cfg.cloud_sync_enabled,
                cfg.cloud_server_url.clone(),
                cfg.cloud_api_token.clone(),
                cfg.cloud_pending_replace,
                cfg.cloud_dataset_epoch,
                packet,
            )
        };

        if !enabled {
            self.set_status(CloudSyncStatus::Disabled);
            return Err("Cloud sync disabled".to_string());
        }

        let Some(base_url) = url_opt
            .map(|u| u.trim().trim_end_matches('/').to_string())
            .filter(|u| !u.is_empty())
        else {
            self.set_status(CloudSyncStatus::Disabled);
            return Err("Cloud server URL not configured".to_string());
        };
        let Some(token) = token_opt
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty())
        else {
            self.set_status(CloudSyncStatus::Disabled);
            return Err("Cloud API token not configured".to_string());
        };

        self.set_status(CloudSyncStatus::Syncing);

        let resp = if let Some(packet) = packet_opt {
            let endpoint = if pending_replace {
                format!("{base_url}/api/sync/replace")
            } else {
                format!("{base_url}/api/sync/exchange")
            };
            let first = match self
                .http_client
                .post(&endpoint)
                .bearer_auth(&token)
                .json(&packet)
                .send()
                .await
            {
                Ok(r) => r,
                Err(e) => {
                    self.set_status(CloudSyncStatus::OfflineQueued);
                    return Err(format!("Network error: {e}"));
                }
            };
            if pending_replace && first.status() == reqwest::StatusCode::NOT_FOUND {
                let fallback = format!("{base_url}/api/sync/exchange");
                match self
                    .http_client
                    .post(&fallback)
                    .bearer_auth(&token)
                    .json(&packet)
                    .send()
                    .await
                {
                    Ok(r) => r,
                    Err(e) => {
                        self.set_status(CloudSyncStatus::OfflineQueued);
                        return Err(format!("Network error: {e}"));
                    }
                }
            } else {
                first
            }
        } else {
            let snap_endpoint = format!("{base_url}/api/sync/snapshot");
            let snap_res = match self
                .http_client
                .get(&snap_endpoint)
                .bearer_auth(&token)
                .send()
                .await
            {
                Ok(r) => r,
                Err(e) => {
                    self.set_status(CloudSyncStatus::OfflineQueued);
                    return Err(format!("Network error: {e}"));
                }
            };
            if snap_res.status() == reqwest::StatusCode::NOT_FOUND {
                let fallback_packet = {
                    let st = self.storage.read().await;
                    SyncPacket {
                        device_id: self.device_id.clone(),
                        device_name: self.device_name.clone(),
                        timestamp: now_ms(),
                        tasks: st.tasks.clone(),
                        projects: st.projects.clone(),
                        sessions: st.sessions.clone(),
                        settings: Some(st.settings.clone()),
                    }
                };
                let ex_endpoint = format!("{base_url}/api/sync/exchange");
                match self
                    .http_client
                    .post(&ex_endpoint)
                    .bearer_auth(&token)
                    .json(&fallback_packet)
                    .send()
                    .await
                {
                    Ok(r) => r,
                    Err(e) => {
                        self.set_status(CloudSyncStatus::OfflineQueued);
                        return Err(format!("Network error: {e}"));
                    }
                }
            } else {
                snap_res
            }
        };

        if resp.status() == reqwest::StatusCode::UNAUTHORIZED {
            self.set_status(CloudSyncStatus::AuthError);
            return Err("Unauthorized (401)".to_string());
        }
        if !resp.status().is_success() {
            let code = resp.status();
            self.set_status(CloudSyncStatus::OfflineQueued);
            return Err(format!("HTTP {code}"));
        }

        let ex: ExchangeResponse = match resp.json().await {
            Ok(v) => v,
            Err(e) => {
                self.set_status(CloudSyncStatus::OfflineQueued);
                return Err(format!("Invalid JSON: {e}"));
            }
        };

        let sync_ts = now_ms();
        let authoritative_replace =
            !pending_replace && ex.dataset_epoch > 0 && ex.dataset_epoch > local_epoch;
        let edited_mid_flight = self.mutation_seq.load(Ordering::Acquire) != seq_before;

        let (writes, disk_lock) = {
            let mut st = self.storage.write().await;
            let (next_tasks, next_projects, next_sessions, next_settings) = if authoritative_replace
            {
                let mut merged_settings = st.settings.clone();
                if let Some(remote_s) = ex.settings {
                    let local_dark = merged_settings.is_dark_theme;
                    let local_aot = merged_settings.always_on_top;
                    merged_settings = remote_s;
                    merged_settings.is_dark_theme = local_dark;
                    merged_settings.always_on_top = local_aot;
                }
                (ex.tasks, ex.projects, ex.sessions, merged_settings)
            } else {
                let incoming = SyncPacket {
                    device_id: "cloud-server".to_string(),
                    device_name: "Cloud Server".to_string(),
                    timestamp: sync_ts,
                    tasks: ex.tasks,
                    projects: ex.projects,
                    sessions: ex.sessions,
                    settings: ex.settings,
                };
                let merged = SyncMergeEngine::merge(
                    &st.tasks,
                    &st.projects,
                    &st.sessions,
                    &st.settings,
                    incoming,
                );
                (
                    merged.merged_tasks,
                    merged.merged_projects,
                    merged.merged_sessions,
                    merged.merged_settings,
                )
            };
            let mut next_sync = st.sync_state.clone();
            next_sync.cloud_dirty = edited_mid_flight;
            next_sync.cloud_pending_replace = false;
            next_sync.cloud_last_sync_time = Some(sync_ts);
            next_sync.cloud_last_server_rev = ex.server_rev;
            if ex.dataset_epoch > 0 {
                next_sync.cloud_dataset_epoch = ex.dataset_epoch;
            }
            let baseline = st.sync_baseline.clone();
            st.stage_resolved_sync(
                next_tasks,
                next_projects,
                next_sessions,
                next_settings,
                baseline,
                next_sync,
            )
        };

        self.set_status(CloudSyncStatus::Synced);
        self.wake_ui();
        DesktopStorage::flush_writes_async(writes, disk_lock).await;

        if edited_mid_flight {
            let _ = self.trigger_tx.send(());
        }
        Ok(ex.server_rev)
    }
}

pub async fn start_cloud_sync_worker(
    state: Arc<CloudSyncState>,
    mut trigger_rx: mpsc::UnboundedReceiver<()>,
) {
    let sse_state = state.clone();
    tokio::spawn(async move {
        run_sse_listener(sse_state).await;
    });

    let mut config_rx = state.config_tx.subscribe();
    let backoff_secs = [5u64, 15, 30, 60];
    let mut err_count = 0usize;

    // Initial startup sync if enabled and configured (always exchange to mix any offline edits)
    if should_attempt_sync(&state).await {
        match state.sync_now_async().await {
            Ok(_) => err_count = 0,
            Err(_) => err_count = 1,
        }
    }

    loop {
        let retry_sleep =
            if err_count > 0 && state.status_snapshot() == CloudSyncStatus::OfflineQueued {
                let secs = backoff_secs[(err_count - 1).min(backoff_secs.len() - 1)];
                Some(tokio::time::sleep(Duration::from_secs(secs)))
            } else {
                None
            };

        tokio::select! {
            msg = trigger_rx.recv() => {
                if msg.is_none() {
                    break;
                }
                // Short 250ms debounce for snappy live sync while coalescing rapid edits
                tokio::time::sleep(Duration::from_millis(250)).await;
                while trigger_rx.try_recv().is_ok() {}
            }
            changed = config_rx.changed() => {
                if changed.is_err() {
                    break;
                }
                err_count = 0;
            }
            _ = async {
                if let Some(s) = retry_sleep {
                    s.await;
                } else {
                    std::future::pending::<()>().await;
                }
            } => {}
        }

        if !should_attempt_sync(&state).await {
            err_count = 0;
            continue;
        }
        if state.status_snapshot() == CloudSyncStatus::AuthError {
            // Pause retries until user updates config
            continue;
        }

        match state.sync_now_async().await {
            Ok(_) => err_count = 0,
            Err(_) => {
                if state.status_snapshot() == CloudSyncStatus::AuthError {
                    err_count = 0;
                } else {
                    err_count = err_count.saturating_add(1);
                }
            }
        }
    }
}

async fn should_attempt_sync(state: &CloudSyncState) -> bool {
    let st = state.storage.read().await;
    st.sync_state.cloud_sync_enabled
        && st
            .sync_state
            .cloud_server_url
            .as_deref()
            .is_some_and(|u| !u.trim().is_empty())
        && st
            .sync_state
            .cloud_api_token
            .as_deref()
            .is_some_and(|t| !t.trim().is_empty())
}

async fn run_sse_listener(state: Arc<CloudSyncState>) {
    let mut config_rx = state.config_tx.subscribe();
    let backoff_secs = [3u64, 10, 30];
    let mut attempt = 0usize;

    loop {
        let cfg = {
            let st = state.storage.read().await;
            (
                st.sync_state.cloud_sync_enabled,
                st.sync_state.cloud_server_url.clone(),
                st.sync_state.cloud_api_token.clone(),
            )
        };

        let (enabled, Some(url), Some(token)) = (
            cfg.0,
            cfg.1
                .map(|s| s.trim().trim_end_matches('/').to_string())
                .filter(|s| !s.is_empty()),
            cfg.2
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty()),
        ) else {
            attempt = 0;
            if config_rx.changed().await.is_err() {
                break;
            }
            continue;
        };

        if !enabled {
            attempt = 0;
            if config_rx.changed().await.is_err() {
                break;
            }
            continue;
        }

        let events_url = format!("{url}/api/sync/events");
        let resp_res = tokio::select! {
            r = state.sse_client
                .get(&events_url)
                .bearer_auth(&token)
                .header(reqwest::header::ACCEPT, "text/event-stream")
                .send() => r,
            changed = config_rx.changed() => {
                if changed.is_err() {
                    break;
                }
                attempt = 0;
                continue;
            }
        };

        match resp_res {
            Ok(resp) if resp.status() == reqwest::StatusCode::UNAUTHORIZED => {
                state.set_status(CloudSyncStatus::AuthError);
                if config_rx.changed().await.is_err() {
                    break;
                }
                attempt = 0;
                continue;
            }
            Ok(resp) if resp.status().is_success() => {
                attempt = 0;
                let mut stream = resp.bytes_stream();
                let mut buf = String::new();
                let mut cur_event = String::new();
                let mut cur_data = String::new();

                loop {
                    let next_chunk = tokio::select! {
                        c = stream.next() => c,
                        changed = config_rx.changed() => {
                            if changed.is_err() {
                                return;
                            }
                            break;
                        }
                    };
                    let Some(Ok(bytes)) = next_chunk else {
                        break;
                    };
                    let text = String::from_utf8_lossy(&bytes);
                    buf.push_str(&text);
                    while let Some(pos) = buf.find('\n') {
                        let line = buf[..pos].trim_end_matches('\r').to_string();
                        buf.drain(..=pos);
                        if line.is_empty() {
                            if cur_event == "ready" && !cur_data.is_empty() {
                                if let Ok(evt) = serde_json::from_str::<SseReadyPayload>(&cur_data)
                                {
                                    let (dirty, pending_rep, local_rev, local_epoch) = {
                                        let st = state.storage.read().await;
                                        (
                                            st.sync_state.cloud_dirty,
                                            st.sync_state.cloud_pending_replace,
                                            st.sync_state.cloud_last_server_rev,
                                            st.sync_state.cloud_dataset_epoch,
                                        )
                                    };
                                    if dirty
                                        || pending_rep
                                        || evt.server_rev > local_rev
                                        || evt.dataset_epoch > local_epoch
                                    {
                                        let pull_state = state.clone();
                                        tokio::spawn(async move {
                                            let _ = pull_state.pull_or_exchange_async().await;
                                        });
                                    }
                                }
                            } else if cur_event == "change" && !cur_data.is_empty() {
                                if let Ok(evt) = serde_json::from_str::<SseChangePayload>(&cur_data)
                                {
                                    if evt.origin_device_id != state.device_id {
                                        let pull_state = state.clone();
                                        tokio::spawn(async move {
                                            let _ = pull_state.pull_or_exchange_async().await;
                                        });
                                    }
                                }
                            }
                            cur_event.clear();
                            cur_data.clear();
                        } else if let Some(ev) = line.strip_prefix("event:") {
                            cur_event = ev.trim().to_string();
                        } else if let Some(da) = line.strip_prefix("data:") {
                            if !cur_data.is_empty() {
                                cur_data.push('\n');
                            }
                            cur_data.push_str(da.trim());
                        }
                    }
                }
            }
            _ => {
                attempt = attempt.saturating_add(1);
            }
        }

        let wait = backoff_secs[attempt.saturating_sub(1).min(backoff_secs.len() - 1)];
        tokio::select! {
            _ = tokio::time::sleep(Duration::from_secs(wait)) => {}
            changed = config_rx.changed() => {
                if changed.is_err() {
                    break;
                }
                attempt = 0;
            }
        }
    }
}

fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for b in input.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            use std::fmt::Write as _;
            let _ = write!(out, "%{b:02X}");
        }
    }
    out
}
