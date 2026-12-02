use focus_core::{
    data::{
        cloud_sync::{start_cloud_sync_worker, CloudSyncState},
        models::{DesktopSettings, ProjectItem, SessionItem, TaskItem},
        storage::DesktopStorage,
        sync_server::{start_sync_server, SyncServerState},
    },
    service::{
        audio::DesktopAudioEngine,
        timer::{DesktopTimerEngine, TimerEvent, TimerMode, TimerState},
    },
};
use serde::Serialize;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::sync::RwLock;

pub struct AppBackend {
    pub storage: Arc<RwLock<DesktopStorage>>,
    pub audio: Arc<DesktopAudioEngine>,
    pub timer: Arc<DesktopTimerEngine>,
    pub sync_server: Arc<SyncServerState>,
    pub cloud_sync: Arc<CloudSyncState>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TimerSnapshot {
    pub mode: String,
    pub time_left: u32,
    pub total_secs: u32,
    pub is_running: bool,
    pub cycle_count: u32,
    pub active_task_title: Option<String>,
}

impl TimerSnapshot {
    fn from_state(st: &TimerState, settings: &DesktopSettings) -> Self {
        let total_secs = match st.mode {
            TimerMode::Work => st
                .active_work_total_secs
                .or_else(|| {
                    st.active_task
                        .as_ref()
                        .and_then(|t| t.duration_minutes)
                        .map(|m| (m.max(1) as u32) * 60)
                })
                .unwrap_or_else(|| (settings.work_duration.max(1) as u32) * 60),
            TimerMode::ShortBreak => (settings.short_break_duration.max(1) as u32) * 60,
            TimerMode::LongBreak => (settings.long_break_duration.max(1) as u32) * 60,
        };
        Self {
            mode: st.mode.as_str().to_string(),
            time_left: st.time_left,
            total_secs,
            is_running: st.is_running,
            cycle_count: st.cycle_count,
            active_task_title: st.active_task.as_ref().map(|t| t.title.clone()),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BootstrapPayload {
    pub timer: TimerSnapshot,
    pub settings: DesktopSettings,
    pub tasks: Vec<TaskItem>,
    pub projects: Vec<ProjectItem>,
    pub sessions: Vec<SessionItem>,
    pub mini_visible: bool,
}

#[tauri::command]
async fn get_bootstrap(
    app: AppHandle,
    backend: State<'_, AppBackend>,
) -> Result<BootstrapPayload, String> {
    let timer_state = backend.timer.get_state().await;
    let storage = backend.storage.read().await;
    let mini_visible = app
        .get_webview_window("mini-island")
        .and_then(|w| w.is_visible().ok())
        .unwrap_or(false);

    Ok(BootstrapPayload {
        timer: TimerSnapshot::from_state(&timer_state, &storage.settings),
        settings: storage.settings.clone(),
        tasks: storage.tasks.clone(),
        projects: storage.projects.clone(),
        sessions: storage.sessions.clone(),
        mini_visible,
    })
}

#[tauri::command]
async fn timer_toggle(backend: State<'_, AppBackend>) -> Result<TimerSnapshot, String> {
    backend.timer.toggle_play().await;
    let st = backend.timer.get_state().await;
    let settings = backend.storage.read().await.settings.clone();
    Ok(TimerSnapshot::from_state(&st, &settings))
}

#[tauri::command]
async fn timer_restart(backend: State<'_, AppBackend>) -> Result<TimerSnapshot, String> {
    backend.timer.restart().await;
    let st = backend.timer.get_state().await;
    let settings = backend.storage.read().await.settings.clone();
    Ok(TimerSnapshot::from_state(&st, &settings))
}

#[tauri::command]
async fn timer_skip(backend: State<'_, AppBackend>) -> Result<TimerSnapshot, String> {
    backend.timer.skip().await;
    let st = backend.timer.get_state().await;
    let settings = backend.storage.read().await.settings.clone();
    Ok(TimerSnapshot::from_state(&st, &settings))
}

#[tauri::command]
async fn timer_set_mode(
    mode: String,
    backend: State<'_, AppBackend>,
) -> Result<TimerSnapshot, String> {
    let parsed = match mode.as_str() {
        "short_break" => TimerMode::ShortBreak,
        "long_break" => TimerMode::LongBreak,
        _ => TimerMode::Work,
    };
    backend.timer.set_mode(parsed).await;
    let st = backend.timer.get_state().await;
    let settings = backend.storage.read().await.settings.clone();
    Ok(TimerSnapshot::from_state(&st, &settings))
}

#[tauri::command]
async fn set_dark_theme(
    is_dark: bool,
    app: AppHandle,
    backend: State<'_, AppBackend>,
) -> Result<(), String> {
    {
        let mut storage = backend.storage.write().await;
        let mut next = storage.settings.clone();
        next.is_dark_theme = is_dark;
        storage.save_settings(next);
    }
    let _ = app.emit("theme-changed", is_dark);
    Ok(())
}

#[tauri::command]
async fn set_mini_island_visible(visible: bool, app: AppHandle) -> Result<bool, String> {
    let mini = app
        .get_webview_window("mini-island")
        .ok_or_else(|| "mini-island window not found".to_string())?;
    if visible {
        let _ = mini.set_always_on_top(true);
        mini.show().map_err(|e| e.to_string())?;
    } else {
        mini.hide().map_err(|e| e.to_string())?;
    }
    let _ = app.emit("mini-visibility-changed", visible);
    Ok(visible)
}

#[tauri::command]
async fn focus_main_window(app: AppHandle) -> Result<(), String> {
    if let Some(main) = app.get_webview_window("main") {
        let _ = main.unminimize();
        let _ = main.show();
        let _ = main.set_focus();
    }
    Ok(())
}

pub fn run() {
    let storage = Arc::new(RwLock::new(DesktopStorage::new()));
    let audio = Arc::new(DesktopAudioEngine::new());
    let timer = Arc::new(DesktopTimerEngine::new(storage.clone(), audio.clone()));

    let sync_server = Arc::new(SyncServerState::new(storage.clone(), 54321));
    let (cloud_sync, cloud_rx) = CloudSyncState::new(
        storage.clone(),
        sync_server.device_id.clone(),
        sync_server.device_name.clone(),
    );

    let backend = AppBackend {
        storage: storage.clone(),
        audio,
        timer: timer.clone(),
        sync_server: sync_server.clone(),
        cloud_sync: cloud_sync.clone(),
    };

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(backend)
        .setup(move |app| {
            let handle = app.handle().clone();

            // Spawn LAN P2P sync server
            let sync_server_bg = sync_server.clone();
            tauri::async_runtime::spawn(async move {
                if let Err(e) = start_sync_server(sync_server_bg).await {
                    eprintln!("LAN sync server error: {e}");
                }
            });

            // Spawn Cloud Sync worker (SSE + debounced push)
            let cloud_sync_bg = cloud_sync.clone();
            tauri::async_runtime::spawn(async move {
                start_cloud_sync_worker(cloud_sync_bg, cloud_rx).await;
            });

            // Forward timer events to all Tauri windows (main + mini-island)
            let mut rx = timer.subscribe();
            let timer_bg = timer.clone();
            let storage_bg = storage.clone();
            tauri::async_runtime::spawn(async move {
                while let Ok(evt) = rx.recv().await {
                    match evt {
                        TimerEvent::Tick { .. } | TimerEvent::StateChanged(_) => {
                            let st = timer_bg.get_state().await;
                            let settings = storage_bg.read().await.settings.clone();
                            let snap = TimerSnapshot::from_state(&st, &settings);
                            let _ = handle.emit("timer-state", snap);
                        }
                        TimerEvent::SessionFinished {
                            title,
                            message,
                            duration_mins,
                            ..
                        } => {
                            let st = timer_bg.get_state().await;
                            let settings = storage_bg.read().await.settings.clone();
                            let snap = TimerSnapshot::from_state(&st, &settings);
                            let _ = handle.emit("timer-state", snap);
                            let _ = handle.emit(
                                "session-finished",
                                serde_json::json!({
                                    "title": title,
                                    "message": message,
                                    "durationMins": duration_mins
                                }),
                            );
                        }
                    }
                }
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_bootstrap,
            timer_toggle,
            timer_restart,
            timer_skip,
            timer_set_mode,
            set_dark_theme,
            set_mini_island_visible,
            focus_main_window,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Focus Desktop (Tauri)");
}
