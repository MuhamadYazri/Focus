use chrono::Local;
use std::sync::Arc;
use tokio::sync::{broadcast, RwLock};
use tokio::task::JoinHandle;

use crate::data::{
    models::{now_ms, DesktopSettings, SessionItem, TaskItem},
    storage::DesktopStorage,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimerMode {
    Work,
    ShortBreak,
    LongBreak,
}

impl TimerMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            TimerMode::Work => "work",
            TimerMode::ShortBreak => "short_break",
            TimerMode::LongBreak => "long_break",
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            TimerMode::Work => "Focus",
            TimerMode::ShortBreak => "Short Break",
            TimerMode::LongBreak => "Long Break",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SuspendedWorkSession {
    pub remaining_secs: u32,
    pub total_secs: u32,
    pub active_task: Option<TaskItem>,
}

#[derive(Debug, Clone)]
pub struct TimerState {
    pub mode: TimerMode,
    pub time_left: u32,
    pub is_running: bool,
    pub cycle_count: u32,
    pub active_task: Option<TaskItem>,
    pub suspended_work: Option<SuspendedWorkSession>,
    pub active_work_total_secs: Option<u32>,
}

#[derive(Debug, Clone)]
#[allow(clippy::large_enum_variant)]
pub enum TimerEvent {
    Tick {
        time_left: u32,
        mode: TimerMode,
    },
    StateChanged(TimerState),
    SessionFinished {
        mode: TimerMode,
        duration_mins: u32,
        context_label: String,
        auto_started: bool,
        title: String,
        message: String,
    },
}

use crate::service::audio::DesktopAudioEngine;

pub struct DesktopTimerEngine {
    storage: Arc<RwLock<DesktopStorage>>,
    audio_engine: Arc<DesktopAudioEngine>,
    state: Arc<RwLock<TimerState>>,
    target_end_wall_ms: Arc<RwLock<i64>>,
    ticker_handle: Arc<RwLock<Option<JoinHandle<()>>>>,
    event_tx: broadcast::Sender<TimerEvent>,
}

impl DesktopTimerEngine {
    pub fn new(
        storage: Arc<RwLock<DesktopStorage>>,
        audio_engine: Arc<DesktopAudioEngine>,
    ) -> Self {
        let (event_tx, _) = broadcast::channel(100);
        let initial_work_mins = storage
            .try_read()
            .map(|st| st.settings.work_duration.max(1))
            .unwrap_or(25);
        let initial_state = TimerState {
            mode: TimerMode::Work,
            time_left: (initial_work_mins as u32) * 60,
            is_running: false,
            cycle_count: 1,
            active_task: None,
            suspended_work: None,
            active_work_total_secs: None,
        };

        Self {
            storage,
            audio_engine,
            state: Arc::new(RwLock::new(initial_state)),
            target_end_wall_ms: Arc::new(RwLock::new(0)),
            ticker_handle: Arc::new(RwLock::new(None)),
            event_tx,
        }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<TimerEvent> {
        self.event_tx.subscribe()
    }

    pub async fn get_state(&self) -> TimerState {
        self.state.read().await.clone()
    }

    fn compute_total_seconds(
        mode: TimerMode,
        settings: &DesktopSettings,
        active_task: &Option<TaskItem>,
    ) -> u32 {
        let mins = match mode {
            TimerMode::Work => active_task
                .as_ref()
                .and_then(|t| t.duration_minutes)
                .unwrap_or(settings.work_duration),
            TimerMode::ShortBreak => settings.short_break_duration,
            TimerMode::LongBreak => settings.long_break_duration,
        };
        (mins.max(1) as u32) * 60
    }

    pub async fn set_active_task(&self, task: Option<TaskItem>) {
        let mut st = self.state.write().await;
        if st.is_running && st.mode == TimerMode::Work && st.active_work_total_secs.is_none() {
            let total = self
                .get_total_seconds_for_mode_internal(TimerMode::Work, &st.active_task)
                .await;
            st.active_work_total_secs = Some(total.max(st.time_left));
        }
        st.active_task = task;
        if !st.is_running && st.mode == TimerMode::Work && st.active_work_total_secs.is_none() {
            let total = self
                .get_total_seconds_for_mode_internal(TimerMode::Work, &st.active_task)
                .await;
            st.time_left = total;
        }
        let cloned = st.clone();
        drop(st);
        let _ = self.event_tx.send(TimerEvent::StateChanged(cloned));
    }

    /// Updates metadata (such as `subtasks_json`, `title`, `project_id`, or `priority`) on the
    /// currently active task in place without pausing, resetting, or altering `time_left` / `mode`.
    pub async fn sync_active_task_metadata(&self, updated: TaskItem) {
        let mut st = self.state.write().await;
        let mut changed = false;
        if st
            .active_task
            .as_ref()
            .is_some_and(|at| at.id == updated.id)
        {
            st.active_task = Some(updated.clone());
            changed = true;
        }
        if let Some(ref mut sw) = st.suspended_work {
            if sw
                .active_task
                .as_ref()
                .is_some_and(|at| at.id == updated.id)
            {
                sw.active_task = Some(updated);
                changed = true;
            }
        }
        if changed {
            let cloned = st.clone();
            drop(st);
            let _ = self.event_tx.send(TimerEvent::StateChanged(cloned));
        }
    }

    /// Switches into Work mode for `task` and starts, or attaches `task` cleanly without
    /// restarting an already-running Focus countdown so completed time saves under `task`.
    pub async fn start_task(&self, task: TaskItem) {
        let mut st = self.state.write().await;
        let same_task = st.active_task.as_ref().is_some_and(|t| t.id == task.id);

        if st.mode == TimerMode::Work && st.is_running {
            if st.active_work_total_secs.is_none() {
                let baseline = self
                    .get_total_seconds_for_mode_internal(TimerMode::Work, &st.active_task)
                    .await;
                st.active_work_total_secs = Some(baseline.max(st.time_left));
            }
            st.active_task = Some(task);
            st.suspended_work = None;
            let cloned = st.clone();
            drop(st);
            let _ = self.event_tx.send(TimerEvent::StateChanged(cloned));
            return;
        }

        if same_task && st.mode == TimerMode::Work {
            st.active_task = Some(task);
            st.suspended_work = None;
            if st.time_left == 0 {
                st.active_work_total_secs = None;
                st.time_left = self
                    .get_total_seconds_for_mode_internal(TimerMode::Work, &st.active_task)
                    .await;
            }
            drop(st);
            self.start().await;
            return;
        }

        self.pause_internal(&mut st).await;

        let suspended = st.suspended_work.take();
        st.mode = TimerMode::Work;
        st.active_task = Some(task);
        let new_total = self
            .get_total_seconds_for_mode_internal(TimerMode::Work, &st.active_task)
            .await;
        st.time_left = new_total;
        st.active_work_total_secs = Some(new_total);
        drop(st);

        if let Some(sw) = suspended {
            Self::commit_partial_work(
                &self.storage,
                &sw.active_task,
                sw.total_secs,
                sw.remaining_secs,
            )
            .await;
        }

        self.start().await;
    }

    pub async fn refresh_duration_if_paused(&self) {
        let mut st = self.state.write().await;
        if !st.is_running {
            let total = self
                .get_total_seconds_for_mode_internal(st.mode, &st.active_task)
                .await;
            st.time_left = total;
            st.active_work_total_secs = None;
            let cloned = st.clone();
            drop(st);
            let _ = self.event_tx.send(TimerEvent::StateChanged(cloned));
        }
    }

    /// Switches mode cleanly without auto-starting: pauses active timer (`Pause` -> `Start`)
    /// and snapshots elapsed Work progress into `suspended_work` so accidental switches back
    /// can resume, while clicking `Start` on Break commits elapsed Focus (`>= 60s`).
    pub async fn set_mode(&self, new_mode: TimerMode) {
        let mut st = self.state.write().await;
        if st.mode == new_mode {
            return;
        }
        let old_mode = st.mode;
        self.pause_internal(&mut st).await;

        if old_mode == TimerMode::Work {
            let default_total = self
                .get_total_seconds_for_mode_internal(TimerMode::Work, &st.active_task)
                .await;
            let total_work_secs = st.active_work_total_secs.take().unwrap_or(default_total);
            if st.time_left < total_work_secs {
                st.suspended_work = Some(SuspendedWorkSession {
                    remaining_secs: st.time_left,
                    total_secs: total_work_secs,
                    active_task: st.active_task.clone(),
                });
            } else {
                st.suspended_work = None;
            }
        }

        st.mode = new_mode;
        if new_mode == TimerMode::Work {
            let total_work_secs = self
                .get_total_seconds_for_mode_internal(TimerMode::Work, &st.active_task)
                .await;
            match st.suspended_work.take() {
                Some(sw) => {
                    st.time_left = sw.remaining_secs.min(sw.total_secs);
                    st.active_work_total_secs = Some(sw.total_secs);
                }
                None => {
                    st.time_left = total_work_secs;
                    st.active_work_total_secs = None;
                }
            }
        } else {
            st.active_work_total_secs = None;
            st.time_left = self
                .get_total_seconds_for_mode_internal(new_mode, &st.active_task)
                .await;
        }

        let cloned = st.clone();
        drop(st);
        let _ = self.event_tx.send(TimerEvent::StateChanged(cloned));
    }

    async fn commit_partial_work(
        storage_ref: &Arc<RwLock<DesktopStorage>>,
        active_task: &Option<TaskItem>,
        total_work_secs: u32,
        remaining_secs: u32,
    ) {
        let elapsed_secs = total_work_secs.saturating_sub(remaining_secs);
        if elapsed_secs >= 60 {
            let elapsed_mins = (elapsed_secs / 60).max(1);
            let today_str = Local::now().format("%Y-%m-%d").to_string();
            let new_session = SessionItem {
                id: uuid::Uuid::new_v4().to_string(),
                duration: elapsed_mins as i32,
                date_str: today_str,
                completed_at: now_ms(),
                project_id: active_task.as_ref().and_then(|t| t.project_id.clone()),
            };

            let (writes, disk_lock) = {
                let mut storage = storage_ref.write().await;
                storage.sessions.push(new_session);
                let bytes = serde_json::to_vec(&storage.sessions).unwrap_or_default();
                storage.bump_revision();
                (
                    vec![(storage.sessions_path(), bytes)],
                    storage.disk_lock_handle(),
                )
            };
            DesktopStorage::flush_writes_async(writes, disk_lock).await;
        }
    }

    pub async fn toggle_play(&self) {
        let is_running = self.state.read().await.is_running;
        if is_running {
            self.pause().await;
        } else {
            self.start().await;
        }
    }

    pub async fn start(&self) {
        Self::start_running_internal(
            self.state.clone(),
            self.target_end_wall_ms.clone(),
            self.ticker_handle.clone(),
            self.storage.clone(),
            self.audio_engine.clone(),
            self.event_tx.clone(),
        )
        .await;
    }

    fn start_running_internal(
        state_ref: Arc<RwLock<TimerState>>,
        target_ref: Arc<RwLock<i64>>,
        ticker_handle_ref: Arc<RwLock<Option<JoinHandle<()>>>>,
        storage_ref: Arc<RwLock<DesktopStorage>>,
        audio_ref: Arc<DesktopAudioEngine>,
        event_tx: broadcast::Sender<TimerEvent>,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send>> {
        Box::pin(async move {
            let settings = storage_ref.read().await.settings.clone();
            let (mode, cloned_st, target, pending_commit) = {
                let mut st = state_ref.write().await;
                if st.is_running {
                    return;
                }
                let pending_commit = if st.mode != TimerMode::Work {
                    st.active_work_total_secs = None;
                    if let Some(sw) = st.suspended_work.take() {
                        st.time_left =
                            Self::compute_total_seconds(st.mode, &settings, &st.active_task);
                        Some(sw)
                    } else {
                        None
                    }
                } else {
                    st.suspended_work = None;
                    if st.active_work_total_secs.is_none() {
                        let base = Self::compute_total_seconds(
                            TimerMode::Work,
                            &settings,
                            &st.active_task,
                        );
                        st.active_work_total_secs = Some(base.max(st.time_left));
                    }
                    None
                };
                st.is_running = true;
                let now = now_ms();
                let target = now + (st.time_left as i64 * 1000);
                (st.mode, st.clone(), target, pending_commit)
            };

            if let Some(sw) = pending_commit {
                Self::commit_partial_work(
                    &storage_ref,
                    &sw.active_task,
                    sw.total_secs,
                    sw.remaining_secs,
                )
                .await;
            }

            *target_ref.write().await = target;
            let _ = event_tx.send(TimerEvent::StateChanged(cloned_st));

            // Start ambient soundscape if configured and in Work mode
            if mode == TimerMode::Work && settings.soundscape != "none" {
                audio_ref.play(&settings.soundscape, settings.sound_volume);
            }

            if let Some(prev) = ticker_handle_ref.write().await.take() {
                prev.abort();
            }

            let s_ref = state_ref.clone();
            let t_ref = target_ref.clone();
            let th_ref = ticker_handle_ref.clone();
            let stg_ref = storage_ref.clone();
            let aud_ref = audio_ref.clone();
            let tx_ref = event_tx.clone();

            let handle = tokio::spawn(async move {
                let mut interval = tokio::time::interval(std::time::Duration::from_millis(250));
                let mut last_sent_secs: Option<u32> = None;
                loop {
                    interval.tick().await;

                    let (is_running, cur_mode) = {
                        let st = s_ref.read().await;
                        (st.is_running, st.mode)
                    };

                    if !is_running {
                        break;
                    }

                    let target = *t_ref.read().await;
                    let remaining_ms = target - now_ms();
                    let remaining_secs = (remaining_ms / 1000).max(0) as u32;

                    if last_sent_secs != Some(remaining_secs) {
                        last_sent_secs = Some(remaining_secs);
                        {
                            let mut st = s_ref.write().await;
                            if !st.is_running || st.mode != cur_mode {
                                break;
                            }
                            st.time_left = remaining_secs;
                        }

                        let _ = tx_ref.send(TimerEvent::Tick {
                            time_left: remaining_secs,
                            mode: cur_mode,
                        });
                    }

                    if remaining_secs == 0 {
                        // Detach our own handle before spawning a possible auto-start successor
                        let _ = th_ref.write().await.take();
                        Self::handle_timer_finished(
                            s_ref.clone(),
                            t_ref.clone(),
                            th_ref.clone(),
                            stg_ref.clone(),
                            aud_ref.clone(),
                            tx_ref.clone(),
                        )
                        .await;
                        break;
                    }
                }
            });

            *ticker_handle_ref.write().await = Some(handle);
        })
    }

    pub async fn pause(&self) {
        let mut st = self.state.write().await;
        self.pause_internal(&mut st).await;
        let cloned = st.clone();
        drop(st);
        let _ = self.event_tx.send(TimerEvent::StateChanged(cloned));
    }

    async fn pause_internal(&self, st: &mut TimerState) {
        st.is_running = false;
        if let Some(h) = self.ticker_handle.write().await.take() {
            h.abort();
        }
        self.audio_engine.stop();
    }

    pub async fn restart(&self) {
        let mut st = self.state.write().await;
        self.pause_internal(&mut st).await;
        if st.mode == TimerMode::Work {
            st.suspended_work = None;
        }
        st.active_work_total_secs = None;
        st.time_left = self
            .get_total_seconds_for_mode_internal(st.mode, &st.active_task)
            .await;
        let cloned = st.clone();
        drop(st);
        let _ = self.event_tx.send(TimerEvent::StateChanged(cloned));
    }

    pub async fn skip(&self) {
        let mut st = self.state.write().await;
        self.pause_internal(&mut st).await;
        st.active_work_total_secs = None;
        let pending_commit = if st.mode != TimerMode::Work {
            st.suspended_work.take()
        } else {
            st.suspended_work = None;
            None
        };
        let next_mode = match st.mode {
            TimerMode::Work => {
                let settings = self.storage.read().await.settings.clone();
                let next_cycle = st.cycle_count + 1;
                if next_cycle > settings.long_break_interval.max(1) as u32 {
                    st.cycle_count = 1;
                    TimerMode::LongBreak
                } else {
                    st.cycle_count = next_cycle;
                    TimerMode::ShortBreak
                }
            }
            TimerMode::ShortBreak | TimerMode::LongBreak => TimerMode::Work,
        };

        st.mode = next_mode;
        st.time_left = self
            .get_total_seconds_for_mode_internal(next_mode, &st.active_task)
            .await;
        let cloned = st.clone();
        drop(st);
        if let Some(sw) = pending_commit {
            Self::commit_partial_work(
                &self.storage,
                &sw.active_task,
                sw.total_secs,
                sw.remaining_secs,
            )
            .await;
        }
        let _ = self.event_tx.send(TimerEvent::StateChanged(cloned));
    }

    async fn get_total_seconds_for_mode_internal(
        &self,
        mode: TimerMode,
        active_task: &Option<TaskItem>,
    ) -> u32 {
        let settings = self.storage.read().await.settings.clone();
        Self::compute_total_seconds(mode, &settings, active_task)
    }

    async fn handle_timer_finished(
        state_ref: Arc<RwLock<TimerState>>,
        target_ref: Arc<RwLock<i64>>,
        ticker_handle_ref: Arc<RwLock<Option<JoinHandle<()>>>>,
        storage_ref: Arc<RwLock<DesktopStorage>>,
        audio_ref: Arc<DesktopAudioEngine>,
        event_tx: broadcast::Sender<TimerEvent>,
    ) {
        audio_ref.stop();
        audio_ref.play_chime();

        let (finished_mode, mut active_task, cycle_count, finished_work_total_secs) = {
            let mut st = state_ref.write().await;
            st.is_running = false;
            (
                st.mode,
                st.active_task.clone(),
                st.cycle_count,
                st.active_work_total_secs.take(),
            )
        };

        let (title, message, work_duration_mins, context_label) =
            if finished_mode == TimerMode::Work {
                let duration_mins = if let Some(total_secs) = finished_work_total_secs {
                    ((total_secs + 30) / 60).max(1) as i32
                } else {
                    let settings = storage_ref.read().await.settings.clone();
                    active_task
                        .as_ref()
                        .and_then(|t| t.duration_minutes)
                        .unwrap_or(settings.work_duration)
                        .max(1)
                };

                let today_str = Local::now().format("%Y-%m-%d").to_string();
                let new_session = SessionItem {
                    id: uuid::Uuid::new_v4().to_string(),
                    duration: duration_mins,
                    date_str: today_str,
                    completed_at: now_ms(),
                    project_id: active_task.as_ref().and_then(|t| t.project_id.clone()),
                };

                let (writes, disk_lock) = {
                    let mut storage = storage_ref.write().await;
                    storage.sessions.push(new_session);
                    let mut batch = vec![(
                        storage.sessions_path(),
                        serde_json::to_vec(&storage.sessions).unwrap_or_default(),
                    )];

                    if let Some(ref mut task) = active_task {
                        task.completed_pomos += 1;
                        task.updated_at = now_ms();
                        for t in storage.tasks.iter_mut() {
                            if t.id == task.id {
                                *t = task.clone();
                                break;
                            }
                        }
                        batch.push((
                            storage.tasks_path(),
                            serde_json::to_vec(&storage.tasks).unwrap_or_default(),
                        ));
                    }
                    storage.bump_revision();
                    (batch, storage.disk_lock_handle())
                };
                DesktopStorage::flush_writes_async(writes, disk_lock).await;

                let context = active_task
                    .as_ref()
                    .map(|t| t.title.trim())
                    .filter(|s| !s.is_empty())
                    .unwrap_or("Deep Work")
                    .to_string();

                (
                    "Focus Complete!".to_string(),
                    "Great job! Time for a well-earned break.".to_string(),
                    Some(duration_mins.max(1) as u32),
                    context,
                )
            } else {
                let context = match finished_mode {
                    TimerMode::LongBreak => "Long break",
                    _ => "Short break",
                }
                .to_string();
                (
                    "Break Finished!".to_string(),
                    "Ready to dive back into deep focus?".to_string(),
                    None,
                    context,
                )
            };

        let settings = storage_ref.read().await.settings.clone();
        let duration_mins = work_duration_mins.unwrap_or_else(|| {
            match finished_mode {
                TimerMode::LongBreak => settings.long_break_duration,
                _ => settings.short_break_duration,
            }
            .max(1) as u32
        });

        let (next_mode, next_cycle) = if finished_mode == TimerMode::Work {
            let next = cycle_count + 1;
            if next > settings.long_break_interval.max(1) as u32 {
                (TimerMode::LongBreak, 1)
            } else {
                (TimerMode::ShortBreak, next)
            }
        } else {
            (TimerMode::Work, cycle_count)
        };

        let auto_start = if finished_mode == TimerMode::Work {
            settings.auto_start_breaks
        } else {
            settings.auto_start_pomodoros
        };

        let next_duration = Self::compute_total_seconds(next_mode, &settings, &active_task);

        {
            let mut st = state_ref.write().await;
            st.mode = next_mode;
            st.cycle_count = next_cycle;
            st.time_left = next_duration;
            st.active_task = active_task;
        }

        // Dispatch desktop D-Bus/OS notification off the async worker pool
        let notif_title = title.clone();
        let notif_body = message.clone();
        tokio::task::spawn_blocking(move || {
            let _ = notify_rust::Notification::new()
                .summary(&notif_title)
                .body(&notif_body)
                .appname("Focus")
                .timeout(notify_rust::Timeout::Milliseconds(5000))
                .show();
        });

        let current_st = state_ref.read().await.clone();
        let _ = event_tx.send(TimerEvent::StateChanged(current_st));
        let _ = event_tx.send(TimerEvent::SessionFinished {
            mode: finished_mode,
            duration_mins,
            context_label,
            auto_started: auto_start,
            title,
            message,
        });

        if auto_start {
            Self::start_running_internal(
                state_ref,
                target_ref,
                ticker_handle_ref,
                storage_ref,
                audio_ref,
                event_tx,
            )
            .await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_task(id: &str, duration_minutes: Option<i32>) -> TaskItem {
        TaskItem {
            id: id.into(),
            title: "Task".into(),
            project_id: None,
            completed: false,
            estimated_pomos: 2,
            completed_pomos: 0,
            priority: "medium".into(),
            schedule_type: "today".into(),
            scheduled_date: None,
            weekly_days_csv: None,
            subtasks_json: "[]".into(),
            created_at: 1000,
            duration_minutes,
            updated_at: 1000,
            is_deleted: false,
        }
    }

    #[tokio::test]
    async fn test_engine_initializes_duration_from_settings() {
        let dir = std::env::temp_dir().join(format!("focus_timer_init_{}", now_ms()));
        let mut storage = DesktopStorage::with_dir(dir.clone());
        storage.update_settings(|s| s.work_duration = 50);

        let engine = DesktopTimerEngine::new(
            Arc::new(RwLock::new(storage)),
            Arc::new(DesktopAudioEngine::new()),
        );
        let st = engine.get_state().await;
        assert_eq!(st.mode, TimerMode::Work);
        assert_eq!(st.time_left, 50 * 60);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn test_start_task_switches_from_break_to_work_and_starts() {
        let dir = std::env::temp_dir().join(format!("focus_timer_task_{}", now_ms()));
        let mut storage = DesktopStorage::with_dir(dir.clone());
        storage.update_settings(|s| {
            s.work_duration = 50;
            s.short_break_duration = 10;
        });

        let engine = DesktopTimerEngine::new(
            Arc::new(RwLock::new(storage)),
            Arc::new(DesktopAudioEngine::new()),
        );
        engine.set_mode(TimerMode::ShortBreak).await;
        assert_eq!(engine.get_state().await.mode, TimerMode::ShortBreak);

        // Task with None inherits 50m from settings and forces Work mode
        let task = sample_task("t-inherit", None);
        engine.start_task(task).await;

        let st = engine.get_state().await;
        assert_eq!(st.mode, TimerMode::Work);
        assert!(st.is_running);
        assert_eq!(st.time_left, 50 * 60);
        engine.pause().await;
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn test_auto_start_breaks_and_pomodoros_transitions() {
        let dir = std::env::temp_dir().join(format!("focus_timer_autostart_{}", now_ms()));
        let mut storage = DesktopStorage::with_dir(dir.clone());
        storage.update_settings(|s| {
            s.work_duration = 50;
            s.short_break_duration = 10;
            s.auto_start_breaks = true;
            s.auto_start_pomodoros = true;
        });
        let storage_arc = Arc::new(RwLock::new(storage));
        let engine =
            DesktopTimerEngine::new(storage_arc.clone(), Arc::new(DesktopAudioEngine::new()));

        let custom_task = sample_task("t-custom", Some(45));
        {
            let mut stg = storage_arc.write().await;
            stg.tasks.push(custom_task.clone());
        }
        {
            let mut st = engine.state.write().await;
            st.active_task = Some(custom_task);
            st.is_running = true;
        }

        // Work finishes -> should transition to ShortBreak (10m) and auto-start
        DesktopTimerEngine::handle_timer_finished(
            engine.state.clone(),
            engine.target_end_wall_ms.clone(),
            engine.ticker_handle.clone(),
            engine.storage.clone(),
            engine.audio_engine.clone(),
            engine.event_tx.clone(),
        )
        .await;

        let break_st = engine.get_state().await;
        assert_eq!(break_st.mode, TimerMode::ShortBreak);
        assert_eq!(break_st.time_left, 10 * 60);
        assert!(break_st.is_running);
        assert_eq!(break_st.active_task.as_ref().unwrap().completed_pomos, 1);

        // ShortBreak finishes -> should return to Work with custom task duration (45m) and auto-start
        DesktopTimerEngine::handle_timer_finished(
            engine.state.clone(),
            engine.target_end_wall_ms.clone(),
            engine.ticker_handle.clone(),
            engine.storage.clone(),
            engine.audio_engine.clone(),
            engine.event_tx.clone(),
        )
        .await;

        let next_work_st = engine.get_state().await;
        assert_eq!(next_work_st.mode, TimerMode::Work);
        assert_eq!(next_work_st.time_left, 45 * 60);
        assert!(next_work_st.is_running);

        engine.pause().await;
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn test_mode_switch_save_on_start_and_resume_on_switch_back() {
        let dir = std::env::temp_dir().join(format!("focus_timer_modeswitch_{}", now_ms()));
        let mut storage = DesktopStorage::with_dir(dir.clone());
        storage.update_settings(|s| {
            s.work_duration = 50;
            s.short_break_duration = 10;
        });
        let storage_arc = Arc::new(RwLock::new(storage));
        let engine =
            DesktopTimerEngine::new(storage_arc.clone(), Arc::new(DesktopAudioEngine::new()));

        // Simulate 5 minutes elapsed while running in Work mode (50m -> 45m left)
        {
            let mut st = engine.state.write().await;
            st.is_running = true;
            st.time_left = 45 * 60;
        }

        // Switch pill Work -> ShortBreak: pauses (Pause -> Start) & previews 10m without committing yet
        engine.set_mode(TimerMode::ShortBreak).await;
        let sb_preview = engine.get_state().await;
        assert_eq!(sb_preview.mode, TimerMode::ShortBreak);
        assert!(!sb_preview.is_running);
        assert_eq!(sb_preview.time_left, 10 * 60);
        assert_eq!(storage_arc.read().await.sessions.len(), 0);

        // Switching back Work before pressing Start resumes 45m cleanly without committing partial
        engine.set_mode(TimerMode::Work).await;
        let resumed_work = engine.get_state().await;
        assert_eq!(resumed_work.mode, TimerMode::Work);
        assert!(!resumed_work.is_running);
        assert_eq!(resumed_work.time_left, 45 * 60);
        assert_eq!(storage_arc.read().await.sessions.len(), 0);

        // Switch back to ShortBreak and press Start -> commits 5m session & starts 10m ShortBreak
        engine.set_mode(TimerMode::ShortBreak).await;
        engine.start().await;
        let started_sb = engine.get_state().await;
        assert_eq!(started_sb.mode, TimerMode::ShortBreak);
        assert!(started_sb.is_running);
        assert_eq!(started_sb.time_left, 10 * 60);

        let stg = storage_arc.read().await;
        assert_eq!(stg.sessions.len(), 1);
        assert_eq!(stg.sessions[0].duration, 5);
        drop(stg);

        engine.pause().await;
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn test_start_task_while_work_running_keeps_countdown_and_credits_selected_task() {
        let dir = std::env::temp_dir().join(format!("focus_timer_switch_run_{}", now_ms()));
        let mut storage = DesktopStorage::with_dir(dir.clone());
        storage.update_settings(|s| {
            s.work_duration = 25;
            s.auto_start_breaks = false;
        });

        let mut selected = sample_task("t-selected", Some(45));
        selected.project_id = Some("proj-alpha".into());
        storage.tasks.push(selected.clone());

        let storage_arc = Arc::new(RwLock::new(storage));
        let engine =
            DesktopTimerEngine::new(storage_arc.clone(), Arc::new(DesktopAudioEngine::new()));

        engine.start().await;
        {
            let mut st = engine.state.write().await;
            st.time_left = 14 * 60;
        }
        *engine.target_end_wall_ms.write().await = now_ms() + 14 * 60 * 1000;

        // Selecting/starting a task mid-run must NOT restart countdown or drop running state
        engine.start_task(selected).await;
        let mid_st = engine.get_state().await;
        assert!(mid_st.is_running);
        assert_eq!(mid_st.mode, TimerMode::Work);
        assert_eq!(mid_st.time_left, 14 * 60);
        assert_eq!(mid_st.active_task.as_ref().unwrap().id, "t-selected");
        assert_eq!(mid_st.active_work_total_secs, Some(25 * 60));

        DesktopTimerEngine::handle_timer_finished(
            engine.state.clone(),
            engine.target_end_wall_ms.clone(),
            engine.ticker_handle.clone(),
            engine.storage.clone(),
            engine.audio_engine.clone(),
            engine.event_tx.clone(),
        )
        .await;

        let stg = storage_arc.read().await;
        assert_eq!(stg.sessions.len(), 1);
        assert_eq!(stg.sessions[0].duration, 25);
        assert_eq!(stg.sessions[0].project_id.as_deref(), Some("proj-alpha"));
        assert_eq!(stg.tasks[0].completed_pomos, 1);
        drop(stg);

        engine.pause().await;
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn test_clear_task_while_work_running_saves_unselected_full_duration() {
        let dir = std::env::temp_dir().join(format!("focus_timer_clear_run_{}", now_ms()));
        let mut storage = DesktopStorage::with_dir(dir.clone());
        storage.update_settings(|s| {
            s.work_duration = 25;
            s.auto_start_breaks = false;
        });

        let mut initial_task = sample_task("t-init", Some(45));
        initial_task.project_id = Some("proj-alpha".into());
        storage.tasks.push(initial_task.clone());

        let storage_arc = Arc::new(RwLock::new(storage));
        let engine =
            DesktopTimerEngine::new(storage_arc.clone(), Arc::new(DesktopAudioEngine::new()));

        engine.start_task(initial_task).await;
        {
            let mut st = engine.state.write().await;
            st.time_left = 20 * 60;
        }

        // Unselecting/clearing active task mid-run keeps countdown running & saves 45m as unselected
        engine.set_active_task(None).await;
        let cleared_st = engine.get_state().await;
        assert!(cleared_st.is_running);
        assert_eq!(cleared_st.time_left, 20 * 60);
        assert!(cleared_st.active_task.is_none());
        assert_eq!(cleared_st.active_work_total_secs, Some(45 * 60));

        DesktopTimerEngine::handle_timer_finished(
            engine.state.clone(),
            engine.target_end_wall_ms.clone(),
            engine.ticker_handle.clone(),
            engine.storage.clone(),
            engine.audio_engine.clone(),
            engine.event_tx.clone(),
        )
        .await;

        let stg = storage_arc.read().await;
        assert_eq!(stg.sessions.len(), 1);
        assert_eq!(stg.sessions[0].duration, 45);
        assert!(stg.sessions[0].project_id.is_none());
        assert_eq!(stg.tasks[0].completed_pomos, 0);
        drop(stg);

        engine.pause().await;
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn test_session_finished_event_includes_duration_context_and_auto_start() {
        let dir = std::env::temp_dir().join(format!("focus_timer_evt_{}", now_ms()));
        let mut storage = DesktopStorage::with_dir(dir.clone());
        storage.update_settings(|s| {
            s.work_duration = 25;
            s.short_break_duration = 5;
            s.auto_start_breaks = false;
            s.auto_start_pomodoros = true;
        });

        let mut task = sample_task("t-deep", Some(30));
        task.title = "Deep Work".into();
        storage.tasks.push(task.clone());

        let storage_arc = Arc::new(RwLock::new(storage));
        let engine =
            DesktopTimerEngine::new(storage_arc.clone(), Arc::new(DesktopAudioEngine::new()));
        let mut rx = engine.subscribe();

        engine.start_task(task).await;
        // Drain Start StateChanged event
        let _ = rx.try_recv();

        DesktopTimerEngine::handle_timer_finished(
            engine.state.clone(),
            engine.target_end_wall_ms.clone(),
            engine.ticker_handle.clone(),
            engine.storage.clone(),
            engine.audio_engine.clone(),
            engine.event_tx.clone(),
        )
        .await;

        let mut finished_work = None;
        while let Ok(ev) = rx.try_recv() {
            if let TimerEvent::SessionFinished {
                mode,
                duration_mins,
                context_label,
                auto_started,
                ..
            } = ev
            {
                finished_work = Some((mode, duration_mins, context_label, auto_started));
            }
        }
        assert_eq!(
            finished_work,
            Some((TimerMode::Work, 30, "Deep Work".to_string(), false))
        );

        // Now ShortBreak finishes with auto_start_pomodoros = true
        DesktopTimerEngine::handle_timer_finished(
            engine.state.clone(),
            engine.target_end_wall_ms.clone(),
            engine.ticker_handle.clone(),
            engine.storage.clone(),
            engine.audio_engine.clone(),
            engine.event_tx.clone(),
        )
        .await;

        let mut finished_break = None;
        while let Ok(ev) = rx.try_recv() {
            if let TimerEvent::SessionFinished {
                mode,
                duration_mins,
                context_label,
                auto_started,
                ..
            } = ev
            {
                finished_break = Some((mode, duration_mins, context_label, auto_started));
            }
        }
        assert_eq!(
            finished_break,
            Some((TimerMode::ShortBreak, 5, "Short break".to_string(), true))
        );

        engine.pause().await;
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn test_sync_active_task_metadata_preserves_running_countdown() {
        let dir = std::env::temp_dir().join(format!("focus_timer_sync_meta_{}", now_ms()));
        let mut storage = DesktopStorage::with_dir(dir.clone());
        let mut task = sample_task("t-sub", Some(30));
        task.subtasks_json = r#"[{"id":"s1","title":"Write spec","completed":false}]"#.to_string();
        storage.tasks.push(task.clone());

        let storage_arc = Arc::new(RwLock::new(storage));
        let engine = DesktopTimerEngine::new(storage_arc, Arc::new(DesktopAudioEngine::new()));

        engine.start_task(task.clone()).await;
        {
            let mut st = engine.state.write().await;
            st.time_left = 1423;
        }

        let mut updated = task;
        updated.subtasks_json =
            r#"[{"id":"s1","title":"Write spec","completed":true}]"#.to_string();
        updated.updated_at = now_ms() + 100;
        engine.sync_active_task_metadata(updated.clone()).await;

        let st = engine.get_state().await;
        assert!(st.is_running);
        assert_eq!(st.mode, TimerMode::Work);
        assert_eq!(st.time_left, 1423);
        assert_eq!(
            st.active_task.as_ref().map(|t| t.subtasks_json.as_str()),
            Some(updated.subtasks_json.as_str())
        );

        engine.pause().await;
        let _ = std::fs::remove_dir_all(dir);
    }
}
