use crate::data::models::{
    DesktopSettings, ProjectItem, SessionItem, SyncBaseline, SyncStateItem, TaskItem,
};
use std::{
    fs::{self, File},
    io::Write,
    path::PathBuf,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
};

pub struct DesktopStorage {
    data_dir: PathBuf,
    pub tasks: Vec<TaskItem>,
    pub projects: Vec<ProjectItem>,
    pub sessions: Vec<SessionItem>,
    pub settings: DesktopSettings,
    pub sync_state: SyncStateItem,
    pub sync_baseline: SyncBaseline,
    revision: Arc<AtomicU64>,
}

impl Default for DesktopStorage {
    fn default() -> Self {
        Self::new()
    }
}

impl DesktopStorage {
    pub fn new() -> Self {
        let data_dir = Self::resolve_data_dir();
        if !data_dir.exists() {
            let _ = fs::create_dir_all(&data_dir);
        }

        let mut storage = Self {
            data_dir,
            tasks: Vec::new(),
            projects: Vec::new(),
            sessions: Vec::new(),
            settings: DesktopSettings::default(),
            sync_state: SyncStateItem::default(),
            sync_baseline: SyncBaseline::default(),
            revision: Arc::new(AtomicU64::new(1)),
        };

        storage.load_all();
        storage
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
        };

        storage.load_all();
        storage
    }

    pub fn revision_handle(&self) -> Arc<AtomicU64> {
        self.revision.clone()
    }

    pub fn revision(&self) -> u64 {
        self.revision.load(Ordering::Acquire)
    }

    fn bump_revision(&self) {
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

    fn tasks_path(&self) -> PathBuf {
        self.data_dir.join("tasks.json")
    }
    fn projects_path(&self) -> PathBuf {
        self.data_dir.join("projects.json")
    }
    fn sessions_path(&self) -> PathBuf {
        self.data_dir.join("sessions.json")
    }
    fn settings_path(&self) -> PathBuf {
        self.data_dir.join("settings.json")
    }
    fn sync_state_path(&self) -> PathBuf {
        self.data_dir.join("sync_state.json")
    }
    fn sync_baseline_path(&self) -> PathBuf {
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

    fn load_tasks(&self) -> Vec<TaskItem> {
        let path = self.tasks_path();
        if !path.exists() {
            return Vec::new();
        }
        fs::read_to_string(&path)
            .ok()
            .and_then(|data| serde_json::from_str(&data).ok())
            .unwrap_or_default()
    }

    pub fn persist_tasks(&self) {
        let json = serde_json::to_string_pretty(&self.tasks).unwrap_or_default();
        let _ = self.atomic_write(&self.tasks_path(), &json);
    }

    pub fn save_tasks(&mut self, tasks: Vec<TaskItem>) {
        self.tasks = tasks;
        self.persist_tasks();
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

        fs::read_to_string(&path)
            .ok()
            .and_then(|data| serde_json::from_str(&data).ok())
            .unwrap_or_default()
    }

    pub fn persist_projects(&self) {
        let json = serde_json::to_string_pretty(&self.projects).unwrap_or_default();
        let _ = self.atomic_write(&self.projects_path(), &json);
    }

    pub fn save_projects(&mut self, projects: Vec<ProjectItem>) {
        self.projects = projects;
        self.persist_projects();
    }

    fn load_sessions(&self) -> Vec<SessionItem> {
        let path = self.sessions_path();
        if !path.exists() {
            return Vec::new();
        }
        fs::read_to_string(&path)
            .ok()
            .and_then(|data| serde_json::from_str(&data).ok())
            .unwrap_or_default()
    }

    pub fn save_sessions(&mut self, sessions: Vec<SessionItem>) {
        self.sessions = sessions;
        let json = serde_json::to_string_pretty(&self.sessions).unwrap_or_default();
        let _ = self.atomic_write(&self.sessions_path(), &json);
    }

    fn load_settings(&self) -> DesktopSettings {
        let path = self.settings_path();
        if !path.exists() {
            return DesktopSettings::default();
        }
        fs::read_to_string(&path)
            .ok()
            .and_then(|data| serde_json::from_str(&data).ok())
            .unwrap_or_default()
    }

    pub fn save_settings(&mut self, settings: DesktopSettings) {
        self.settings = settings;
        let json = serde_json::to_string_pretty(&self.settings).unwrap_or_default();
        let _ = self.atomic_write(&self.settings_path(), &json);
    }

    pub fn update_settings<F: FnOnce(&mut DesktopSettings)>(&mut self, f: F) {
        f(&mut self.settings);
        self.settings.updated_at = crate::data::models::now_ms();
        let json = serde_json::to_string_pretty(&self.settings).unwrap_or_default();
        let _ = self.atomic_write(&self.settings_path(), &json);
    }

    fn load_sync_state(&self) -> SyncStateItem {
        let path = self.sync_state_path();
        if !path.exists() {
            return SyncStateItem::default();
        }
        fs::read_to_string(&path)
            .ok()
            .and_then(|data| serde_json::from_str(&data).ok())
            .unwrap_or_default()
    }

    pub fn save_sync_state(&mut self, state: SyncStateItem) {
        self.sync_state = state;
        let json = serde_json::to_string_pretty(&self.sync_state).unwrap_or_default();
        let _ = self.atomic_write(&self.sync_state_path(), &json);
    }

    fn load_sync_baseline(&self) -> SyncBaseline {
        let path = self.sync_baseline_path();
        if !path.exists() {
            return SyncBaseline::default();
        }
        fs::read_to_string(&path)
            .ok()
            .and_then(|data| serde_json::from_str(&data).ok())
            .unwrap_or_default()
    }

    pub fn save_sync_baseline(&mut self, baseline: SyncBaseline) {
        self.sync_baseline = baseline;
        let json = serde_json::to_string_pretty(&self.sync_baseline).unwrap_or_default();
        let _ = self.atomic_write(&self.sync_baseline_path(), &json);
    }

    pub fn clear_sync_state(&mut self) {
        self.save_sync_state(SyncStateItem::default());
        self.save_sync_baseline(SyncBaseline::default());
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

    fn atomic_write(&self, target: &PathBuf, content: &str) -> std::io::Result<()> {
        let tmp = target.with_extension("tmp");
        {
            let mut file = File::create(&tmp)?;
            file.write_all(content.as_bytes())?;
            file.sync_all()?;
        }
        fs::rename(tmp, target)?;
        self.bump_revision();
        Ok(())
    }
}
