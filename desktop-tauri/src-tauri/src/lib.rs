use focus_core::{
    data::{
        cloud_sync::{start_cloud_sync_worker, CloudSyncState},
        models::{now_ms, DesktopSettings, ProjectItem, SessionItem, SyncStateItem, TaskItem},
        storage::DesktopStorage,
        sync_server::{start_sync_server, SyncServerState},
    },
    service::{
        audio::DesktopAudioEngine,
        timer::{DesktopTimerEngine, TimerEvent, TimerMode, TimerState},
    },
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::sync::RwLock;
use uuid::Uuid;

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
    pub active_task_id: Option<String>,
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
            active_task_id: st.active_task.as_ref().map(|t| t.id.clone()),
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
    pub sync_state: SyncStateItem,
    pub mini_visible: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskInput {
    pub title: String,
    pub project_id: Option<String>,
    pub estimated_pomos: i32,
    pub priority: String,
    pub schedule_type: String,
    pub scheduled_date: Option<String>,
    pub weekly_days_csv: Option<String>,
    pub subtasks_json: String,
    pub duration_minutes: Option<i32>,
}

async fn build_bootstrap(app: &AppHandle, backend: &AppBackend) -> BootstrapPayload {
    let timer_state = backend.timer.get_state().await;
    let storage = backend.storage.read().await;
    let mini_visible = app
        .get_webview_window("mini-island")
        .and_then(|w| w.is_visible().ok())
        .unwrap_or(false);

    BootstrapPayload {
        timer: TimerSnapshot::from_state(&timer_state, &storage.settings),
        settings: storage.settings.clone(),
        tasks: storage.tasks.clone(),
        projects: storage.projects.clone(),
        sessions: storage.sessions.clone(),
        sync_state: storage.sync_state.clone(),
        mini_visible,
    }
}

async fn mark_cloud_dirty_and_emit(app: &AppHandle, backend: &AppBackend) {
    let should_sync = {
        let mut storage = backend.storage.write().await;
        if storage.sync_state.cloud_sync_enabled {
            let mut next = storage.sync_state.clone();
            next.cloud_dirty = true;
            storage.save_sync_state(next);
            true
        } else {
            false
        }
    };
    if should_sync {
        backend.cloud_sync.trigger_sync();
    }
    let _ = app.emit("data-changed", ());
}

#[tauri::command]
async fn get_bootstrap(
    app: AppHandle,
    backend: State<'_, AppBackend>,
) -> Result<BootstrapPayload, String> {
    Ok(build_bootstrap(&app, &backend).await)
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
async fn timer_select_task(
    task_id: Option<String>,
    backend: State<'_, AppBackend>,
) -> Result<TimerSnapshot, String> {
    let found = {
        let storage = backend.storage.read().await;
        task_id.and_then(|id| {
            storage
                .tasks
                .iter()
                .find(|t| t.id == id && !t.is_deleted)
                .cloned()
        })
    };
    backend.timer.set_active_task(found).await;
    let st = backend.timer.get_state().await;
    let settings = backend.storage.read().await.settings.clone();
    Ok(TimerSnapshot::from_state(&st, &settings))
}

#[tauri::command]
async fn timer_start_task(
    task_id: String,
    backend: State<'_, AppBackend>,
) -> Result<TimerSnapshot, String> {
    let found = {
        let storage = backend.storage.read().await;
        storage
            .tasks
            .iter()
            .find(|t| t.id == task_id && !t.is_deleted)
            .cloned()
            .ok_or_else(|| "Task not found".to_string())?
    };
    backend.timer.start_task(found).await;
    let st = backend.timer.get_state().await;
    let settings = backend.storage.read().await.settings.clone();
    Ok(TimerSnapshot::from_state(&st, &settings))
}

#[tauri::command]
async fn set_soundscape(
    soundscape: String,
    app: AppHandle,
    backend: State<'_, AppBackend>,
) -> Result<DesktopSettings, String> {
    let (next_settings, vol) = {
        let mut storage = backend.storage.write().await;
        let mut next = storage.settings.clone();
        next.soundscape = soundscape.clone();
        next.updated_at = now_ms();
        let vol = next.sound_volume;
        storage.save_settings(next.clone());
        (next, vol)
    };
    if soundscape == "none" {
        backend.audio.stop();
    } else {
        backend.audio.play(&soundscape, vol);
    }
    mark_cloud_dirty_and_emit(&app, &backend).await;
    Ok(next_settings)
}

#[tauri::command]
async fn set_sound_volume(
    volume: f32,
    app: AppHandle,
    backend: State<'_, AppBackend>,
) -> Result<DesktopSettings, String> {
    let clamped = volume.clamp(0.0, 1.0);
    let next_settings = {
        let mut storage = backend.storage.write().await;
        let mut next = storage.settings.clone();
        next.sound_volume = clamped;
        next.updated_at = now_ms();
        storage.save_settings(next.clone());
        next
    };
    backend.audio.set_volume(clamped);
    backend.audio.refresh_playing_volume(clamped);
    mark_cloud_dirty_and_emit(&app, &backend).await;
    Ok(next_settings)
}

#[tauri::command]
async fn create_task(
    input: TaskInput,
    app: AppHandle,
    backend: State<'_, AppBackend>,
) -> Result<BootstrapPayload, String> {
    let title = input.title.trim().to_string();
    if title.is_empty() {
        return Err("Task title cannot be empty".to_string());
    }
    let ts = now_ms();
    let item = TaskItem {
        id: Uuid::new_v4().to_string(),
        title,
        project_id: input.project_id.filter(|s| !s.trim().is_empty()),
        completed: false,
        estimated_pomos: input.estimated_pomos.max(1),
        completed_pomos: 0,
        priority: input.priority.to_lowercase(),
        schedule_type: input.schedule_type.to_lowercase(),
        scheduled_date: input.scheduled_date.filter(|s| !s.trim().is_empty()),
        weekly_days_csv: input.weekly_days_csv.filter(|s| !s.trim().is_empty()),
        subtasks_json: if input.subtasks_json.trim().is_empty() {
            "[]".to_string()
        } else {
            input.subtasks_json
        },
        created_at: ts,
        duration_minutes: input.duration_minutes.filter(|&m| m > 0),
        updated_at: ts,
        is_deleted: false,
    };
    {
        let mut storage = backend.storage.write().await;
        let mut tasks = storage.tasks.clone();
        tasks.push(item);
        storage.save_tasks(tasks);
    }
    mark_cloud_dirty_and_emit(&app, &backend).await;
    Ok(build_bootstrap(&app, &backend).await)
}

#[tauri::command]
async fn update_task(
    id: String,
    input: TaskInput,
    app: AppHandle,
    backend: State<'_, AppBackend>,
) -> Result<BootstrapPayload, String> {
    let title = input.title.trim().to_string();
    if title.is_empty() {
        return Err("Task title cannot be empty".to_string());
    }
    let updated_item = {
        let mut storage = backend.storage.write().await;
        let mut tasks = storage.tasks.clone();
        let target = tasks
            .iter_mut()
            .find(|t| t.id == id && !t.is_deleted)
            .ok_or_else(|| "Task not found".to_string())?;
        target.title = title;
        target.project_id = input.project_id.filter(|s| !s.trim().is_empty());
        target.estimated_pomos = input.estimated_pomos.max(1);
        target.priority = input.priority.to_lowercase();
        target.schedule_type = input.schedule_type.to_lowercase();
        target.scheduled_date = input.scheduled_date.filter(|s| !s.trim().is_empty());
        target.weekly_days_csv = input.weekly_days_csv.filter(|s| !s.trim().is_empty());
        target.subtasks_json = if input.subtasks_json.trim().is_empty() {
            "[]".to_string()
        } else {
            input.subtasks_json
        };
        target.duration_minutes = input.duration_minutes.filter(|&m| m > 0);
        target.updated_at = now_ms();
        let cloned = target.clone();
        storage.save_tasks(tasks);
        cloned
    };
    backend.timer.sync_active_task_metadata(updated_item).await;
    mark_cloud_dirty_and_emit(&app, &backend).await;
    Ok(build_bootstrap(&app, &backend).await)
}

#[tauri::command]
async fn toggle_task_completed(
    id: String,
    app: AppHandle,
    backend: State<'_, AppBackend>,
) -> Result<BootstrapPayload, String> {
    let updated_item = {
        let mut storage = backend.storage.write().await;
        let mut tasks = storage.tasks.clone();
        let target = tasks
            .iter_mut()
            .find(|t| t.id == id && !t.is_deleted)
            .ok_or_else(|| "Task not found".to_string())?;
        target.completed = !target.completed;
        target.updated_at = now_ms();
        let cloned = target.clone();
        storage.save_tasks(tasks);
        cloned
    };
    backend.timer.sync_active_task_metadata(updated_item).await;
    mark_cloud_dirty_and_emit(&app, &backend).await;
    Ok(build_bootstrap(&app, &backend).await)
}

#[tauri::command]
async fn toggle_subtask(
    task_id: String,
    subtask_id: String,
    app: AppHandle,
    backend: State<'_, AppBackend>,
) -> Result<BootstrapPayload, String> {
    let updated_item = {
        let mut storage = backend.storage.write().await;
        let mut tasks = storage.tasks.clone();
        let target = tasks
            .iter_mut()
            .find(|t| t.id == task_id && !t.is_deleted)
            .ok_or_else(|| "Task not found".to_string())?;
        let mut subs = target.get_subtasks();
        if let Some(sub) = subs.iter_mut().find(|s| s.id == subtask_id) {
            sub.completed = !sub.completed;
        }
        target.set_subtasks(&subs);
        target.updated_at = now_ms();
        let cloned = target.clone();
        storage.save_tasks(tasks);
        cloned
    };
    backend.timer.sync_active_task_metadata(updated_item).await;
    mark_cloud_dirty_and_emit(&app, &backend).await;
    Ok(build_bootstrap(&app, &backend).await)
}

#[tauri::command]
async fn delete_task(
    id: String,
    app: AppHandle,
    backend: State<'_, AppBackend>,
) -> Result<BootstrapPayload, String> {
    {
        let mut storage = backend.storage.write().await;
        let mut tasks = storage.tasks.clone();
        if let Some(target) = tasks.iter_mut().find(|t| t.id == id) {
            target.is_deleted = true;
            target.updated_at = now_ms();
            storage.save_tasks(tasks);
        }
    }
    let st = backend.timer.get_state().await;
    if st.active_task.as_ref().map(|t| t.id.as_str()) == Some(id.as_str()) {
        backend.timer.set_active_task(None).await;
    }
    mark_cloud_dirty_and_emit(&app, &backend).await;
    Ok(build_bootstrap(&app, &backend).await)
}

#[tauri::command]
async fn create_project(
    name: String,
    color: String,
    app: AppHandle,
    backend: State<'_, AppBackend>,
) -> Result<BootstrapPayload, String> {
    let trimmed = name.trim().to_string();
    if trimmed.is_empty() {
        return Err("Category name cannot be empty".to_string());
    }
    let item = ProjectItem {
        id: Uuid::new_v4().to_string(),
        name: trimmed,
        color: if color.trim().is_empty() {
            "#111111".to_string()
        } else {
            color
        },
        icon: "folder".to_string(),
        pomodoros: 0,
        updated_at: now_ms(),
        is_deleted: false,
    };
    {
        let mut storage = backend.storage.write().await;
        let mut projects = storage.projects.clone();
        projects.push(item);
        storage.save_projects(projects);
    }
    mark_cloud_dirty_and_emit(&app, &backend).await;
    Ok(build_bootstrap(&app, &backend).await)
}

#[tauri::command]
async fn delete_project(
    id: String,
    app: AppHandle,
    backend: State<'_, AppBackend>,
) -> Result<BootstrapPayload, String> {
    let ts = now_ms();
    {
        let mut storage = backend.storage.write().await;
        let mut projects = storage.projects.clone();
        if let Some(proj) = projects.iter_mut().find(|p| p.id == id) {
            proj.is_deleted = true;
            proj.updated_at = ts;
            storage.save_projects(projects);
        }
        let mut tasks = storage.tasks.clone();
        let mut touched = false;
        for t in tasks.iter_mut() {
            if t.project_id.as_deref() == Some(id.as_str()) {
                t.project_id = None;
                t.updated_at = ts;
                touched = true;
            }
        }
        if touched {
            storage.save_tasks(tasks);
        }
    }
    mark_cloud_dirty_and_emit(&app, &backend).await;
    Ok(build_bootstrap(&app, &backend).await)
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

            // Wake React UI whenever Cloud Sync SSE pulls new data
            let waker_handle = handle.clone();
            cloud_sync.set_ui_waker(Arc::new(move || {
                let _ = waker_handle.emit("data-changed", ());
            }));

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
                            let _ = handle.emit("data-changed", ());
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
            timer_select_task,
            timer_start_task,
            set_soundscape,
            set_sound_volume,
            create_task,
            update_task,
            toggle_task_completed,
            toggle_subtask,
            delete_task,
            create_project,
            delete_project,
            set_dark_theme,
            set_mini_island_visible,
            focus_main_window,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Focus Desktop (Tauri)");
}
