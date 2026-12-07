use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::Local;
use gpui::{Context, RenderImage};
use tokio::sync::RwLock;

use crate::data::{
    cloud_sync::CloudSyncState,
    models::{
        now_ms, DesktopSettings, ProjectItem, SessionItem, SubtaskItem, SyncChoice, SyncStateItem,
        TaskItem,
    },
    storage::DesktopStorage,
    sync_server::SyncServerState,
};
use crate::service::{
    audio::DesktopAudioEngine,
    timer::{DesktopTimerEngine, TimerEvent, TimerMode, TimerState},
};
use crate::ui::state::{
    build_qr_render_image, build_report_view_with_index, build_session_index, build_tasks_view,
    compute_report_chart_key, ensure_contrast_hsla, is_task_pinned, parse_subtasks,
    timer_dropdown_candidates, ActiveModal, CachedReportView, CachedSessionIndex, CachedTasksView,
    DesktopTab, ReportCacheKey, ReportChartKey, ReportPeriod, TaskViewFilter, TasksCacheKey,
    ToastKind, ToastState, UndoAction,
};

enum UiWakeSignal {
    Tick { time_left: u32, mode: TimerMode },
    StateChanged(Box<TimerState>),
    Backend,
}

#[derive(Clone)]
pub struct CachedComboboxCandidate {
    pub id: String,
    pub drop_id: gpui::SharedString,
    pub title: String,
    pub display_title: gpui::SharedString,
    pub title_lower: String,
    pub proj_name_lower: String,
    pub duration_minutes: Option<i32>,
    pub dur_label: Option<gpui::SharedString>,
    pub dot_color: gpui::Hsla,
    pub pinned: bool,
}

type ComboboxCacheEntry = ((u64, bool), Arc<Vec<CachedComboboxCandidate>>);
type ActiveSubtasksCache = ((String, i64), Arc<Vec<SubtaskItem>>);

pub struct FocusModel {
    pub storage: Arc<RwLock<DesktopStorage>>,
    pub timer_engine: Arc<DesktopTimerEngine>,
    pub sync_server_state: Arc<SyncServerState>,
    pub cloud_sync: Arc<CloudSyncState>,
    pub audio_engine: Arc<DesktopAudioEngine>,
    pub rt_handle: tokio::runtime::Handle,
    pub storage_revision: Arc<AtomicU64>,
    pub seen_storage_revision: u64,
    pub data_revision: u64,
    wake_tx: tokio::sync::mpsc::UnboundedSender<UiWakeSignal>,
    storage_retry_pending: bool,

    pub timer_state: TimerState,
    pub cached_tasks: Arc<Vec<TaskItem>>,
    pub cached_projects: Vec<ProjectItem>,
    pub cached_sessions: Vec<SessionItem>,
    pub cached_settings: DesktopSettings,
    pub cached_sync_state: SyncStateItem,

    pub cached_tasks_view: Option<Arc<CachedTasksView>>,
    pub cached_session_index: Option<Arc<CachedSessionIndex>>,
    pub cached_report_view: Option<Arc<CachedReportView>>,
    pub cached_combobox: Option<ComboboxCacheEntry>,
    pub cached_active_subtasks: Option<ActiveSubtasksCache>,
    pub cached_qr: Option<(String, Arc<RenderImage>)>,
    pub cached_cloud_qr: Option<(String, Arc<RenderImage>)>,
    pub cloud_show_qr: bool,
    pub cloud_lan_expanded: bool,
    pub cloud_show_token: bool,
    pub update_state: crate::data::update_checker::UpdateCheckState,

    pub current_tab: DesktopTab,
    pub prev_tab: DesktopTab,
    pub tab_switch_gen: u64,

    pub is_mini_mode: bool,
    pub mini_pos: Option<(f32, f32)>,
    pub mini_drag_anchor: Option<(f32, f32, f32, f32)>,
    pub last_workspace_bounds: Option<gpui::WindowBounds>,
    pub last_workspace_size: gpui::Size<gpui::Pixels>,
    pub last_workspace_origin: Option<gpui::Point<gpui::Pixels>>,
    pub saved_mini_origin: Option<gpui::Point<gpui::Pixels>>,
    pub mini_anchor_origin: Option<gpui::Point<gpui::Pixels>>,
    pub task_view_filter: TaskViewFilter,
    pub selected_task_id: Option<String>,
    pub hovered_task_id: Option<String>,
    pub last_pinned_toggled_at: Option<(String, Instant)>,
    pub is_adding_project: bool,
    pub new_project_color: String,
    pub timer_task_menu_open: bool,
    pub combobox_opened_at: Option<Instant>,
    pub combobox_hovered_idx: usize,
    pub combobox_close_gen: u64,
    pub active_task_swapped_at: Option<Instant>,
    pub timer_subtask_hold: Option<(String, String, String, Instant)>,
    pub timer_subtask_hold_gen: u64,

    pub report_period: ReportPeriod,
    pub report_offset: i64,
    pub prev_report_chart_key: ReportChartKey,
    pub report_anim_gen: u64,
    pub report_anim_started_at: Option<Instant>,
    pub report_hover_bar: Option<String>,
    pub report_hover_cell: Option<String>,
    pub report_hover_color: Option<String>,
    pub report_cursor_pos: Option<(f32, f32)>,
    pub report_follow_pos: (f32, f32),
    pub report_last_hover: Option<(String, String, Option<String>)>,
    pub report_other_open: bool,
    pub report_scroll: gpui::ScrollHandle,

    pub custom_work_open: bool,
    pub custom_short_break_open: bool,
    pub custom_long_break_open: bool,
    pub custom_long_break_interval_open: bool,
    pub custom_daily_goal_open: bool,
    pub custom_task_dur_open_for: Option<String>,

    pub active_modal: Option<ActiveModal>,
    pub active_toast: Option<ToastState>,
    pub next_toast_id: u64,

    pub last_known_paired_id: Option<String>,
    pub seen_sync_error_seq: u64,
    pub seen_desktop_prompt_seq: u64,
    pub seen_review_changed_seq: u64,
    pub seen_desktop_sync_ok_seq: u64,
    pub sync_review_choices: HashMap<String, SyncChoice>,

    pub workspace_window: Option<gpui::WindowHandle<gpui_base::Root>>,
}

impl FocusModel {
    pub fn new(
        storage: Arc<RwLock<DesktopStorage>>,
        timer_engine: Arc<DesktopTimerEngine>,
        sync_server_state: Arc<SyncServerState>,
        cloud_sync: Arc<CloudSyncState>,
        audio_engine: Arc<DesktopAudioEngine>,
        rt_handle: tokio::runtime::Handle,
        cx: &mut Context<Self>,
    ) -> Self {
        let (
            storage_revision,
            seen_storage_revision,
            cached_tasks,
            cached_projects,
            cached_sessions,
            cached_settings,
            cached_sync_state,
            timer_state,
        ) = rt_handle.block_on(async {
            let st = storage.read().await;
            let rev_h = st.revision_handle();
            let rev = st.revision();
            let tasks = Arc::new(st.tasks.clone());
            let projects = st.projects.clone();
            let sessions = st.sessions.clone();
            let settings = st.settings.clone();
            let sync = st.sync_state.clone();
            drop(st);
            let ts = timer_engine.get_state().await;
            (rev_h, rev, tasks, projects, sessions, settings, sync, ts)
        });

        let selected_task_id = cached_tasks
            .iter()
            .find(|t| !t.is_deleted && !t.completed)
            .map(|t| t.id.clone());
        let today = Local::now().date_naive();
        let initial_chart_key = compute_report_chart_key(ReportPeriod::Weekly, 0, today);
        let last_known_paired_id = cached_sync_state.paired_device_id.clone();

        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<UiWakeSignal>();
        let wake_tx = tx.clone();
        let sync_tx = tx.clone();
        sync_server_state.set_ui_waker(Arc::new(move || {
            let _ = sync_tx.send(UiWakeSignal::Backend);
        }));
        let cloud_tx = tx.clone();
        cloud_sync.set_ui_waker(Arc::new(move || {
            let _ = cloud_tx.send(UiWakeSignal::Backend);
        }));
        let mut timer_rx = timer_engine.subscribe();
        let timer_tx = tx.clone();
        let engine_for_rx = timer_engine.clone();
        let cloud_for_timer = cloud_sync.clone();
        rt_handle.spawn(async move {
            loop {
                match timer_rx.recv().await {
                    Ok(TimerEvent::Tick { time_left, mode }) => {
                        let _ = timer_tx.send(UiWakeSignal::Tick { time_left, mode });
                    }
                    Ok(TimerEvent::StateChanged(st)) => {
                        let _ = timer_tx.send(UiWakeSignal::StateChanged(Box::new(st)));
                    }
                    Ok(TimerEvent::SessionFinished { .. }) => {
                        cloud_for_timer.trigger_sync();
                        let _ = timer_tx.send(UiWakeSignal::Backend);
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {
                        let st = engine_for_rx.get_state().await;
                        let _ = timer_tx.send(UiWakeSignal::StateChanged(Box::new(st)));
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                }
            }
        });

        let date_tx = tx;
        rt_handle.spawn(async move {
            let mut last_day = Local::now().date_naive();
            loop {
                tokio::time::sleep(std::time::Duration::from_secs(60)).await;
                let cur_day = Local::now().date_naive();
                if cur_day != last_day {
                    last_day = cur_day;
                    let _ = date_tx.send(UiWakeSignal::Backend);
                }
            }
        });

        cx.spawn(async move |this, cx| {
            while let Some(first) = rx.recv().await {
                let mut batch = vec![first];
                while let Ok(next) = rx.try_recv() {
                    batch.push(next);
                }
                let ok = this
                    .update(cx, |model, cx| {
                        for sig in batch {
                            model.apply_wake_signal(sig);
                        }
                        model.sync_from_backend(cx);
                    })
                    .is_ok();
                if !ok {
                    break;
                }
            }
        })
        .detach();

        let mut model = Self {
            storage,
            timer_engine,
            sync_server_state,
            cloud_sync,
            audio_engine,
            rt_handle,
            storage_revision,
            seen_storage_revision,
            data_revision: 1,
            wake_tx,
            storage_retry_pending: false,
            timer_state,
            cached_tasks,
            cached_projects,
            cached_sessions,
            cached_settings,
            cached_sync_state,
            cached_tasks_view: None,
            cached_session_index: None,
            cached_report_view: None,
            cached_combobox: None,
            cached_active_subtasks: None,
            cached_qr: None,
            cached_cloud_qr: None,
            cloud_show_qr: false,
            cloud_lan_expanded: false,
            cloud_show_token: false,
            update_state: crate::data::update_checker::UpdateCheckState::Idle,
            current_tab: DesktopTab::Timer,
            prev_tab: DesktopTab::Timer,
            tab_switch_gen: 0,
            is_mini_mode: false,
            mini_pos: None,
            mini_drag_anchor: None,
            last_workspace_bounds: None,
            last_workspace_size: gpui::size(gpui::px(1120.), gpui::px(740.)),
            last_workspace_origin: None,
            saved_mini_origin: None,
            mini_anchor_origin: None,
            task_view_filter: TaskViewFilter::Today,
            selected_task_id,
            hovered_task_id: None,
            last_pinned_toggled_at: None,
            is_adding_project: false,
            new_project_color: "#1F5E3B".to_string(),
            timer_task_menu_open: false,
            combobox_opened_at: None,
            combobox_hovered_idx: 0,
            combobox_close_gen: 0,
            active_task_swapped_at: None,
            timer_subtask_hold: None,
            timer_subtask_hold_gen: 0,
            report_period: ReportPeriod::Weekly,
            report_offset: 0,
            prev_report_chart_key: initial_chart_key,
            report_anim_gen: 0,
            report_anim_started_at: Some(Instant::now()),
            custom_work_open: false,
            custom_short_break_open: false,
            custom_long_break_open: false,
            custom_long_break_interval_open: false,
            custom_daily_goal_open: false,
            report_hover_bar: None,
            report_hover_cell: None,
            report_hover_color: None,
            report_cursor_pos: None,
            report_follow_pos: (0.0, 0.0),
            report_last_hover: None,
            report_other_open: false,
            report_scroll: gpui::ScrollHandle::new(),
            custom_task_dur_open_for: None,
            active_modal: None,
            active_toast: None,
            next_toast_id: 1,
            last_known_paired_id,
            seen_sync_error_seq: 0,
            seen_desktop_prompt_seq: 0,
            seen_review_changed_seq: 0,
            seen_desktop_sync_ok_seq: u64::default(),
            sync_review_choices: HashMap::new(),
            workspace_window: None,
        };
        model.check_for_updates(true, cx);
        model
    }

    pub fn check_for_updates(&mut self, silent: bool, cx: &mut Context<Self>) {
        if matches!(
            self.update_state,
            crate::data::update_checker::UpdateCheckState::Checking
        ) {
            return;
        }
        if !silent {
            self.update_state = crate::data::update_checker::UpdateCheckState::Checking;
            cx.notify();
        }
        let (tx, rx) = tokio::sync::oneshot::channel();
        self.rt_handle.spawn(async move {
            let res = crate::data::update_checker::check_latest_release().await;
            let _ = tx.send(res);
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.await {
                let _ = this.update(cx, |m, cx| {
                    match res {
                        Ok(Some(info)) => {
                            m.update_state =
                                crate::data::update_checker::UpdateCheckState::UpdateAvailable(
                                    info,
                                );
                        }
                        Ok(None) => {
                            m.update_state =
                                crate::data::update_checker::UpdateCheckState::UpToDate {
                                    current_version:
                                        crate::data::update_checker::current_app_version()
                                            .to_string(),
                                };
                        }
                        Err(err) => {
                            if !silent {
                                m.update_state =
                                    crate::data::update_checker::UpdateCheckState::Error(err);
                            }
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn apply_wake_signal(&mut self, sig: UiWakeSignal) {
        match sig {
            UiWakeSignal::Tick { time_left, mode } => {
                self.timer_state.time_left = time_left;
                self.timer_state.mode = mode;
            }
            UiWakeSignal::StateChanged(st) => {
                self.timer_state = *st;
            }
            UiWakeSignal::Backend => {}
        }
    }

    pub fn sync_from_backend(&mut self, cx: &mut Context<Self>) {
        let rev = self.storage_revision.load(Ordering::Acquire);
        if rev != self.seen_storage_revision {
            let snapshot = self.storage.try_read().ok().map(|st| {
                (
                    st.tasks.clone(),
                    st.projects.clone(),
                    st.sessions.clone(),
                    st.settings.clone(),
                    st.sync_state.clone(),
                )
            });
            if let Some((tasks, projects, sessions, settings, sync)) = snapshot {
                self.seen_storage_revision = rev;
                self.storage_retry_pending = false;
                self.cached_tasks = Arc::new(tasks);
                self.cached_projects = projects;
                self.cached_sessions = sessions;
                if settings.updated_at >= self.cached_settings.updated_at {
                    self.cached_settings = settings;
                }
                self.cached_sync_state = sync;
                self.data_revision = self.data_revision.wrapping_add(1);

                if self.cached_sync_state.paired_device_id != self.last_known_paired_id {
                    self.last_known_paired_id = self.cached_sync_state.paired_device_id.clone();
                    if let Some(name) = &self.cached_sync_state.paired_device_name {
                        self.show_toast(format!("Paired with {}.", name), ToastKind::Success, None);
                    }
                }
            } else if !self.storage_retry_pending {
                self.storage_retry_pending = true;
                let storage = self.storage.clone();
                let wake_tx = self.wake_tx.clone();
                self.rt_handle.spawn(async move {
                    let _guard = storage.read().await;
                    drop(_guard);
                    let _ = wake_tx.send(UiWakeSignal::Backend);
                });
            }
        } else {
            self.storage_retry_pending = false;
        }

        if let Some(ref cur_active) = self.timer_state.active_task {
            if let Some(newer) = self.cached_tasks.iter().find(|t| {
                t.id == cur_active.id && !t.is_deleted && t.updated_at > cur_active.updated_at
            }) {
                self.timer_state.active_task = Some(newer.clone());
            }
        }

        let err_seq = self.sync_server_state.error_seq();
        if err_seq != self.seen_sync_error_seq {
            self.seen_sync_error_seq = err_seq;
            if let Some(err) = self.sync_server_state.last_error() {
                self.show_toast(err, ToastKind::Warning, None);
            }
        }
        let ok_seq = self.sync_server_state.desktop_sync_ok_seq();
        if ok_seq != self.seen_desktop_sync_ok_seq {
            self.seen_desktop_sync_ok_seq = ok_seq;
            self.show_toast("Sync completed.", ToastKind::Success, None);
        }
        let prompt_seq = self.sync_server_state.desktop_prompt_seq();
        if prompt_seq != self.seen_desktop_prompt_seq {
            self.seen_desktop_prompt_seq = prompt_seq;
            self.show_toast(
                "Sync differences ready for review.",
                ToastKind::Info,
                Some(UndoAction::ReviewSync),
            );
        }

        cx.notify();
    }

    pub fn get_or_parse_active_subtasks(&mut self) -> Option<(String, Arc<Vec<SubtaskItem>>)> {
        let t = self.timer_state.active_task.as_ref()?;
        if let Some(((cid, cupd), subs)) = &self.cached_active_subtasks {
            if *cid == t.id && *cupd == t.updated_at {
                return Some((cid.clone(), Arc::clone(subs)));
            }
        }
        let parsed = Arc::new(parse_subtasks(&t.subtasks_json));
        let id = t.id.clone();
        let upd = t.updated_at;
        self.cached_active_subtasks = Some(((id.clone(), upd), Arc::clone(&parsed)));
        Some((id, parsed))
    }

    pub fn show_toast(
        &mut self,
        message: impl Into<String>,
        kind: ToastKind,
        undo: Option<UndoAction>,
    ) {
        let id = self.next_toast_id;
        self.next_toast_id += 1;
        let duration_secs = if undo.is_some() { 5.0 } else { 2.8 };
        self.active_toast = Some(ToastState {
            id,
            message: message.into(),
            kind,
            undo,
            created_at: std::time::Instant::now(),
            duration_secs,
        });
    }

    pub fn get_or_build_tasks_view(&mut self) -> Arc<CachedTasksView> {
        let key = TasksCacheKey {
            data_revision: self.data_revision,
            filter: self.task_view_filter,
            selected_task_id: self.selected_task_id.clone(),
        };
        if self.cached_tasks_view.as_ref().is_none_or(|c| c.key != key) {
            self.cached_tasks_view = Some(Arc::new(build_tasks_view(
                key,
                &self.cached_tasks,
                &self.cached_projects,
            )));
        }
        self.cached_tasks_view.as_ref().unwrap().clone()
    }

    pub fn get_or_build_report_view(&mut self) -> Arc<CachedReportView> {
        let today = Local::now().date_naive();
        let chart_key = compute_report_chart_key(self.report_period, self.report_offset, today);
        if chart_key != self.prev_report_chart_key {
            self.prev_report_chart_key = chart_key;
            self.report_anim_gen = self.report_anim_gen.wrapping_add(1);
            self.report_anim_started_at = Some(Instant::now());
        }
        if self
            .cached_session_index
            .as_ref()
            .is_none_or(|idx| idx.data_revision != self.data_revision)
        {
            self.cached_session_index = Some(Arc::new(build_session_index(
                self.data_revision,
                &self.cached_sessions,
            )));
        }
        let key = ReportCacheKey {
            data_revision: self.data_revision,
            period: self.report_period,
            offset: self.report_offset,
            today,
            daily_goal_bits: self.cached_settings.daily_goal_hours.to_bits(),
        };
        if self
            .cached_report_view
            .as_ref()
            .is_none_or(|c| c.key != key)
        {
            let idx = self.cached_session_index.as_ref().unwrap();
            self.cached_report_view = Some(Arc::new(build_report_view_with_index(
                key,
                &self.cached_sessions,
                &self.cached_projects,
                idx,
            )));
        }
        Arc::clone(self.cached_report_view.as_ref().unwrap())
    }

    pub fn clear_report_hover(&mut self) {
        self.report_hover_bar = None;
        self.report_hover_cell = None;
        self.report_hover_color = None;
        self.report_cursor_pos = None;
        self.report_other_open = false;
    }

    pub fn clear_report_hover_and_notify(&mut self, cx: &mut Context<Self>) {
        if self.report_hover_bar.is_some()
            || self.report_hover_cell.is_some()
            || self.report_hover_color.is_some()
            || self.report_cursor_pos.is_some()
        {
            self.report_hover_bar = None;
            self.report_hover_cell = None;
            self.report_hover_color = None;
            self.report_cursor_pos = None;
            cx.notify();
        }
    }

    pub fn set_report_bar_hover(&mut self, next: Option<String>, cx: &mut Context<Self>) {
        self.set_report_bar_hover_with_color(next, None, cx);
    }

    pub fn set_report_bar_hover_with_color(
        &mut self,
        next: Option<String>,
        color: Option<String>,
        cx: &mut Context<Self>,
    ) {
        if self.report_hover_bar != next || self.report_hover_color != color {
            self.report_hover_bar = next;
            if self.report_hover_bar.is_some() {
                self.report_hover_cell = None;
                self.report_hover_color = color;
            } else if self.report_hover_cell.is_none() {
                self.report_hover_color = None;
            }
            cx.notify();
        }
    }

    pub fn set_report_bar_hover_for(
        &mut self,
        hovered: bool,
        tip: &str,
        color: Option<String>,
        cx: &mut Context<Self>,
    ) {
        if hovered {
            self.set_report_bar_hover_with_color(Some(tip.to_string()), color, cx);
        } else if self.report_hover_bar.as_deref() == Some(tip) {
            self.set_report_bar_hover_with_color(None, None, cx);
        }
    }

    pub fn set_report_cell_hover(&mut self, next: Option<String>, cx: &mut Context<Self>) {
        if self.report_hover_cell != next {
            self.report_hover_cell = next;
            if self.report_hover_cell.is_some() {
                self.report_hover_bar = None;
                self.report_hover_color = None;
            }
            cx.notify();
        }
    }

    pub fn set_report_cell_hover_for(&mut self, hovered: bool, tip: &str, cx: &mut Context<Self>) {
        if hovered {
            self.set_report_cell_hover(Some(tip.to_string()), cx);
        } else if self.report_hover_cell.as_deref() == Some(tip) {
            self.set_report_cell_hover(None, cx);
        }
    }

    pub fn set_report_cursor_pos(&mut self, lx: f32, ly: f32, cx: &mut Context<Self>) {
        let was_none = self.report_cursor_pos.is_none();
        self.report_cursor_pos = Some((lx, ly));
        if was_none {
            self.report_follow_pos = (lx + 15.0, ly + 15.0);
        }
        if self.report_hover_bar.is_some() || self.report_hover_cell.is_some() {
            cx.notify();
        }
    }

    pub fn step_report_offset(&mut self, delta: i64, cx: &mut Context<Self>) {
        if self.report_period == ReportPeriod::All {
            return;
        }
        let min_off = self.get_or_build_report_view().min_offset;
        let next = (self.report_offset + delta).clamp(min_off, 0);
        if next != self.report_offset {
            self.report_offset = next;
            self.clear_report_hover();
            cx.notify();
        }
    }

    pub fn reset_report_offset(&mut self, cx: &mut Context<Self>) {
        if self.report_offset != 0 {
            self.report_offset = 0;
            self.clear_report_hover();
            cx.notify();
        }
    }

    pub fn switch_report_period(&mut self, next_period: ReportPeriod, cx: &mut Context<Self>) {
        use chrono::Datelike as _;
        if self.report_period == next_period {
            return;
        }
        let today = Local::now().date_naive();
        let days_from_mon = today.weekday().num_days_from_monday() as i64;
        let monday_this = today - chrono::Duration::days(days_from_mon);
        let m_now = today.year() * 12 + (today.month() as i32 - 1);

        let anchor_date = match self.report_period {
            ReportPeriod::Daily => today + chrono::Duration::days(self.report_offset),
            ReportPeriod::Weekly => {
                if self.report_offset == 0 {
                    today
                } else {
                    monday_this + chrono::Duration::weeks(self.report_offset)
                }
            }
            ReportPeriod::Monthly => {
                if self.report_offset == 0 {
                    today
                } else {
                    let total_m = m_now + self.report_offset as i32;
                    let year = total_m.div_euclid(12);
                    let month = (total_m.rem_euclid(12) + 1) as u32;
                    chrono::NaiveDate::from_ymd_opt(year, month, 1).unwrap_or(today)
                }
            }
            ReportPeriod::All => today,
        };

        let next_offset = match next_period {
            ReportPeriod::Daily => (anchor_date - today).num_days().min(0),
            ReportPeriod::Weekly => {
                let anchor_mon = anchor_date
                    - chrono::Duration::days(anchor_date.weekday().num_days_from_monday() as i64);
                ((anchor_mon - monday_this).num_days() / 7).min(0)
            }
            ReportPeriod::Monthly => {
                let m_anchor = anchor_date.year() * 12 + (anchor_date.month() as i32 - 1);
                ((m_anchor - m_now) as i64).min(0)
            }
            ReportPeriod::All => 0,
        };

        self.report_period = next_period;
        self.report_offset = next_offset;
        self.clear_report_hover();
        cx.notify();
    }

    pub fn jump_to_report_period(
        &mut self,
        period: ReportPeriod,
        offset: i64,
        cx: &mut Context<Self>,
    ) {
        self.report_period = period;
        self.report_offset = offset.min(0);
        self.clear_report_hover();
        cx.notify();
    }

    pub fn get_or_build_qr(&mut self) -> Option<Arc<RenderImage>> {
        let payload = self.sync_server_state.get_pairing_qr_payload();
        if let Some((cached_p, img)) = &self.cached_qr {
            if cached_p == &payload {
                return Some(img.clone());
            }
        }
        let img = build_qr_render_image(&payload)?;
        self.cached_qr = Some((payload, img.clone()));
        Some(img)
    }

    pub fn get_or_build_cloud_qr(&mut self) -> Option<Arc<RenderImage>> {
        let url = self.cached_sync_state.cloud_server_url.as_deref()?.trim();
        let tok = self.cached_sync_state.cloud_api_token.as_deref()?.trim();
        if url.is_empty() || tok.is_empty() {
            return None;
        }
        let payload = CloudSyncState::get_cloud_qr_payload(url, tok);
        if let Some((cached_p, img)) = &self.cached_cloud_qr {
            if cached_p == &payload {
                return Some(img.clone());
            }
        }
        let img = build_qr_render_image(&payload)?;
        self.cached_cloud_qr = Some((payload, img.clone()));
        Some(img)
    }

    pub fn save_cloud_config(
        &mut self,
        url: String,
        token: String,
        enabled: bool,
        cx: &mut Context<Self>,
    ) {
        let clean_url = url.trim().trim_end_matches('/').to_string();
        let clean_tok = token.trim().to_string();
        if enabled && (clean_url.is_empty() || clean_tok.is_empty()) {
            self.show_toast(
                "Enter both Server URL and API Token.",
                ToastKind::Warning,
                None,
            );
            cx.notify();
            return;
        }
        self.cached_sync_state.cloud_server_url = if clean_url.is_empty() {
            None
        } else {
            Some(clean_url)
        };
        self.cached_sync_state.cloud_api_token = if clean_tok.is_empty() {
            None
        } else {
            Some(clean_tok)
        };
        self.cached_sync_state.cloud_sync_enabled = enabled;
        self.cached_cloud_qr = None;
        let next_sync = self.cached_sync_state.clone();
        let storage = self.storage.clone();
        let cloud = self.cloud_sync.clone();
        self.rt_handle.spawn(async move {
            let (path, bytes, disk_lock) = {
                let mut st = storage.write().await;
                st.stage_sync_state(next_sync)
            };
            DesktopStorage::flush_writes_async(vec![(path, bytes)], disk_lock).await;
            cloud.notify_config_changed();
        });
        self.show_toast(
            if enabled {
                "Cloud sync saved & syncing..."
            } else {
                "Cloud sync saved."
            },
            ToastKind::Info,
            None,
        );
        cx.notify();
    }

    pub fn toggle_cloud_sync(&mut self, enabled: bool, cx: &mut Context<Self>) {
        self.cached_sync_state.cloud_sync_enabled = enabled;
        let next_sync = self.cached_sync_state.clone();
        let storage = self.storage.clone();
        let cloud = self.cloud_sync.clone();
        self.rt_handle.spawn(async move {
            let (path, bytes, disk_lock) = {
                let mut st = storage.write().await;
                st.stage_sync_state(next_sync)
            };
            DesktopStorage::flush_writes_async(vec![(path, bytes)], disk_lock).await;
            cloud.notify_config_changed();
        });
        cx.notify();
    }

    pub fn sync_cloud_now(&mut self, cx: &mut Context<Self>) {
        let cloud = self.cloud_sync.clone();
        let wake_tx = self.wake_tx.clone();
        self.rt_handle.spawn(async move {
            let _ = cloud.sync_now_async().await;
            let _ = wake_tx.send(UiWakeSignal::Backend);
        });
        self.show_toast("Cloud sync requested.", ToastKind::Info, None);
        cx.notify();
    }

    pub fn set_tab(&mut self, tab: DesktopTab, cx: &mut Context<Self>) {
        if self.current_tab != tab {
            self.prev_tab = self.current_tab;
            self.current_tab = tab;
            self.tab_switch_gen = self.tab_switch_gen.wrapping_add(1);
            self.timer_task_menu_open = false;
            self.clear_report_hover();
            if tab == DesktopTab::Reports {
                self.report_anim_started_at = Some(Instant::now());
            }
            cx.notify();
        }
    }

    pub fn toggle_timer(&mut self, cx: &mut Context<Self>) {
        let engine = self.timer_engine.clone();
        self.rt_handle.spawn(async move {
            engine.toggle_play().await;
        });
        cx.notify();
    }

    pub fn restart_timer(&mut self, cx: &mut Context<Self>) {
        let engine = self.timer_engine.clone();
        self.rt_handle.spawn(async move {
            engine.restart().await;
        });
        cx.notify();
    }

    pub fn skip_timer(&mut self, cx: &mut Context<Self>) {
        let engine = self.timer_engine.clone();
        self.rt_handle.spawn(async move {
            engine.skip().await;
        });
        cx.notify();
    }

    pub fn get_or_build_combobox_candidates(
        &mut self,
        is_dark: bool,
    ) -> Arc<Vec<CachedComboboxCandidate>> {
        let key = (self.data_revision, is_dark);
        if let Some((cached_key, cached_vec)) = &self.cached_combobox {
            if *cached_key == key {
                return Arc::clone(cached_vec);
            }
        }
        let card_bg_rgb = if is_dark {
            (26, 26, 26)
        } else {
            (250, 250, 250)
        };
        let list = timer_dropdown_candidates(&self.cached_tasks)
            .into_iter()
            .map(|t| {
                let (proj_name, hex) = t
                    .project_id
                    .as_deref()
                    .and_then(|pid| {
                        self.cached_projects
                            .iter()
                            .find(|p| p.id == pid && !p.is_deleted)
                    })
                    .map(|p| (p.name.clone(), p.color.clone()))
                    .unwrap_or_else(|| {
                        (
                            "General".to_string(),
                            crate::ui::state::GENERAL_CATEGORY_HEX.to_string(),
                        )
                    });
                let dot_color = ensure_contrast_hsla(&hex, card_bg_rgb, 3.0, is_dark);
                let title_lower = t.title.to_lowercase();
                let proj_name_lower = proj_name.to_lowercase();
                let pinned = is_task_pinned(&t.priority);
                let drop_id = gpui::SharedString::from(format!("timer-drop-{}", t.id));
                let display_title =
                    gpui::SharedString::from(crate::ui::state::truncate_chars(&t.title, 24));
                let dur_label = t
                    .duration_minutes
                    .map(|d| gpui::SharedString::from(format!("{}m", d)));
                CachedComboboxCandidate {
                    id: t.id.clone(),
                    drop_id,
                    title: t.title.clone(),
                    display_title,
                    title_lower,
                    proj_name_lower,
                    duration_minutes: t.duration_minutes,
                    dur_label,
                    dot_color,
                    pinned,
                }
            })
            .collect();
        let arc = Arc::new(list);
        self.cached_combobox = Some((key, Arc::clone(&arc)));
        arc
    }

    pub fn switch_mode(&mut self, mode: TimerMode, cx: &mut Context<Self>) {
        if self.timer_task_menu_open {
            self.timer_task_menu_open = false;
            self.combobox_close_gen = self.combobox_close_gen.wrapping_add(1);
        }
        let engine = self.timer_engine.clone();
        self.rt_handle.spawn(async move {
            engine.set_mode(mode).await;
        });
        cx.notify();
    }

    fn active_combobox_index(&self, task_id: Option<&str>) -> usize {
        match task_id {
            None => 0,
            Some(id) => timer_dropdown_candidates(&self.cached_tasks)
                .iter()
                .position(|t| t.id == id)
                .map(|p| p + 1)
                .unwrap_or(0),
        }
    }

    pub fn set_timer_task_menu_open(&mut self, open: bool, cx: &mut Context<Self>) {
        self.combobox_close_gen = self.combobox_close_gen.wrapping_add(1);
        if open && !self.timer_task_menu_open {
            self.combobox_opened_at = Some(Instant::now());
            let active_id = self.timer_state.active_task.as_ref().map(|t| t.id.clone());
            self.combobox_hovered_idx = self.active_combobox_index(active_id.as_deref());
        }
        self.timer_task_menu_open = open;
        cx.notify();
    }

    pub fn toggle_task_pin(&mut self, task_id: &str, cx: &mut Context<Self>) {
        self.last_pinned_toggled_at = Some((task_id.to_string(), Instant::now()));
        self.update_task(
            task_id,
            |tk| {
                tk.priority = if is_task_pinned(&tk.priority) {
                    "medium".to_string()
                } else {
                    "high".to_string()
                };
            },
            cx,
        );
    }

    pub fn select_active_task(&mut self, task: Option<TaskItem>, cx: &mut Context<Self>) {
        let chosen_id = task.as_ref().map(|t| t.id.clone());
        let chosen_idx = self.active_combobox_index(chosen_id.as_deref());
        if self
            .timer_subtask_hold
            .as_ref()
            .is_some_and(|(htid, _, _, _)| Some(htid.as_str()) != chosen_id.as_deref())
        {
            self.timer_subtask_hold = None;
            self.timer_subtask_hold_gen = self.timer_subtask_hold_gen.wrapping_add(1);
        }
        self.timer_state.active_task = task.clone();
        self.active_task_swapped_at = Some(Instant::now());
        self.combobox_hovered_idx = chosen_idx;
        if let Some(ref t) = task {
            self.selected_task_id = Some(t.id.clone());
        }
        let engine = self.timer_engine.clone();
        self.rt_handle.spawn(async move {
            engine.set_active_task(task).await;
        });
        if self.timer_task_menu_open {
            self.combobox_close_gen = self.combobox_close_gen.wrapping_add(1);
            let close_gen = self.combobox_close_gen;
            cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(140))
                    .await;
                let _ = this.update(cx, |m, cx| {
                    if m.combobox_close_gen == close_gen && m.timer_task_menu_open {
                        m.timer_task_menu_open = false;
                        cx.notify();
                    }
                });
            })
            .detach();
        }
        cx.notify();
    }

    pub fn start_task(&mut self, task: TaskItem, cx: &mut Context<Self>) {
        if self
            .timer_subtask_hold
            .as_ref()
            .is_some_and(|(htid, _, _, _)| htid != &task.id)
        {
            self.timer_subtask_hold = None;
            self.timer_subtask_hold_gen = self.timer_subtask_hold_gen.wrapping_add(1);
        }
        self.selected_task_id = Some(task.id.clone());
        self.active_task_swapped_at = Some(Instant::now());
        self.set_tab(DesktopTab::Timer, cx);
        let engine = self.timer_engine.clone();
        self.rt_handle.spawn(async move {
            engine.start_task(task).await;
        });
        cx.notify();
    }

    pub fn add_task(&mut self, title: String, cx: &mut Context<Self>) {
        let trimmed = title.trim().to_string();
        if trimmed.is_empty() {
            return;
        }
        let project_id = match self.task_view_filter {
            TaskViewFilter::Project(idx) => self
                .cached_projects
                .iter()
                .filter(|p| !p.is_deleted)
                .nth(idx)
                .map(|p| p.id.clone()),
            _ => None,
        };
        let schedule_type = match self.task_view_filter {
            TaskViewFilter::Planned => "planned".to_string(),
            _ => "today".to_string(),
        };
        let now = now_ms();
        let new_task = TaskItem {
            id: uuid::Uuid::new_v4().to_string(),
            title: trimmed,
            project_id,
            completed: false,
            estimated_pomos: 1,
            completed_pomos: 0,
            priority: "medium".to_string(),
            schedule_type,
            scheduled_date: None,
            weekly_days_csv: None,
            subtasks_json: "[]".to_string(),
            created_at: now,
            duration_minutes: None,
            updated_at: now,
            is_deleted: false,
        };
        self.selected_task_id = Some(new_task.id.clone());
        Arc::make_mut(&mut self.cached_tasks).insert(0, new_task);
        self.persist_tasks_async();
        self.show_toast("Task added.", ToastKind::Success, None);
        cx.notify();
    }

    pub fn add_project(&mut self, name: String, cx: &mut Context<Self>) {
        let trimmed = name.trim().to_string();
        if trimmed.is_empty() {
            return;
        }
        let now = now_ms();
        let proj = ProjectItem {
            id: uuid::Uuid::new_v4().to_string(),
            name: trimmed,
            color: self.new_project_color.clone(),
            icon: "folder".to_string(),
            pomodoros: 0,
            updated_at: now,
            is_deleted: false,
        };
        self.cached_projects.push(proj);
        self.is_adding_project = false;
        let projects = self.cached_projects.clone();
        let storage = self.storage.clone();
        let sync = self.sync_server_state.clone();
        let cloud = self.cloud_sync.clone();
        self.data_revision = self.data_revision.wrapping_add(1);
        self.rt_handle.spawn(async move {
            let (path, bytes, disk_lock) = {
                let mut st = storage.write().await;
                st.stage_projects(projects)
            };
            DesktopStorage::flush_writes_async(vec![(path, bytes)], disk_lock).await;
            sync.broadcast_change();
            cloud.trigger_sync();
        });
        self.show_toast("Project added.", ToastKind::Success, None);
        cx.notify();
    }

    pub fn execute_delete_project(&mut self, project_id: &str, cx: &mut Context<Self>) {
        let now = now_ms();
        let mut deleted_any = false;
        for p in &mut self.cached_projects {
            if p.id == project_id && !p.is_deleted {
                p.is_deleted = true;
                p.updated_at = now;
                deleted_any = true;
            }
        }
        if !deleted_any {
            return;
        }

        let mut tasks_changed = false;
        for t in Arc::make_mut(&mut self.cached_tasks).iter_mut() {
            if t.project_id.as_deref() == Some(project_id) {
                t.project_id = None;
                t.updated_at = now;
                tasks_changed = true;
            }
        }

        let updated_active_task = self.timer_state.active_task.as_mut().and_then(|active| {
            if active.project_id.as_deref() == Some(project_id) {
                active.project_id = None;
                active.updated_at = now;
                Some(active.clone())
            } else {
                None
            }
        });

        if matches!(self.task_view_filter, TaskViewFilter::Project(_)) {
            self.task_view_filter = TaskViewFilter::Today;
        }

        self.data_revision = self.data_revision.wrapping_add(1);
        let projects = self.cached_projects.clone();
        let tasks_opt = if tasks_changed {
            Some((*self.cached_tasks).clone())
        } else {
            None
        };
        let storage = self.storage.clone();
        let sync = self.sync_server_state.clone();
        let cloud = self.cloud_sync.clone();
        let engine = self.timer_engine.clone();
        self.rt_handle.spawn(async move {
            let (writes, disk_lock) = {
                let mut st = storage.write().await;
                let mut batch = Vec::with_capacity(2);
                let (p_path, p_bytes, lock) = st.stage_projects(projects);
                batch.push((p_path, p_bytes));
                if let Some(tasks) = tasks_opt {
                    let (t_path, t_bytes, _) = st.stage_tasks(tasks);
                    batch.push((t_path, t_bytes));
                }
                (batch, lock)
            };
            DesktopStorage::flush_writes_async(writes, disk_lock).await;
            if let Some(active) = updated_active_task {
                engine.sync_active_task_metadata(active).await;
            }
            sync.broadcast_change();
            cloud.trigger_sync();
        });
        self.show_toast("Category deleted.", ToastKind::Success, None);
        cx.notify();
    }

    pub fn toggle_task_completed(
        &mut self,
        task_id: &str,
        completed: bool,
        cx: &mut Context<Self>,
    ) {
        if let Some(t) = Arc::make_mut(&mut self.cached_tasks)
            .iter_mut()
            .find(|t| t.id == task_id)
        {
            t.completed = completed;
            t.updated_at = now_ms();
        }
        self.persist_tasks_async();
        if completed {
            self.show_toast(
                "Task completed.",
                ToastKind::Success,
                Some(UndoAction::RestoreTask(task_id.to_string())),
            );
        }
        cx.notify();
    }

    pub fn update_task<F>(&mut self, task_id: &str, mutate: F, cx: &mut Context<Self>)
    where
        F: FnOnce(&mut TaskItem),
    {
        let mut updated_clone = None;
        if let Some(t) = Arc::make_mut(&mut self.cached_tasks)
            .iter_mut()
            .find(|t| t.id == task_id)
        {
            mutate(t);
            t.updated_at = now_ms();
            updated_clone = Some(t.clone());
        }
        if let Some(updated) = updated_clone {
            if self
                .timer_state
                .active_task
                .as_ref()
                .is_some_and(|at| at.id == task_id)
            {
                self.timer_state.active_task = Some(updated.clone());
                let engine = self.timer_engine.clone();
                let updated_for_engine = updated;
                self.rt_handle.spawn(async move {
                    engine.sync_active_task_metadata(updated_for_engine).await;
                });
            }
        }
        self.persist_tasks_async();
        cx.notify();
    }

    pub fn set_task_project(
        &mut self,
        task_id: &str,
        project_id: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.update_task(task_id, |t| t.project_id = project_id, cx);
    }

    pub fn toggle_subtask(&mut self, task_id: &str, sub_id: &str, cx: &mut Context<Self>) {
        let sub_id = sub_id.to_string();
        self.update_task(
            task_id,
            |t| {
                let mut subs = crate::ui::state::parse_subtasks(&t.subtasks_json);
                if let Some(item) = subs.iter_mut().find(|s| s.id == sub_id) {
                    item.completed = !item.completed;
                }
                t.subtasks_json = serde_json::to_string(&subs).unwrap_or_else(|_| "[]".into());
            },
            cx,
        );
    }

    pub fn click_timer_subtask_pill(
        &mut self,
        task_id: &str,
        sub_id: &str,
        sub_title: &str,
        cx: &mut Context<Self>,
    ) {
        let is_undoing_hold =
            self.timer_subtask_hold
                .as_ref()
                .is_some_and(|(htid, hsid, _, hat)| {
                    htid == task_id && hsid == sub_id && hat.elapsed() < Duration::from_secs(3)
                });
        self.timer_subtask_hold_gen = self.timer_subtask_hold_gen.wrapping_add(1);
        let hold_gen = self.timer_subtask_hold_gen;

        if is_undoing_hold {
            self.timer_subtask_hold = None;
            let sid = sub_id.to_string();
            self.update_task(
                task_id,
                |t| {
                    let mut subs = crate::ui::state::parse_subtasks(&t.subtasks_json);
                    if let Some(item) = subs.iter_mut().find(|s| s.id == sid) {
                        item.completed = false;
                    }
                    t.subtasks_json = serde_json::to_string(&subs).unwrap_or_else(|_| "[]".into());
                },
                cx,
            );
        } else {
            self.timer_subtask_hold = Some((
                task_id.to_string(),
                sub_id.to_string(),
                sub_title.to_string(),
                Instant::now(),
            ));
            let sid = sub_id.to_string();
            self.update_task(
                task_id,
                |t| {
                    let mut subs = crate::ui::state::parse_subtasks(&t.subtasks_json);
                    if let Some(item) = subs.iter_mut().find(|s| s.id == sid) {
                        item.completed = true;
                    }
                    t.subtasks_json = serde_json::to_string(&subs).unwrap_or_else(|_| "[]".into());
                },
                cx,
            );
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(Duration::from_secs(3)).await;
                let _ = this.update(cx, |m, cx| {
                    if m.timer_subtask_hold_gen == hold_gen {
                        m.timer_subtask_hold = None;
                        cx.notify();
                    }
                });
            })
            .detach();
        }
    }

    pub fn execute_delete_task(&mut self, task_id: &str, cx: &mut Context<Self>) {
        if let Some(t) = Arc::make_mut(&mut self.cached_tasks)
            .iter_mut()
            .find(|t| t.id == task_id)
        {
            t.is_deleted = true;
            t.updated_at = now_ms();
        }
        if self.selected_task_id.as_deref() == Some(task_id) {
            self.selected_task_id = self
                .cached_tasks
                .iter()
                .find(|t| !t.is_deleted && !t.completed)
                .map(|t| t.id.clone());
        }
        self.persist_tasks_async();
        self.show_toast("Task deleted.", ToastKind::Info, None);
        cx.notify();
    }

    pub fn persist_tasks_async(&mut self) {
        self.data_revision = self.data_revision.wrapping_add(1);
        let tasks = (*self.cached_tasks).clone();
        let storage = self.storage.clone();
        let sync = self.sync_server_state.clone();
        let cloud = self.cloud_sync.clone();
        self.rt_handle.spawn(async move {
            let (path, bytes, disk_lock) = {
                let mut st = storage.write().await;
                st.stage_tasks(tasks)
            };
            DesktopStorage::flush_writes_async(vec![(path, bytes)], disk_lock).await;
            sync.broadcast_change();
            cloud.trigger_sync();
        });
    }

    pub fn apply_settings_change<F>(
        &mut self,
        refresh_timer: bool,
        broadcast_sync: bool,
        mutate: F,
        cx: &mut Context<Self>,
    ) where
        F: Fn(&mut DesktopSettings) + Send + Sync + 'static,
    {
        mutate(&mut self.cached_settings);
        self.cached_settings.updated_at = now_ms();
        self.data_revision = self.data_revision.wrapping_add(1);
        let storage = self.storage.clone();
        let engine = self.timer_engine.clone();
        let sync = self.sync_server_state.clone();
        let cloud = self.cloud_sync.clone();
        self.rt_handle.spawn(async move {
            let (path, bytes, disk_lock) = {
                let mut st = storage.write().await;
                st.stage_settings_update(|s| mutate(s))
            };
            if refresh_timer {
                engine.refresh_duration_if_paused().await;
            }
            DesktopStorage::flush_writes_async(vec![(path, bytes)], disk_lock).await;
            if broadcast_sync {
                sync.broadcast_change();
                cloud.trigger_sync();
            }
        });
        cx.notify();
    }

    pub fn close_all_custom_steppers(&mut self) {
        self.custom_work_open = false;
        self.custom_short_break_open = false;
        self.custom_long_break_open = false;
        self.custom_long_break_interval_open = false;
        self.custom_daily_goal_open = false;
    }

    pub fn unpair_device(&mut self, cx: &mut Context<Self>) {
        self.cached_sync_state.paired_device_name = None;
        self.cached_sync_state.paired_device_id = None;
        self.cached_sync_state.paired_client_ip = None;
        self.cached_sync_state.last_sync_time = None;
        self.last_known_paired_id = None;
        self.sync_review_choices.clear();
        self.sync_server_state.clear_pending_review();
        self.data_revision = self.data_revision.wrapping_add(1);
        let storage = self.storage.clone();
        self.rt_handle.spawn(async move {
            let (writes, disk_lock) = {
                let mut st = storage.write().await;
                st.stage_clear_sync_state()
            };
            DesktopStorage::flush_writes_async(writes, disk_lock).await;
        });
        self.show_toast("LAN device unpaired.", ToastKind::Info, None);
        cx.notify();
    }

    pub fn set_sync_review_choice(
        &mut self,
        key: String,
        choice: SyncChoice,
        cx: &mut Context<Self>,
    ) {
        self.sync_review_choices.insert(key, choice);
        cx.notify();
    }

    pub fn set_all_sync_review_choices(&mut self, choice: SyncChoice, cx: &mut Context<Self>) {
        if let Some(snap) = self.sync_server_state.pending_review_snapshot() {
            for d in snap.diffs {
                self.sync_review_choices.insert(d.key, choice);
            }
            cx.notify();
        }
    }

    pub fn apply_sync_review(&mut self, cx: &mut Context<Self>) {
        let Some(snap) = self.sync_server_state.pending_review_snapshot() else {
            self.active_modal = None;
            cx.notify();
            return;
        };
        let mut choices = HashMap::with_capacity(snap.diffs.len());
        for d in &snap.diffs {
            let picked = self
                .sync_review_choices
                .get(&d.key)
                .copied()
                .unwrap_or(SyncChoice::Desktop);
            choices.insert(d.key.clone(), picked);
        }
        let review_id = snap.review_id;
        let sync = self.sync_server_state.clone();
        let cloud = self.cloud_sync.clone();
        self.sync_review_choices.clear();
        self.active_modal = None;
        self.rt_handle.spawn(async move {
            let _ = sync
                .commit_sync_review(Some(&review_id), choices, true)
                .await;
            cloud.trigger_sync();
        });
        self.show_toast("Sync review applied.", ToastKind::Success, None);
        cx.notify();
    }

    pub fn current_mode_total_seconds(&self) -> u32 {
        match self.timer_state.mode {
            TimerMode::Work => self
                .timer_state
                .active_work_total_secs
                .unwrap_or_else(|| (self.cached_settings.work_duration.max(1) as u32) * 60)
                .max(60),
            TimerMode::ShortBreak => (self.cached_settings.short_break_duration.max(1) as u32) * 60,
            TimerMode::LongBreak => (self.cached_settings.long_break_duration.max(1) as u32) * 60,
        }
    }

    pub fn toggle_mini_mode(&mut self, mini: bool, cx: &mut gpui::Context<Self>) {
        if self.is_mini_mode == mini {
            return;
        }
        self.is_mini_mode = mini;
        self.mini_drag_anchor = None;
        cx.notify();
    }

    pub fn prompt_export_backup(&mut self, cx: &mut Context<Self>) {
        let home_dir = std::env::var_os("HOME")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::PathBuf::from("."));
        let default_name = format!(
            "focus-backup-{}.json",
            chrono::Local::now().format("%Y-%m-%d")
        );
        let rx = cx.prompt_for_new_path(&home_dir, Some(&default_name));
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(path))) = rx.await {
                let _ = this.update(cx, |m, cx| {
                    m.export_backup_to_path(path, cx);
                });
            }
        })
        .detach();
    }

    pub fn prompt_import_backup(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await {
                if let Some(path) = paths.into_iter().next() {
                    let _ = this.update(cx, |m, cx| {
                        m.import_backup_from_path(path, cx);
                    });
                }
            }
        })
        .detach();
    }

    pub fn export_backup_to_path(&self, path: std::path::PathBuf, cx: &mut Context<Self>) {
        let storage = self.storage.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();
        self.rt_handle.spawn(async move {
            let res = {
                let st = storage.read().await;
                crate::data::backup::export_backup_json(&st)
            };
            let write_res = match res {
                Ok(json_str) => tokio::fs::write(&path, json_str)
                    .await
                    .map_err(|e| format!("Failed to write backup: {}", e)),
                Err(e) => Err(e),
            };
            let _ = tx.send(write_res);
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.await {
                let _ = this.update(cx, |m, cx| {
                    match res {
                        Ok(()) => m.show_toast("Backup exported.", ToastKind::Success, None),
                        Err(err) => m.show_toast(err, ToastKind::Warning, None),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn import_backup_from_path(&mut self, path: std::path::PathBuf, cx: &mut Context<Self>) {
        let current_settings = self.cached_settings.clone();
        let storage = self.storage.clone();
        let sync = self.sync_server_state.clone();
        let cloud = self.cloud_sync.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();
        self.rt_handle.spawn(async move {
            let res: Result<crate::data::backup::ImportedBackup, String> = async {
                let raw = tokio::fs::read_to_string(&path)
                    .await
                    .map_err(|e| format!("Failed to read backup: {}", e))?;
                let imported = crate::data::backup::import_backup_json(&raw, &current_settings)?;
                let (writes, disk_lock) = {
                    let mut st = storage.write().await;
                    if st.sync_state.cloud_sync_enabled {
                        st.sync_state.cloud_dirty = true;
                        st.sync_state.cloud_pending_replace = true;
                    }
                    let sync_state = st.sync_state.clone();
                    st.stage_resolved_sync(
                        imported.tasks.clone(),
                        imported.projects.clone(),
                        imported.sessions.clone(),
                        imported.settings.clone(),
                        crate::data::models::SyncBaseline::default(),
                        sync_state,
                    )
                };
                DesktopStorage::flush_writes_async(writes, disk_lock).await;
                sync.broadcast_change();
                cloud.trigger_sync();
                Ok(imported)
            }
            .await;
            let _ = tx.send(res);
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.await {
                let _ = this.update(cx, |m, cx| {
                    match res {
                        Ok(imported) => {
                            m.cached_tasks = Arc::new(imported.tasks);
                            m.cached_projects = imported.projects;
                            m.cached_sessions = imported.sessions;
                            m.cached_settings = imported.settings;
                            m.selected_task_id = None;
                            m.task_view_filter = TaskViewFilter::Today;
                            m.data_revision = m.data_revision.wrapping_add(1);
                            m.show_toast("Backup restored.", ToastKind::Success, None);
                        }
                        Err(err) => {
                            m.show_toast(err, ToastKind::Warning, None);
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn execute_reset_all_data(&mut self, cx: &mut Context<Self>) {
        self.cached_tasks = Arc::new(Vec::new());
        self.cached_projects = Vec::new();
        self.cached_sessions = Vec::new();
        self.selected_task_id = None;
        self.task_view_filter = TaskViewFilter::Today;
        self.data_revision = self.data_revision.wrapping_add(1);

        let settings = self.cached_settings.clone();
        let storage = self.storage.clone();
        let sync = self.sync_server_state.clone();
        let cloud = self.cloud_sync.clone();
        let engine = self.timer_engine.clone();
        self.rt_handle.spawn(async move {
            let (writes, disk_lock) = {
                let mut st = storage.write().await;
                if st.sync_state.cloud_sync_enabled {
                    st.sync_state.cloud_dirty = true;
                    st.sync_state.cloud_pending_replace = true;
                }
                let sync_state = st.sync_state.clone();
                st.stage_resolved_sync(
                    Vec::new(),
                    Vec::new(),
                    Vec::new(),
                    settings,
                    crate::data::models::SyncBaseline::default(),
                    sync_state,
                )
            };
            DesktopStorage::flush_writes_async(writes, disk_lock).await;
            engine.set_active_task(None).await;
            sync.broadcast_change();
            cloud.trigger_sync();
        });
        self.show_toast("Local data cleared.", ToastKind::Success, None);
        cx.notify();
    }
}
