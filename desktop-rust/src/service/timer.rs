use std::sync::Arc;
use tokio::sync::{broadcast, RwLock};
use tokio::task::JoinHandle;
use chrono::Local;

use crate::data::{
    models::{now_ms, SessionItem, TaskItem},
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

#[derive(Debug, Clone)]
pub struct TimerState {
    pub mode: TimerMode,
    pub time_left: u32,
    pub is_running: bool,
    pub cycle_count: u32,
    pub active_task: Option<TaskItem>,
}

#[derive(Debug, Clone)]
pub enum TimerEvent {
    Tick { time_left: u32, mode: TimerMode },
    StateChanged(TimerState),
    SessionFinished { mode: TimerMode, title: String, message: String },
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
    pub fn new(storage: Arc<RwLock<DesktopStorage>>, audio_engine: Arc<DesktopAudioEngine>) -> Self {
        let (event_tx, _) = broadcast::channel(100);
        let initial_state = TimerState {
            mode: TimerMode::Work,
            time_left: 25 * 60,
            is_running: false,
            cycle_count: 1,
            active_task: None,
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

    pub async fn set_active_task(&self, task: Option<TaskItem>) {
        let mut st = self.state.write().await;
        st.active_task = task;
        if !st.is_running && st.mode == TimerMode::Work {
            let total = self.get_total_seconds_for_mode_internal(TimerMode::Work, &st.active_task).await;
            st.time_left = total;
        }
        let cloned = st.clone();
        drop(st);
        let _ = self.event_tx.send(TimerEvent::StateChanged(cloned));
    }

    pub async fn refresh_duration_if_paused(&self) {
        let mut st = self.state.write().await;
        if !st.is_running {
            let total = self.get_total_seconds_for_mode_internal(st.mode, &st.active_task).await;
            st.time_left = total;
            let cloned = st.clone();
            drop(st);
            let _ = self.event_tx.send(TimerEvent::StateChanged(cloned));
        }
    }

    pub async fn set_mode(&self, new_mode: TimerMode) {
        let mut st = self.state.write().await;
        if st.mode == new_mode {
            return;
        }
        self.pause_internal(&mut st).await;
        st.mode = new_mode;
        st.time_left = self.get_total_seconds_for_mode_internal(new_mode, &st.active_task).await;
        let cloned = st.clone();
        drop(st);
        let _ = self.event_tx.send(TimerEvent::StateChanged(cloned));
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
        let mut st = self.state.write().await;
        if st.is_running {
            return;
        }
        st.is_running = true;
        let now = now_ms();
        let target = now + (st.time_left as i64 * 1000);
        *self.target_end_wall_ms.write().await = target;

        let mode = st.mode;
        let cloned_st = st.clone();
        drop(st);
        let _ = self.event_tx.send(TimerEvent::StateChanged(cloned_st));

        // Start ambient soundscape if configured and in Work mode
        if mode == TimerMode::Work {
            let settings = self.storage.read().await.settings.clone();
            if settings.soundscape != "none" {
                self.audio_engine.play(&settings.soundscape, settings.sound_volume);
            }
        }

        // Spawn ticker task with drift compensation
        let state_ref = self.state.clone();
        let target_ref = self.target_end_wall_ms.clone();
        let event_tx_ref = self.event_tx.clone();
        let storage_ref = self.storage.clone();
        let audio_ref = self.audio_engine.clone();

        let handle = tokio::spawn(async move {
            let mut interval = tokio::time::interval(std::time::Duration::from_millis(250));
            loop {
                interval.tick().await;

                let (is_running, mode) = {
                    let st = state_ref.read().await;
                    (st.is_running, st.mode)
                };

                if !is_running {
                    break;
                }

                let target = *target_ref.read().await;
                let remaining_ms = target - now_ms();
                let remaining_secs = (remaining_ms / 1000).max(0) as u32;

                {
                    let mut st = state_ref.write().await;
                    st.time_left = remaining_secs;
                }

                let _ = event_tx_ref.send(TimerEvent::Tick {
                    time_left: remaining_secs,
                    mode,
                });

                if remaining_secs == 0 {
                    // Session finished!
                    Self::handle_timer_finished(state_ref.clone(), storage_ref.clone(), audio_ref.clone(), event_tx_ref.clone()).await;
                    break;
                }
            }
        });

        *self.ticker_handle.write().await = Some(handle);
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
        st.time_left = self.get_total_seconds_for_mode_internal(st.mode, &st.active_task).await;
        let cloned = st.clone();
        drop(st);
        let _ = self.event_tx.send(TimerEvent::StateChanged(cloned));
    }

    pub async fn skip(&self) {
        let mut st = self.state.write().await;
        self.pause_internal(&mut st).await;
        let next_mode = match st.mode {
            TimerMode::Work => {
                let settings = self.storage.read().await.settings.clone();
                let next_cycle = st.cycle_count + 1;
                if next_cycle > settings.long_break_interval as u32 {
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
        st.time_left = self.get_total_seconds_for_mode_internal(next_mode, &st.active_task).await;
        let cloned = st.clone();
        drop(st);
        let _ = self.event_tx.send(TimerEvent::StateChanged(cloned));
    }

    async fn get_total_seconds_for_mode_internal(&self, mode: TimerMode, active_task: &Option<TaskItem>) -> u32 {
        let settings = self.storage.read().await.settings.clone();
        match mode {
            TimerMode::Work => {
                let custom_minutes = active_task.as_ref().and_then(|t| t.duration_minutes);
                let mins = custom_minutes.unwrap_or(settings.work_duration);
                (mins as u32) * 60
            }
            TimerMode::ShortBreak => (settings.short_break_duration as u32) * 60,
            TimerMode::LongBreak => (settings.long_break_duration as u32) * 60,
        }
    }

    async fn handle_timer_finished(
        state_ref: Arc<RwLock<TimerState>>,
        storage_ref: Arc<RwLock<DesktopStorage>>,
        audio_ref: Arc<DesktopAudioEngine>,
        event_tx: broadcast::Sender<TimerEvent>,
    ) {
        audio_ref.stop();
        audio_ref.play_chime();

        let (finished_mode, active_task, cycle_count) = {
            let mut st = state_ref.write().await;
            st.is_running = false;
            (st.mode, st.active_task.clone(), st.cycle_count)
        };

        let (title, message) = if finished_mode == TimerMode::Work {
            // Record completed session
            let duration_mins = {
                let settings = storage_ref.read().await.settings.clone();
                active_task.as_ref().and_then(|t| t.duration_minutes).unwrap_or(settings.work_duration)
            };

            let today_str = Local::now().format("%Y-%m-%d").to_string();
            let session_id = uuid::Uuid::new_v4().to_string();

            let new_session = SessionItem {
                id: session_id,
                duration: duration_mins,
                date_str: today_str,
                completed_at: now_ms(),
                project_id: active_task.as_ref().and_then(|t| t.project_id.clone()),
            };

            let mut storage = storage_ref.write().await;
            let mut sessions = storage.sessions.clone();
            sessions.push(new_session);
            storage.save_sessions(sessions);

            // Increment task pomos if active
            if let Some(task) = active_task {
                let mut updated_task = task.clone();
                updated_task.completed_pomos += 1;
                updated_task.updated_at = now_ms();

                let mut tasks = storage.tasks.clone();
                for t in tasks.iter_mut() {
                    if t.id == updated_task.id {
                        *t = updated_task.clone();
                    }
                }
                storage.save_tasks(tasks);
            }

            ("Focus Complete!", "Great job! Time for a well-earned break.".to_string())
        } else {
            ("Break Finished!", "Ready to dive back into deep focus?".to_string())
        };

        // Trigger native desktop notification
        let _ = notify_rust::Notification::new()
            .summary(&title)
            .body(&message)
            .appname("Focus")
            .timeout(notify_rust::Timeout::Milliseconds(5000))
            .show();

        // Notify session finished event
        let _ = event_tx.send(TimerEvent::SessionFinished {
            mode: finished_mode,
            title: title.to_string(),
            message,
        });

        // Determine next mode
        let settings = storage_ref.read().await.settings.clone();
        let (next_mode, next_cycle) = if finished_mode == TimerMode::Work {
            let next = cycle_count + 1;
            if next > settings.long_break_interval as u32 {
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

        let next_duration = match next_mode {
            TimerMode::Work => (settings.work_duration as u32) * 60,
            TimerMode::ShortBreak => (settings.short_break_duration as u32) * 60,
            TimerMode::LongBreak => (settings.long_break_duration as u32) * 60,
        };

        {
            let mut st = state_ref.write().await;
            st.mode = next_mode;
            st.cycle_count = next_cycle;
            st.time_left = next_duration;
        }

        let current_st = state_ref.read().await.clone();
        let _ = event_tx.send(TimerEvent::StateChanged(current_st));

        if auto_start {
            // Trigger auto start
        }
    }
}
