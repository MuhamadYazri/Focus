use std::time::{Duration, Instant};

use gpui::{
    canvas, div, hsla, point, prelude::FluentBuilder as _, px, size, AppContext, BoxShadow,
    Context, DispatchPhase, Entity, InteractiveElement, IntoElement, KeyDownEvent, MouseButton,
    MouseExitEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Render, SharedString,
    StatefulInteractiveElement, Styled, Window,
};
use gpui_base::{h_flex, spring, v_flex, Spring};

use crate::service::timer::TimerMode;
use crate::ui::components::{
    external_arrow_icon, liquid_glass_card, mix_rgb, pill_button, segmented_pills, ButtonSize,
    ButtonVariant,
};
use crate::ui::mini_overlay::{render_mini_island_content, smoothstep, MiniIslandProps};
use crate::ui::model::FocusModel;
use crate::ui::reports_tab::render_reports_tab;
use crate::ui::settings_tab::{render_settings_tab, SettingsInputs};
use crate::ui::state::{ActiveModal, ConfirmAction, DesktopTab, ToastKind, UndoAction};
use crate::ui::tasks_tab::{render_tasks_tab, TasksInputs};
use crate::ui::theme::{rgba_u8, with_alpha, FocusPalette};
use crate::ui::timer_tab::render_timer_tab;

fn tab_index(tab: DesktopTab) -> usize {
    match tab {
        DesktopTab::Timer => 0,
        DesktopTab::Tasks => 1,
        DesktopTab::Reports => 2,
        DesktopTab::Settings => 3,
    }
}

fn perf_log_enabled() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| {
        std::env::var("FOCUS_PERF_LOG").is_ok_and(|v| v == "1" || v.eq_ignore_ascii_case("true"))
    })
}

fn metaball_shell_svgs() -> (&'static [u8], &'static [u8]) {
    static SVGS: std::sync::OnceLock<(&'static [u8], &'static [u8])> = std::sync::OnceLock::new();
    *SVGS.get_or_init(|| {
        use std::fmt::Write as _;
        let centers = [49.0_f32, 151.0, 253.0, 355.0];
        let y_top = 1.0_f32;
        let y_bot = 41.0_f32;
        let cy = 21.0_f32;
        let flat_hw = 28.0_f32;
        let neck_y_top = cy - 14.0;
        let neck_y_bot = cy + 14.0;

        let mut d = String::with_capacity(512);
        let push_cubic = |s: &mut String, to: (f32, f32), c1: (f32, f32), c2: (f32, f32)| {
            let _ = write!(
                s,
                "C{} {},{} {},{} {}",
                c1.0, c1.1, c2.0, c2.1, to.0, to.1
            );
        };
        let _ = write!(&mut d, "M0 {}", cy);
        // Top-left arc of pod 0
        push_cubic(
            &mut d,
            (centers[0] - flat_hw, y_top),
            (0.0, cy - 11.0),
            (centers[0] - flat_hw - 11.0, y_top),
        );
        let _ = write!(&mut d, "L{} {}", centers[0] + flat_hw, y_top);
        // Top concave bridges
        for i in 0..3 {
            let cl = centers[i] + flat_hw;
            let cr = centers[i + 1] - flat_hw;
            let mid = (cl + cr) * 0.5;
            push_cubic(&mut d, (mid, neck_y_top), (cl + 10.0, y_top), (mid - 8.0, neck_y_top));
            push_cubic(&mut d, (cr, y_top), (mid + 8.0, neck_y_top), (cr - 10.0, y_top));
            let _ = write!(&mut d, "L{} {}", centers[i + 1] + flat_hw, y_top);
        }
        // Top-right & bottom-right arc of pod 3
        push_cubic(
            &mut d,
            (404.0, cy),
            (centers[3] + flat_hw + 11.0, y_top),
            (404.0, cy - 11.0),
        );
        push_cubic(
            &mut d,
            (centers[3] + flat_hw, y_bot),
            (404.0, cy + 11.0),
            (centers[3] + flat_hw + 11.0, y_bot),
        );
        let _ = write!(&mut d, "L{} {}", centers[3] - flat_hw, y_bot);
        // Bottom concave bridges (exact vertical mirror)
        for i in (0..3).rev() {
            let cr = centers[i + 1] - flat_hw;
            let cl = centers[i] + flat_hw;
            let mid = (cl + cr) * 0.5;
            push_cubic(&mut d, (mid, neck_y_bot), (cr - 10.0, y_bot), (mid + 8.0, neck_y_bot));
            push_cubic(&mut d, (cl, y_bot), (mid - 8.0, neck_y_bot), (cl + 10.0, y_bot));
            let _ = write!(&mut d, "L{} {}", centers[i] - flat_hw, y_bot);
        }
        // Bottom-left arc of pod 0
        push_cubic(
            &mut d,
            (0.0, cy),
            (centers[0] - flat_hw - 11.0, y_bot),
            (0.0, cy + 11.0),
        );
        d.push('Z');

        let fill_svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="-1 0 406 42"><path fill="black" d="{}"/></svg>"#,
            d
        );
        let stroke_svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="-1 0 406 42"><path fill="none" stroke="black" stroke-width="1" d="{}"/></svg>"#,
            d
        );
        (
            Box::leak(fill_svg.into_bytes().into_boxed_slice()),
            Box::leak(stroke_svg.into_bytes().into_boxed_slice()),
        )
    })
}

pub struct WorkspaceView {
    model: Entity<FocusModel>,
    tasks_inputs: Option<TasksInputs>,
    settings_inputs: Option<SettingsInputs>,
    combobox_search: Option<Entity<gpui_base::input::InputState>>,
    focus_handle: gpui::FocusHandle,
    focused_once: bool,
    glyphs_prewarmed: bool,
    mini_hovered: bool,
    mini_hover_watchdog_active: bool,
    mini_idle: bool,
    mini_idle_gen: u64,
    mini_idle_scheduled_gen: u64,
    mini_window_shrunk: bool,
    last_input_region: Option<(i32, i32, i32, i32)>,
    last_recorded_ws_size: (f32, f32),
    display_tab: DesktopTab,
    tab_chop_started_at: Option<Instant>,
    tab_nav_back: bool,
    last_seen_switch_gen: u64,
    bounds_observed: bool,
    monitors: Vec<gpui::Bounds<gpui::Pixels>>,
    active_monitor: Option<gpui::Bounds<gpui::Pixels>>,
    virtual_bounds: Option<gpui::Bounds<gpui::Pixels>>,
    last_mini_hover_bounds: Option<gpui::Bounds<gpui::Pixels>>,
    last_morph_t: f32,
    last_always_on_top: Option<bool>,
    last_modal_cache: Option<ActiveModal>,
    last_window_title: String,
    perf_last_frame: Option<Instant>,
    perf_frame_ms: Vec<f32>,
    perf_render_ms: Vec<f32>,
}

impl WorkspaceView {
    pub fn new(model: Entity<FocusModel>, cx: &mut Context<Self>) -> Self {
        cx.observe(&model, |_, _, cx| cx.notify()).detach();
        let cur_tab = model.read(cx).current_tab;
        let switch_gen = model.read(cx).tab_switch_gen;
        Self {
            model,
            tasks_inputs: None,
            settings_inputs: None,
            combobox_search: None,
            focus_handle: cx.focus_handle(),
            focused_once: false,
            glyphs_prewarmed: false,
            mini_hovered: false,
            mini_hover_watchdog_active: false,
            mini_idle: false,
            mini_idle_gen: 0,
            mini_idle_scheduled_gen: 0,
            mini_window_shrunk: false,
            last_input_region: None,
            last_recorded_ws_size: (1120.0, 740.0),
            display_tab: cur_tab,
            tab_chop_started_at: None,
            tab_nav_back: false,
            last_seen_switch_gen: switch_gen,
            bounds_observed: false,
            monitors: Vec::new(),
            active_monitor: None,
            virtual_bounds: None,
            last_mini_hover_bounds: None,
            last_morph_t: 1.0,
            last_always_on_top: None,
            last_modal_cache: None,
            last_window_title: String::new(),
            perf_last_frame: None,
            perf_frame_ms: Vec::with_capacity(64),
            perf_render_ms: Vec::with_capacity(64),
        }
    }

    fn sync_virtual_window_bounds(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(snap) = crate::ui::app::query_x11_monitor_snapshot(window) else {
            return;
        };
        let v_bounds = crate::ui::app::virtual_desktop_bounds(&snap.monitors, snap.window_bounds);
        self.monitors = snap.monitors.clone();
        self.virtual_bounds = Some(v_bounds);
        if self.active_monitor.is_none() {
            let initial_mon = snap
                .pointer_global
                .and_then(|(rx, ry)| {
                    crate::ui::app::monitor_containing_point(&snap.monitors, rx, ry)
                })
                .or_else(|| snap.monitors.first().copied());
            if let Some(mon) = initial_mon {
                self.active_monitor = Some(mon);
                let mw: f32 = mon.size.width.into();
                let mh: f32 = mon.size.height.into();
                self.last_recorded_ws_size = (mw, mh);
                self.model
                    .update(cx, |m, _| m.last_workspace_size = mon.size);
            }
        }
        if crate::ui::app::bounds_differ(snap.window_bounds, v_bounds) {
            crate::ui::app::set_x11_window_bounds(window, v_bounds);
            let aot = self.model.read(cx).cached_settings.always_on_top;
            crate::ui::app::set_x11_window_always_on_top(window, aot);
        }
    }
}

impl Render for WorkspaceView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let perf_sample = if perf_log_enabled() {
            let now = Instant::now();
            let dt_opt = self
                .perf_last_frame
                .map(|prev| now.duration_since(prev).as_secs_f32() * 1000.0);
            self.perf_last_frame = Some(now);
            Some((now, dt_opt))
        } else {
            None
        };
        if !self.focused_once {
            self.focused_once = true;
            window.focus(&self.focus_handle, cx);
        }
        if self.virtual_bounds.is_none() {
            self.sync_virtual_window_bounds(window, cx);
        }
        if !self.bounds_observed {
            self.bounds_observed = true;
            cx.observe_window_bounds(window, |this, window, cx| {
                this.sync_virtual_window_bounds(window, cx);
            })
            .detach();
        }
        if self.tasks_inputs.is_none() {
            self.tasks_inputs = Some(TasksInputs::new(window, cx));
        }
        if self.settings_inputs.is_none() {
            let (init_url, init_tok) = {
                let m = self.model.read(cx);
                (
                    m.cached_sync_state.cloud_server_url.clone(),
                    m.cached_sync_state.cloud_api_token.clone(),
                )
            };
            self.settings_inputs = Some(SettingsInputs::new(
                init_url.as_deref(),
                init_tok.as_deref(),
                window,
                cx,
            ));
        }
        if self.combobox_search.is_none() {
            let ent = cx.new(|cx| {
                gpui_base::input::InputState::new(window, cx).placeholder("Search tasks...")
            });
            cx.observe(&ent, |_, _, cx| cx.notify()).detach();
            self.combobox_search = Some(ent);
        }

        let (
            cur_tab,
            switch_gen,
            is_dark,
            always_on_top,
            strict_running,
            active_modal,
            active_toast,
            time_left,
            total_secs,
            is_running,
            timer_mode,
            active_title,
            is_mini_mode,
            mini_pos,
            mini_drag_anchor,
            last_workspace_size,
        ) = {
            let m = self.model.read(cx);
            let total_secs = m
                .current_mode_total_seconds()
                .max(m.timer_state.time_left)
                .max(1) as f32;
            (
                m.current_tab,
                m.tab_switch_gen,
                m.cached_settings.is_dark_theme,
                m.cached_settings.always_on_top,
                m.cached_settings.strict_mode && m.timer_state.is_running,
                m.active_modal.clone(),
                m.active_toast.clone(),
                m.timer_state.time_left,
                total_secs,
                m.timer_state.is_running,
                m.timer_state.mode,
                m.timer_state.active_task.as_ref().map(|t| t.title.clone()),
                m.is_mini_mode,
                m.mini_pos,
                m.mini_drag_anchor,
                m.last_workspace_size,
            )
        };

        if self.last_always_on_top != Some(always_on_top) {
            self.last_always_on_top = Some(always_on_top);
            crate::ui::app::set_x11_window_always_on_top(window, always_on_top);
        }

        let title = match active_title.as_deref() {
            Some(ctx_name) if !ctx_name.is_empty() => format!("{} — Focus", ctx_name),
            _ => "Focus".to_string(),
        };
        if self.last_window_title != title {
            window.set_window_title(&title);
            self.last_window_title = title;
        }

        if switch_gen != self.last_seen_switch_gen {
            self.last_seen_switch_gen = switch_gen;
            if self.display_tab != cur_tab {
                self.tab_nav_back = tab_index(cur_tab) < tab_index(self.display_tab);
                self.tab_chop_started_at = Some(Instant::now());
            }
        }

        let (chop_active, tab_dx_px, tab_opacity) = if let Some(started) = self.tab_chop_started_at
        {
            if self.display_tab != cur_tab {
                self.display_tab = cur_tab;
            }
            let raw = (started.elapsed().as_secs_f32() / 0.15).clamp(0.0, 1.0);
            if raw < 1.0 {
                window.request_animation_frame();
                let ease_out = 1.0 - (1.0 - raw).powi(3);
                let dx = (if self.tab_nav_back { -18.0 } else { 18.0 }) * (1.0 - ease_out);
                let op = (0.35 + 0.65 * ease_out).clamp(0.0, 1.0);
                (true, dx, op)
            } else {
                self.tab_chop_started_at = None;
                (false, 0.0_f32, 1.0_f32)
            }
        } else {
            if self.display_tab != cur_tab {
                self.display_tab = cur_tab;
            }
            (false, 0.0_f32, 1.0_f32)
        };

        let viewport = window.viewport_size();
        let vw: f32 = viewport.width.into();
        let vh: f32 = viewport.height.into();
        let virtual_bounds = self
            .virtual_bounds
            .unwrap_or_else(|| gpui::Bounds::new(point(px(0.), px(0.)), viewport));
        let virtual_w = f32::from(virtual_bounds.size.width).max(600.0);
        let virtual_h = f32::from(virtual_bounds.size.height).max(400.0);
        let active_mon = self.active_monitor.unwrap_or_else(|| {
            gpui::Bounds::new(
                point(px(0.), px(0.)),
                size(
                    px(if vw >= 600.0 {
                        vw
                    } else {
                        last_workspace_size.width.into()
                    }),
                    px(if vh >= 400.0 {
                        vh
                    } else {
                        last_workspace_size.height.into()
                    }),
                ),
            )
        });
        let full_left: f32 = active_mon.origin.x.into();
        let full_top: f32 = active_mon.origin.y.into();
        let mut full_w: f32 = active_mon.size.width.into();
        let mut full_h: f32 = active_mon.size.height.into();
        let origin_changed = self
            .model
            .read(cx)
            .last_workspace_origin
            .map(|o| (f32::from(o.x) - full_left).abs() + (f32::from(o.y) - full_top).abs() > 1.0)
            .unwrap_or(true);
        if origin_changed
            || (self.last_recorded_ws_size.0 - full_w).abs()
                + (self.last_recorded_ws_size.1 - full_h).abs()
                > 1.0
        {
            self.last_recorded_ws_size = (full_w, full_h);
            self.model.update(cx, |m, _| {
                m.last_workspace_size = active_mon.size;
                m.last_workspace_origin = Some(active_mon.origin);
            });
        }
        let compact_w = full_w < 960.0;
        let pad_x = if compact_w { 24.0_f32 } else { 32.0_f32 };

        let palette = FocusPalette::for_dark(is_dark);
        let prog = (1.0 - (time_left as f32 / total_secs)).clamp(0.0, 1.0);

        let display_label = match &active_title {
            Some(t) => crate::ui::state::truncate_chars(t, 15),
            None => match timer_mode {
                TimerMode::Work => "Focus".to_string(),
                TimerMode::ShortBreak => "Short Break".to_string(),
                TimerMode::LongBreak => "Long Break".to_string(),
            },
        };
        let mini_time_text = format!("{:02}:{:02}", time_left / 60, time_left % 60);
        let rest_w = (70.0 + display_label.chars().count() as f32 * 7.6 + 52.0).clamp(192.0, 290.0);
        let mini_accent = match timer_mode {
            TimerMode::Work => palette.primary,
            TimerMode::ShortBreak | TimerMode::LongBreak => palette.emerald,
        };

        let morph_target = if is_mini_mode { 0.0_f32 } else { 1.0_f32 };
        let morph_t = spring(
            "ws-shape-morph",
            morph_target,
            Spring::new(Duration::from_millis(340)).with_damping(0.82),
            window,
            cx,
        )
        .clamp(0.0, 1.0);

        self.last_morph_t = morph_t;

        if (morph_t - morph_target).abs() > 0.002 {
            window.request_animation_frame();
        }
        let mut mini_pos = mini_pos;
        let mut mini_drag_anchor = mini_drag_anchor;
        if is_mini_mode {
            if let Some((sx, sy, scx, sty)) = mini_drag_anchor {
                window.request_animation_frame();
                if let Some((pointer_global, button1_pressed)) =
                    crate::ui::app::query_x11_pointer_state(window)
                {
                    if !button1_pressed {
                        mini_drag_anchor = None;
                        self.model.update(cx, |m, _| m.mini_drag_anchor = None);
                    } else if let Some((rx, ry)) = pointer_global {
                        let new_cx = (rx + (scx - sx)).clamp(8.0, (virtual_w - 8.0).max(8.0));
                        let new_ty = (ry + (sty - sy)).clamp(8.0, (virtual_h - 8.0).max(8.0));
                        mini_pos = Some((new_cx, new_ty));
                        if let Some(mon) =
                            crate::ui::app::monitor_containing_point(&self.monitors, new_cx, new_ty)
                        {
                            self.active_monitor = Some(mon);
                            full_w = mon.size.width.into();
                            full_h = mon.size.height.into();
                            self.last_recorded_ws_size = (full_w, full_h);
                            self.model.update(cx, |m, _| {
                                m.mini_pos = mini_pos;
                                m.last_workspace_size = mon.size;
                            });
                        } else {
                            self.model.update(cx, |m, _| {
                                m.mini_pos = mini_pos;
                            });
                        }
                    }
                }
            }
        } else if mini_drag_anchor.is_some() {
            mini_drag_anchor = None;
            self.model.update(cx, |m, _| m.mini_drag_anchor = None);
        }

        let is_dragging_mini = is_mini_mode && mini_drag_anchor.is_some();
        if is_dragging_mini {
            self.mini_hovered = true;
        }
        let expand_target = if is_mini_mode && (self.mini_hovered || is_dragging_mini) {
            1.0_f32
        } else {
            0.0_f32
        };
        let expand_spring = if expand_target > 0.5 {
            Spring::new(Duration::from_millis(340)).with_damping(0.82)
        } else {
            Spring::new(Duration::from_millis(320)).with_damping(0.85)
        };
        let expand_t = spring(
            "mini-island-expand",
            expand_target,
            expand_spring,
            window,
            cx,
        )
        .clamp(0.0, 1.0);
        if (expand_t - expand_target).abs() > 0.002 {
            window.request_animation_frame();
        }

        let final_minute_wake = is_running && time_left <= 60;
        if !is_mini_mode || self.mini_hovered || is_dragging_mini || final_minute_wake {
            if self.mini_idle {
                self.mini_idle = false;
            }
            if self.mini_idle_scheduled_gen == self.mini_idle_gen {
                self.mini_idle_gen = self.mini_idle_gen.wrapping_add(1);
            }
        } else if !self.mini_idle
            && morph_t <= 0.05
            && self.mini_idle_scheduled_gen != self.mini_idle_gen
        {
            self.mini_idle_scheduled_gen = self.mini_idle_gen;
            let scheduled_gen = self.mini_idle_gen;
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(Duration::from_secs(5)).await;
                let _ = this.update(cx, |view, cx| {
                    let m = view.model.read(cx);
                    let wake = m.timer_state.is_running && m.timer_state.time_left <= 60;
                    if view.mini_idle_gen == scheduled_gen
                        && !view.mini_hovered
                        && m.mini_drag_anchor.is_none()
                        && m.is_mini_mode
                        && !wake
                    {
                        view.mini_idle = true;
                        cx.notify();
                    }
                });
            })
            .detach();
        }

        let idle_target = if is_mini_mode
            && !self.mini_hovered
            && !is_dragging_mini
            && self.mini_idle
            && !final_minute_wake
        {
            1.0_f32
        } else {
            0.0_f32
        };
        let idle_spring = if idle_target > 0.5 {
            Spring::new(Duration::from_millis(380)).with_damping(0.84)
        } else {
            Spring::new(Duration::from_millis(300)).with_damping(0.82)
        };
        let idle_t =
            spring("mini-island-idle", idle_target, idle_spring, window, cx).clamp(0.0, 1.0);
        if (idle_t - idle_target).abs() > 0.002 {
            window.request_animation_frame();
        }

        let eff_idle = (idle_t * (1.0 - expand_t)).clamp(0.0, 1.0);
        let base_w = rest_w + (102.0 - rest_w) * idle_t;
        let base_h = 42.0 + (34.0 - 42.0) * idle_t;
        let base_r = 21.0 + (17.0 - 21.0) * idle_t;

        let w_e = smoothstep(0.0, 0.84, expand_t);
        let h_e = smoothstep(0.18, 1.0, expand_t);
        let mini_w = base_w + (368.0 - base_w) * w_e;
        let mini_h = base_h + (104.0 - base_h) * h_e;
        let mini_r = base_r + (18.0 - base_r) * h_e;

        let (center_x, top_y) = mini_pos.unwrap_or((full_left + full_w * 0.5, full_top + 20.0));
        let mini_left = (center_x - mini_w * 0.5).clamp(8.0, (virtual_w - mini_w - 8.0).max(8.0));
        let mini_top = top_y.clamp(8.0, (virtual_h - mini_h - 8.0).max(8.0));

        let w_t = 1.0 - (1.0 - morph_t).powi(2);
        let h_t = morph_t * morph_t;
        let shell_w = mini_w + (full_w - mini_w) * w_t;
        let shell_h = mini_h + (full_h - mini_h) * h_t;
        let shell_r = (mini_r * (1.0 - h_t)).min(shell_h * 0.5);
        let shell_top = mini_top + (full_top - mini_top) * h_t;
        let shell_left = mini_left + (full_left - mini_left) * w_t;

        if is_mini_mode && self.mini_hovered && !is_dragging_mini {
            let hover_bounds = gpui::Bounds::new(
                point(px(shell_left - 2.0), px(shell_top - 2.0)),
                size(px(shell_w + 4.0), px(shell_h + 4.0)),
            );
            self.last_mini_hover_bounds = Some(hover_bounds);
            if crate::ui::app::is_cursor_inside_rect(window, hover_bounds) == Some(false) {
                self.mini_hovered = false;
                window.request_animation_frame();
            } else if !self.mini_hover_watchdog_active {
                self.mini_hover_watchdog_active = true;
                cx.spawn(async move |this, cx| loop {
                    cx.background_executor()
                        .timer(Duration::from_millis(60))
                        .await;
                    let keep_watching = this
                        .update(cx, |view, cx| {
                            let m = view.model.read(cx);
                            if !view.mini_hovered || !m.is_mini_mode || m.mini_drag_anchor.is_some()
                            {
                                view.mini_hover_watchdog_active = false;
                                return false;
                            }
                            let Some(hb) = view.last_mini_hover_bounds else {
                                return true;
                            };
                            let Some(win_handle) = m.workspace_window else {
                                return true;
                            };
                            let exited = win_handle
                                .update(cx, |_, win, _| {
                                    crate::ui::app::is_cursor_inside_rect(win, hb) == Some(false)
                                })
                                .unwrap_or(false);
                            if exited {
                                view.mini_hovered = false;
                                view.mini_hover_watchdog_active = false;
                                cx.notify();
                                false
                            } else {
                                // Cursor is still inside Mini Island — do NOT call cx.notify()
                                // so settled hover consumes 0% GPU/CPU redraws!
                                true
                            }
                        })
                        .unwrap_or(false);
                    if !keep_watching {
                        break;
                    }
                })
                .detach();
            }
        }

        if is_mini_mode && is_dragging_mini {
            if self.last_input_region.is_some() {
                self.last_input_region = None;
                crate::ui::app::set_window_input_region(window, None);
            }
        } else {
            let (rx, ry, rw, rh) = if is_mini_mode && morph_t <= 0.02 {
                self.mini_window_shrunk = true;
                (
                    (shell_left - 8.0).max(0.0),
                    (shell_top - 8.0).max(0.0),
                    shell_w + 16.0,
                    shell_h + 16.0,
                )
            } else {
                self.mini_window_shrunk = false;
                (shell_left.max(0.0), shell_top.max(0.0), shell_w, shell_h)
            };
            let rect_key = (
                rx.round() as i32,
                ry.round() as i32,
                rw.round() as i32,
                rh.round() as i32,
            );
            if self.last_input_region != Some(rect_key) {
                self.last_input_region = Some(rect_key);
                crate::ui::app::set_window_input_region(
                    window,
                    Some(gpui::Bounds::new(
                        point(px(rx), px(ry)),
                        size(px(rw), px(rh)),
                    )),
                );
            }
        }

        // Overlapping cross-fade so neither content nor card is ever empty
        let full_content_alpha = ((morph_t - 0.65) / 0.35).clamp(0.0, 1.0);
        let mini_content_alpha = ((0.80 - morph_t) / 0.40).clamp(0.0, 1.0);
        let m_keys = self.model.clone();
        let m_mini = self.model.clone();
        let m_mode = self.model.clone();
        let tabs_meta = [
            ("Timer", DesktopTab::Timer),
            ("Tasks", DesktopTab::Tasks),
            ("Reports", DesktopTab::Reports),
            ("Settings", DesktopTab::Settings),
        ];

        let mode_idx = match timer_mode {
            TimerMode::Work => 0,
            TimerMode::ShortBreak => 1,
            TimerMode::LongBreak => 2,
        };

        let top_dock = h_flex()
            .w_full()
            .px(px(pad_x))
            .pt(px(20.))
            .items_center()
            .justify_between()
            .child(if strict_running {
                h_flex()
                    .h(px(36.))
                    .px(px(14.))
                    .gap(px(8.))
                    .rounded(px(8.))
                    .bg(palette.bg_card)
                    .border_1()
                    .border_color(palette.border)
                    .items_center()
                    .child(div().w(px(8.)).h(px(8.)).rounded_full().bg(palette.orange))
                    .child(
                        div()
                            .text_size(px(12.))
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(palette.fg_primary)
                            .child("Strict mode active"),
                    )
                    .into_any_element()
            } else {
                let cur_idx = tab_index(cur_tab);
                let dock_pos = spring(
                    "dock-tab-x",
                    cur_idx as f32,
                    Spring::new(Duration::from_millis(190)).with_damping(0.82),
                    window,
                    cx,
                );
                if (dock_pos - cur_idx as f32).abs() > 0.005 {
                    window.request_animation_frame();
                }
                let frac = (dock_pos - dock_pos.round()).abs() * 2.0;
                let squeeze_y = 8.5 * frac;
                let stretch_x = 6.0 * frac;
                let pill_w = 74.0 + stretch_x;
                let pill_h = 28.0 - squeeze_y;
                let pill_left = (49.0 + dock_pos * 102.0) - pill_w * 0.5;
                let pill_top = 7.0 + squeeze_y * 0.5;
                let shell_fill = if palette.is_dark {
                    rgba_u8(26, 26, 26, 255)
                } else {
                    rgba_u8(20, 20, 20, 255)
                };
                let shell_stroke = if palette.is_dark {
                    rgba_u8(50, 50, 50, 255)
                } else {
                    rgba_u8(40, 40, 40, 255)
                };
                let active_pill_bg = if palette.is_dark {
                    rgba_u8(214, 122, 46, 255)
                } else {
                    rgba_u8(200, 109, 30, 255)
                };
                let centers = [49.0_f32, 151.0, 253.0, 355.0];

                div()
                    .relative()
                    .w(px(404.))
                    .h(px(42.))
                    .child({
                        let (fill_svg, stroke_svg) = metaball_shell_svgs();
                        canvas(
                            |_, _, _| {},
                            move |bounds, _, window, cx| {
                                let _ = window.paint_svg(
                                    bounds,
                                    SharedString::new_static("metaball-shell-fill"),
                                    Some(fill_svg),
                                    gpui::TransformationMatrix::unit(),
                                    shell_fill,
                                    cx,
                                );
                                let _ = window.paint_svg(
                                    bounds,
                                    SharedString::new_static("metaball-shell-stroke"),
                                    Some(stroke_svg),
                                    gpui::TransformationMatrix::unit(),
                                    shell_stroke,
                                    cx,
                                );
                            },
                        )
                        .absolute()
                        .left(px(-1.0))
                        .top(px(0.0))
                        .w(px(406.0))
                        .h(px(42.0))
                    })
                    .child(
                        // Gliding liquid metaball inner capsule
                        div()
                            .absolute()
                            .left(px(pill_left))
                            .top(px(pill_top))
                            .w(px(pill_w))
                            .h(px(pill_h))
                            .rounded(px(pill_h * 0.5))
                            .bg(active_pill_bg)
                            .shadow(vec![
                                BoxShadow {
                                    color: rgba_u8(142, 72, 14, 255), // #8E480E
                                    offset: point(px(0.), px(2.)),
                                    blur_radius: px(0.),
                                    spread_radius: px(0.),
                                    inset: false,
                                },
                                BoxShadow {
                                    color: rgba_u8(255, 255, 255, 64),
                                    offset: point(px(0.), px(1.)),
                                    blur_radius: px(0.),
                                    spread_radius: px(0.),
                                    inset: true,
                                },
                            ]),
                    )
                    .children(tabs_meta.into_iter().enumerate().map(|(idx, (lbl, tb))| {
                        let m_t = self.model.clone();
                        let hov_state = window.use_keyed_state(
                            gpui::ElementId::named_usize("dock-tab-hov-st", idx),
                            cx,
                            |_, _| false,
                        );
                        let is_hov = *hov_state.read(cx);
                        let hov_target = if is_hov { 1.0_f32 } else { 0.0_f32 };
                        let hov_t = spring(
                            gpui::ElementId::named_usize("dock-tab-hov", idx),
                            hov_target,
                            Spring::new(Duration::from_millis(180)).with_damping(0.88),
                            window,
                            cx,
                        )
                        .clamp(0.0, 1.0);
                        if (hov_t - hov_target).abs() > 0.005 {
                            window.request_animation_frame();
                        }
                        let sel_prox = (1.0_f32 - (dock_pos - idx as f32).abs()).clamp(0.0, 1.0);
                        let inactive_fg = rgba_u8(178, 178, 178, 255);
                        let hovered_fg = rgba_u8(250, 250, 250, 255);
                        let active_fg = rgba_u8(255, 255, 255, 255);
                        let unselected_fg = mix_rgb(inactive_fg, hovered_fg, hov_t);
                        let fg = mix_rgb(unselected_fg, active_fg, sel_prox);
                        let hov_bg =
                            rgba_u8(255, 255, 255, (20.0 * hov_t * (1.0 - sel_prox)) as u8);

                        div()
                            .id(gpui::ElementId::named_usize("dock-tab", idx))
                            .absolute()
                            .left(px(centers[idx] - 44.0))
                            .top(px(1.))
                            .w(px(88.))
                            .h(px(40.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .active(|s| s.opacity(0.78))
                            .on_hover(move |hov, _, cx| {
                                hov_state.update(cx, |v, cx| {
                                    if *v != *hov {
                                        *v = *hov;
                                        cx.notify();
                                    }
                                });
                            })
                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                cx.stop_propagation();
                                m_t.update(cx, |m, cx| m.set_tab(tb, cx));
                            })
                            .child(
                                div()
                                    .w(px(74.))
                                    .h(px(28.))
                                    .rounded(px(14.))
                                    .bg(hov_bg)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(13.))
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(fg)
                                    .child(lbl),
                            )
                    }))
                    .into_any_element()
            })
            .child(
                h_flex()
                    .items_center()
                    .gap(px(12.))
                    .when(cur_tab == DesktopTab::Timer, |row| {
                        row.child(segmented_pills(
                            "timer-mode-pills",
                            &["Focus", "Short", "Long"],
                            mode_idx,
                            if compact_w { 64.0 } else { 66.0 },
                            36.0,
                            palette,
                            window,
                            cx,
                            move |idx, _, cx| {
                                let next_mode = match idx {
                                    0 => TimerMode::Work,
                                    1 => TimerMode::ShortBreak,
                                    _ => TimerMode::LongBreak,
                                };
                                m_mode.update(cx, |m, cx| m.switch_mode(next_mode, cx));
                            },
                        ))
                    })
                    .child({
                        let mini_lip = if palette.is_dark {
                            rgba_u8(14, 14, 14, 255)
                        } else {
                            rgba_u8(207, 207, 207, 255)
                        };
                        h_flex()
                            .id("dock-mini-btn")
                            .relative()
                            .h(px(36.))
                            .px(px(13.))
                            .gap(px(6.))
                            .rounded(px(10.))
                            .bg(palette.bg_card)
                            .border_1()
                            .border_color(palette.border)
                            .shadow(vec![
                                gpui::BoxShadow {
                                    color: mini_lip,
                                    offset: gpui::point(px(0.), px(1.5)),
                                    blur_radius: px(0.5),
                                    spread_radius: px(0.),
                                    inset: false,
                                },
                                gpui::BoxShadow {
                                    color: rgba_u8(0, 0, 0, if palette.is_dark { 72 } else { 14 }),
                                    offset: gpui::point(px(0.), px(2.)),
                                    blur_radius: px(4.),
                                    spread_radius: px(0.),
                                    inset: false,
                                },
                            ])
                            .items_center()
                            .cursor_pointer()
                            .hover(|s| s.bg(palette.bg_muted))
                            .active(move |s| {
                                s.top(px(1.)).shadow(vec![gpui::BoxShadow {
                                    color: mini_lip,
                                    offset: gpui::point(px(0.), px(0.5)),
                                    blur_radius: px(0.5),
                                    spread_radius: px(0.),
                                    inset: false,
                                }])
                            })
                            .on_click(move |_, _, cx| {
                                m_mini.update(cx, |m, cx| m.toggle_mini_mode(true, cx));
                            })
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(palette.fg_primary)
                                    .child("Mini"),
                            )
                            .child(external_arrow_icon(palette.fg_secondary))
                    }),
            );

        let render_tab_pane = |tab: DesktopTab, window: &mut Window, cx: &mut Context<Self>| {
            let body = match tab {
                DesktopTab::Timer => render_timer_tab(
                    self.model.clone(),
                    self.combobox_search.as_ref().unwrap(),
                    palette,
                    window,
                    cx,
                )
                .into_any_element(),
                DesktopTab::Tasks => render_tasks_tab(
                    self.model.clone(),
                    self.tasks_inputs.as_ref().unwrap(),
                    palette,
                    window,
                    cx,
                )
                .into_any_element(),
                DesktopTab::Reports => {
                    render_reports_tab(self.model.clone(), palette, window, cx).into_any_element()
                }
                DesktopTab::Settings => render_settings_tab(
                    self.model.clone(),
                    self.settings_inputs.as_ref().unwrap(),
                    palette,
                    window,
                    cx,
                )
                .into_any_element(),
            };
            div()
                .size_full()
                .flex()
                .flex_col()
                .overflow_hidden()
                .when(tab != DesktopTab::Timer, |d| {
                    d.px(px(pad_x)).pt(px(16.)).pb(px(20.))
                })
                .child(body)
        };

        let cur_tab_pane = render_tab_pane(self.display_tab, window, cx);
        let view_weak = cx.entity().downgrade();
        let mut root = v_flex()
            .id("workspace-root")
            .track_focus(&self.focus_handle)
            .size_full()
            .items_start()
            .font_family("Inter")
            .bg(hsla(0., 0., 0., 0.))
            .when(is_mini_mode, |r| {
                r.on_mouse_move(cx.listener(move |this, ev: &MouseMoveEvent, _, cx| {
                    let lx = f32::from(ev.position.x);
                    let ly = f32::from(ev.position.y);
                    if ev.pressed_button == Some(MouseButton::Left) {
                        let anchor = this.model.read(cx).mini_drag_anchor;
                        if let Some((sx, sy, scx, sty)) = anchor {
                            this.mini_hovered = true;
                            let new_cx = (scx + (lx - sx)).clamp(8.0, (virtual_w - 8.0).max(8.0));
                            let new_ty = (sty + (ly - sy)).clamp(8.0, (virtual_h - 8.0).max(8.0));
                            if let Some(mon) = crate::ui::app::monitor_containing_point(
                                &this.monitors,
                                new_cx,
                                new_ty,
                            ) {
                                this.active_monitor = Some(mon);
                                let mw: f32 = mon.size.width.into();
                                let mh: f32 = mon.size.height.into();
                                this.last_recorded_ws_size = (mw, mh);
                                this.model.update(cx, |m, cx| {
                                    m.last_workspace_size = mon.size;
                                    m.mini_pos = Some((new_cx, new_ty));
                                    cx.notify();
                                });
                                return;
                            }
                            this.model.update(cx, |m, cx| {
                                m.mini_pos = Some((new_cx, new_ty));
                                cx.notify();
                            });
                            return;
                        }
                    } else if this.model.read(cx).mini_drag_anchor.is_some() {
                        this.model.update(cx, |m, cx| {
                            m.mini_drag_anchor = None;
                            cx.notify();
                        });
                    }
                    if this.mini_hovered
                        && ev.pressed_button.is_none()
                        && (lx < shell_left - 2.0
                            || lx > shell_left + shell_w + 2.0
                            || ly < shell_top - 2.0
                            || ly > shell_top + shell_h + 2.0)
                    {
                        this.mini_hovered = false;
                        cx.notify();
                    }
                }))
                .on_mouse_up(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseUpEvent, _, cx| {
                        if this.model.read(cx).mini_drag_anchor.is_some() {
                            this.model.update(cx, |m, cx| {
                                m.mini_drag_anchor = None;
                                cx.notify();
                            });
                        }
                    }),
                )
                .child(
                    canvas(
                        |_, _, _| {},
                        move |_, _, window, _| {
                            let view = view_weak.clone();
                            window.on_mouse_event(move |ev: &MouseExitEvent, phase, window, cx| {
                                if phase == DispatchPhase::Bubble && ev.pressed_button.is_none() {
                                    let _ = view.update(cx, |this, cx| {
                                        if this.model.read(cx).mini_drag_anchor.is_some() {
                                            return;
                                        }
                                        if this.mini_hovered {
                                            this.mini_hovered = false;
                                            cx.notify();
                                            window.refresh();
                                        }
                                    });
                                }
                            });
                        },
                    )
                    .w(px(0.))
                    .h(px(0.)),
                )
            })
            .on_key_down(move |ev: &KeyDownEvent, _, cx| {
                let key = ev.keystroke.key.as_str();
                let ctrl = ev.keystroke.modifiers.control;
                let alt = ev.keystroke.modifiers.alt;
                if (ctrl && key == "m") || (alt && key == "f") {
                    m_keys.update(cx, |m, cx| m.toggle_mini_mode(!m.is_mini_mode, cx));
                    return;
                }
                match key {
                    "escape" => {
                        m_keys.update(cx, |m, cx| {
                            if m.is_mini_mode {
                                m.toggle_mini_mode(false, cx);
                            } else if m.active_modal.is_some() {
                                m.active_modal = None;
                                cx.notify();
                            } else if m.timer_task_menu_open {
                                m.timer_task_menu_open = false;
                                cx.notify();
                            }
                        });
                    }
                    "1" => m_keys.update(cx, |m, cx| m.set_tab(DesktopTab::Timer, cx)),
                    "2" => m_keys.update(cx, |m, cx| m.set_tab(DesktopTab::Tasks, cx)),
                    "3" => m_keys.update(cx, |m, cx| m.set_tab(DesktopTab::Reports, cx)),
                    "4" => m_keys.update(cx, |m, cx| m.set_tab(DesktopTab::Settings, cx)),
                    "[" | "left" | "{" => m_keys.update(cx, |m, cx| {
                        if m.current_tab == DesktopTab::Reports {
                            if key == "{"
                                || (ev.keystroke.modifiers.shift && (key == "[" || key == "left"))
                            {
                                let prev = match m.report_period {
                                    crate::ui::state::ReportPeriod::Daily => {
                                        crate::ui::state::ReportPeriod::All
                                    }
                                    crate::ui::state::ReportPeriod::Weekly => {
                                        crate::ui::state::ReportPeriod::Daily
                                    }
                                    crate::ui::state::ReportPeriod::Monthly => {
                                        crate::ui::state::ReportPeriod::Weekly
                                    }
                                    crate::ui::state::ReportPeriod::All => {
                                        crate::ui::state::ReportPeriod::Monthly
                                    }
                                };
                                m.switch_report_period(prev, cx);
                            } else {
                                m.step_report_offset(-1, cx);
                            }
                        }
                    }),
                    "]" | "right" | "}" => m_keys.update(cx, |m, cx| {
                        if m.current_tab == DesktopTab::Reports {
                            if key == "}"
                                || (ev.keystroke.modifiers.shift && (key == "]" || key == "right"))
                            {
                                let next = match m.report_period {
                                    crate::ui::state::ReportPeriod::Daily => {
                                        crate::ui::state::ReportPeriod::Weekly
                                    }
                                    crate::ui::state::ReportPeriod::Weekly => {
                                        crate::ui::state::ReportPeriod::Monthly
                                    }
                                    crate::ui::state::ReportPeriod::Monthly => {
                                        crate::ui::state::ReportPeriod::All
                                    }
                                    crate::ui::state::ReportPeriod::All => {
                                        crate::ui::state::ReportPeriod::Daily
                                    }
                                };
                                m.switch_report_period(next, cx);
                            } else {
                                m.step_report_offset(1, cx);
                            }
                        }
                    }),
                    _ => {}
                }
            })
            .child({
                let shell_alpha = 1.0 - 0.24 * eff_idle * (1.0 - morph_t);
                div()
                    .id("ws-morph-shell")
                    .relative()
                    .w(px(shell_w))
                    .h(px(shell_h))
                    .ml(px(shell_left))
                    .mt(px(shell_top))
                    .rounded(px(shell_r))
                    .overflow_hidden()
                    .when(shell_alpha < 0.999, |d| d.opacity(shell_alpha))
                    .flex()
                    .justify_center()
                    .bg({
                        let bg_t = ((morph_t - 0.15) / 0.65).clamp(0.0, 1.0);
                        let a = palette.glass_thick;
                        let b = palette.bg_background;
                        hsla(
                            a.h + (b.h - a.h) * bg_t,
                            a.s + (b.s - a.s) * bg_t,
                            a.l + (b.l - a.l) * bg_t,
                            a.a + (b.a - a.a) * bg_t,
                        )
                    })
                    .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                        if this.mini_hovered != *hovered {
                            this.mini_hovered = *hovered;
                            cx.notify();
                        }
                    }))
                    .when(morph_t < 0.99, |s| {
                        let base_alpha = if palette.is_dark { 115.0 } else { 32.0 };
                        let shadow_alpha = (base_alpha * (1.0 - 0.35 * eff_idle)).round() as u8;
                        let shadow_blur = (18.0 + expand_t * 6.0 - 5.0 * eff_idle).max(8.0);
                        s.border_1()
                            .border_color(palette.glass_rim)
                            .shadow(vec![BoxShadow {
                                color: rgba_u8(0, 0, 0, shadow_alpha),
                                offset: point(px(0.), px(6.0 - 2.0 * eff_idle)),
                                blur_radius: px(shadow_blur),
                                spread_radius: px(0.),
                                inset: false,
                            }])
                    })
                    .when(morph_t >= 0.60, |shell| {
                        shell.child(
                            v_flex()
                                .id("ws-full-content")
                                .w(px(full_w))
                                .h(px(full_h))
                                .flex_shrink_0()
                                .when(full_content_alpha < 0.999, |d| {
                                    d.opacity(full_content_alpha)
                                })
                                .child(top_dock)
                                .child({
                                    let stage = div()
                                        .id("ws-tab-stage")
                                        .relative()
                                        .w_full()
                                        .flex_1()
                                        .overflow_hidden();

                                    if chop_active {
                                        stage.child(
                                            div()
                                                .absolute()
                                                .top_0()
                                                .bottom_0()
                                                .left(px(tab_dx_px))
                                                .w(px(full_w))
                                                .when(tab_opacity < 0.999, |d| {
                                                    d.opacity(tab_opacity)
                                                })
                                                .child(cur_tab_pane),
                                        )
                                    } else {
                                        stage.child(cur_tab_pane)
                                    }
                                }),
                        )
                    })
                    .when(morph_t <= 0.82, |shell| {
                        shell.child(
                            div()
                                .absolute()
                                .inset_0()
                                .when(mini_content_alpha < 0.999, |d| {
                                    d.opacity(mini_content_alpha)
                                })
                                .child(render_mini_island_content(MiniIslandProps {
                                    model: self.model.clone(),
                                    palette: &palette,
                                    accent: mini_accent,
                                    is_mini_mode,
                                    is_running,
                                    prog,
                                    display_label,
                                    time_text: mini_time_text,
                                    expand_t,
                                    idle_t,
                                    content_alpha: 1.0,
                                    center_x,
                                    top_y,
                                })),
                        )
                    })
            });

        // Toast overlay (10px radius obsidian bar, 6px Undo/Review button, animated In/Out)
        if let Some(toast) = active_toast {
            let elapsed = toast.created_at.elapsed().as_secs_f32();
            if elapsed < toast.duration_secs {
                let enter_raw = (elapsed / 0.18).clamp(0.0, 1.0);
                let enter_t = 1.0 - (1.0 - enter_raw).powi(3);
                let exit_raw = ((toast.duration_secs - elapsed) / 0.18).clamp(0.0, 1.0);
                let exit_t = 1.0 - (1.0 - exit_raw).powi(2);
                let toast_t = enter_t.min(exit_t);
                if elapsed < 0.25 || elapsed > (toast.duration_secs - 0.28).max(0.0) {
                    window.request_animation_frame();
                }
                let m_undo = self.model.clone();
                let undo_opt = toast.undo.clone();
                let accent_dot = match toast.kind {
                    ToastKind::Success => rgba_u8(76, 169, 118, 255),
                    ToastKind::Info => rgba_u8(242, 242, 242, 255),
                    ToastKind::Warning => rgba_u8(232, 146, 66, 255),
                };
                root = root.child(
                    div()
                        .absolute()
                        .left(px(full_left))
                        .top(px(full_top + full_h - 56.0 + 12.0 * (1.0 - toast_t)))
                        .w(px(full_w))
                        .when(toast_t < 0.999, |d| d.opacity(toast_t))
                        .flex()
                        .justify_center()
                        .child(
                            div()
                                .h(px(40.))
                                .px(px(14.))
                                .rounded(px(10.))
                                .bg(rgba_u8(20, 20, 20, 255))
                                .border_1()
                                .border_color(rgba_u8(43, 43, 43, 255))
                                .flex()
                                .items_center()
                                .gap(px(10.))
                                .child(div().w(px(8.)).h(px(8.)).rounded_full().bg(accent_dot))
                                .child(
                                    div()
                                        .text_size(px(13.))
                                        .text_color(rgba_u8(242, 242, 242, 255))
                                        .child(toast.message),
                                )
                                .when_some(undo_opt, |row, act| {
                                    let lbl = match act {
                                        UndoAction::RestoreTask(_) => "Undo",
                                        UndoAction::ReviewSync => "Review",
                                    };
                                    row.child(
                                        div()
                                            .id("toast-undo-btn")
                                            .h(px(28.))
                                            .px(px(12.))
                                            .rounded(px(6.))
                                            .bg(rgba_u8(36, 36, 36, 255))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .cursor_pointer()
                                            .text_size(px(12.))
                                            .font_weight(gpui::FontWeight::MEDIUM)
                                            .text_color(rgba_u8(242, 242, 242, 255))
                                            .hover(|s| s.bg(rgba_u8(50, 50, 50, 255)))
                                            .active(|s| s.opacity(0.80))
                                            .on_click(move |_, _, cx| {
                                                m_undo.update(cx, |m, cx| {
                                                    m.active_toast = None;
                                                    match &act {
                                                        UndoAction::RestoreTask(tid) => {
                                                            m.toggle_task_completed(tid, false, cx);
                                                        }
                                                        UndoAction::ReviewSync => {
                                                            m.active_modal =
                                                                Some(ActiveModal::SyncReview);
                                                            cx.notify();
                                                        }
                                                    }
                                                });
                                            })
                                            .child(lbl),
                                    )
                                }),
                        ),
                );
            } else {
                self.model.update(cx, |m, _| m.active_toast = None);
            }
        }

        // Confirmation / SyncReview modal (animated In/Out via static spring)
        if let Some(ref m) = active_modal {
            self.last_modal_cache = Some(m.clone());
        }
        let modal_target = if active_modal.is_some() {
            1.0_f32
        } else {
            0.0_f32
        };
        let modal_t = spring(
            "ws-modal-open",
            modal_target,
            Spring::new(Duration::from_millis(185)).with_damping(0.86),
            window,
            cx,
        )
        .clamp(0.0, 1.0);
        if (modal_t - modal_target).abs() > 0.005 {
            window.request_animation_frame();
        }
        if active_modal.is_none() && modal_t <= 0.01 {
            self.last_modal_cache = None;
        }
        if let Some(modal) = active_modal.or_else(|| {
            if modal_t > 0.01 {
                self.last_modal_cache.clone()
            } else {
                None
            }
        }) {
            let m_cancel = self.model.clone();
            let m_confirm = self.model.clone();
            let modal_card = match modal {
                ActiveModal::Confirmation {
                    title,
                    message,
                    confirm_label,
                    destructive,
                    action,
                } => liquid_glass_card(palette, 18.0)
                    .w(px(380.))
                    .p(px(22.))
                    .flex()
                    .flex_col()
                    .gap(px(14.))
                    .child(
                        div()
                            .text_size(px(17.))
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(palette.fg_primary)
                            .child(title),
                    )
                    .child(
                        div()
                            .text_size(px(13.5))
                            .text_color(palette.fg_secondary)
                            .child(message),
                    )
                    .child(
                        h_flex()
                            .w_full()
                            .justify_end()
                            .gap(px(10.))
                            .child(pill_button(
                                "modal-cancel-btn",
                                "Cancel",
                                ButtonVariant::Secondary,
                                ButtonSize::Default,
                                palette,
                                move |_, _, cx| {
                                    m_cancel.update(cx, |m, cx| {
                                        m.active_modal = None;
                                        cx.notify();
                                    });
                                },
                            ))
                            .child(pill_button(
                                "modal-confirm-btn",
                                confirm_label,
                                if destructive {
                                    ButtonVariant::DangerFilled
                                } else {
                                    ButtonVariant::Primary
                                },
                                ButtonSize::Default,
                                palette,
                                move |_, _, cx| {
                                    m_confirm.update(cx, |m, cx| {
                                        m.active_modal = None;
                                        match &action {
                                            ConfirmAction::DeleteTask(tid) => {
                                                m.execute_delete_task(tid, cx);
                                            }
                                            ConfirmAction::DeleteProject(pid) => {
                                                m.execute_delete_project(pid, cx);
                                            }
                                            ConfirmAction::UnpairDevice => {
                                                m.unpair_device(cx);
                                            }
                                            ConfirmAction::ResetAllData => {
                                                m.execute_reset_all_data(cx);
                                            }
                                        }
                                    });
                                },
                            )),
                    ),
                ActiveModal::SyncReview => {
                    let m_cancel = self.model.clone();
                    let m_apply = self.model.clone();
                    let m_all_desk = self.model.clone();
                    let m_all_mob = self.model.clone();
                    let (snap, cur_choices) = {
                        let m = self.model.read(cx);
                        (
                            m.sync_server_state.pending_review_snapshot(),
                            m.sync_review_choices.clone(),
                        )
                    };
                    let diffs = snap.as_ref().map(|s| s.diffs.clone()).unwrap_or_default();
                    let count = diffs.len();
                    let mut diff_list = v_flex()
                        .id("sync-review-scroll")
                        .w_full()
                        .max_h(px(260.))
                        .overflow_y_scroll()
                        .pr(px(4.))
                        .gap(px(6.));
                    for (idx, d) in diffs.iter().enumerate() {
                        let picked = cur_choices
                            .get(&d.key)
                            .copied()
                            .unwrap_or(crate::data::models::SyncChoice::Desktop);
                        let is_desk = picked == crate::data::models::SyncChoice::Desktop;
                        let desk_target = if is_desk { 1.0_f32 } else { 0.0_f32 };
                        let desk_t = spring(
                            gpui::ElementId::named_usize("sync-pick-sp", idx),
                            desk_target,
                            Spring::new(Duration::from_millis(180)).with_damping(0.88),
                            window,
                            cx,
                        )
                        .clamp(0.0, 1.0);
                        if (desk_t - desk_target).abs() > 0.005 {
                            window.request_animation_frame();
                        }
                        let mob_t = 1.0 - desk_t;
                        let desk_bg = mix_rgb(palette.bg_card, palette.primary, desk_t);
                        let desk_border = mix_rgb(palette.border, palette.primary, desk_t);
                        let desk_fg = mix_rgb(palette.fg_secondary, palette.primary_fg, desk_t);
                        let mob_bg = mix_rgb(palette.bg_card, palette.primary, mob_t);
                        let mob_border = mix_rgb(palette.border, palette.primary, mob_t);
                        let mob_fg = mix_rgb(palette.fg_secondary, palette.primary_fg, mob_t);
                        let key_d = d.key.clone();
                        let key_m = d.key.clone();
                        let m_d = self.model.clone();
                        let m_m = self.model.clone();
                        let summary_str =
                            format!("Desktop: {} · Mobile: {}", d.desktop.label, d.android.label);
                        diff_list = diff_list.child(
                            h_flex()
                                .id(gpui::ElementId::named_usize("sync-diff-row", idx))
                                .w_full()
                                .flex_shrink_0()
                                .px(px(10.))
                                .py(px(8.))
                                .rounded(px(8.))
                                .bg(palette.bg_background)
                                .border_1()
                                .border_color(palette.border)
                                .items_center()
                                .justify_between()
                                .gap(px(10.))
                                .child(
                                    v_flex()
                                        .flex_1()
                                        .min_w(px(0.))
                                        .gap(px(2.))
                                        .child(
                                            div()
                                                .truncate()
                                                .text_size(px(12.5))
                                                .font_weight(gpui::FontWeight::MEDIUM)
                                                .text_color(palette.fg_primary)
                                                .child(d.title.clone()),
                                        )
                                        .child(
                                            div()
                                                .truncate()
                                                .text_size(px(11.))
                                                .text_color(palette.fg_muted)
                                                .child(summary_str),
                                        ),
                                )
                                .child(
                                    h_flex()
                                        .flex_shrink_0()
                                        .gap(px(4.))
                                        .child(
                                            div()
                                                .id(gpui::ElementId::named_usize(
                                                    "sync-pick-desk",
                                                    idx,
                                                ))
                                                .h(px(26.))
                                                .px(px(8.))
                                                .rounded(px(6.))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .cursor_pointer()
                                                .bg(desk_bg)
                                                .border_1()
                                                .border_color(desk_border)
                                                .text_size(px(11.))
                                                .font_weight(gpui::FontWeight::MEDIUM)
                                                .text_color(desk_fg)
                                                .hover(|s| {
                                                    if !is_desk {
                                                        s.bg(palette.bg_background)
                                                    } else {
                                                        s
                                                    }
                                                })
                                                .active(|s| s.opacity(0.80))
                                                .on_click(move |_, _, cx| {
                                                    m_d.update(cx, |m, cx| {
                                                        m.set_sync_review_choice(
                                                            key_d.clone(),
                                                            crate::data::models::SyncChoice::Desktop,
                                                            cx,
                                                        );
                                                    });
                                                })
                                                .child("Desktop"),
                                        )
                                        .child(
                                            div()
                                                .id(gpui::ElementId::named_usize(
                                                    "sync-pick-mob",
                                                    idx,
                                                ))
                                                .h(px(26.))
                                                .px(px(8.))
                                                .rounded(px(6.))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .cursor_pointer()
                                                .bg(mob_bg)
                                                .border_1()
                                                .border_color(mob_border)
                                                .text_size(px(11.))
                                                .font_weight(gpui::FontWeight::MEDIUM)
                                                .text_color(mob_fg)
                                                .hover(|s| {
                                                    if is_desk {
                                                        s.bg(palette.bg_background)
                                                    } else {
                                                        s
                                                    }
                                                })
                                                .active(|s| s.opacity(0.80))
                                                .on_click(move |_, _, cx| {
                                                    m_m.update(cx, |m, cx| {
                                                        m.set_sync_review_choice(
                                                            key_m.clone(),
                                                            crate::data::models::SyncChoice::Android,
                                                            cx,
                                                        );
                                                    });
                                                })
                                                .child("Mobile"),
                                        ),
                                ),
                        );
                    }
                    liquid_glass_card(palette, 18.0)
                        .w(px(520.))
                        .p(px(22.))
                        .flex()
                        .flex_col()
                        .gap(px(12.))
                        .child(
                            h_flex()
                                .flex_shrink_0()
                                .w_full()
                                .items_center()
                                .justify_between()
                                .gap(px(8.))
                                .child(
                                    div()
                                        .text_size(px(17.))
                                        .font_weight(gpui::FontWeight::BOLD)
                                        .text_color(palette.fg_primary)
                                        .child(format!("Initial Sync Review ({})", count)),
                                )
                                .when(!diffs.is_empty(), |row| {
                                    row.child(
                                        h_flex()
                                            .gap(px(6.))
                                            .child(pill_button(
                                                "sync-all-desk-btn",
                                                "All Desktop",
                                                ButtonVariant::Secondary,
                                                ButtonSize::Sm,
                                                palette,
                                                move |_, _, cx| {
                                                    m_all_desk.update(cx, |m, cx| {
                                                        m.set_all_sync_review_choices(
                                                            crate::data::models::SyncChoice::Desktop,
                                                            cx,
                                                        );
                                                    });
                                                },
                                            ))
                                            .child(pill_button(
                                                "sync-all-mob-btn",
                                                "All Mobile",
                                                ButtonVariant::Secondary,
                                                ButtonSize::Sm,
                                                palette,
                                                move |_, _, cx| {
                                                    m_all_mob.update(cx, |m, cx| {
                                                        m.set_all_sync_review_choices(
                                                            crate::data::models::SyncChoice::Android,
                                                            cx,
                                                        );
                                                    });
                                                },
                                            )),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .flex_shrink_0()
                                .text_size(px(12.5))
                                .text_color(palette.fg_secondary)
                                .child(
                                    "Choose which version to keep for first-time sync. Future changes will auto-sync.",
                                ),
                        )
                        .when(!diffs.is_empty(), |card| card.child(diff_list))
                        .child(
                            h_flex()
                                .flex_shrink_0()
                                .w_full()
                                .justify_end()
                                .gap(px(10.))
                                .child(pill_button(
                                    "sync-cancel-btn",
                                    "Cancel",
                                    ButtonVariant::Secondary,
                                    ButtonSize::Default,
                                    palette,
                                    move |_, _, cx| {
                                        m_cancel.update(cx, |m, cx| {
                                            m.active_modal = None;
                                            cx.notify();
                                        });
                                    },
                                ))
                                .when(!diffs.is_empty(), |row| {
                                    row.child(pill_button(
                                        "sync-apply-btn",
                                        "Apply Sync",
                                        ButtonVariant::Primary,
                                        ButtonSize::Default,
                                        palette,
                                        move |_, _, cx| {
                                            m_apply.update(cx, |m, cx| m.apply_sync_review(cx));
                                        },
                                    ))
                                }),
                        )
                }
            };

            root = root.child(
                div()
                    .occlude()
                    .absolute()
                    .left(px(full_left))
                    .top(px(full_top))
                    .w(px(full_w))
                    .h(px(full_h))
                    .bg(with_alpha(hsla(0., 0., 0., 1.), 0.35 * modal_t))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .relative()
                            .top(px(10.0 * (1.0 - modal_t)))
                            .when(modal_t < 0.999, |d| d.opacity(modal_t))
                            .child(modal_card),
                    ),
            );
        }

        if !self.glyphs_prewarmed {
            self.glyphs_prewarmed = true;
            let min_fsize = ((full_h - 240.0) * 0.44).clamp(132.0, 232.0);
            let sec_fsize = (min_fsize * 0.948).clamp(124.0, 220.0);
            root = root.child(
                div().w(px(0.)).h(px(0.)).overflow_hidden().child(
                    canvas(
                        |_, _, _| {},
                        move |_, _, window, _| {
                            let digits = SharedString::new_static("0123456789");
                            for sz in [min_fsize, sec_fsize, 232.0_f32] {
                                let mut f = gpui::font("Inter");
                                f.weight = gpui::FontWeight::BOLD;
                                let run = gpui::TextRun {
                                    len: digits.len(),
                                    font: f,
                                    ..Default::default()
                                };
                                let shaped = window.text_system().shape_line(
                                    digits.clone(),
                                    px(sz),
                                    &[run],
                                    None,
                                );
                                for font_run in &shaped.runs {
                                    for glyph in &font_run.glyphs {
                                        let _ = window.paint_glyph(
                                            point(px(0.), px(0.)),
                                            font_run.font_id,
                                            glyph.id,
                                            px(sz),
                                            hsla(0., 0., 0., 0.),
                                        );
                                    }
                                }
                            }

                            let ascii: SharedString = SharedString::from(
                                (32u8..=126).map(char::from).collect::<String>(),
                            );
                            let weights = [
                                gpui::FontWeight::NORMAL,
                                gpui::FontWeight::MEDIUM,
                                gpui::FontWeight::SEMIBOLD,
                                gpui::FontWeight::BOLD,
                            ];
                            for weight in weights {
                                for sz in [12.0_f32, 13.0, 14.0, 16.0, 22.0] {
                                    let mut f = gpui::font("Inter");
                                    f.weight = weight;
                                    let run = gpui::TextRun {
                                        len: ascii.len(),
                                        font: f,
                                        ..Default::default()
                                    };
                                    let shaped = window.text_system().shape_line(
                                        ascii.clone(),
                                        px(sz),
                                        &[run],
                                        None,
                                    );
                                    for font_run in &shaped.runs {
                                        for glyph in &font_run.glyphs {
                                            let _ = window.paint_glyph(
                                                point(px(0.), px(0.)),
                                                font_run.font_id,
                                                glyph.id,
                                                px(sz),
                                                hsla(0., 0., 0., 0.),
                                            );
                                        }
                                    }
                                }
                            }
                        },
                    )
                    .w(px(0.))
                    .h(px(0.)),
                ),
            );
        }

        if let Some((start, dt_opt)) = perf_sample {
            let render_ms = start.elapsed().as_secs_f32() * 1000.0;
            if let Some(dt_ms) = dt_opt {
                if dt_ms <= 55.0 || render_ms > 10.0 {
                    self.perf_frame_ms.push(dt_ms);
                    self.perf_render_ms.push(render_ms);
                }
            }
            if self.perf_frame_ms.len() >= 60 {
                let mut f_sorted = self.perf_frame_ms.clone();
                f_sorted.sort_by(|a, b| a.total_cmp(b));
                let mut r_sorted = self.perf_render_ms.clone();
                r_sorted.sort_by(|a, b| a.total_cmp(b));
                let n = f_sorted.len();
                let f_p50 = f_sorted[n / 2];
                let f_p95 = f_sorted[((n as f32 * 0.95) as usize).min(n - 1)];
                let f_p99 = f_sorted[((n as f32 * 0.99) as usize).min(n - 1)];
                let dropped = f_sorted.iter().filter(|&&ms| ms > 18.5).count();
                let rn = r_sorted.len().max(1);
                let r_p50 = r_sorted.get(rn / 2).copied().unwrap_or(0.0);
                let r_p95 = r_sorted
                    .get(((rn as f32 * 0.95) as usize).min(rn - 1))
                    .copied()
                    .unwrap_or(0.0);
                let r_max = r_sorted.last().copied().unwrap_or(0.0);
                eprintln!(
                    "[FOCUS_PERF] frames=60 | frame_ms P50={:.2} P95={:.2} P99={:.2} dropped(>18.5ms)={} | render_ms P50={:.2} P95={:.2} max={:.2}",
                    f_p50, f_p95, f_p99, dropped, r_p50, r_p95, r_max
                );
                self.perf_frame_ms.clear();
                self.perf_render_ms.clear();
            }
        }

        root
    }
}
