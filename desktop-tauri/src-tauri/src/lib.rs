use focus_core::{
    data::{
        backup::{export_backup_json, import_backup_json},
        cloud_sync::{start_cloud_sync_worker, CloudSyncState, CloudSyncStatus},
        models::{now_ms, DesktopSettings, ProjectItem, SessionItem, SyncStateItem, TaskItem},
        storage::DesktopStorage,
        sync_server::{start_sync_server, SyncServerState},
        update_checker::{check_latest_release, current_app_version},
    },
    service::{
        audio::DesktopAudioEngine,
        timer::{DesktopTimerEngine, TimerEvent, TimerMode, TimerState},
    },
};
use qrcode::{render::svg, QrCode};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, PhysicalSize, State};
use tokio::sync::RwLock;
use uuid::Uuid;

pub struct AppBackend {
    pub storage: Arc<RwLock<DesktopStorage>>,
    pub audio: Arc<DesktopAudioEngine>,
    pub timer: Arc<DesktopTimerEngine>,
    pub sync_server: Arc<SyncServerState>,
    pub cloud_sync: Arc<CloudSyncState>,
    pub last_mini_pos: Mutex<Option<PhysicalPosition<i32>>>,
    pub last_main_pos: Mutex<Option<PhysicalPosition<i32>>>,
    pub last_main_size: Mutex<Option<PhysicalSize<u32>>>,
    pub last_main_maximized: Mutex<bool>,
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
    pub cloud_status: String,
    pub lan_pairing_uri: String,
    pub lan_ip: String,
    pub device_name: String,
    pub app_version: String,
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

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheckPayload {
    pub current_version: String,
    pub update: Option<UpdateInfoDto>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfoDto {
    pub version_name: String,
    pub release_name: String,
    pub changelog: String,
    pub download_url: String,
    pub html_url: String,
}

fn cloud_status_str(status: CloudSyncStatus) -> String {
    match status {
        CloudSyncStatus::Disabled => "disabled",
        CloudSyncStatus::Synced => "synced",
        CloudSyncStatus::Syncing => "syncing",
        CloudSyncStatus::OfflineQueued => "offline_queued",
        CloudSyncStatus::AuthError => "auth_error",
    }
    .to_string()
}

fn render_qr_svg(payload: &str) -> Result<String, String> {
    let code = QrCode::new(payload.as_bytes()).map_err(|e| e.to_string())?;
    Ok(code
        .render::<svg::Color>()
        .min_dimensions(180, 180)
        .quiet_zone(true)
        .dark_color(svg::Color("#111111"))
        .light_color(svg::Color("#ffffff"))
        .build())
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
        cloud_status: cloud_status_str(backend.cloud_sync.status_snapshot()),
        lan_pairing_uri: backend.sync_server.get_pairing_qr_payload(),
        lan_ip: SyncServerState::get_lan_ip(),
        device_name: backend.sync_server.device_name.clone(),
        app_version: current_app_version().to_string(),
        mini_visible,
    }
}

async fn mark_cloud_dirty_and_emit(app: &AppHandle, backend: &AppBackend, pending_replace: bool) {
    let should_sync = {
        let mut storage = backend.storage.write().await;
        if storage.sync_state.cloud_sync_enabled {
            let mut next = storage.sync_state.clone();
            next.cloud_dirty = true;
            if pending_replace {
                next.cloud_pending_replace = true;
            }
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
    mark_cloud_dirty_and_emit(&app, &backend, false).await;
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
    mark_cloud_dirty_and_emit(&app, &backend, false).await;
    Ok(next_settings)
}

#[tauri::command]
async fn update_settings(
    mut settings: DesktopSettings,
    app: AppHandle,
    backend: State<'_, AppBackend>,
) -> Result<BootstrapPayload, String> {
    settings.work_duration = settings.work_duration.clamp(1, 180);
    settings.short_break_duration = settings.short_break_duration.clamp(1, 60);
    settings.long_break_duration = settings.long_break_duration.clamp(1, 90);
    settings.long_break_interval = settings.long_break_interval.clamp(2, 10);
    settings.daily_goal_hours = settings.daily_goal_hours.clamp(0.5, 16.0);
    settings.updated_at = now_ms();

    let always_on_top = settings.always_on_top;
    let is_dark = settings.is_dark_theme;
    {
        let mut storage = backend.storage.write().await;
        storage.save_settings(settings);
    }
    backend.timer.refresh_duration_if_paused().await;
    if let Some(main) = app.get_webview_window("main") {
        let _ = main.set_always_on_top(always_on_top);
    }
    let _ = app.emit("theme-changed", is_dark);
    mark_cloud_dirty_and_emit(&app, &backend, false).await;
    Ok(build_bootstrap(&app, &backend).await)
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
    mark_cloud_dirty_and_emit(&app, &backend, false).await;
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
    mark_cloud_dirty_and_emit(&app, &backend, false).await;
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
    mark_cloud_dirty_and_emit(&app, &backend, false).await;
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
    mark_cloud_dirty_and_emit(&app, &backend, false).await;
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
    mark_cloud_dirty_and_emit(&app, &backend, false).await;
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
    mark_cloud_dirty_and_emit(&app, &backend, false).await;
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
    mark_cloud_dirty_and_emit(&app, &backend, false).await;
    Ok(build_bootstrap(&app, &backend).await)
}

#[tauri::command]
async fn save_cloud_config(
    url: String,
    token: String,
    enabled: bool,
    app: AppHandle,
    backend: State<'_, AppBackend>,
) -> Result<BootstrapPayload, String> {
    {
        let mut storage = backend.storage.write().await;
        let mut next = storage.sync_state.clone();
        let trimmed_url = url.trim().trim_end_matches('/').to_string();
        let trimmed_token = token.trim().to_string();
        next.cloud_server_url = if trimmed_url.is_empty() {
            None
        } else {
            Some(trimmed_url)
        };
        next.cloud_api_token = if trimmed_token.is_empty() {
            None
        } else {
            Some(trimmed_token)
        };
        next.cloud_sync_enabled = enabled;
        storage.save_sync_state(next);
    }
    backend.cloud_sync.notify_config_changed();
    let _ = app.emit("data-changed", ());
    Ok(build_bootstrap(&app, &backend).await)
}

#[tauri::command]
async fn test_cloud_connection(
    url: String,
    token: String,
    backend: State<'_, AppBackend>,
) -> Result<u64, String> {
    backend.cloud_sync.test_connection(&url, &token).await
}

#[tauri::command]
async fn cloud_sync_now(
    app: AppHandle,
    backend: State<'_, AppBackend>,
) -> Result<BootstrapPayload, String> {
    backend.cloud_sync.sync_now_async().await?;
    let _ = app.emit("data-changed", ());
    Ok(build_bootstrap(&app, &backend).await)
}

#[tauri::command]
async fn get_cloud_qr_svg(url: String, token: String) -> Result<String, String> {
    let payload = CloudSyncState::get_cloud_qr_payload(url.trim(), token.trim());
    render_qr_svg(&payload)
}

#[tauri::command]
async fn get_lan_qr_svg(backend: State<'_, AppBackend>) -> Result<String, String> {
    let payload = backend.sync_server.get_pairing_qr_payload();
    render_qr_svg(&payload)
}

#[tauri::command]
async fn export_backup_to_path(
    path: String,
    backend: State<'_, AppBackend>,
) -> Result<(), String> {
    let json = {
        let storage = backend.storage.read().await;
        export_backup_json(&storage)?
    };
    std::fs::write(&path, json).map_err(|e| format!("Failed to write backup: {e}"))
}

#[tauri::command]
async fn import_backup_from_path(
    path: String,
    app: AppHandle,
    backend: State<'_, AppBackend>,
) -> Result<BootstrapPayload, String> {
    let raw = std::fs::read_to_string(&path).map_err(|e| format!("Failed to read backup: {e}"))?;
    let imported = {
        let storage = backend.storage.read().await;
        import_backup_json(&raw, &storage.settings)?
    };
    {
        let mut storage = backend.storage.write().await;
        storage.save_tasks(imported.tasks);
        storage.save_projects(imported.projects);
        storage.save_sessions(imported.sessions);
        storage.save_settings(imported.settings);
    }
    backend.timer.set_active_task(None).await;
    backend.timer.refresh_duration_if_paused().await;
    mark_cloud_dirty_and_emit(&app, &backend, true).await;
    Ok(build_bootstrap(&app, &backend).await)
}

#[tauri::command]
async fn reset_all_data(
    app: AppHandle,
    backend: State<'_, AppBackend>,
) -> Result<BootstrapPayload, String> {
    {
        let mut storage = backend.storage.write().await;
        storage.save_tasks(Vec::new());
        storage.save_projects(Vec::new());
        storage.save_sessions(Vec::new());
    }
    backend.timer.set_active_task(None).await;
    backend.timer.restart().await;
    mark_cloud_dirty_and_emit(&app, &backend, true).await;
    Ok(build_bootstrap(&app, &backend).await)
}

#[tauri::command]
async fn check_for_updates() -> Result<UpdateCheckPayload, String> {
    let update = check_latest_release().await?.map(|u| UpdateInfoDto {
        version_name: u.version_name,
        release_name: u.release_name,
        changelog: u.changelog,
        download_url: u.download_url,
        html_url: u.html_url,
    });
    Ok(UpdateCheckPayload {
        current_version: current_app_version().to_string(),
        update,
    })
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

async fn animate_window_rect(
    win: &tauri::WebviewWindow,
    from_pos: PhysicalPosition<i32>,
    from_size: PhysicalSize<u32>,
    to_pos: PhysicalPosition<i32>,
    to_size: PhysicalSize<u32>,
    steps: u32,
) {
    let mut ticker = tokio::time::interval(std::time::Duration::from_millis(16));
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    for step in 1..=steps {
        ticker.tick().await;
        let t = (step as f64) / (steps as f64);
        // Smooth cubic ease-out: fast start from source shape, silky settle into target shape
        let e = 1.0 - (1.0 - t).powi(3);
        let x = (from_pos.x as f64 + (to_pos.x - from_pos.x) as f64 * e).round() as i32;
        let y = (from_pos.y as f64 + (to_pos.y - from_pos.y) as f64 * e).round() as i32;
        let w = (from_size.width as f64 + (to_size.width as f64 - from_size.width as f64) * e)
            .round()
            .max(120.0) as u32;
        let h = (from_size.height as f64 + (to_size.height as f64 - from_size.height as f64) * e)
            .round()
            .max(40.0) as u32;
        let _ = win.set_size(PhysicalSize::new(w, h));
        let _ = win.set_position(PhysicalPosition::new(x, y));
    }
}

#[tauri::command]
async fn set_mini_island_visible(
    visible: bool,
    app: AppHandle,
    backend: State<'_, AppBackend>,
) -> Result<bool, String> {
    let mini = app
        .get_webview_window("mini-island")
        .ok_or_else(|| "mini-island window not found".to_string())?;
    let main = app
        .get_webview_window("main")
        .ok_or_else(|| "main window not found".to_string())?;

    let scale = main.scale_factor().unwrap_or(1.0);
    let pad = (18.0 * scale).round() as i32;
    let pill_size = PhysicalSize::new(
        (260.0 * scale).round() as u32,
        (44.0 * scale).round() as u32,
    );

    if visible {
        let was_max = main.is_maximized().unwrap_or(false);
        if let Ok(mut g) = backend.last_main_maximized.lock() {
            *g = was_max;
        }
        let from_pos = main
            .outer_position()
            .unwrap_or(PhysicalPosition::new(100, 100));
        let from_size = main.outer_size().unwrap_or(PhysicalSize::new(
            (1060.0 * scale) as u32,
            (740.0 * scale) as u32,
        ));
        if !was_max {
            if let Ok(mut g) = backend.last_main_pos.lock() {
                *g = Some(from_pos);
            }
            if let Ok(mut g) = backend.last_main_size.lock() {
                *g = Some(from_size);
            }
        }

        // Compute target mini pill box on screen
        let saved_mini = backend.last_mini_pos.lock().ok().and_then(|g| *g);
        let target_mini_win_pos = if let Some(pos) = saved_mini {
            pos
        } else if let Ok(Some(mon)) = main.current_monitor() {
            let mpos = mon.position();
            let msize = mon.size();
            let mw = (296.0 * scale).round() as i32;
            PhysicalPosition::new(
                mpos.x + (msize.width as i32 - mw) / 2,
                mpos.y + (36.0 * scale).round() as i32,
            )
        } else {
            PhysicalPosition::new(from_pos.x + 120, from_pos.y + 24)
        };
        let target_pill_pos = PhysicalPosition::new(
            target_mini_win_pos.x + pad,
            target_mini_win_pos.y + pad,
        );

        let _ = app.emit("window-morph", "to-mini");
        tokio::time::sleep(std::time::Duration::from_millis(24)).await;

        if was_max {
            let _ = main.unmaximize();
            let _ = main.set_size(from_size);
            let _ = main.set_position(from_pos);
        }
        let _ = main.set_min_size(None::<tauri::Size>);

        animate_window_rect(&main, from_pos, from_size, target_pill_pos, pill_size, 15).await;

        let _ = mini.set_always_on_top(true);
        let _ = mini.set_position(target_mini_win_pos);
        mini.show().map_err(|e| e.to_string())?;
        let _ = mini.set_position(target_mini_win_pos);
        let _ = main.hide();

        let _ = main.set_min_size(Some(LogicalSize::new(820.0_f64, 600.0_f64)));
        let _ = app.emit("window-morph", "idle");
    } else {
        let mini_pos = mini
            .outer_position()
            .unwrap_or(PhysicalPosition::new(400, 80));
        if let Ok(mut g) = backend.last_mini_pos.lock() {
            *g = Some(mini_pos);
        }

        let start_pill_pos = PhysicalPosition::new(mini_pos.x + pad, mini_pos.y + pad);
        let was_max = backend.last_main_maximized.lock().map(|g| *g).unwrap_or(false);

        let (target_pos, target_size) = if was_max {
            if let Ok(Some(mon)) = mini.current_monitor() {
                (*mon.position(), *mon.size())
            } else {
                (
                    PhysicalPosition::new(0, 0),
                    PhysicalSize::new((1920.0 * scale) as u32, (1080.0 * scale) as u32),
                )
            }
        } else {
            let sz = backend
                .last_main_size
                .lock()
                .ok()
                .and_then(|g| *g)
                .unwrap_or(PhysicalSize::new(
                    (1060.0 * scale).round() as u32,
                    (740.0 * scale).round() as u32,
                ));
            let pos = backend
                .last_main_pos
                .lock()
                .ok()
                .and_then(|g| *g)
                .unwrap_or_else(|| {
                    if let Ok(Some(mon)) = mini.current_monitor() {
                        let mpos = mon.position();
                        let msize = mon.size();
                        PhysicalPosition::new(
                            mpos.x + (msize.width as i32 - sz.width as i32) / 2,
                            mpos.y + (msize.height as i32 - sz.height as i32) / 2,
                        )
                    } else {
                        PhysicalPosition::new(200, 120)
                    }
                });
            (pos, sz)
        };

        let _ = app.emit("window-morph", "from-mini");
        let _ = main.set_min_size(None::<tauri::Size>);
        let _ = main.set_size(pill_size);
        let _ = main.set_position(start_pill_pos);
        let _ = main.unminimize();
        let _ = main.show();
        let _ = main.set_position(start_pill_pos);
        mini.hide().map_err(|e| e.to_string())?;

        animate_window_rect(&main, start_pill_pos, pill_size, target_pos, target_size, 16).await;

        let _ = main.set_min_size(Some(LogicalSize::new(820.0_f64, 600.0_f64)));
        if was_max {
            let _ = main.maximize();
        } else {
            let _ = main.set_size(target_size);
            let _ = main.set_position(target_pos);
        }
        let _ = main.set_focus();
        let _ = app.emit("window-morph", "idle");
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
        last_mini_pos: Mutex::new(None),
        last_main_pos: Mutex::new(None),
        last_main_size: Mutex::new(None),
        last_main_maximized: Mutex::new(false),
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
            update_settings,
            create_task,
            update_task,
            toggle_task_completed,
            toggle_subtask,
            delete_task,
            create_project,
            delete_project,
            save_cloud_config,
            test_cloud_connection,
            cloud_sync_now,
            get_cloud_qr_svg,
            get_lan_qr_svg,
            export_backup_to_path,
            import_backup_from_path,
            reset_all_data,
            check_for_updates,
            set_dark_theme,
            set_mini_island_visible,
            focus_main_window,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Focus Desktop (Tauri)");
}
