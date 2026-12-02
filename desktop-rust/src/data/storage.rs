use crate::data::models::{
    DesktopSettings, ProjectItem, SessionItem, SyncBaseline, SyncStateItem, TaskItem,
};
use std::{
    fs::{self, File},
    io::Write,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
};

pub type StagedWriteBatch = (Vec<(PathBuf, Vec<u8>)>, Arc<std::sync::Mutex<()>>);

pub struct DesktopStorage {
    data_dir: PathBuf,
    pub tasks: Vec<TaskItem>,
    pub projects: Vec<ProjectItem>,
    pub sessions: Vec<SessionItem>,
    pub settings: DesktopSettings,
    pub sync_state: SyncStateItem,
    pub sync_baseline: SyncBaseline,
    revision: Arc<AtomicU64>,
    disk_lock: Arc<std::sync::Mutex<()>>,
}

impl Default for DesktopStorage {
    fn default() -> Self {
        Self::new()
    }
}

impl DesktopStorage {
    pub fn new() -> Self {
        Self::with_dir(Self::resolve_data_dir())
    }

    pub fn with_dir(dir: PathBuf) -> Self {
        if !dir.exists() {
            let _ = fs::create_dir_all(&dir);
        }

        let mut storage = Self {
            data_dir: dir,
            tasks: Vec::new(),
            projects: Vec::new(),
            sessions: Vec::new(),
            settings: DesktopSettings::default(),
            sync_state: SyncStateItem::default(),
            sync_baseline: SyncBaseline::default(),
            revision: Arc::new(AtomicU64::new(1)),
            disk_lock: Arc::new(std::sync::Mutex::new(())),
        };

        storage.load_all();
        storage
    }

    pub fn revision_handle(&self) -> Arc<AtomicU64> {
        self.revision.clone()
    }

    pub fn disk_lock_handle(&self) -> Arc<std::sync::Mutex<()>> {
        self.disk_lock.clone()
    }

    pub fn revision(&self) -> u64 {
        self.revision.load(Ordering::Acquire)
    }

    pub fn bump_revision(&self) {
        self.revision.fetch_add(1, Ordering::Release);
    }

    fn resolve_data_dir() -> PathBuf {
        #[cfg(target_os = "windows")]
        {
            if let Ok(app_data) = std::env::var("APPDATA") {
                return PathBuf::from(app_data).join("Focus");
            }
            if let Some(home) = dirs::home_dir() {
                return home.join("AppData").join("Roaming").join("Focus");
            }
        }

        #[cfg(target_os = "macos")]
        {
            if let Some(home) = dirs::home_dir() {
                return home
                    .join("Library")
                    .join("Application Support")
                    .join("Focus");
            }
        }

        // Linux / Unix / Fallback
        if let Ok(xdg_data) = std::env::var("XDG_DATA_HOME") {
            return PathBuf::from(xdg_data).join("focus");
        }
        if let Some(home) = dirs::home_dir() {
            return home.join(".local").join("share").join("focus");
        }

        PathBuf::from("./focus_data")
    }

    pub fn tasks_path(&self) -> PathBuf {
        self.data_dir.join("tasks.json")
    }
    pub fn projects_path(&self) -> PathBuf {
        self.data_dir.join("projects.json")
    }
    pub fn sessions_path(&self) -> PathBuf {
        self.data_dir.join("sessions.json")
    }
    pub fn settings_path(&self) -> PathBuf {
        self.data_dir.join("settings.json")
    }
    pub fn sync_state_path(&self) -> PathBuf {
        self.data_dir.join("sync_state.json")
    }
    pub fn sync_baseline_path(&self) -> PathBuf {
        self.data_dir.join("sync_baseline.json")
    }

    pub fn load_all(&mut self) {
        self.tasks = self.load_tasks();
        self.projects = self.load_projects();
        self.sessions = self.load_sessions();
        self.settings = self.load_settings();
        self.sync_state = self.load_sync_state();
        self.sync_baseline = self.load_sync_baseline();
        self.bump_revision();
    }

    fn load_json<T: serde::de::DeserializeOwned + Default>(path: &Path) -> T {
        if !path.exists() {
            return T::default();
        }
        fs::read(path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    fn load_tasks(&self) -> Vec<TaskItem> {
        Self::load_json(&self.tasks_path())
    }

    pub fn persist_tasks(&self) {
        let bytes = serde_json::to_vec(&self.tasks).unwrap_or_default();
        let _ = self.atomic_write(&self.tasks_path(), &bytes);
    }

    pub fn mark_cloud_dirty_if_enabled(&mut self) {
        if self.sync_state.cloud_sync_enabled && !self.sync_state.cloud_dirty {
            self.sync_state.cloud_dirty = true;
            let bytes = serde_json::to_vec(&self.sync_state).unwrap_or_default();
            let _ = Self::write_atomic_raw(&self.sync_state_path(), &bytes);
        }
    }

    pub fn save_tasks(&mut self, tasks: Vec<TaskItem>) {
        self.tasks = tasks;
        self.mark_cloud_dirty_if_enabled();
        self.persist_tasks();
    }

    /// Updates in-memory tasks and returns `(path, serialized_bytes, disk_lock)` so callers can
    /// drop the `RwLock` immediately and flush to disk inside `tokio::task::spawn_blocking`.
    pub fn stage_tasks(
        &mut self,
        tasks: Vec<TaskItem>,
    ) -> (PathBuf, Vec<u8>, Arc<std::sync::Mutex<()>>) {
        self.tasks = tasks;
        self.mark_cloud_dirty_if_enabled();
        let bytes = serde_json::to_vec(&self.tasks).unwrap_or_default();
        self.bump_revision();
        (self.tasks_path(), bytes, self.disk_lock.clone())
    }

    fn load_projects(&mut self) -> Vec<ProjectItem> {
        let path = self.projects_path();
        if !path.exists() {
            let defaults = vec![
                ProjectItem {
                    id: "work".into(),
                    name: "Work".into(),
                    color: "#D93829".into(),
                    icon: "folder".into(),
                    pomodoros: 0,
                    updated_at: 0,
                    is_deleted: false,
                },
                ProjectItem {
                    id: "study".into(),
                    name: "Study".into(),
                    color: "#1F5E3B".into(),
                    icon: "folder".into(),
                    pomodoros: 0,
                    updated_at: 0,
                    is_deleted: false,
                },
                ProjectItem {
                    id: "code".into(),
                    name: "Code".into(),
                    color: "#C86D14".into(),
                    icon: "folder".into(),
                    pomodoros: 0,
                    updated_at: 0,
                    is_deleted: false,
                },
            ];
            self.save_projects(defaults.clone());
            return defaults;
        }

        Self::load_json(&path)
    }

    pub fn persist_projects(&self) {
        let bytes = serde_json::to_vec(&self.projects).unwrap_or_default();
        let _ = self.atomic_write(&self.projects_path(), &bytes);
    }

    pub fn save_projects(&mut self, projects: Vec<ProjectItem>) {
        self.projects = projects;
        self.mark_cloud_dirty_if_enabled();
        self.persist_projects();
    }

    pub fn stage_projects(
        &mut self,
        projects: Vec<ProjectItem>,
    ) -> (PathBuf, Vec<u8>, Arc<std::sync::Mutex<()>>) {
        self.projects = projects;
        self.mark_cloud_dirty_if_enabled();
        let bytes = serde_json::to_vec(&self.projects).unwrap_or_default();
        self.bump_revision();
        (self.projects_path(), bytes, self.disk_lock.clone())
    }

    fn load_sessions(&self) -> Vec<SessionItem> {
        Self::load_json(&self.sessions_path())
    }

    pub fn save_sessions(&mut self, sessions: Vec<SessionItem>) {
        self.sessions = sessions;
        self.mark_cloud_dirty_if_enabled();
        let bytes = serde_json::to_vec(&self.sessions).unwrap_or_default();
        let _ = self.atomic_write(&self.sessions_path(), &bytes);
    }

    fn load_settings(&self) -> DesktopSettings {
        Self::load_json(&self.settings_path())
    }

    pub fn save_settings(&mut self, settings: DesktopSettings) {
        self.settings = settings;
        self.mark_cloud_dirty_if_enabled();
        let bytes = serde_json::to_vec(&self.settings).unwrap_or_default();
        let _ = self.atomic_write(&self.settings_path(), &bytes);
    }

    pub fn update_settings<F: FnOnce(&mut DesktopSettings)>(&mut self, f: F) {
        f(&mut self.settings);
        self.settings.updated_at = crate::data::models::now_ms();
        self.mark_cloud_dirty_if_enabled();
        let bytes = serde_json::to_vec(&self.settings).unwrap_or_default();
        let _ = self.atomic_write(&self.settings_path(), &bytes);
    }

    pub fn stage_settings_update<F: FnOnce(&mut DesktopSettings)>(
        &mut self,
        f: F,
    ) -> (PathBuf, Vec<u8>, Arc<std::sync::Mutex<()>>) {
        f(&mut self.settings);
        self.settings.updated_at = crate::data::models::now_ms();
        self.mark_cloud_dirty_if_enabled();
        let bytes = serde_json::to_vec(&self.settings).unwrap_or_default();
        self.bump_revision();
        (self.settings_path(), bytes, self.disk_lock.clone())
    }

    fn load_sync_state(&self) -> SyncStateItem {
        Self::load_json(&self.sync_state_path())
    }

    pub fn save_sync_state(&mut self, state: SyncStateItem) {
        self.sync_state = state;
        let bytes = serde_json::to_vec(&self.sync_state).unwrap_or_default();
        let _ = self.atomic_write(&self.sync_state_path(), &bytes);
    }

    pub fn stage_sync_state(
        &mut self,
        state: SyncStateItem,
    ) -> (PathBuf, Vec<u8>, Arc<std::sync::Mutex<()>>) {
        self.sync_state = state;
        let bytes = serde_json::to_vec(&self.sync_state).unwrap_or_default();
        self.bump_revision();
        (self.sync_state_path(), bytes, self.disk_lock.clone())
    }

    fn load_sync_baseline(&self) -> SyncBaseline {
        Self::load_json(&self.sync_baseline_path())
    }

    pub fn save_sync_baseline(&mut self, baseline: SyncBaseline) {
        self.sync_baseline = baseline;
        let bytes = serde_json::to_vec(&self.sync_baseline).unwrap_or_default();
        let _ = self.atomic_write(&self.sync_baseline_path(), &bytes);
    }

    pub fn clear_sync_state(&mut self) {
        let mut next = self.sync_state.clone();
        next.paired_device_name = None;
        next.paired_device_id = None;
        next.paired_client_ip = None;
        next.last_sync_time = None;
        self.save_sync_state(next);
        self.save_sync_baseline(SyncBaseline::default());
    }

    pub fn stage_clear_sync_state(&mut self) -> StagedWriteBatch {
        self.sync_state.paired_device_name = None;
        self.sync_state.paired_device_id = None;
        self.sync_state.paired_client_ip = None;
        self.sync_state.last_sync_time = None;
        self.sync_baseline = SyncBaseline::default();
        let writes = vec![
            (
                self.sync_state_path(),
                serde_json::to_vec(&self.sync_state).unwrap_or_default(),
            ),
            (
                self.sync_baseline_path(),
                serde_json::to_vec(&self.sync_baseline).unwrap_or_default(),
            ),
        ];
        self.bump_revision();
        (writes, self.disk_lock.clone())
    }

    pub fn save_merged_state(
        &mut self,
        tasks: Vec<TaskItem>,
        projects: Vec<ProjectItem>,
        sessions: Vec<SessionItem>,
        settings: DesktopSettings,
    ) {
        self.save_tasks(tasks);
        self.save_projects(projects);
        self.save_sessions(sessions);
        self.save_settings(settings);
    }

    /// Stages all 6 sync files in memory in one atomic revision bump so callers can release
    /// `RwLock::write()` immediately and flush all files in a single `spawn_blocking` batch.
    pub fn stage_resolved_sync(
        &mut self,
        tasks: Vec<TaskItem>,
        projects: Vec<ProjectItem>,
        sessions: Vec<SessionItem>,
        settings: DesktopSettings,
        baseline: SyncBaseline,
        sync_state: SyncStateItem,
    ) -> StagedWriteBatch {
        self.tasks = tasks;
        self.projects = projects;
        self.sessions = sessions;
        self.settings = settings;
        self.sync_baseline = baseline;
        self.sync_state = sync_state;
        let writes = vec![
            (
                self.tasks_path(),
                serde_json::to_vec(&self.tasks).unwrap_or_default(),
            ),
            (
                self.projects_path(),
                serde_json::to_vec(&self.projects).unwrap_or_default(),
            ),
            (
                self.sessions_path(),
                serde_json::to_vec(&self.sessions).unwrap_or_default(),
            ),
            (
                self.settings_path(),
                serde_json::to_vec(&self.settings).unwrap_or_default(),
            ),
            (
                self.sync_baseline_path(),
                serde_json::to_vec(&self.sync_baseline).unwrap_or_default(),
            ),
            (
                self.sync_state_path(),
                serde_json::to_vec(&self.sync_state).unwrap_or_default(),
            ),
        ];
        self.bump_revision();
        (writes, self.disk_lock.clone())
    }

    pub fn write_atomic_raw(target: &Path, bytes: &[u8]) -> std::io::Result<()> {
        let tmp = target.with_extension("tmp");
        {
            let mut file = File::create(&tmp)?;
            file.write_all(bytes)?;
            file.sync_all()?;
        }
        fs::rename(tmp, target)
    }

    pub async fn flush_writes_async(
        writes: Vec<(PathBuf, Vec<u8>)>,
        disk_lock: Arc<std::sync::Mutex<()>>,
    ) {
        let _ = tokio::task::spawn_blocking(move || {
            let _guard = disk_lock.lock().unwrap_or_else(|e| e.into_inner());
            for (path, bytes) in writes {
                let _ = Self::write_atomic_raw(&path, &bytes);
            }
        })
        .await;
    }

    fn atomic_write(&self, target: &Path, content: &[u8]) -> std::io::Result<()> {
        let _guard = self.disk_lock.lock().unwrap_or_else(|e| e.into_inner());
        Self::write_atomic_raw(target, content)?;
        self.bump_revision();
        Ok(())
    }
}
