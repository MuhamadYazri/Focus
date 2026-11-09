use std::sync::Arc;
use tokio::sync::RwLock;
use chrono::{Duration, Local, NaiveDate};
use eframe::egui::{
    self, Align, Color32, FontData, FontDefinitions, FontFamily, Frame, Layout, Margin, Pos2, Rect,
    Rounding, Sense, Stroke, TextStyle, Vec2,
};
use qrcode::QrCode;

use crate::{
    data::{
        models::{now_ms, DesktopSettings, ProjectItem, SessionItem, SubtaskItem, SyncStateItem, TaskItem},
        storage::DesktopStorage,
        sync_server::SyncServerState,
    },
    service::{
        audio::DesktopAudioEngine,
        timer::{DesktopTimerEngine, TimerEvent, TimerMode, TimerState},
    },
    ui::{
        components::{BadgeVariant, ButtonSize, ButtonVariant, RustUi, RustUiTheme},
        icons::Icons,
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DesktopTab {
    Timer,
    Tasks,
    Reports,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportPeriod {
    Daily,
    Weekly,
    Monthly,
    All,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TaskViewFilter {
    Today,
    Planned,
    Completed,
    All,
    Project(String),
}

pub struct FocusDesktopApp {
    pub storage: Arc<RwLock<DesktopStorage>>,
    pub timer_engine: Arc<DesktopTimerEngine>,
    pub sync_server_state: Arc<SyncServerState>,
    pub audio_engine: Arc<DesktopAudioEngine>,
    pub rt_handle: tokio::runtime::Handle,
    pub timer_rx: tokio::sync::broadcast::Receiver<TimerEvent>,
    pub last_storage_refresh: std::time::Instant,
    pub current_tab: DesktopTab,
    pub is_mini_mode: bool,
    pub timer_state: TimerState,
    pub task_view_filter: TaskViewFilter,
    pub new_task_input: String,
    pub new_project_name: String,
    pub new_project_color: String,
    pub is_adding_project: bool,
    pub new_subtask_input: String,
    pub selected_task_id: Option<String>,
    pub report_period: ReportPeriod,
    pub report_offset: i64,
    pub cached_tasks: Vec<TaskItem>,
    pub cached_projects: Vec<ProjectItem>,
    pub cached_sessions: Vec<SessionItem>,
    pub cached_settings: DesktopSettings,
    pub cached_sync_state: SyncStateItem,
    pub screenshot_tour_dir: Option<String>,
    pub screenshot_step: usize,
    pub screenshot_frames_waited: usize,
    pub screenshot_requested: bool,
}

impl FocusDesktopApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        storage: Arc<RwLock<DesktopStorage>>,
        timer_engine: Arc<DesktopTimerEngine>,
        sync_server_state: Arc<SyncServerState>,
        audio_engine: Arc<DesktopAudioEngine>,
        rt_handle: tokio::runtime::Handle,
    ) -> Self {
        Self::setup_custom_fonts(&cc.egui_ctx);

        let initial_timer_state = rt_handle.block_on(timer_engine.get_state());
        let (cached_tasks, cached_projects, cached_sessions, cached_settings, cached_sync_state) = {
            let st = rt_handle.block_on(storage.read());
            (
                st.tasks.iter().filter(|t| !t.is_deleted).cloned().collect::<Vec<_>>(),
                st.projects.iter().filter(|p| !p.is_deleted).cloned().collect::<Vec<_>>(),
                st.sessions.clone(),
                st.settings.clone(),
                st.sync_state.clone(),
            )
        };

        let timer_rx = timer_engine.subscribe();
        let selected_task_id = cached_tasks.first().map(|t| t.id.clone());
        let has_today_tasks = cached_tasks
            .iter()
            .any(|t| !t.completed && (t.schedule_type == "today" || t.schedule_type.is_empty()));
        let initial_filter = if has_today_tasks || cached_tasks.is_empty() {
            TaskViewFilter::Today
        } else {
            TaskViewFilter::All
        };

        Self {
            storage,
            timer_engine,
            sync_server_state,
            audio_engine,
            rt_handle,
            timer_rx,
            last_storage_refresh: std::time::Instant::now(),
            current_tab: DesktopTab::Timer,
            is_mini_mode: false,
            timer_state: initial_timer_state,
            task_view_filter: initial_filter,
            new_task_input: String::new(),
            new_project_name: String::new(),
            new_project_color: "#1F5E3B".to_string(),
            is_adding_project: false,
            new_subtask_input: String::new(),
            selected_task_id,
            report_period: ReportPeriod::Weekly,
            report_offset: 0,
            cached_tasks,
            cached_projects,
            cached_sessions,
            cached_settings,
            cached_sync_state,
            screenshot_tour_dir: std::env::var("FOCUS_SCREENSHOT_DIR").ok(),
            screenshot_step: 0,
            screenshot_frames_waited: 0,
            screenshot_requested: false,
        }
    }

    fn setup_custom_fonts(ctx: &egui::Context) {
        let mut fonts = FontDefinitions::default();

        let font_candidates = [
            "assets/fonts/clash_display_bold.ttf",
            "../desktop-rust/assets/fonts/clash_display_bold.ttf",
            "/home/muhamad-yazri/Project/Focus-Native/desktop-rust/assets/fonts/clash_display_bold.ttf",
        ];

        for path in font_candidates {
            if let Ok(font_bytes) = std::fs::read(path) {
                fonts.font_data.insert(
                    "ClashDisplay".to_owned(),
                    FontData::from_owned(font_bytes),
                );

                fonts
                    .families
                    .entry(FontFamily::Name("ClashDisplay".into()))
                    .or_default()
                    .insert(0, "ClashDisplay".to_owned());
                break;
            }
        }

        ctx.set_fonts(fonts);
    }

    pub fn refresh_cached_data(&mut self) {
        if let Ok(st) = self.storage.try_read() {
            self.cached_tasks = st.tasks.iter().filter(|t| !t.is_deleted).cloned().collect();
            self.cached_projects = st.projects.iter().filter(|p| !p.is_deleted).cloned().collect();
            self.cached_sessions = st.sessions.clone();
            self.cached_settings = st.settings.clone();
            self.cached_sync_state = st.sync_state.clone();
        }

        // Keep selected_task_id valid
        if let Some(ref sel_id) = self.selected_task_id {
            if !self.cached_tasks.iter().any(|t| &t.id == sel_id) {
                self.selected_task_id = self.cached_tasks.first().map(|t| t.id.clone());
            }
        } else {
            self.selected_task_id = self.cached_tasks.first().map(|t| t.id.clone());
        }
    }

    pub fn get_project_info(&self, project_id: Option<&str>) -> (String, Color32) {
        if let Some(pid) = project_id {
            if let Some(p) = self.cached_projects.iter().find(|p| p.id == pid) {
                return (p.name.clone(), Self::hex_to_color32(&p.color));
            }
        }
        ("General".to_string(), Color32::from_rgb(113, 113, 122))
    }

    pub fn hex_to_color32(hex: &str) -> Color32 {
        let hex = hex.trim_start_matches('#');
        if hex.len() == 6 {
            let r = u8::from_str_radix(&hex[0..2], 16).unwrap_or(31);
            let g = u8::from_str_radix(&hex[2..4], 16).unwrap_or(94);
            let b = u8::from_str_radix(&hex[4..6], 16).unwrap_or(59);
            Color32::from_rgb(r, g, b)
        } else {
            Color32::from_rgb(31, 94, 59)
        }
    }

    pub fn calculate_streak(&self) -> i32 {
        if self.cached_sessions.is_empty() {
            return 0;
        }

        let dates: std::collections::HashSet<String> = self.cached_sessions.iter().map(|s| s.date_str.clone()).collect();
        let today = Local::now().date_naive();
        let yesterday = today - Duration::days(1);

        let start_date = if dates.contains(&today.format("%Y-%m-%d").to_string()) {
            today
        } else if dates.contains(&yesterday.format("%Y-%m-%d").to_string()) {
            yesterday
        } else {
            return 0;
        };

        let mut streak = 0;
        let mut cur = start_date;
        while dates.contains(&cur.format("%Y-%m-%d").to_string()) {
            streak += 1;
            cur -= Duration::days(1);
        }
        streak
    }
}

impl eframe::App for FocusDesktopApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Exact rust-ui.com Zinc Theme (Light & Dark mode aware)
        let theme = RustUiTheme::for_dark_mode(self.cached_settings.is_dark_theme);

        let mut visuals = if theme.is_dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
        visuals.panel_fill = theme.bg_background;
        visuals.window_fill = theme.bg_card;
        visuals.widgets.noninteractive.bg_fill = theme.bg_card;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, theme.border);
        visuals.widgets.inactive.bg_fill = theme.bg_muted;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, theme.border);
        visuals.widgets.hovered.bg_fill = theme.bg_accent;
        visuals.widgets.active.bg_fill = theme.primary;
        ctx.set_visuals(visuals);

        // Drain any timer events non-blockingly
        while let Ok(event) = self.timer_rx.try_recv() {
            match event {
                TimerEvent::Tick { time_left, .. } => {
                    self.timer_state.time_left = time_left;
                }
                TimerEvent::StateChanged(new_st) => {
                    self.timer_state = new_st;
                }
                TimerEvent::SessionFinished { .. } => {
                    self.refresh_cached_data();
                }
            }
        }

        // Periodic storage check (every 500ms) to pick up background mobile sync changes
        if self.last_storage_refresh.elapsed() >= std::time::Duration::from_millis(500) {
            self.refresh_cached_data();
            self.last_storage_refresh = std::time::Instant::now();
        }

        // Smooth 200ms repaint so countdown and sync updates tick smoothly without mouse movement
        ctx.request_repaint_after(std::time::Duration::from_millis(200));

        // Automated Screenshot Tour sequence (mandor automated test & screenshot capture)
        let mut screenshot_img = None;
        for ev in &ctx.input(|i| i.raw.events.clone()) {
            if let egui::Event::Screenshot { image, .. } = ev {
                screenshot_img = Some(image.clone());
            }
        }

        if let (Some(ref tour_dir), Some(img)) = (&self.screenshot_tour_dir, screenshot_img) {
            let filename = match self.screenshot_step {
                0 => "rust_screen_1_timer.png",
                1 => "rust_screen_2_tasks.png",
                2 => "rust_screen_3_reports.png",
                3 => "rust_screen_4_settings.png",
                4 => "rust_screen_5_mini_overlay.png",
                _ => "screenshot.png",
            };
            let path = std::path::Path::new(tour_dir).join(filename);
            let (w, h) = (img.size[0] as u32, img.size[1] as u32);
            let pixels = img.as_raw();
            if let Err(e) = image::save_buffer(&path, pixels, w, h, image::ExtendedColorType::Rgba8) {
                eprintln!("Failed to save screenshot {}: {}", path.display(), e);
            } else {
                println!("Saved screenshot: {}", path.display());
            }

            self.screenshot_step += 1;
            self.screenshot_frames_waited = 0;
            self.screenshot_requested = false;

            match self.screenshot_step {
                1 => {
                    self.current_tab = DesktopTab::Tasks;
                }
                2 => {
                    self.current_tab = DesktopTab::Reports;
                }
                3 => {
                    self.current_tab = DesktopTab::Settings;
                }
                4 => {
                    self.is_mini_mode = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(Vec2::new(400.0, 256.0)));
                    ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(egui::WindowLevel::AlwaysOnTop));
                }
                _ => {
                    println!("All 5 screenshots captured successfully!");
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    std::process::exit(0);
                }
            }
        }

        if self.screenshot_tour_dir.is_some() && !self.screenshot_requested {
            self.screenshot_frames_waited += 1;
            ctx.request_repaint();

            let required_frames = if self.screenshot_step == 4 { 15 } else { 8 };
            if self.screenshot_frames_waited >= required_frames {
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot);
                self.screenshot_requested = true;
            }
        }

        // Global hotkey: Alt+F or Ctrl+M toggles Mini Float Mode
        let toggle_mini = ctx.input(|i| {
            (i.key_pressed(egui::Key::F) && i.modifiers.alt)
                || (i.key_pressed(egui::Key::M) && (i.modifiers.ctrl || i.modifiers.command))
        });

        if toggle_mini {
            self.is_mini_mode = !self.is_mini_mode;
            if self.is_mini_mode {
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(Vec2::new(400.0, 256.0)));
                ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(egui::WindowLevel::AlwaysOnTop));
            } else {
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(Vec2::new(1120.0, 740.0)));
                ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(egui::WindowLevel::Normal));
            }
        }

        if self.is_mini_mode {
            self.render_mini_overlay(ctx, &theme);
        } else {
            egui::TopBottomPanel::top("top_dock")
                .frame(Frame::none().fill(theme.bg_card).stroke(Stroke::new(1.0_f32, theme.border)).inner_margin(Margin::symmetric(24.0, 10.0)))
                .show(ctx, |ui| {
                    self.render_top_dock(ui, &theme);
                });

            egui::CentralPanel::default()
                .frame(Frame::none().fill(theme.bg_background).inner_margin(Margin::symmetric(24.0, 14.0)))
                .show(ctx, |ui| {
                    match self.current_tab {
                        DesktopTab::Timer => self.render_timer_screen(ui, &theme),
                        DesktopTab::Tasks => self.render_tasks_screen(ui, &theme),
                        DesktopTab::Reports => self.render_reports_screen(ui, &theme),
                        DesktopTab::Settings => self.render_settings_screen(ui, &theme),
                    }
                });
        }
    }
}

impl FocusDesktopApp {
    fn render_top_dock(&mut self, ui: &mut egui::Ui, theme: &RustUiTheme) {
        ui.horizontal(|ui| {
            // macOS traffic lights & App branding
            ui.horizontal(|ui| {
                let (r1, _) = ui.allocate_exact_size(Vec2::new(12.0, 12.0), Sense::hover());
                ui.painter().circle_filled(r1.center(), 5.0, Color32::from_rgb(255, 95, 86));

                let (r2, _) = ui.allocate_exact_size(Vec2::new(12.0, 12.0), Sense::hover());
                ui.painter().circle_filled(r2.center(), 5.0, Color32::from_rgb(255, 189, 46));

                let (r3, _) = ui.allocate_exact_size(Vec2::new(12.0, 12.0), Sense::hover());
                ui.painter().circle_filled(r3.center(), 5.0, Color32::from_rgb(39, 201, 63));

                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new("FOCUS")
                        .family(FontFamily::Name("ClashDisplay".into()))
                        .size(15.0)
                        .strong()
                        .color(theme.fg_primary),
                );

                ui.add_space(8.0);

                // Quick Theme Toggle pill (Zinc Light vs Zinc Dark)
                let theme_label = if theme.is_dark { "☀ Light" } else { "☾ Dark" };
                if RustUi::button(ui, theme, theme_label, ButtonVariant::Ghost, ButtonSize::Sm).clicked() {
                    self.cached_settings.is_dark_theme = !self.cached_settings.is_dark_theme;
                    let is_dark = self.cached_settings.is_dark_theme;
                    let storage = self.storage.clone();
                    let sync_server = self.sync_server_state.clone();
                    self.rt_handle.spawn(async move {
                        let mut st = storage.write().await;
                        st.update_settings(|s| s.is_dark_theme = is_dark);
                        drop(st);
                        sync_server.broadcast_change();
                    });
                    ui.ctx().request_repaint();
                }
            });

            // Centered Rust/UI Tabs List
            let avail_w = ui.available_width();
            let dock_w = 340.0;
            let pad = (avail_w - dock_w - 220.0).max(0.0) / 2.0;
            ui.add_space(pad);

            let tabs = [
                (DesktopTab::Timer, "Timer"),
                (DesktopTab::Tasks, "Tasks"),
                (DesktopTab::Reports, "Reports"),
                (DesktopTab::Settings, "Settings"),
            ];
            RustUi::tabs_list(ui, theme, &tabs, &mut self.current_tab);

            // Right status: Paired Badge, Live Date & Mini Mode Toggle
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if RustUi::button(ui, theme, "Mini (Alt+F)", ButtonVariant::Outline, ButtonSize::Sm).clicked() {
                    self.is_mini_mode = true;
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::InnerSize(Vec2::new(400.0, 256.0)));
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::WindowLevel(egui::WindowLevel::AlwaysOnTop));
                }

                ui.add_space(8.0);
                let live_date = Local::now().format("%a, %-d %b").to_string();
                ui.label(egui::RichText::new(live_date).size(11.0).color(theme.fg_muted));

                ui.add_space(8.0);
                if let Some(ref dev_name) = self.cached_sync_state.paired_device_name {
                    RustUi::badge(
                        ui,
                        theme,
                        &format!("PAIRED ({})", dev_name),
                        BadgeVariant::Emerald,
                        Some(theme.emerald),
                    );
                } else {
                    RustUi::badge(
                        ui,
                        theme,
                        "PORT 54321",
                        BadgeVariant::Secondary,
                        Some(theme.fg_muted),
                    );
                }
            });
        });
    }

    fn render_timer_screen(&mut self, ui: &mut egui::Ui, theme: &RustUiTheme) {
        let avail_w = ui.available_width();
        let gap = 16.0;
        let left_w = ((avail_w - gap) * 0.56).floor();
        let right_w = avail_w - gap - left_w;

        ui.horizontal_top(|ui| {
            // LEFT COLUMN: Countdown Hero Card (56% width, bounded to avoid overflow)
            ui.allocate_ui_with_layout(Vec2::new(left_w, ui.available_height()), Layout::top_down(Align::Min), |ui| {
                ui.set_max_width(left_w);

                RustUi::card(ui, theme, |ui| {
                    // Mode selector pill using Rust/UI Tabs List
                    let modes = [
                        (TimerMode::Work, "Focus"),
                        (TimerMode::ShortBreak, "Short Break"),
                        (TimerMode::LongBreak, "Long Break"),
                    ];
                    let mut current_mode = self.timer_state.mode;
                    if RustUi::tabs_list(ui, theme, &modes, &mut current_mode) {
                        let engine = self.timer_engine.clone();
                        self.rt_handle.spawn(async move {
                            engine.set_mode(current_mode).await;
                        });
                        ui.ctx().request_repaint();
                    }

                    ui.add_space(16.0);

                    // Real active task title & project lookup
                    let active_task = self.timer_state.active_task.clone();
                    let (task_title, project_id, completed_pomos) = match active_task {
                        Some(ref t) => (t.title.clone(), t.project_id.clone(), t.completed_pomos),
                        None => ("Free Focus Session".to_string(), None, 0),
                    };

                    let (proj_name, proj_color) = self.get_project_info(project_id.as_deref());

                    ui.label(
                        egui::RichText::new(&task_title)
                            .strong()
                            .size(18.0)
                            .color(theme.fg_primary),
                    );

                    ui.horizontal(|ui| {
                        RustUi::badge(ui, theme, &proj_name, BadgeVariant::Secondary, Some(proj_color));
                        ui.label(
                            egui::RichText::new(format!(
                                "{} completed pomodoros (Cycle {})",
                                completed_pomos, self.timer_state.cycle_count
                            ))
                            .size(11.0)
                            .color(theme.fg_muted),
                        );
                    });

                    ui.add_space(18.0);

                    // 2-TIER CLASH DISPLAY NUMERALS (Centered horizontally with right-aligned min/sec badge)
                    let minutes = self.timer_state.time_left / 60;
                    let seconds = self.timer_state.time_left % 60;
                    let clash_font = FontFamily::Name("ClashDisplay".into());

                    // Minutes (Top, Zinc Muted, Centered)
                    let min_row_h = 112.0;
                    let (min_rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), min_row_h), Sense::hover());
                    ui.painter().text(
                        min_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        format!("{:02}", minutes),
                        egui::FontId::new(104.0, clash_font.clone()),
                        theme.fg_muted,
                    );
                    let mut min_badge_ui = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(min_rect)
                            .layout(Layout::right_to_left(Align::Center)),
                    );
                    RustUi::badge(&mut min_badge_ui, theme, "min", BadgeVariant::Outline, None);

                    // Separator Hairline
                    RustUi::separator(ui, theme);

                    // Seconds (Bottom, Zinc Primary, Centered)
                    let sec_row_h = 112.0;
                    let (sec_rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), sec_row_h), Sense::hover());
                    ui.painter().text(
                        sec_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        format!("{:02}", seconds),
                        egui::FontId::new(104.0, clash_font),
                        theme.fg_primary,
                    );
                    let mut sec_badge_ui = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(sec_rect)
                            .layout(Layout::right_to_left(Align::Center)),
                    );
                    RustUi::badge(&mut sec_badge_ui, theme, "sec", BadgeVariant::Outline, None);

                    ui.add_space(20.0);

                    // Transport Controls: Restart(40.0), Play/Pause(56.0), Skip(40.0) centered horizontally & vertically
                    let ctrls_row_h = 56.0_f32;
                    let total_ctrls_w = 40.0 + 16.0 + 56.0 + 16.0 + 40.0;
                    let avail_row_w = ui.available_width();
                    ui.allocate_ui_with_layout(
                        Vec2::new(avail_row_w, ctrls_row_h),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;
                            let pad = ((avail_row_w - total_ctrls_w) / 2.0).max(0.0);
                            ui.add_space(pad);

                            if Icons::restart_button(ui, 40.0)
                                .on_hover_text("Restart Timer")
                                .clicked()
                            {
                                let engine = self.timer_engine.clone();
                                self.rt_handle.spawn(async move {
                                    engine.restart().await;
                                });
                                ui.ctx().request_repaint();
                            }

                            ui.add_space(16.0);

                            if Icons::play_pause_button(ui, self.timer_state.is_running, 56.0)
                                .on_hover_text(if self.timer_state.is_running {
                                    "Pause Session"
                                } else {
                                    "Start Session"
                                })
                                .clicked()
                            {
                                self.timer_state.is_running = !self.timer_state.is_running;
                                let engine = self.timer_engine.clone();
                                self.rt_handle.spawn(async move {
                                    engine.toggle_play().await;
                                });
                                ui.ctx().request_repaint();
                            }

                            ui.add_space(16.0);

                            if Icons::skip_button(ui, 40.0)
                                .on_hover_text("Skip to Next Phase")
                                .clicked()
                            {
                                let engine = self.timer_engine.clone();
                                self.rt_handle.spawn(async move {
                                    engine.skip().await;
                                });
                                ui.ctx().request_repaint();
                            }
                        },
                    );
                });
            });

            ui.add_space(gap);

            // RIGHT COLUMN: Today's Focus KPI & Tasks Queue (44% width, wrapped in ScrollArea)
            ui.allocate_ui_with_layout(Vec2::new(right_w, ui.available_height()), Layout::top_down(Align::Min), |ui| {
                ui.set_max_width(right_w);

                egui::ScrollArea::vertical().id_salt("timer_right_scroll").show(ui, |ui| {
                    // Real Today's Focus Computation
                    let today_str = Local::now().format("%Y-%m-%d").to_string();
                    let today_mins: i32 = self
                        .cached_sessions
                        .iter()
                        .filter(|s| s.date_str == today_str)
                        .map(|s| s.duration)
                        .sum();
                    let today_hours = (today_mins as f32) / 60.0;
                    let goal_hours = 5.0_f32;
                    let progress_fraction = (today_hours / goal_hours).min(1.0);
                    let current_streak = self.calculate_streak();

                    RustUi::card(ui, theme, |ui| {
                        RustUi::card_header(
                            ui,
                            theme,
                            "TODAY'S FOCUS",
                            Some("Daily target & streak progression"),
                            Some(|ui: &mut egui::Ui| {
                                RustUi::badge(
                                    ui,
                                    theme,
                                    &format!("{} DAY STREAK", current_streak),
                                    BadgeVariant::Emerald,
                                    Some(theme.emerald),
                                );
                            }),
                        );

                        ui.add_space(10.0);

                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(format!("{:.1}h", today_hours))
                                    .family(FontFamily::Name("ClashDisplay".into()))
                                    .size(28.0)
                                    .strong()
                                    .color(theme.fg_primary),
                            );
                            ui.label(
                                egui::RichText::new(format!("/ {:.1}h goal", goal_hours))
                                    .size(12.0)
                                    .color(theme.fg_muted),
                            );
                        });

                        ui.add_space(8.0);
                        RustUi::progress(ui, theme, progress_fraction, 6.0, theme.emerald);
                    });

                    ui.add_space(14.0);

                    // REAL INTERACTIVE TODAY'S TASKS QUEUE
                    RustUi::card(ui, theme, |ui| {
                        RustUi::card_header(
                            ui,
                            theme,
                            "TODAY'S TASKS",
                            Some("Queue for focused execution"),
                            Some(|ui: &mut egui::Ui| {
                                if RustUi::button(ui, theme, "View All", ButtonVariant::Outline, ButtonSize::Sm).clicked() {
                                    self.current_tab = DesktopTab::Tasks;
                                }
                            }),
                        );

                        ui.add_space(10.0);

                        let today_tasks: Vec<TaskItem> = self
                            .cached_tasks
                            .iter()
                            .filter(|t| !t.completed && (t.schedule_type == "today" || t.schedule_type.is_empty()))
                            .take(5)
                            .cloned()
                            .collect();

                        if today_tasks.is_empty() {
                            ui.add_space(16.0);
                            ui.label(
                                egui::RichText::new("All tasks for today are completed!")
                                    .size(12.0)
                                    .color(theme.fg_muted),
                            );
                        } else {
                            for task in today_tasks {
                                let is_active = self.timer_state.active_task.as_ref().map(|t| t.id == task.id).unwrap_or(false);
                                let bg = if is_active { theme.bg_muted } else { theme.bg_card };
                                let border_color = if is_active { theme.border_focus } else { theme.border };

                                Frame::none()
                                    .fill(bg)
                                    .rounding(Rounding::same(8.0))
                                    .stroke(Stroke::new(1.0_f32, border_color))
                                    .inner_margin(Margin::same(10.0))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            // Checkbox toggle
                                            if RustUi::checkbox(ui, theme, task.completed).clicked() {
                                                if let Some(t) = self.cached_tasks.iter_mut().find(|t| t.id == task.id) {
                                                    t.completed = true;
                                                    t.updated_at = now_ms();
                                                }
                                                let task_id = task.id.clone();
                                                let storage = self.storage.clone();
                                                let sync_server = self.sync_server_state.clone();
                                                self.rt_handle.spawn(async move {
                                                    let mut st = storage.write().await;
                                                    if let Some(t) = st.tasks.iter_mut().find(|t| t.id == task_id) {
                                                        t.completed = true;
                                                        t.updated_at = now_ms();
                                                    }
                                                    st.persist_tasks();
                                                    drop(st);
                                                    sync_server.broadcast_change();
                                                });
                                                ui.ctx().request_repaint();
                                            }

                                            let title_resp = ui.vertical(|ui| {
                                                ui.label(
                                                    egui::RichText::new(&task.title)
                                                        .size(12.0)
                                                        .strong()
                                                        .color(theme.fg_primary),
                                                );
                                                let (pname, pcol) = self.get_project_info(task.project_id.as_deref());
                                                ui.horizontal(|ui| {
                                                    let (dot_rect, _) = ui.allocate_exact_size(Vec2::new(6.0, 6.0), Sense::hover());
                                                    ui.painter().circle_filled(dot_rect.center(), 3.0, pcol);
                                                    ui.label(
                                                        egui::RichText::new(format!(
                                                            "{} • {}/{} Pomos",
                                                            pname, task.completed_pomos, task.estimated_pomos
                                                        ))
                                                        .size(10.0)
                                                        .color(theme.fg_muted),
                                                    );
                                                });
                                            });

                                            if title_resp.response.interact(Sense::click()).clicked() {
                                                let engine = self.timer_engine.clone();
                                                let task_clone = task.clone();
                                                self.rt_handle.spawn(async move {
                                                    engine.set_active_task(Some(task_clone)).await;
                                                });
                                                ui.ctx().request_repaint();
                                            }

                                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                if Icons::small_play_button(ui).clicked() {
                                                    let engine = self.timer_engine.clone();
                                                    let task_clone = task.clone();
                                                    self.rt_handle.spawn(async move {
                                                        engine.set_active_task(Some(task_clone)).await;
                                                        engine.start().await;
                                                    });
                                                    ui.ctx().request_repaint();
                                                }
                                            });
                                        });
                                    });
                                ui.add_space(6.0);
                            }
                        }
                    });
                });
            });
        });
    }

    fn render_mini_overlay(&mut self, ctx: &egui::Context, theme: &RustUiTheme) {
        egui::CentralPanel::default()
            .frame(Frame::none().fill(theme.bg_card).inner_margin(Margin::same(14.0)))
            .show(ctx, |ui| {
                // Dynamic Island capsule header
                ui.horizontal(|ui| {
                    let task_name = self.timer_state.active_task.as_ref().map(|t| t.title.as_str()).unwrap_or("Focus Session");
                    RustUi::badge(ui, theme, &format!("PINNED • {}", task_name), BadgeVariant::Secondary, Some(theme.emerald));

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if RustUi::button(ui, theme, "Expand", ButtonVariant::Outline, ButtonSize::Sm).clicked() {
                            self.is_mini_mode = false;
                            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(Vec2::new(1120.0, 740.0)));
                            ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(egui::WindowLevel::Normal));
                        }
                    });
                });

                ui.add_space(8.0);

                let minutes = self.timer_state.time_left / 60;
                let seconds = self.timer_state.time_left % 60;
                let clash_font = FontFamily::Name("ClashDisplay".into());

                // Numerals: 56pt MM in muted, separator, 58pt SS in primary
                ui.vertical_centered(|ui| {
                    ui.label(
                        egui::RichText::new(format!("{:02}", minutes))
                            .family(clash_font.clone())
                            .size(56.0)
                            .strong()
                            .color(theme.fg_muted),
                    );

                    RustUi::separator(ui, theme);

                    ui.label(
                        egui::RichText::new(format!("{:02}", seconds))
                            .family(clash_font.clone())
                            .size(58.0)
                            .strong()
                            .color(theme.fg_primary),
                    );
                });

                ui.add_space(6.0);

                // Bottom row: mode badge + cycle drum + controls
                ui.horizontal(|ui| {
                    RustUi::badge(ui, theme, "FOCUS", BadgeVariant::Default, None);
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new(format!("{}/4 POMOS", self.timer_state.cycle_count))
                            .size(10.0)
                            .color(theme.fg_muted),
                    );

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if Icons::restart_button(ui, 26.0).clicked() {
                            let engine = self.timer_engine.clone();
                            self.rt_handle.spawn(async move {
                                engine.restart().await;
                            });
                            ui.ctx().request_repaint();
                        }
                        ui.add_space(6.0);
                        if Icons::play_pause_button(ui, self.timer_state.is_running, 32.0).clicked() {
                            self.timer_state.is_running = !self.timer_state.is_running;
                            let engine = self.timer_engine.clone();
                            self.rt_handle.spawn(async move {
                                engine.toggle_play().await;
                            });
                            ui.ctx().request_repaint();
                        }
                    });
                });
            });
    }

    fn render_tasks_screen(&mut self, ui: &mut egui::Ui, theme: &RustUiTheme) {
        let avail_w = ui.available_width();
        let gap = 14.0;
        let col1_w = ((avail_w - gap * 2.0) * 0.22).floor();
        let col2_w = ((avail_w - gap * 2.0) * 0.43).floor();
        let col3_w = (avail_w - gap * 2.0 - col1_w - col2_w - 4.0).max(220.0);

        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;

            // PANE 1: LEFT SIDEBAR (22% width)
            ui.allocate_ui_with_layout(Vec2::new(col1_w, ui.available_height()), Layout::top_down(Align::Min), |ui| {
                ui.set_max_width(col1_w);

                RustUi::card(ui, theme, |ui| {
                    ui.label(
                        egui::RichText::new("VIEWS")
                            .strong()
                            .size(10.0)
                            .color(theme.fg_muted),
                    );
                    ui.add_space(6.0);

                    let today_count = self.cached_tasks.iter().filter(|t| !t.completed && (t.schedule_type == "today" || t.schedule_type.is_empty())).count();
                    let planned_count = self.cached_tasks.iter().filter(|t| !t.completed && t.schedule_type == "planned").count();
                    let completed_count = self.cached_tasks.iter().filter(|t| t.completed).count();
                    let all_count = self.cached_tasks.len();

                    let views = [
                        (TaskViewFilter::Today, "Today", today_count),
                        (TaskViewFilter::Planned, "Planned", planned_count),
                        (TaskViewFilter::Completed, "Completed", completed_count),
                        (TaskViewFilter::All, "All Tasks", all_count),
                    ];

                    for (filter, name, count) in views {
                        let is_active = self.task_view_filter == filter;
                        let bg = if is_active { theme.bg_muted } else { Color32::TRANSPARENT };
                        let tc = if is_active { theme.fg_primary } else { theme.fg_secondary };

                        let row_resp = Frame::none()
                            .fill(bg)
                            .rounding(Rounding::same(6.0))
                            .inner_margin(Margin::symmetric(8.0, 6.0))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(egui::RichText::new(name).size(12.0).strong().color(tc));
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        RustUi::badge(ui, theme, &count.to_string(), BadgeVariant::Secondary, None);
                                    });
                                });
                            });

                        let interact = row_resp
                            .response
                            .interact(Sense::click())
                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                        if interact.hovered() && !is_active {
                            ui.painter().rect_stroke(
                                interact.rect,
                                Rounding::same(6.0),
                                Stroke::new(1.0_f32, theme.border),
                            );
                        }
                        if interact.clicked() {
                            self.task_view_filter = filter;
                        }
                        ui.add_space(2.0);
                    }

                    RustUi::separator(ui, theme);

                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("PROJECTS")
                                .strong()
                                .size(10.0)
                                .color(theme.fg_muted),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if RustUi::button(ui, theme, "+", ButtonVariant::Ghost, ButtonSize::Icon).clicked() {
                                self.is_adding_project = !self.is_adding_project;
                            }
                        });
                    });

                    ui.add_space(6.0);

                    // Dynamic Projects list
                    for p in &self.cached_projects {
                        let is_active = match &self.task_view_filter {
                            TaskViewFilter::Project(id) => id == &p.id,
                            _ => false,
                        };
                        let bg = if is_active { theme.bg_muted } else { Color32::TRANSPARENT };
                        let p_count = self.cached_tasks.iter().filter(|t| !t.is_deleted && t.project_id.as_deref() == Some(&p.id)).count();
                        let p_color = Self::hex_to_color32(&p.color);

                        let row_resp = Frame::none()
                            .fill(bg)
                            .rounding(Rounding::same(6.0))
                            .inner_margin(Margin::symmetric(8.0, 6.0))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    let (dot_rect, _) = ui.allocate_exact_size(Vec2::new(8.0, 8.0), Sense::hover());
                                    ui.painter().circle_filled(dot_rect.center(), 4.0, p_color);
                                    ui.label(egui::RichText::new(&p.name).size(12.0).color(theme.fg_primary));
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        RustUi::badge(ui, theme, &p_count.to_string(), BadgeVariant::Secondary, None);
                                    });
                                });
                            });

                        let pid = p.id.clone();
                        let interact = row_resp
                            .response
                            .interact(Sense::click())
                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                        if interact.hovered() && !is_active {
                            ui.painter().rect_stroke(
                                interact.rect,
                                Rounding::same(6.0),
                                Stroke::new(1.0_f32, theme.border),
                            );
                        }
                        if interact.clicked() {
                            self.task_view_filter = TaskViewFilter::Project(pid);
                        }
                        ui.add_space(2.0);
                    }

                    // Add Project Modal inline
                    if self.is_adding_project {
                        ui.add_space(8.0);
                        ui.vertical(|ui| {
                            let committed = RustUi::input_group(ui, theme, &mut self.new_project_name, "Project name...", "Save");
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                let swatches = ["#1F5E3B", "#2F6FEB", "#E37400", "#8A8680", "#D9381E"];
                                for hex in swatches {
                                    let (swatch_rect, swatch_resp) = ui.allocate_exact_size(Vec2::new(14.0, 14.0), Sense::click());
                                    let swatch_resp = swatch_resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                                    let col = Self::hex_to_color32(hex);
                                    ui.painter().circle_filled(swatch_rect.center(), 6.0, col);
                                    if self.new_project_color == hex || swatch_resp.hovered() {
                                        ui.painter().circle_stroke(swatch_rect.center(), 7.0, Stroke::new(1.5_f32, theme.fg_primary));
                                    }
                                    if swatch_resp.clicked() {
                                        self.new_project_color = hex.to_string();
                                    }
                                }
                            });
                            ui.add_space(4.0);
                            if committed && !self.new_project_name.trim().is_empty() {
                                let pname = self.new_project_name.trim().to_string();
                                self.new_project_name.clear();
                                self.is_adding_project = false;
                                let pid = pname.to_lowercase().replace(' ', "-");
                                let new_p = ProjectItem {
                                    id: pid,
                                    name: pname,
                                    color: self.new_project_color.clone(),
                                    icon: "folder".to_string(),
                                    pomodoros: 0,
                                    updated_at: now_ms(),
                                    is_deleted: false,
                                };
                                self.cached_projects.push(new_p.clone());
                                let storage = self.storage.clone();
                                let sync_server = self.sync_server_state.clone();
                                self.rt_handle.spawn(async move {
                                    let mut st = storage.write().await;
                                    st.projects.push(new_p);
                                    st.persist_projects();
                                    drop(st);
                                    sync_server.broadcast_change();
                                });
                                ui.ctx().request_repaint();
                            }
                        });
                    }
                });
            });

            ui.add_space(gap);

            // PANE 2: CENTER TASKS LIST (43% width)
            ui.allocate_ui_with_layout(Vec2::new(col2_w, ui.available_height()), Layout::top_down(Align::Min), |ui| {
                ui.set_max_width(col2_w);

                RustUi::card(ui, theme, |ui| {
                    let (filter_title, filter_desc) = match &self.task_view_filter {
                        TaskViewFilter::Today => ("Today".to_string(), "Tasks scheduled for deep focus today"),
                        TaskViewFilter::Planned => ("Planned".to_string(), "Upcoming and scheduled items"),
                        TaskViewFilter::Completed => ("Completed".to_string(), "Accomplished focus sessions"),
                        TaskViewFilter::All => ("All Tasks".to_string(), "Entire backlog"),
                        TaskViewFilter::Project(pid) => {
                            let (pname, _) = self.get_project_info(Some(pid));
                            (pname, "Filtered by project category")
                        }
                    };

                    RustUi::card_header(ui, theme, &filter_title, Some(filter_desc), None::<fn(&mut egui::Ui)>);

                    RustUi::separator(ui, theme);

                    // Anti-overflow Input Group with Enter key support
                    if RustUi::input_group(ui, theme, &mut self.new_task_input, "+ Add a task, press Enter to save...", "+ Add") {
                        let title = self.new_task_input.trim().to_string();
                        if !title.is_empty() {
                            self.new_task_input.clear();
                            let new_t = TaskItem {
                                id: uuid::Uuid::new_v4().to_string(),
                                title,
                                project_id: match &self.task_view_filter {
                                    TaskViewFilter::Project(pid) => Some(pid.clone()),
                                    _ => None,
                                },
                                completed: false,
                                estimated_pomos: 1,
                                completed_pomos: 0,
                                priority: "medium".into(),
                                schedule_type: if self.task_view_filter == TaskViewFilter::Today { "today".into() } else { "planned".into() },
                                scheduled_date: None,
                                weekly_days_csv: None,
                                subtasks_json: "[]".into(),
                                created_at: now_ms(),
                                duration_minutes: Some(25),
                                updated_at: now_ms(),
                                is_deleted: false,
                            };
                            self.cached_tasks.insert(0, new_t.clone());
                            self.selected_task_id = Some(new_t.id.clone());
                            let storage = self.storage.clone();
                            let sync_server = self.sync_server_state.clone();
                            self.rt_handle.spawn(async move {
                                let mut st = storage.write().await;
                                st.tasks.insert(0, new_t);
                                st.persist_tasks();
                                drop(st);
                                sync_server.broadcast_change();
                            });
                            ui.ctx().request_repaint();
                        }
                    }

                    ui.add_space(14.0);

                    // Filtered Task List in Scroll Area
                    let filtered_tasks: Vec<TaskItem> = self
                        .cached_tasks
                        .iter()
                        .filter(|t| match &self.task_view_filter {
                            TaskViewFilter::Today => !t.completed && (t.schedule_type == "today" || t.schedule_type.is_empty()),
                            TaskViewFilter::Planned => !t.completed && t.schedule_type == "planned",
                            TaskViewFilter::Completed => t.completed,
                            TaskViewFilter::All => true,
                            TaskViewFilter::Project(pid) => t.project_id.as_deref() == Some(pid),
                        })
                        .cloned()
                        .collect();

                    egui::ScrollArea::vertical().id_salt("tasks_center_scroll").max_height(480.0).show(ui, |ui| {
                        if filtered_tasks.is_empty() {
                            ui.add_space(30.0);
                            ui.label(
                                egui::RichText::new("No tasks found in this view.")
                                    .size(12.0)
                                    .color(theme.fg_muted),
                            );
                        } else {
                            for task in filtered_tasks {
                                let is_active = self.selected_task_id.as_deref() == Some(&task.id);
                                let border_color = if is_active { theme.border_focus } else { theme.border };
                                let bg = if is_active { theme.bg_muted } else { theme.bg_card };

                                let card_frame = Frame::none()
                                    .fill(bg)
                                    .rounding(Rounding::same(8.0))
                                    .stroke(Stroke::new(if is_active { 1.5_f32 } else { 1.0_f32 }, border_color))
                                    .inner_margin(Margin::same(12.0))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            if RustUi::checkbox(ui, theme, task.completed).clicked() {
                                                let new_val = !task.completed;
                                                if let Some(t) = self.cached_tasks.iter_mut().find(|t| t.id == task.id) {
                                                    t.completed = new_val;
                                                    t.updated_at = now_ms();
                                                }
                                                let task_id = task.id.clone();
                                                let storage = self.storage.clone();
                                                let sync_server = self.sync_server_state.clone();
                                                self.rt_handle.spawn(async move {
                                                    let mut st = storage.write().await;
                                                    if let Some(t) = st.tasks.iter_mut().find(|t| t.id == task_id) {
                                                        t.completed = new_val;
                                                        t.updated_at = now_ms();
                                                    }
                                                    st.persist_tasks();
                                                    drop(st);
                                                    sync_server.broadcast_change();
                                                });
                                                ui.ctx().request_repaint();
                                            }

                                            let text_resp = ui.vertical(|ui| {
                                                let title_style = if task.completed {
                                                    egui::RichText::new(&task.title).size(13.0).strikethrough().color(theme.fg_muted)
                                                } else {
                                                    egui::RichText::new(&task.title).size(13.0).strong().color(theme.fg_primary)
                                                };
                                                ui.label(title_style);
                                                let (pname, pcol) = self.get_project_info(task.project_id.as_deref());
                                                ui.horizontal(|ui| {
                                                    let (dot_rect, _) = ui.allocate_exact_size(Vec2::new(6.0, 6.0), Sense::hover());
                                                    ui.painter().circle_filled(dot_rect.center(), 3.0, pcol);
                                                    ui.label(
                                                        egui::RichText::new(format!(
                                                            "{} • {}/{} Pomos • {}",
                                                            pname, task.completed_pomos, task.estimated_pomos, task.priority
                                                        ))
                                                        .size(10.0)
                                                        .color(theme.fg_muted),
                                                    );
                                                });
                                            });

                                            let text_interact = text_resp
                                                .response
                                                .interact(Sense::click())
                                                .on_hover_cursor(egui::CursorIcon::PointingHand);
                                            if text_interact.clicked() {
                                                self.selected_task_id = Some(task.id.clone());
                                            }

                                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                if Icons::small_play_button(ui)
                                                    .on_hover_text("Start Focus on Task")
                                                    .clicked()
                                                {
                                                    self.selected_task_id = Some(task.id.clone());
                                                    let engine = self.timer_engine.clone();
                                                    let task_clone = task.clone();
                                                    self.rt_handle.spawn(async move {
                                                        engine.set_active_task(Some(task_clone)).await;
                                                        engine.start().await;
                                                    });
                                                    self.current_tab = DesktopTab::Timer;
                                                    ui.ctx().request_repaint();
                                                }
                                            });
                                        });
                                    });

                                if card_frame.response.hovered() && !is_active {
                                    ui.painter().rect_stroke(
                                        card_frame.response.rect,
                                        Rounding::same(8.0),
                                        Stroke::new(1.2_f32, theme.fg_muted),
                                    );
                                }
                                ui.add_space(6.0);
                            }
                        }
                    });
                });
            });

            ui.add_space(gap);

            // PANE 3: RIGHT TASK INSPECTOR (35% width with right breathing room)
            ui.allocate_ui_with_layout(Vec2::new(col3_w, ui.available_height()), Layout::top_down(Align::Min), |ui| {
                ui.set_max_width(col3_w);

                let selected_task = self.cached_tasks.iter().find(|t| Some(&t.id) == self.selected_task_id.as_ref()).cloned();

                RustUi::card(ui, theme, |ui| {
                    egui::ScrollArea::vertical().id_salt("tasks_inspector_scroll").show(ui, |ui| {
                        Frame::none()
                            .inner_margin(Margin {
                                left: 0.0,
                                right: 6.0,
                                top: 0.0,
                                bottom: 0.0,
                            })
                            .show(ui, |ui| {
                                RustUi::card_header(ui, theme, "TASK INSPECTOR", Some("Details & properties"), None::<fn(&mut egui::Ui)>);

                                RustUi::separator(ui, theme);

                                if let Some(mut task) = selected_task {
                                    ui.label(
                                        egui::RichText::new(&task.title)
                                            .strong()
                                            .size(16.0)
                                            .color(theme.fg_primary),
                                    );
                                    let (pname, pcolor) = self.get_project_info(task.project_id.as_deref());
                                    RustUi::badge(ui, theme, &pname, BadgeVariant::Secondary, Some(pcolor));

                                    ui.add_space(12.0);

                                    // Priority Tabs
                                    ui.label(egui::RichText::new("PRIORITY").size(10.0).strong().color(theme.fg_muted));
                                    let priorities = [("low", "Low"), ("medium", "Med"), ("high", "High")];
                                    let mut current_priority = task.priority.as_str();
                                    if RustUi::tabs_list(ui, theme, &priorities, &mut current_priority) {
                                        task.priority = current_priority.to_string();
                                        task.updated_at = now_ms();
                                        if let Some(t) = self.cached_tasks.iter_mut().find(|t| t.id == task.id) {
                                            *t = task.clone();
                                        }
                                        let task_clone = task.clone();
                                        let storage = self.storage.clone();
                                        let sync_server = self.sync_server_state.clone();
                                        self.rt_handle.spawn(async move {
                                            let mut st = storage.write().await;
                                            if let Some(t) = st.tasks.iter_mut().find(|t| t.id == task_clone.id) {
                                                *t = task_clone;
                                            }
                                            st.persist_tasks();
                                            drop(st);
                                            sync_server.broadcast_change();
                                        });
                                        ui.ctx().request_repaint();
                                    }

                                    ui.add_space(12.0);

                                    // Focus Duration Tabs
                                    ui.label(egui::RichText::new("DURATION OVERRIDE").size(10.0).strong().color(theme.fg_muted));
                                    let mut cur_dur = task.duration_minutes.unwrap_or(25);
                                    let durations = [(15, "15m"), (25, "25m"), (45, "45m"), (60, "60m")];
                                    if RustUi::tabs_list(ui, theme, &durations, &mut cur_dur) {
                                        task.duration_minutes = Some(cur_dur);
                                        task.updated_at = now_ms();
                                        if let Some(t) = self.cached_tasks.iter_mut().find(|t| t.id == task.id) {
                                            *t = task.clone();
                                        }
                                        let task_clone = task.clone();
                                        let storage = self.storage.clone();
                                        let sync_server = self.sync_server_state.clone();
                                        self.rt_handle.spawn(async move {
                                            let mut st = storage.write().await;
                                            if let Some(t) = st.tasks.iter_mut().find(|t| t.id == task_clone.id) {
                                                *t = task_clone;
                                            }
                                            st.persist_tasks();
                                            drop(st);
                                            sync_server.broadcast_change();
                                        });
                                        ui.ctx().request_repaint();
                                    }

                                    ui.add_space(12.0);

                                    // Pomodoro Target & Steppers
                                    ui.label(
                                        egui::RichText::new("POMODORO TARGET")
                                            .size(10.0)
                                            .strong()
                                            .color(theme.fg_muted),
                                    );

                                    ui.horizontal(|ui| {
                                        ui.label(
                                            egui::RichText::new(format!(
                                                "{} of {} Completed",
                                                task.completed_pomos, task.estimated_pomos
                                            ))
                                            .size(12.0)
                                            .strong()
                                            .color(theme.fg_primary),
                                        );
                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            if RustUi::stepper(ui, theme, &mut task.estimated_pomos, 1, 20, "Pomos") {
                                                task.updated_at = now_ms();
                                                if let Some(t) = self.cached_tasks.iter_mut().find(|t| t.id == task.id) {
                                                    *t = task.clone();
                                                }
                                                let task_clone = task.clone();
                                                let storage = self.storage.clone();
                                                let sync_server = self.sync_server_state.clone();
                                                self.rt_handle.spawn(async move {
                                                    let mut st = storage.write().await;
                                                    if let Some(t) = st.tasks.iter_mut().find(|t| t.id == task_clone.id) {
                                                        *t = task_clone;
                                                    }
                                                    st.persist_tasks();
                                                    drop(st);
                                                    sync_server.broadcast_change();
                                                });
                                                ui.ctx().request_repaint();
                                            }
                                        });
                                    });

                                    ui.add_space(6.0);
                                    RustUi::segmented_progress(ui, theme, task.completed_pomos, task.estimated_pomos, theme.emerald);

                                    ui.add_space(14.0);

                                    // Subtasks Section (Real CRUD)
                                    let mut subtasks = task.get_subtasks();
                                    let completed_subs = subtasks.iter().filter(|s| s.completed).count();
                                    ui.label(
                                        egui::RichText::new(format!("SUBTASKS ({}/{})", completed_subs, subtasks.len()))
                                            .size(10.0)
                                            .strong()
                                            .color(theme.fg_muted),
                                    );

                                    let mut subtasks_modified = false;
                                    for sub in subtasks.iter_mut() {
                                        ui.horizontal(|ui| {
                                            if RustUi::checkbox(ui, theme, sub.completed).clicked() {
                                                sub.completed = !sub.completed;
                                                subtasks_modified = true;
                                            }
                                            let txt = if sub.completed {
                                                egui::RichText::new(&sub.title).size(11.0).strikethrough().color(theme.fg_muted)
                                            } else {
                                                egui::RichText::new(&sub.title).size(11.0).color(theme.fg_primary)
                                            };
                                            ui.label(txt);
                                        });
                                    }

                                    // Add Subtask input group
                                    if RustUi::input_group(ui, theme, &mut self.new_subtask_input, "+ Add subtask...", "+") && !self.new_subtask_input.trim().is_empty() {
                                        let stitle = self.new_subtask_input.trim().to_string();
                                        self.new_subtask_input.clear();
                                        subtasks.push(SubtaskItem {
                                            id: uuid::Uuid::new_v4().to_string(),
                                            title: stitle,
                                            completed: false,
                                        });
                                        subtasks_modified = true;
                                    }

                                    if subtasks_modified {
                                        task.set_subtasks(&subtasks);
                                        task.updated_at = now_ms();
                                        if let Some(t) = self.cached_tasks.iter_mut().find(|t| t.id == task.id) {
                                            *t = task.clone();
                                        }
                                        let task_clone = task.clone();
                                        let storage = self.storage.clone();
                                        let sync_server = self.sync_server_state.clone();
                                        self.rt_handle.spawn(async move {
                                            let mut st = storage.write().await;
                                            if let Some(t) = st.tasks.iter_mut().find(|t| t.id == task_clone.id) {
                                                *t = task_clone;
                                            }
                                            st.persist_tasks();
                                            drop(st);
                                            sync_server.broadcast_change();
                                        });
                                        ui.ctx().request_repaint();
                                    }

                                    ui.add_space(16.0);

                                    // Responsive Side-by-Side Flex Action Row (Start Focus Session + Delete Task)
                                    let duration = task.duration_minutes.unwrap_or(25);
                                    let row_w = ui.available_width();
                                    let btn_gap = 8.0_f32;
                                    let delete_w = ((row_w - btn_gap) * 0.36).clamp(90.0, 114.0);
                                    let start_w = (row_w - btn_gap - delete_w).max(110.0);

                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 0.0;
                                        if RustUi::button_with_width(
                                            ui,
                                            theme,
                                            &format!("▶ Start Focus • {}m", duration),
                                            ButtonVariant::Primary,
                                            ButtonSize::Lg,
                                            start_w,
                                        )
                                        .clicked()
                                        {
                                            let engine = self.timer_engine.clone();
                                            let task_clone = task.clone();
                                            self.rt_handle.spawn(async move {
                                                engine.set_active_task(Some(task_clone)).await;
                                                engine.start().await;
                                            });
                                            self.current_tab = DesktopTab::Timer;
                                            ui.ctx().request_repaint();
                                        }

                                        ui.add_space(btn_gap);

                                        if RustUi::button_with_width(
                                            ui,
                                            theme,
                                            "Delete Task",
                                            ButtonVariant::Destructive,
                                            ButtonSize::Lg,
                                            delete_w,
                                        )
                                        .clicked()
                                        {
                                            let task_id = task.id.clone();
                                            self.cached_tasks.retain(|t| t.id != task_id);
                                            self.selected_task_id = None;
                                            let storage = self.storage.clone();
                                            let sync_server = self.sync_server_state.clone();
                                            self.rt_handle.spawn(async move {
                                                let mut st = storage.write().await;
                                                if let Some(t) = st.tasks.iter_mut().find(|t| t.id == task_id) {
                                                    t.is_deleted = true;
                                                    t.updated_at = now_ms();
                                                }
                                                st.persist_tasks();
                                                drop(st);
                                                sync_server.broadcast_change();
                                            });
                                            ui.ctx().request_repaint();
                                        }
                                    });
                                } else {
                                    ui.label(
                                        egui::RichText::new("Select a task from the list to view and edit details.")
                                            .size(12.0)
                                            .color(theme.fg_muted),
                                    );
                                }
                            });
                    });
                });
            });
        });
    }

    fn render_reports_screen(&mut self, ui: &mut egui::Ui, theme: &RustUiTheme) {
        let avail_w = ui.available_width();
        let gap = 16.0;
        let left_w = ((avail_w - gap) * 0.56).floor();
        let right_w = avail_w - gap - left_w;

        // Compute anchor date based on report_period and report_offset
        let today = Local::now().date_naive();
        let (period_start, period_end, range_label) = match self.report_period {
            ReportPeriod::Daily => {
                let d = today + Duration::days(self.report_offset);
                let lbl = if self.report_offset == 0 {
                    d.format("Today (%b %-d, %Y)").to_string()
                } else {
                    d.format("%a, %b %-d, %Y").to_string()
                };
                (d, d, lbl)
            }
            ReportPeriod::Weekly => {
                let end = today + Duration::days(self.report_offset * 7);
                let start = end - Duration::days(6);
                let lbl = format!("{} – {}", start.format("%b %-d"), end.format("%b %-d, %Y"));
                (start, end, lbl)
            }
            ReportPeriod::Monthly => {
                let end = today + Duration::days(self.report_offset * 30);
                let start = end - Duration::days(29);
                let lbl = format!("{} – {}", start.format("%b %-d"), end.format("%b %-d, %Y"));
                (start, end, lbl)
            }
            ReportPeriod::All => (
                NaiveDate::from_ymd_opt(2000, 1, 1).unwrap_or(today),
                today,
                "All Recorded Sessions".to_string(),
            ),
        };

        // Top Header Strip Card
        RustUi::card_with_margin(ui, theme, Margin::symmetric(20.0, 12.0), |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        egui::RichText::new("REPORTS & ANALYTICS")
                            .strong()
                            .size(10.0)
                            .color(theme.fg_muted),
                    );
                    ui.label(
                        egui::RichText::new("Focus Performance")
                            .strong()
                            .size(20.0)
                            .color(theme.fg_primary),
                    );
                });

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let periods = [
                        (ReportPeriod::All, "All"),
                        (ReportPeriod::Monthly, "Monthly"),
                        (ReportPeriod::Weekly, "Weekly"),
                        (ReportPeriod::Daily, "Daily"),
                    ];
                    let prev_period = self.report_period;
                    if RustUi::tabs_list(ui, theme, &periods, &mut self.report_period) && self.report_period != prev_period {
                        self.report_offset = 0;
                    }

                    ui.add_space(10.0);

                    // Functional Date Navigator Group: [ < ]  Nov 3 – Nov 9, 2026  [ > ]
                    if self.report_period != ReportPeriod::All {
                        Frame::none()
                            .fill(theme.bg_muted)
                            .rounding(Rounding::same(8.0))
                            .inner_margin(Margin::same(3.0))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    // Next period button (>)
                                    let can_go_next = self.report_offset < 0;
                                    let next_resp = RustUi::button(
                                        ui,
                                        theme,
                                        ">",
                                        ButtonVariant::Ghost,
                                        ButtonSize::Sm,
                                    );
                                    if next_resp.clicked() && can_go_next {
                                        self.report_offset += 1;
                                    }

                                    // Date range pill
                                    Frame::none()
                                        .fill(theme.bg_card)
                                        .rounding(Rounding::same(6.0))
                                        .stroke(Stroke::new(1.0_f32, theme.border))
                                        .inner_margin(Margin::symmetric(12.0, 5.0))
                                        .show(ui, |ui| {
                                            ui.label(
                                                egui::RichText::new(&range_label)
                                                    .size(11.0)
                                                    .strong()
                                                    .color(theme.fg_primary),
                                            );
                                        });

                                    // Previous period button (<)
                                    if RustUi::button(ui, theme, "<", ButtonVariant::Ghost, ButtonSize::Sm).clicked() {
                                        self.report_offset -= 1;
                                    }
                                });
                            });
                    } else {
                        RustUi::badge(ui, theme, &range_label, BadgeVariant::Outline, None);
                    }
                });
            });
        });

        ui.add_space(10.0);

        // Compute metrics for selected period & offset
        let filtered_sessions: Vec<&SessionItem> = self
            .cached_sessions
            .iter()
            .filter(|s| match self.report_period {
                ReportPeriod::All => true,
                _ => {
                    if let Ok(d) = NaiveDate::parse_from_str(&s.date_str, "%Y-%m-%d") {
                        d >= period_start && d <= period_end
                    } else {
                        false
                    }
                }
            })
            .collect();

        let total_mins: i32 = filtered_sessions.iter().map(|s| s.duration).sum();
        let total_hours = (total_mins as f32) / 60.0;
        let session_count = filtered_sessions.len();
        let avg_mins = if session_count > 0 { total_mins / session_count as i32 } else { 0 };
        let current_streak = self.calculate_streak();

        // 4 Full-Width Equal KPI Cards (spanning 100% of avail_w with zero right gap)
        let kpi_gap = 12.0_f32;
        let kpi_w = (avail_w - (kpi_gap * 3.0)) / 4.0;
        let kpis = [
            ("TOTAL TIME", format!("{:.1}h", total_hours), "focused in period"),
            ("SESSIONS", session_count.to_string(), "completed pomos"),
            ("DAILY AVERAGE", format!("{}m", avg_mins), "per active day"),
            ("STREAK", format!("{} days", current_streak), "consistency record"),
        ];

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for (i, (lbl, val, sub)) in kpis.iter().enumerate() {
                let card_w = if i == 3 {
                    (avail_w - (kpi_w.floor() + kpi_gap) * 3.0).max(100.0)
                } else {
                    kpi_w.floor()
                };
                ui.allocate_ui_with_layout(Vec2::new(card_w, 80.0), Layout::top_down(Align::Min), |ui| {
                    ui.set_max_width(card_w);
                    RustUi::card_with_margin(ui, theme, Margin::symmetric(16.0, 10.0), |ui| {
                        ui.set_min_width((card_w - 34.0).max(40.0));
                        ui.label(egui::RichText::new(*lbl).size(9.5).strong().color(theme.fg_muted));
                        ui.add_space(1.0);
                        ui.label(
                            egui::RichText::new(val)
                                .family(FontFamily::Name("ClashDisplay".into()))
                                .size(24.0)
                                .strong()
                                .color(if *lbl == "STREAK" { theme.emerald } else { theme.fg_primary }),
                        );
                        ui.label(egui::RichText::new(*sub).size(9.5).color(theme.fg_muted));
                    });
                });
                if i < 3 {
                    ui.add_space(kpi_gap);
                }
            }
        });

        ui.add_space(10.0);

        // 2-Column Split: 56% Left / 44% Right filling full remaining height symmetrically
        let remaining_h = ui.available_height().max(320.0);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;

            // LEFT COLUMN (56%): 7-Day Stacked Capsule Bars + Full-Width Calendar Heatmap
            ui.allocate_ui_with_layout(Vec2::new(left_w, remaining_h), Layout::top_down(Align::Min), |ui| {
                ui.set_max_width(left_w);

                // 1) Multi-Color Grouped Category 7-Day Bar Chart
                RustUi::card_with_margin(ui, theme, Margin::symmetric(16.0, 12.0), |ui| {
                    ui.set_min_width(ui.available_width());
                    RustUi::card_header(
                        ui,
                        theme,
                        "7-DAY FOCUS DISTRIBUTION",
                        Some("Category breakdown against 5.0h daily target"),
                        None::<fn(&mut egui::Ui)>,
                    );

                    ui.add_space(6.0);

                    let anchor_end = match self.report_period {
                        ReportPeriod::All => today,
                        _ => period_end,
                    };
                    let days: Vec<NaiveDate> = (0..7).rev().map(|i| anchor_end - Duration::days(i)).collect();

                    let (chart_rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 152.0), Sense::hover());
                    ui.painter().rect_filled(chart_rect, Rounding::same(8.0), theme.bg_muted);

                    let bar_width = 32.0_f32;
                    let step = chart_rect.width() / 7.0;
                    let max_daily_mins: f32 = days
                        .iter()
                        .map(|d| {
                            let ds = d.format("%Y-%m-%d").to_string();
                            let m: i32 = self
                                .cached_sessions
                                .iter()
                                .filter(|s| s.date_str == ds)
                                .map(|s| s.duration)
                                .sum();
                            m as f32
                        })
                        .fold(300.0_f32, f32::max)
                        * 1.12;

                    let bottom_y = chart_rect.max.y - 24.0;
                    let avail_h = 104.0_f32;

                    // Subtle horizontal grid lines (2.5h and 5.0h Goal)
                    let half_goal_y = bottom_y - ((150.0 / max_daily_mins) * avail_h);
                    ui.painter().line_segment(
                        [Pos2::new(chart_rect.min.x + 10.0, half_goal_y), Pos2::new(chart_rect.max.x - 10.0, half_goal_y)],
                        Stroke::new(1.0_f32, theme.border),
                    );

                    let goal_y = bottom_y - ((300.0 / max_daily_mins) * avail_h);
                    ui.painter().line_segment(
                        [Pos2::new(chart_rect.min.x + 10.0, goal_y), Pos2::new(chart_rect.max.x - 10.0, goal_y)],
                        Stroke::new(1.2_f32, theme.border_focus),
                    );

                    for (idx, day) in days.iter().enumerate() {
                        let d_str = day.format("%Y-%m-%d").to_string();
                        let d_sessions: Vec<&SessionItem> = self.cached_sessions.iter().filter(|s| s.date_str == d_str).collect();
                        let day_total_mins: i32 = d_sessions.iter().map(|s| s.duration).sum();

                        let cx = chart_rect.min.x + (idx as f32 * step) + (step / 2.0);

                        // Inset track groove behind each day's bar
                        let track_rect = Rect::from_min_max(
                            Pos2::new(cx - bar_width / 2.0, bottom_y - avail_h),
                            Pos2::new(cx + bar_width / 2.0, bottom_y),
                        );
                        let bar_interact = ui
                            .interact(track_rect, ui.id().with(("bar_col", idx)), Sense::hover())
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .on_hover_text(format!(
                                "{}: {:.1}h ({}m)",
                                day.format("%a, %b %-d"),
                                (day_total_mins as f32) / 60.0,
                                day_total_mins
                            ));

                        ui.painter().rect_filled(
                            track_rect,
                            Rounding::same(6.0),
                            if bar_interact.hovered() {
                                if theme.is_dark {
                                    Color32::from_rgba_unmultiplied(255, 255, 255, 20)
                                } else {
                                    Color32::from_rgba_unmultiplied(0, 0, 0, 18)
                                }
                            } else if theme.is_dark {
                                Color32::from_rgba_unmultiplied(255, 255, 255, 8)
                            } else {
                                Color32::from_rgba_unmultiplied(0, 0, 0, 10)
                            },
                        );

                        // Day label
                        let day_name = day.format("%a").to_string();
                        ui.painter().text(
                            Pos2::new(cx, bottom_y + 12.0),
                            egui::Align2::CENTER_CENTER,
                            day_name,
                            TextStyle::Small.resolve(ui.style()),
                            if bar_interact.hovered() { theme.fg_primary } else { theme.fg_muted },
                        );

                        // Group sessions by project_id so each category forms a single clean block
                        let mut grouped: Vec<(Option<String>, i32)> = Vec::new();
                        for s in &d_sessions {
                            if let Some(entry) = grouped.iter_mut().find(|(pid, _)| *pid == s.project_id) {
                                entry.1 += s.duration;
                            } else {
                                grouped.push((s.project_id.clone(), s.duration));
                            }
                        }

                        let mut current_y = bottom_y;
                        let seg_count = grouped.len();
                        for (s_idx, (pid, mins)) in grouped.iter().enumerate() {
                            let seg_h = ((*mins as f32) / max_daily_mins) * avail_h;
                            let gap_px = if s_idx > 0 { 1.5_f32 } else { 0.0_f32 };
                            let seg_rect = Rect::from_min_max(
                                Pos2::new(cx - bar_width / 2.0, (current_y - seg_h).min(current_y - 2.0)),
                                Pos2::new(cx + bar_width / 2.0, current_y - gap_px),
                            );
                            let (_, color) = self.get_project_info(pid.as_deref());
                            let is_top = s_idx + 1 == seg_count;
                            let is_bottom = s_idx == 0;
                            let rounding = Rounding {
                                nw: if is_top { 6.0 } else { 2.0 },
                                ne: if is_top { 6.0 } else { 2.0 },
                                sw: if is_bottom { 5.0 } else { 2.0 },
                                se: if is_bottom { 5.0 } else { 2.0 },
                            };
                            ui.painter().rect_filled(seg_rect, rounding, color);
                            current_y -= seg_h;
                        }

                        if bar_interact.hovered() {
                            ui.painter().rect_stroke(
                                track_rect,
                                Rounding::same(6.0),
                                Stroke::new(1.2_f32, theme.border_focus),
                            );
                        }

                        // Total hours label above bar
                        if day_total_mins > 0 {
                            let label = format!("{:.1}h", (day_total_mins as f32) / 60.0);
                            ui.painter().text(
                                Pos2::new(cx, (current_y - 4.0).max(chart_rect.min.y + 12.0)),
                                egui::Align2::CENTER_BOTTOM,
                                label,
                                egui::FontId::proportional(10.5),
                                theme.fg_primary,
                            );
                        }
                    }

                    // Goal pill tag drawn on top of bars
                    let badge_rect = Rect::from_min_size(
                        Pos2::new(chart_rect.max.x - 66.0, goal_y - 16.0),
                        Vec2::new(56.0, 15.0),
                    );
                    ui.painter().rect_filled(badge_rect, Rounding::same(4.0), theme.bg_card);
                    ui.painter().rect_stroke(badge_rect, Rounding::same(4.0), Stroke::new(1.0_f32, theme.border));
                    ui.painter().text(
                        badge_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "Goal 5.0h",
                        egui::FontId::proportional(9.5),
                        theme.fg_primary,
                    );
                });

                ui.add_space(10.0);

                // 2) Full-Width Calendar Heatmap (Headline: CALENDAR HEATMAP, stretching across 100% of left column & matching bottom height)
                let rem_left_h = (ui.available_height() - 2.0).max(150.0);
                RustUi::card_with_margin(ui, theme, Margin::symmetric(16.0, 12.0), |ui| {
                    let card_inner_w = ui.available_width();
                    ui.set_min_width(card_inner_w);
                    ui.set_min_height((rem_left_h - 26.0).max(120.0));
                    RustUi::card_header(
                        ui,
                        theme,
                        "CALENDAR HEATMAP",
                        Some("28-day focus consistency & daily intensity"),
                        None::<fn(&mut egui::Ui)>,
                    );

                    ui.add_space(6.0);

                    let cell_gap = 6.0_f32;
                    let cell_w = ((card_inner_w - cell_gap * 6.0) / 7.0).floor().max(24.0);
                    let cell_h = 22.0_f32;

                    let day_headers = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        for (i, h) in day_headers.iter().enumerate() {
                            let (h_rect, _) = ui.allocate_exact_size(Vec2::new(cell_w, 14.0), Sense::hover());
                            ui.painter().text(
                                h_rect.center(),
                                egui::Align2::CENTER_CENTER,
                                *h,
                                egui::FontId::proportional(9.5),
                                theme.fg_muted,
                            );
                            if i < 6 {
                                ui.add_space(cell_gap);
                            }
                        }
                    });

                    ui.add_space(4.0);

                    let start_heatmap_date = period_end - Duration::days(27);
                    for week in 0..4 {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;
                            for d_idx in 0..7 {
                                let cell_date = start_heatmap_date + Duration::days((week * 7 + d_idx) as i64);
                                let d_str = cell_date.format("%Y-%m-%d").to_string();
                                let cell_mins: i32 = self
                                    .cached_sessions
                                    .iter()
                                    .filter(|s| s.date_str == d_str)
                                    .map(|s| s.duration)
                                    .sum();

                                let (cell_color, text_col) = if cell_mins == 0 {
                                    (theme.bg_muted, theme.fg_muted)
                                } else if cell_mins < 120 {
                                    (Color32::from_rgb(155, 233, 168), Color32::from_rgb(20, 83, 45))
                                } else if cell_mins < 240 {
                                    (Color32::from_rgb(64, 196, 99), Color32::WHITE)
                                } else {
                                    (Color32::from_rgb(33, 110, 57), Color32::WHITE)
                                };

                                let (c_rect, c_resp) = ui.allocate_exact_size(Vec2::new(cell_w, cell_h), Sense::hover());
                                let c_resp = c_resp
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .on_hover_text(format!(
                                        "{}: {:.1}h ({}m)",
                                        cell_date.format("%b %-d, %Y"),
                                        (cell_mins as f32) / 60.0,
                                        cell_mins
                                    ));
                                ui.painter().rect_filled(c_rect, Rounding::same(5.0), cell_color);
                                if c_resp.hovered() {
                                    ui.painter().rect_stroke(
                                        c_rect,
                                        Rounding::same(5.0),
                                        Stroke::new(1.5_f32, theme.border_focus),
                                    );
                                }
                                ui.painter().text(
                                    c_rect.center(),
                                    egui::Align2::CENTER_CENTER,
                                    cell_date.format("%-d").to_string(),
                                    egui::FontId::proportional(9.5),
                                    text_col,
                                );

                                if d_idx < 6 {
                                    ui.add_space(cell_gap);
                                }
                            }
                        });
                        if week < 3 {
                            ui.add_space(4.0);
                        }
                    }
                });
            });

            ui.add_space(gap);

            // RIGHT COLUMN (44%): Compact Category Breakdown + Elevated Recent Sessions aligned with Left Column
            ui.allocate_ui_with_layout(Vec2::new(right_w, remaining_h), Layout::top_down(Align::Min), |ui| {
                ui.set_max_width(right_w);

                // Category Breakdown (Exact height matching 7-Day Focus Distribution so Recent Sessions aligns 100% with Calendar Heatmap)
                RustUi::card_with_margin(ui, theme, Margin::symmetric(16.0, 12.0), |ui| {
                    ui.set_min_width(ui.available_width());
                    RustUi::card_header(ui, theme, "BY CATEGORY", Some("Distribution of focus time"), None::<fn(&mut egui::Ui)>);

                    ui.add_space(6.0);

                    let mut cat_stats: Vec<(&ProjectItem, i32)> = self
                        .cached_projects
                        .iter()
                        .map(|p| {
                            let mins: i32 = filtered_sessions
                                .iter()
                                .filter(|s| s.project_id.as_deref() == Some(&p.id))
                                .map(|s| s.duration)
                                .sum();
                            (p, mins)
                        })
                        .collect();
                    cat_stats.sort_by(|a, b| b.1.cmp(&a.1));

                    ui.allocate_ui_with_layout(
                        Vec2::new(ui.available_width(), 152.0),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.spacing_mut().item_spacing.y = 3.0;
                            for (p, p_mins) in cat_stats.into_iter().take(4) {
                                let p_color = Self::hex_to_color32(&p.color);
                                let p_hours = (p_mins as f32) / 60.0;
                                let p_pct = if total_mins > 0 {
                                    ((p_mins as f32 / total_mins as f32) * 100.0) as i32
                                } else {
                                    0
                                };

                                ui.horizontal(|ui| {
                                    let (dot_rect, _) = ui.allocate_exact_size(Vec2::new(8.0, 8.0), Sense::hover());
                                    ui.painter().circle_filled(dot_rect.center(), 4.0, p_color);
                                    ui.add_space(4.0);
                                    ui.label(egui::RichText::new(&p.name).size(12.0).strong().color(theme.fg_primary));
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.label(
                                            egui::RichText::new(format!("{:.1}h ({}%)", p_hours, p_pct))
                                                .size(11.0)
                                                .color(theme.fg_muted),
                                        );
                                    });
                                });

                                let frac = if total_mins > 0 { p_mins as f32 / total_mins as f32 } else { 0.0 };
                                RustUi::progress(ui, theme, frac, 6.0, p_color);
                                ui.add_space(5.0);
                            }
                        },
                    );
                });

                ui.add_space(10.0);

                // Recent Completed Sessions Card (Sits higher up & expands to match left column bottom border cleanly)
                let rem_card_h = (ui.available_height() - 2.0).max(150.0);
                RustUi::card_with_margin(ui, theme, Margin::symmetric(16.0, 12.0), |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.set_min_height((rem_card_h - 26.0).max(120.0));
                    RustUi::card_header(ui, theme, "RECENT SESSIONS", Some("History of completed pomodoros"), None::<fn(&mut egui::Ui)>);

                    ui.add_space(6.0);

                    let recent_sessions: Vec<&SessionItem> = self.cached_sessions.iter().rev().take(4).collect();
                    if recent_sessions.is_empty() {
                        ui.label(
                            egui::RichText::new("No completed sessions yet.")
                                .size(11.0)
                                .color(theme.fg_muted),
                        );
                    } else {
                        for s in recent_sessions {
                            let (pname, pcol) = self.get_project_info(s.project_id.as_deref());
                            ui.horizontal(|ui| {
                                let (dot_rect, _) = ui.allocate_exact_size(Vec2::new(6.0, 6.0), Sense::hover());
                                ui.painter().circle_filled(dot_rect.center(), 3.0, pcol);
                                ui.add_space(4.0);
                                ui.label(egui::RichText::new(pname).size(12.0).strong().color(theme.fg_primary));
                                ui.add_space(6.0);
                                ui.label(egui::RichText::new(&s.date_str).size(10.0).color(theme.fg_muted));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    RustUi::badge(
                                        ui,
                                        theme,
                                        &format!("{}m", s.duration),
                                        BadgeVariant::Emerald,
                                        None,
                                    );
                                });
                            });
                            ui.add_space(4.0);
                        }
                    }
                });
            });
        });
    }

    fn render_settings_screen(&mut self, ui: &mut egui::Ui, theme: &RustUiTheme) {
        let avail_w = ui.available_width();
        let gap = 16.0;
        let left_w = ((avail_w - gap) * 0.46).floor();
        let right_w = avail_w - gap - left_w;

        ui.horizontal_top(|ui| {
            // LEFT COLUMN: P2P Sync & Pairing Hub (46% width)
            ui.allocate_ui_with_layout(Vec2::new(left_w, ui.available_height()), Layout::top_down(Align::Min), |ui| {
                ui.set_max_width(left_w);

                RustUi::card(ui, theme, |ui| {
                    RustUi::card_header(ui, theme, "DEVICE SYNC & P2P HUB", Some("Pair with Focus Android app"), None::<fn(&mut egui::Ui)>);

                    RustUi::separator(ui, theme);

                    // Real QR Code Generation - Always white background with #09090B modules for 100% camera contrast
                    let qr_payload = self.sync_server_state.get_pairing_qr_payload();
                    if let Ok(code) = QrCode::new(qr_payload.as_bytes()) {
                        let (qr_rect, _) = ui.allocate_exact_size(Vec2::new(180.0, 180.0), Sense::hover());
                        ui.painter().rect_filled(qr_rect, Rounding::same(12.0), Color32::WHITE);
                        ui.painter().rect_stroke(qr_rect, Rounding::same(12.0), Stroke::new(1.0_f32, Color32::from_rgb(228, 228, 231)));

                        let colors = code.to_colors();
                        let width = code.width();
                        let cell_size = (180.0 - 24.0) / (width as f32);

                        for y in 0..width {
                            for x in 0..width {
                                if colors[y * width + x] == qrcode::Color::Dark {
                                    let cell_rect = Rect::from_min_size(
                                        Pos2::new(qr_rect.min.x + 12.0 + (x as f32 * cell_size), qr_rect.min.y + 12.0 + (y as f32 * cell_size)),
                                        Vec2::splat(cell_size),
                                    );
                                    ui.painter().rect_filled(cell_rect, Rounding::ZERO, Color32::from_rgb(9, 9, 11));
                                }
                            }
                        }
                    }

                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Pairing Token:").size(11.0).color(theme.fg_muted));
                        RustUi::badge(ui, theme, &self.sync_server_state.pairing_token, BadgeVariant::Outline, None);
                    });

                    RustUi::separator(ui, theme);

                    ui.label(
                        egui::RichText::new("Connected Devices")
                            .strong()
                            .size(13.0)
                            .color(theme.fg_primary),
                    );
                    ui.add_space(8.0);

                    let paired_info = self.cached_sync_state.paired_device_name.as_ref().map(|dname| {
                        let ip = self.cached_sync_state.paired_client_ip.as_deref().unwrap_or("Local IP").to_string();
                        (dname.clone(), ip)
                    });

                    if let Some((dname, ip)) = paired_info {
                        Frame::none()
                            .fill(theme.bg_muted)
                            .rounding(Rounding::same(8.0))
                            .stroke(Stroke::new(1.0_f32, theme.border))
                            .inner_margin(Margin::same(10.0))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.vertical(|ui| {
                                        ui.label(egui::RichText::new(&dname).strong().size(12.0).color(theme.fg_primary));
                                        RustUi::badge(
                                            ui,
                                            theme,
                                            &format!("{} • Sync Active", ip),
                                            BadgeVariant::Emerald,
                                            Some(theme.emerald),
                                        );
                                    });
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if RustUi::button(ui, theme, "Unpair", ButtonVariant::Destructive, ButtonSize::Sm).clicked() {
                                            self.cached_sync_state = SyncStateItem::default();
                                            let storage = self.storage.clone();
                                            self.rt_handle.spawn(async move {
                                                let mut st = storage.write().await;
                                                st.clear_sync_state();
                                            });
                                            ui.ctx().request_repaint();
                                        }
                                        ui.add_space(4.0);
                                        if RustUi::button(ui, theme, "Resync", ButtonVariant::Outline, ButtonSize::Sm).clicked() {
                                            self.sync_server_state.broadcast_change();
                                        }
                                    });
                                });
                            });
                    } else {
                        ui.label(
                            egui::RichText::new("No phone paired yet — scan QR code above with Focus Android to sync")
                                .size(11.0)
                                .color(theme.fg_muted),
                        );
                    }

                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Server Status:").size(11.0).color(theme.fg_muted));
                        RustUi::badge(
                            ui,
                            theme,
                            "RUNNING (0.0.0.0:54321)",
                            BadgeVariant::Emerald,
                            Some(theme.emerald),
                        );
                    });
                });
            });

            ui.add_space(gap);

            // RIGHT COLUMN: Preferences, Soundscape & Rules (54% width, wrapped in ScrollArea)
            ui.allocate_ui_with_layout(Vec2::new(right_w, ui.available_height()), Layout::top_down(Align::Min), |ui| {
                ui.set_max_width(right_w);

                egui::ScrollArea::vertical().id_salt("settings_right_scroll").show(ui, |ui| {
                    RustUi::card(ui, theme, |ui| {
                        RustUi::card_header(ui, theme, "TIMER DURATIONS", Some("Adjust default intervals"), None::<fn(&mut egui::Ui)>);

                        RustUi::separator(ui, theme);

                        // Work Duration
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("Focus Duration").size(12.0).color(theme.fg_primary));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if RustUi::stepper(ui, theme, &mut self.cached_settings.work_duration, 1, 120, "min") {
                                    let new_val = self.cached_settings.work_duration;
                                    let storage = self.storage.clone();
                                    let timer_engine = self.timer_engine.clone();
                                    let sync_server = self.sync_server_state.clone();
                                    self.rt_handle.spawn(async move {
                                        let mut st = storage.write().await;
                                        st.update_settings(|s| s.work_duration = new_val);
                                        drop(st);
                                        timer_engine.refresh_duration_if_paused().await;
                                        sync_server.broadcast_change();
                                    });
                                    ui.ctx().request_repaint();
                                }
                            });
                        });

                        RustUi::separator(ui, theme);

                        // Short Break
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("Short Break").size(12.0).color(theme.fg_primary));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if RustUi::stepper(ui, theme, &mut self.cached_settings.short_break_duration, 1, 60, "min") {
                                    let new_val = self.cached_settings.short_break_duration;
                                    let storage = self.storage.clone();
                                    let timer_engine = self.timer_engine.clone();
                                    let sync_server = self.sync_server_state.clone();
                                    self.rt_handle.spawn(async move {
                                        let mut st = storage.write().await;
                                        st.update_settings(|s| s.short_break_duration = new_val);
                                        drop(st);
                                        timer_engine.refresh_duration_if_paused().await;
                                        sync_server.broadcast_change();
                                    });
                                    ui.ctx().request_repaint();
                                }
                            });
                        });

                        RustUi::separator(ui, theme);

                        // Long Break
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("Long Break").size(12.0).color(theme.fg_primary));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if RustUi::stepper(ui, theme, &mut self.cached_settings.long_break_duration, 1, 60, "min") {
                                    let new_val = self.cached_settings.long_break_duration;
                                    let storage = self.storage.clone();
                                    let timer_engine = self.timer_engine.clone();
                                    let sync_server = self.sync_server_state.clone();
                                    self.rt_handle.spawn(async move {
                                        let mut st = storage.write().await;
                                        st.update_settings(|s| s.long_break_duration = new_val);
                                        drop(st);
                                        timer_engine.refresh_duration_if_paused().await;
                                        sync_server.broadcast_change();
                                    });
                                    ui.ctx().request_repaint();
                                }
                            });
                        });
                    });

                    ui.add_space(14.0);

                    // Ambient Soundscapes
                    RustUi::card(ui, theme, |ui| {
                        RustUi::card_header(ui, theme, "AUDIO & SOUNDSCAPE", Some("Ambient background audio loops"), None::<fn(&mut egui::Ui)>);

                        RustUi::separator(ui, theme);

                        // Soundscape selector tabs
                        let sounds = [
                            ("none", "None"),
                            ("rain", "Rain"),
                            ("forest", "Forest"),
                            ("waves", "Waves"),
                            ("cafe", "Cafe"),
                            ("clock", "Clock"),
                        ];
                        let prev_sound = self.cached_settings.soundscape.clone();
                        let mut current_sound = prev_sound.as_str();
                        if RustUi::tabs_list(ui, theme, &sounds, &mut current_sound) {
                            let snd = current_sound.to_string();
                            self.cached_settings.soundscape = snd.clone();
                            if snd != "none" {
                                self.audio_engine.play(&snd, self.cached_settings.sound_volume);
                            } else {
                                self.audio_engine.stop();
                            }
                            let storage = self.storage.clone();
                            self.rt_handle.spawn(async move {
                                let mut st = storage.write().await;
                                st.update_settings(|sett| sett.soundscape = snd);
                            });
                            ui.ctx().request_repaint();
                        }

                        ui.add_space(10.0);

                        // Master Volume Slider
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("Master Volume").size(12.0).color(theme.fg_primary));
                            let mut vol = self.cached_settings.sound_volume;
                            if ui.add(egui::Slider::new(&mut vol, 0.0..=1.0).show_value(true)).changed() {
                                self.cached_settings.sound_volume = vol;
                                self.audio_engine.set_volume(vol);
                                let storage = self.storage.clone();
                                self.rt_handle.spawn(async move {
                                    let mut st = storage.write().await;
                                    st.update_settings(|s| s.sound_volume = vol);
                                });
                            }
                        });
                    });

                    ui.add_space(14.0);

                    // Automation & Rules
                    RustUi::card(ui, theme, |ui| {
                        RustUi::card_header(ui, theme, "AUTOMATION & RULES", Some("Workflow behavior toggles"), None::<fn(&mut egui::Ui)>);

                        RustUi::separator(ui, theme);

                        // Auto-start Breaks
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("Auto-start Breaks").size(12.0).color(theme.fg_primary));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if RustUi::switch(ui, theme, &mut self.cached_settings.auto_start_breaks) {
                                    let new_val = self.cached_settings.auto_start_breaks;
                                    let storage = self.storage.clone();
                                    self.rt_handle.spawn(async move {
                                        let mut st = storage.write().await;
                                        st.update_settings(|s| s.auto_start_breaks = new_val);
                                    });
                                    ui.ctx().request_repaint();
                                }
                            });
                        });

                        RustUi::separator(ui, theme);

                        // Auto-start Pomodoros
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("Auto-start Pomodoros").size(12.0).color(theme.fg_primary));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if RustUi::switch(ui, theme, &mut self.cached_settings.auto_start_pomodoros) {
                                    let new_val = self.cached_settings.auto_start_pomodoros;
                                    let storage = self.storage.clone();
                                    self.rt_handle.spawn(async move {
                                        let mut st = storage.write().await;
                                        st.update_settings(|s| s.auto_start_pomodoros = new_val);
                                    });
                                    ui.ctx().request_repaint();
                                }
                            });
                        });

                        RustUi::separator(ui, theme);

                        // Strict Mode
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("Strict Mode (Zen Fullscreen)").size(12.0).color(theme.fg_primary));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if RustUi::switch(ui, theme, &mut self.cached_settings.strict_mode) {
                                    let new_val = self.cached_settings.strict_mode;
                                    let storage = self.storage.clone();
                                    self.rt_handle.spawn(async move {
                                        let mut st = storage.write().await;
                                        st.update_settings(|s| s.strict_mode = new_val);
                                    });
                                    ui.ctx().request_repaint();
                                }
                            });
                        });

                        RustUi::separator(ui, theme);

                        // Dark Theme Toggle
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("Zinc Dark Mode (#18181b)").size(12.0).color(theme.fg_primary));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if RustUi::switch(ui, theme, &mut self.cached_settings.is_dark_theme) {
                                    let new_val = self.cached_settings.is_dark_theme;
                                    let storage = self.storage.clone();
                                    self.rt_handle.spawn(async move {
                                        let mut st = storage.write().await;
                                        st.update_settings(|s| s.is_dark_theme = new_val);
                                    });
                                    ui.ctx().request_repaint();
                                }
                            });
                        });

                        RustUi::separator(ui, theme);

                        // Shortcuts
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("Toggle Mini Clock").size(12.0).color(theme.fg_primary));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                RustUi::badge(ui, theme, "Ctrl+M", BadgeVariant::Outline, None);
                                ui.add_space(4.0);
                                RustUi::badge(ui, theme, "Alt+F", BadgeVariant::Outline, None);
                            });
                        });
                    });
                });
            });
        });
    }
}
