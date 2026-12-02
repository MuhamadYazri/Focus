use std::time::Duration;

use chrono::Local;
use gpui::{
    div, point, prelude::FluentBuilder as _, px, App, BoxShadow, Entity, InteractiveElement,
    IntoElement, ParentElement, SharedString, StatefulInteractiveElement, Styled, Window,
};
use gpui_base::{h_flex, input::InputState, spring, v_flex, Input, Spring};

use crate::service::timer::TimerMode;
use crate::ui::icons::{lucide_icon, LucideIcon};
use crate::ui::model::FocusModel;
use crate::ui::state::{classify_task_schedule, truncate_chars};
use crate::ui::theme::{parse_hex_color, with_alpha, FocusPalette};

const SOUNDSCAPE_CARDS: [(&str, &str); 4] = [
    ("none", "Silent"),
    ("forest", "Forest"),
    ("rain", "Rain"),
    ("waves", "Waves"),
];

fn format_hours_minutes(total_mins: i32) -> String {
    let mins = total_mins.max(0);
    let h = mins / 60;
    let m = mins % 60;
    if h == 0 {
        format!("{m}m")
    } else if m == 0 {
        format!("{h}h")
    } else {
        format!("{h}h {m}m")
    }
}

fn format_editorial_lines(title: Option<&str>, mode: TimerMode) -> Vec<String> {
    if let Some(raw) = title {
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            let words: Vec<&str> = trimmed.split_whitespace().collect();
            if words.len() <= 2 {
                return vec![truncate_chars(trimmed, 30)];
            }
            if words.len() == 3 {
                return vec![
                    truncate_chars(&format!("{} {}", words[0], words[1]), 28),
                    truncate_chars(words[2], 28),
                ];
            }
            let mid = words.len().div_ceil(2);
            return vec![
                truncate_chars(&words[..mid].join(" "), 28),
                truncate_chars(&words[mid..].join(" "), 28),
            ];
        }
    }
    match mode {
        TimerMode::Work => vec!["Focus".to_string(), "Session".to_string()],
        TimerMode::ShortBreak => vec!["Short".to_string(), "Break".to_string()],
        TimerMode::LongBreak => vec!["Long".to_string(), "Break".to_string()],
    }
}

pub fn render_timer_tab(
    model: Entity<FocusModel>,
    combobox_search: &Entity<InputState>,
    palette: FocusPalette,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let active_subtasks = model.update(cx, |m, _| m.get_or_parse_active_subtasks());
    let m = model.read(cx);
    let viewport = if m.last_workspace_size.width >= px(200.) {
        m.last_workspace_size
    } else {
        window.viewport_size()
    };
    let vw: f32 = viewport.width.into();
    let vh: f32 = viewport.height.into();
    let stacked = vw < 940.0;
    let rail_w = if vw >= 1240.0 { 400.0_f32 } else { 370.0_f32 };

    let mode = m.timer_state.mode;
    let is_running = m.timer_state.is_running;
    let time_left = m.timer_state.time_left;
    let total_mode_secs = m.current_mode_total_seconds().max(60);
    let strict_mode = m.cached_settings.strict_mode;
    let long_break_interval = m.cached_settings.long_break_interval.max(1);
    let daily_goal_hours = m.cached_settings.daily_goal_hours.max(0.5);
    let daily_goal_label = if (daily_goal_hours - daily_goal_hours.round()).abs() < 0.05 {
        format!("{}h", daily_goal_hours.round() as i32)
    } else {
        format!("{daily_goal_hours:.1}h")
    };
    let current_sound = if SOUNDSCAPE_CARDS
        .iter()
        .any(|(id, _)| *id == m.cached_settings.soundscape)
    {
        m.cached_settings.soundscape.clone()
    } else {
        "none".to_string()
    };
    let sound_vol = m.cached_settings.sound_volume.clamp(0.0, 1.0);
    let sound_vol_pct = (sound_vol * 100.0).round() as i32;
    let is_sound_active = current_sound != "none";
    let sound_label = SOUNDSCAPE_CARDS
        .iter()
        .find(|(id, _)| *id == current_sound)
        .map(|(_, label)| *label)
        .unwrap_or("Silent");

    let active_task = m.timer_state.active_task.clone();
    let active_task_id = active_task.as_ref().map(|t| t.id.clone());
    let active_project = active_task.as_ref().and_then(|t| {
        t.project_id.as_deref().and_then(|pid| {
            m.cached_projects
                .iter()
                .find(|p| p.id == pid && !p.is_deleted)
                .cloned()
        })
    });

    // Today's Daily Goal progress from completed sessions
    let now = Local::now();
    let today_naive = now.date_naive();
    let today_iso = now.format("%Y-%m-%d").to_string();
    let day_short = format!("{},", now.format("%a"));
    let date_short = now.format("%-d %b").to_string();

    let today_mins: i32 = m
        .cached_sessions
        .iter()
        .filter(|s| s.date_str == today_iso)
        .map(|s| s.duration)
        .sum();
    let daily_goal_mins = (daily_goal_hours * 60.0).round().max(30.0) as i32;
    let daily_goal_pct = ((today_mins as f32 / daily_goal_mins as f32) * 100.0)
        .round()
        .clamp(0.0, 100.0) as i32;

    // Cycle drum numbers
    let total_cycles = active_task
        .as_ref()
        .map(|t| t.estimated_pomos.max(1))
        .unwrap_or(long_break_interval);
    let current_cycle = active_task
        .as_ref()
        .map(|t| t.completed_pomos.max(0))
        .unwrap_or_else(|| ((m.timer_state.cycle_count as i32 - 1).rem_euclid(total_cycles)) + 1);
    let prev_cycle = if active_task.is_some() {
        if current_cycle > 0 {
            current_cycle - 1
        } else {
            total_cycles
        }
    } else if current_cycle > 1 {
        current_cycle - 1
    } else {
        total_cycles
    };
    let next_cycle = if active_task.is_some() {
        if current_cycle < total_cycles {
            current_cycle + 1
        } else {
            0
        }
    } else if current_cycle < total_cycles {
        current_cycle + 1
    } else {
        1
    };

    // Up Next queue: today's pending tasks first, then remaining incomplete tasks
    let mut in_today = Vec::new();
    let mut others = Vec::new();
    for t in m.cached_tasks.iter() {
        if t.is_deleted || t.completed {
            continue;
        }
        if active_task_id.as_deref() == Some(t.id.as_str()) {
            continue;
        }
        let (is_today, _) = classify_task_schedule(t, today_naive);
        if is_today {
            in_today.push(t.clone());
        } else {
            others.push(t.clone());
        }
    }
    let today_queue_count = in_today.len();
    let mut up_next = in_today;
    up_next.extend(others);
    up_next.truncate(3);

    let project_lookup: Vec<(String, String, String)> = m
        .cached_projects
        .iter()
        .filter(|p| !p.is_deleted)
        .map(|p| (p.id.clone(), p.name.clone(), p.color.clone()))
        .collect();

    let editorial_lines =
        format_editorial_lines(active_task.as_ref().map(|t| t.title.as_str()), mode);
    let duration_label = active_task
        .as_ref()
        .and_then(|t| t.duration_minutes)
        .map(|mins| format!("{mins}m focus"))
        .unwrap_or_else(|| format!("{}m focus", (total_mode_secs / 60).max(1)));

    let menu_open = m.timer_task_menu_open;
    let combobox_hovered_idx = m.combobox_hovered_idx;

    // Rolling digit wheel springs
    let total_secs = time_left as i32;
    let min_tens_target = (total_secs / 600) as f32;
    let min_ones_target = (total_secs / 60) as f32;
    let sec_tens_target = (total_secs / 10) as f32;
    let sec_ones_target = total_secs as f32;

    let min_tens_pos = spring(
        "timer-wheel-min-tens",
        min_tens_target,
        Spring::new(Duration::from_millis(240)).with_damping(0.84),
        window,
        cx,
    );
    let min_ones_pos = spring(
        "timer-wheel-min-ones",
        min_ones_target,
        Spring::new(Duration::from_millis(240)).with_damping(0.84),
        window,
        cx,
    );
    let sec_tens_pos = spring(
        "timer-wheel-sec-tens",
        sec_tens_target,
        Spring::new(Duration::from_millis(240)).with_damping(0.84),
        window,
        cx,
    );
    let sec_ones_pos = spring(
        "timer-wheel-sec-ones",
        sec_ones_target,
        Spring::new(Duration::from_millis(240)).with_damping(0.84),
        window,
        cx,
    );

    let min_tens_vel = min_tens_pos - min_tens_target;
    let min_ones_vel = min_ones_pos - min_ones_target;
    let sec_tens_vel = sec_tens_pos - sec_tens_target;
    let sec_ones_vel = sec_ones_pos - sec_ones_target;

    if min_tens_vel.abs() > 0.0015
        || min_ones_vel.abs() > 0.0015
        || sec_tens_vel.abs() > 0.0015
        || sec_ones_vel.abs() > 0.0015
    {
        window.request_animation_frame();
    }

    let drop_target = if menu_open { 1.0_f32 } else { 0.0_f32 };
    let drop_t = spring(
        "timer-combobox-open",
        drop_target,
        Spring::new(Duration::from_millis(185)).with_damping(0.88),
        window,
        cx,
    );
    if (drop_t - drop_target).abs() > 0.005 {
        window.request_animation_frame();
    }
    let show_popup = menu_open || drop_t > 0.01;

    // Scale clock digits cleanly to viewport height (matches Tauri clamp(92px, 13.5vh, 174px))
    let digit_fsize = (vh * 0.165).clamp(96.0, 172.0).round();
    let digit_col_w = (digit_fsize * 0.64).round();
    let min_tier_h = (digit_fsize * 0.72).round();
    let sec_tier_h = (digit_fsize * 1.02).round();

    let warm_key = (digit_fsize as u32, 0u32);
    let glyph_warm_state = window.use_keyed_state("timer-glyph-warm-key", cx, |_, _| (0u32, 0u32));
    let need_glyph_warm = *glyph_warm_state.read(cx) != warm_key;
    if need_glyph_warm {
        glyph_warm_state.update(cx, |k, _| *k = warm_key);
    }

    // ── LEFT HERO STAGE ────────────────────────────────────────────────────────
    let mut mode_bar = h_flex()
        .items_center()
        .gap(px(2.))
        .p(px(4.))
        .rounded_full()
        .bg(palette.bg_card)
        .border_1()
        .border_color(palette.border);

    for (m_val, label, eid) in [
        (TimerMode::Work, "Focus", "timer-mode-work"),
        (TimerMode::ShortBreak, "Short", "timer-mode-short"),
        (TimerMode::LongBreak, "Long", "timer-mode-long"),
    ] {
        let selected = mode == m_val;
        let m_click = model.clone();
        mode_bar = mode_bar.child(
            div()
                .id(eid)
                .min_w(px(68.))
                .h(px(30.))
                .px(px(14.))
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(13.))
                .font_weight(gpui::FontWeight::MEDIUM)
                .cursor_pointer()
                .when(selected, |d| {
                    d.bg(palette.primary).text_color(palette.primary_fg)
                })
                .when(!selected, |d| {
                    d.text_color(palette.fg_secondary)
                        .hover(|s| s.text_color(palette.fg_primary))
                })
                .on_click(move |_, _, cx| {
                    m_click.update(cx, |m, cx| m.switch_mode(m_val, cx));
                })
                .child(label),
        );
    }

    let m_strict = model.clone();
    let strict_btn = h_flex()
        .id("timer-strict-toggle")
        .h(px(36.))
        .px(px(14.))
        .gap(px(8.))
        .items_center()
        .rounded_full()
        .border_1()
        .cursor_pointer()
        .text_size(px(13.))
        .font_weight(gpui::FontWeight::MEDIUM)
        .when(strict_mode, |d| {
            d.bg(palette.primary)
                .border_color(palette.primary)
                .text_color(palette.primary_fg)
        })
        .when(!strict_mode, |d| {
            d.bg(palette.bg_card)
                .border_color(palette.border)
                .text_color(palette.fg_secondary)
                .hover(|s| s.text_color(palette.fg_primary))
        })
        .on_click(move |_, _, cx| {
            m_strict.update(cx, |m, cx| {
                let next = !m.cached_settings.strict_mode;
                m.apply_settings_change(false, true, move |s| s.strict_mode = next, cx);
            });
        })
        .child(lucide_icon(
            if strict_mode {
                LucideIcon::Lock
            } else {
                LucideIcon::LockOpen
            },
            14.0,
            if strict_mode {
                palette.primary_fg
            } else {
                palette.fg_secondary
            },
        ))
        .child(if strict_mode {
            "Strict: On"
        } else {
            "Strict: Off"
        });

    let top_strip = h_flex()
        .w_full()
        .items_center()
        .justify_between()
        .gap(px(12.))
        .child(mode_bar)
        .child(strict_btn);

    // Stacked Clash Display Filmstrip Clock (ones behind, tens in front with canvas-bg knockout stroke)
    let clock_min_color = if palette.is_dark {
        crate::ui::theme::rgba_u8(110, 110, 110, 255)
    } else {
        crate::ui::theme::rgba_u8(115, 115, 115, 255)
    };
    let clock_sec_color = palette.fg_primary;
    let ones_left = (digit_col_w * 0.76).round();
    let pair_w = ones_left + digit_col_w;

    let clock_stack = v_flex()
        .flex_shrink_0()
        .child(div().w_full().h(px(1.)).bg(palette.border))
        // Tier 1: Minutes (bottom ~28% cropped into hairline)
        .child(
            div()
                .relative()
                .h(px(min_tier_h))
                .pr(px(34.))
                .overflow_hidden()
                .flex()
                .items_start()
                .child(
                    div()
                        .relative()
                        .w(px(pair_w))
                        .h(px(digit_fsize))
                        .font_family("Clash Display")
                        // Ones behind
                        .child(
                            div()
                                .absolute()
                                .left(px(ones_left))
                                .top(px(0.))
                                .h_full()
                                .child(render_rolling_digit(
                                    min_ones_pos,
                                    min_ones_vel,
                                    10,
                                    digit_fsize,
                                    digit_col_w,
                                    clock_min_color,
                                    None,
                                    false,
                                    false,
                                    -(digit_fsize * 0.04),
                                )),
                        )
                        // Tens in front with knockout stroke carving into ones
                        .child(
                            div()
                                .absolute()
                                .left(px(0.))
                                .top(px(0.))
                                .h_full()
                                .child(render_rolling_digit(
                                    min_tens_pos,
                                    min_tens_vel,
                                    10,
                                    digit_fsize,
                                    digit_col_w,
                                    clock_min_color,
                                    Some(palette.bg_background),
                                    false,
                                    false,
                                    -(digit_fsize * 0.04),
                                )),
                        ),
                )
                .child(
                    div()
                        .absolute()
                        .top(px(10.))
                        .right(px(0.))
                        .text_size(px(12.))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(clock_min_color)
                        .child("min"),
                ),
        )
        .child(div().w_full().h(px(1.)).bg(palette.border))
        // Tier 2: Seconds (full height)
        .child(
            div()
                .relative()
                .h(px(sec_tier_h))
                .pr(px(34.))
                .overflow_hidden()
                .flex()
                .items_center()
                .child(
                    div()
                        .relative()
                        .w(px(pair_w))
                        .h(px(digit_fsize))
                        .font_family("Clash Display")
                        // Ones behind
                        .child(
                            div()
                                .absolute()
                                .left(px(ones_left))
                                .top(px(0.))
                                .h_full()
                                .child(render_rolling_digit(
                                    sec_ones_pos,
                                    sec_ones_vel,
                                    10,
                                    digit_fsize,
                                    digit_col_w,
                                    clock_sec_color,
                                    None,
                                    false,
                                    false,
                                    0.0,
                                )),
                        )
                        // Tens in front with knockout stroke carving into ones
                        .child(
                            div()
                                .absolute()
                                .left(px(0.))
                                .top(px(0.))
                                .h_full()
                                .child(render_rolling_digit(
                                    sec_tens_pos,
                                    sec_tens_vel,
                                    6,
                                    digit_fsize,
                                    digit_col_w,
                                    clock_sec_color,
                                    Some(palette.bg_background),
                                    false,
                                    false,
                                    0.0,
                                )),
                        ),
                )
                .child(
                    div()
                        .absolute()
                        .top(px(12.))
                        .right(px(0.))
                        .text_size(px(12.))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(clock_sec_color)
                        .child("sec"),
                ),
        )
        .child(div().w_full().h(px(1.)).bg(palette.border));

    // Date & Vertical Pomodoro Cycle Drum
    let cycle_drum = v_flex()
        .flex_1()
        .justify_between()
        .py(px(4.))
        .child(
            v_flex()
                .gap(px(2.))
                .child(
                    div()
                        .text_size(px(14.))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(palette.fg_secondary)
                        .child(day_short),
                )
                .child(
                    div()
                        .text_size(px(15.))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(palette.fg_primary)
                        .child(date_short),
                ),
        )
        .child(
            v_flex()
                .items_start()
                .gap(px(2.))
                .child(
                    div()
                        .text_size(px(24.))
                        .line_height(px(26.))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(with_alpha(palette.fg_primary, 0.18))
                        .child(format!("{:02}", prev_cycle)),
                )
                .child(
                    h_flex()
                        .items_end()
                        .gap(px(6.))
                        .child(
                            div()
                                .text_size(px(42.))
                                .line_height(px(44.))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(palette.fg_primary)
                                .child(format!("{:02}", current_cycle)),
                        )
                        .child(
                            div()
                                .pb(px(6.))
                                .text_size(px(13.))
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(palette.fg_secondary)
                                .child(format!("/{:02}", total_cycles)),
                        ),
                )
                .child(
                    div()
                        .text_size(px(24.))
                        .line_height(px(26.))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(with_alpha(palette.fg_primary, 0.18))
                        .child(format!("{:02}", next_cycle)),
                ),
        );

    let clock_row = h_flex()
        .w_full()
        .items_stretch()
        .gap(px(32.))
        .child(clock_stack)
        .child(cycle_drum);

    // Editorial Task Title Block
    let title_fsize = (vh * 0.042).clamp(28.0, 40.0).round();
    let mut title_block = v_flex().gap(px(4.));
    for line in editorial_lines {
        title_block = title_block.child(
            div()
                .text_size(px(title_fsize))
                .line_height(px(title_fsize * 1.12))
                .font_weight(gpui::FontWeight::NORMAL)
                .text_color(palette.fg_primary)
                .child(line),
        );
    }

    let mut meta_row = h_flex()
        .mt(px(4.))
        .items_center()
        .gap(px(8.))
        .text_size(px(13.))
        .font_weight(gpui::FontWeight::MEDIUM)
        .text_color(palette.fg_secondary);

    if let Some(ref proj) = active_project {
        meta_row = meta_row
            .child(
                h_flex()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        div()
                            .w(px(8.))
                            .h(px(8.))
                            .rounded_full()
                            .bg(parse_hex_color(&proj.color)),
                    )
                    .child(proj.name.clone()),
            )
            .child("·");
    }
    meta_row = meta_row.child(duration_label);
    if let Some(ref task) = active_task {
        meta_row = meta_row
            .child("·")
            .child(format!("{}/{} pomos", task.completed_pomos, task.estimated_pomos));
    }
    title_block = title_block.child(meta_row);

    // Left-Aligned Architectural Transport Dock
    let model_play = model.clone();
    let model_reset = model.clone();
    let model_skip = model.clone();

    let primary_label = if is_running {
        "Pause"
    } else if mode == TimerMode::Work {
        "Start Focus"
    } else {
        "Start Break"
    };

    let transport_dock = v_flex()
        .gap(px(10.))
        .child(
            h_flex()
                .items_center()
                .gap(px(10.))
                .child(
                    h_flex()
                        .id("timer-primary-play")
                        .h(px(48.))
                        .min_w(px(160.))
                        .px(px(24.))
                        .gap(px(10.))
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .bg(palette.primary)
                        .text_color(palette.primary_fg)
                        .text_size(px(14.))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .cursor_pointer()
                        .hover(|s| s.bg(palette.primary_hover))
                        .active(|s| s.opacity(0.86))
                        .on_click(move |_, _, cx| {
                            model_play.update(cx, |m, cx| m.toggle_timer(cx));
                        })
                        .child(lucide_icon(
                            if is_running {
                                LucideIcon::Pause
                            } else {
                                LucideIcon::Play
                            },
                            15.0,
                            palette.primary_fg,
                        ))
                        .child(primary_label),
                )
                .child(
                    div()
                        .id("timer-btn-restart")
                        .h(px(44.))
                        .px(px(20.))
                        .rounded_full()
                        .border_1()
                        .border_color(palette.border)
                        .bg(palette.bg_card)
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(14.))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(palette.fg_secondary)
                        .cursor_pointer()
                        .hover(|s| s.text_color(palette.fg_primary))
                        .active(|s| s.opacity(0.8))
                        .on_click(move |_, _, cx| {
                            model_reset.update(cx, |m, cx| m.restart_timer(cx));
                        })
                        .child("Restart"),
                )
                .child(
                    div()
                        .id("timer-btn-skip")
                        .h(px(44.))
                        .px(px(20.))
                        .rounded_full()
                        .border_1()
                        .border_color(palette.border)
                        .bg(palette.bg_card)
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(14.))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(palette.fg_secondary)
                        .cursor_pointer()
                        .hover(|s| s.text_color(palette.fg_primary))
                        .active(|s| s.opacity(0.8))
                        .on_click(move |_, _, cx| {
                            model_skip.update(cx, |m, cx| m.skip_timer(cx));
                        })
                        .child("Skip"),
                ),
        )
        .child(
            div()
                .text_size(px(12.))
                .text_color(palette.fg_secondary)
                .child("Space Start / Pause · R Restart · Ctrl+M Mini Island"),
        );

    let left_stage = v_flex()
        .flex_1()
        .min_w(px(0.))
        .justify_between()
        .gap(px(24.))
        .child(top_strip)
        .child(clock_row)
        .child(title_block)
        .child(transport_dock);

    // ── RIGHT COMPANION RAIL ───────────────────────────────────────────────────
    // Card 1: Unified Daily Goal + Current Focus & Live Subtasks
    let model_menu_toggle = model.clone();
    let combobox_focus = combobox_search.clone();
    let mut focus_card_body = v_flex()
        .gap(px(12.))
        // Daily Goal section
        .child(
            v_flex()
                .gap(px(6.))
                .child(
                    h_flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(13.))
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(palette.fg_secondary)
                                .child("Daily goal"),
                        )
                        .child(
                            div()
                                .h(px(24.))
                                .px(px(8.))
                                .rounded(px(6.))
                                .bg(palette.bg_muted)
                                .flex()
                                .items_center()
                                .text_size(px(12.))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(palette.fg_primary)
                                .child(format!("{daily_goal_pct}%")),
                        ),
                )
                .child(
                    h_flex()
                        .items_end()
                        .gap(px(6.))
                        .child(
                            div()
                                .text_size(px(28.))
                                .line_height(px(30.))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(palette.fg_primary)
                                .child(format_hours_minutes(today_mins)),
                        )
                        .child(
                            div()
                                .pb(px(3.))
                                .text_size(px(14.))
                                .text_color(palette.fg_secondary)
                                .child(format!("/ {daily_goal_label}")),
                        ),
                )
                .child(
                    div()
                        .mt(px(4.))
                        .w_full()
                        .h(px(8.))
                        .rounded_full()
                        .bg(palette.bg_muted)
                        .overflow_hidden()
                        .child(
                            div()
                                .h_full()
                                .w(gpui::relative((daily_goal_pct as f32 / 100.0).clamp(0.0, 1.0)))
                                .rounded_full()
                                .bg(palette.fg_primary),
                        ),
                ),
        )
        .child(div().w_full().h(px(1.)).bg(palette.border))
        // Current Focus header + Switch button
        .child(
            h_flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(12.))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(palette.fg_secondary)
                        .child("Current focus"),
                )
                .child(
                    div()
                        .id("timer-switch-task-btn")
                        .h(px(28.))
                        .px(px(10.))
                        .rounded(px(8.))
                        .border_1()
                        .border_color(palette.border)
                        .bg(palette.bg_background)
                        .flex()
                        .items_center()
                        .text_size(px(12.))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(palette.fg_secondary)
                        .cursor_pointer()
                        .hover(|s| s.text_color(palette.fg_primary))
                        .on_click(move |_, win, cx| {
                            let will_open = !model_menu_toggle.read(cx).timer_task_menu_open;
                            model_menu_toggle.update(cx, |m, cx| {
                                m.set_timer_task_menu_open(will_open, cx);
                            });
                            if will_open {
                                combobox_focus.update(cx, |s, cx| {
                                    s.set_value("", win, cx);
                                    s.focus(win, cx);
                                });
                            }
                        })
                        .child(if active_task.is_some() {
                            "Switch"
                        } else {
                            "Pick task"
                        }),
                ),
        );

    if let Some(ref task) = active_task {
        let mut chips = h_flex()
            .items_center()
            .gap(px(8.))
            .text_size(px(12.))
            .text_color(palette.fg_secondary);

        if let Some(ref proj) = active_project {
            chips = chips.child(
                h_flex()
                    .items_center()
                    .gap(px(6.))
                    .px(px(8.))
                    .py(px(2.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(palette.border)
                    .bg(palette.bg_background)
                    .text_color(palette.fg_primary)
                    .child(
                        div()
                            .w(px(7.))
                            .h(px(7.))
                            .rounded_full()
                            .bg(parse_hex_color(&proj.color)),
                    )
                    .child(proj.name.clone()),
            );
        }
        chips = chips.child(format!(
            "{}/{} pomos",
            task.completed_pomos, task.estimated_pomos
        ));
        if let Some(dm) = task.duration_minutes {
            chips = chips.child(format!("· {dm}m"));
        }

        let mut subs_col = v_flex().gap(px(4.));
        if let Some((ref tid, ref subs)) = active_subtasks {
            if !subs.is_empty() {
                let done_count = subs.iter().filter(|s| s.completed).count();
                chips = chips.child(format!("· Subtasks {}/{}", done_count, subs.len()));
                for sub in subs.iter().take(4) {
                    let m_sub = model.clone();
                    let tid_c = tid.clone();
                    let sid_c = sub.id.clone();
                    let checked = sub.completed;
                    subs_col = subs_col.child(
                        h_flex()
                            .id(SharedString::from(format!("timer-sub-{}", sub.id)))
                            .w_full()
                            .px(px(8.))
                            .py(px(5.))
                            .gap(px(10.))
                            .items_center()
                            .rounded(px(8.))
                            .cursor_pointer()
                            .hover(|s| s.bg(palette.bg_background))
                            .on_click(move |_, _, cx| {
                                m_sub.update(cx, |m, cx| m.toggle_subtask(&tid_c, &sid_c, cx));
                            })
                            .child(
                                div()
                                    .w(px(16.))
                                    .h(px(16.))
                                    .rounded(px(5.))
                                    .border_1()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .when(checked, |d| {
                                        d.bg(palette.primary)
                                            .border_color(palette.primary)
                                            .child(lucide_icon(
                                                LucideIcon::Check,
                                                10.0,
                                                palette.primary_fg,
                                            ))
                                    })
                                    .when(!checked, |d| {
                                        d.bg(palette.bg_background).border_color(palette.border)
                                    }),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .text_size(px(13.))
                                    .when(checked, |d| {
                                        d.text_color(palette.fg_muted).line_through()
                                    })
                                    .when(!checked, |d| d.text_color(palette.fg_primary))
                                    .child(truncate_chars(&sub.title, 34)),
                            ),
                    );
                }
            }
        }

        focus_card_body = focus_card_body
            .child(
                v_flex()
                    .gap(px(6.))
                    .child(
                        div()
                            .text_size(px(15.))
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(palette.fg_primary)
                            .child(truncate_chars(&task.title, 36)),
                    )
                    .child(chips),
            )
            .when(
                active_subtasks.as_ref().is_some_and(|(_, s)| !s.is_empty()),
                |card| card.child(subs_col),
            );
    } else {
        focus_card_body = focus_card_body.child(
            div()
                .text_size(px(13.))
                .text_color(palette.fg_secondary)
                .child("Free focus session — pick a task to track pomos and subtasks."),
        );
    }

    let card_1 = div()
        .relative()
        .w_full()
        .p(px(18.))
        .rounded(px(16.))
        .border_1()
        .border_color(palette.border)
        .bg(palette.bg_card)
        .child(focus_card_body);

    // Card 2: Up Next Queue
    let mut up_next_list = v_flex().gap(px(8.));
    if up_next.is_empty() {
        up_next_list = up_next_list.child(
            div()
                .w_full()
                .py(px(16.))
                .rounded(px(12.))
                .border_1()
                .border_color(palette.border)
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(13.))
                .text_color(palette.fg_secondary)
                .child("All queued tasks are done"),
        );
    } else {
        for task in up_next {
            let proj_info = task.project_id.as_deref().and_then(|pid| {
                project_lookup
                    .iter()
                    .find(|(id, _, _)| id == pid)
                    .map(|(_, name, color)| (name.as_str(), parse_hex_color(color)))
            });
            let dot_color = proj_info
                .map(|(_, c)| c)
                .unwrap_or(palette.fg_muted);
            let meta_str = match proj_info {
                Some((pname, _)) => format!(
                    "{pname} · {}/{} pomos",
                    task.completed_pomos, task.estimated_pomos
                ),
                None => format!("{}/{} pomos", task.completed_pomos, task.estimated_pomos),
            };
            let m_sel = model.clone();
            let task_clone = task.clone();
            up_next_list = up_next_list.child(
                h_flex()
                    .id(SharedString::from(format!("timer-upnext-{}", task.id)))
                    .w_full()
                    .px(px(12.))
                    .py(px(9.))
                    .gap(px(10.))
                    .items_center()
                    .justify_between()
                    .rounded(px(12.))
                    .border_1()
                    .border_color(palette.border)
                    .bg(palette.bg_background)
                    .cursor_pointer()
                    .hover(|s| s.border_color(with_alpha(palette.fg_primary, 0.3)))
                    .on_click(move |_, _, cx| {
                        let t = task_clone.clone();
                        m_sel.update(cx, |m, cx| m.select_active_task(Some(t), cx));
                    })
                    .child(
                        h_flex()
                            .flex_1()
                            .min_w(px(0.))
                            .items_center()
                            .gap(px(10.))
                            .child(div().w(px(8.)).h(px(8.)).rounded_full().bg(dot_color))
                            .child(
                                v_flex()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .gap(px(2.))
                                    .child(
                                        div()
                                            .text_size(px(13.))
                                            .font_weight(gpui::FontWeight::MEDIUM)
                                            .text_color(palette.fg_primary)
                                            .child(truncate_chars(&task.title, 28)),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.))
                                            .text_color(palette.fg_secondary)
                                            .child(meta_str),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .w(px(28.))
                            .h(px(28.))
                            .rounded(px(8.))
                            .border_1()
                            .border_color(palette.border)
                            .bg(palette.bg_card)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(lucide_icon(LucideIcon::Play, 11.0, palette.fg_secondary)),
                    ),
            );
        }
    }

    let card_2 = v_flex()
        .w_full()
        .p(px(18.))
        .gap(px(10.))
        .rounded(px(16.))
        .border_1()
        .border_color(palette.border)
        .bg(palette.bg_card)
        .child(
            h_flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(15.))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(palette.fg_primary)
                        .child("Up next"),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(palette.fg_secondary)
                        .child(format!("Today · {today_queue_count}")),
                ),
        )
        .child(up_next_list);

    // Card 3: Ambient Soundscape
    let mut sound_grid = h_flex().w_full().gap(px(6.));
    for (sid, slabel) in SOUNDSCAPE_CARDS {
        let active = current_sound == sid;
        let m_snd = model.clone();
        sound_grid = sound_grid.child(
            div()
                .id(SharedString::from(format!("timer-snd-{sid}")))
                .flex_1()
                .h(px(34.))
                .rounded(px(10.))
                .border_1()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(13.))
                .font_weight(gpui::FontWeight::MEDIUM)
                .cursor_pointer()
                .when(active, |d| {
                    d.bg(palette.primary)
                        .border_color(palette.primary)
                        .text_color(palette.primary_fg)
                })
                .when(!active, |d| {
                    d.bg(palette.bg_background)
                        .border_color(palette.border)
                        .text_color(palette.fg_secondary)
                        .hover(|s| s.text_color(palette.fg_primary))
                })
                .on_click(move |_, _, cx| {
                    let snd = sid.to_string();
                    m_snd.update(cx, |m, cx| {
                        let vol = m.cached_settings.sound_volume;
                        if snd == "none" {
                            m.audio_engine.stop();
                        } else {
                            m.audio_engine.play(&snd, vol);
                        }
                        m.apply_settings_change(
                            false,
                            true,
                            move |s| s.soundscape = snd.clone(),
                            cx,
                        );
                    });
                })
                .child(slabel),
        );
    }

    let mut vol_bar = h_flex().flex_1().h(px(16.)).items_center().gap(px(4.));
    for seg_idx in 1..=10 {
        let target_vol = (seg_idx as f32) * 0.1;
        let filled = sound_vol + 0.01 >= target_vol;
        let seg_bg = if filled {
            palette.primary
        } else {
            palette.bg_muted
        };
        let m_vol = model.clone();
        vol_bar = vol_bar.child(
            div()
                .id(gpui::ElementId::named_usize("timer-vol-seg", seg_idx))
                .flex_1()
                .h(px(6.))
                .rounded_full()
                .bg(seg_bg)
                .when(is_sound_active, |d| {
                    d.cursor_pointer()
                        .hover(|s| s.opacity(0.84))
                        .on_click(move |_, _, cx| {
                            m_vol.update(cx, |m, cx| {
                                m.audio_engine.refresh_playing_volume(target_vol);
                                m.apply_settings_change(
                                    false,
                                    true,
                                    move |s| s.sound_volume = target_vol,
                                    cx,
                                );
                            });
                        })
                }),
        );
    }

    let card_3 = v_flex()
        .w_full()
        .p(px(18.))
        .gap(px(10.))
        .rounded(px(16.))
        .border_1()
        .border_color(palette.border)
        .bg(palette.bg_card)
        .child(
            h_flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(13.))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(palette.fg_secondary)
                        .child("Ambient soundscape"),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(palette.fg_secondary)
                        .child(if is_sound_active {
                            format!("{sound_label} · {sound_vol_pct}%")
                        } else {
                            "Silent".to_string()
                        }),
                ),
        )
        .child(sound_grid)
        .child(
            h_flex()
                .mt(px(2.))
                .items_center()
                .gap(px(10.))
                .when(!is_sound_active, |d| d.opacity(0.4))
                .child(lucide_icon(
                    if is_sound_active {
                        LucideIcon::Volume2
                    } else {
                        LucideIcon::VolumeX
                    },
                    15.0,
                    palette.fg_secondary,
                ))
                .child(vol_bar)
                .child(
                    div()
                        .w(px(34.))
                        .text_size(px(12.))
                        .text_color(palette.fg_secondary)
                        .child(format!("{sound_vol_pct}%")),
                ),
        );

    let right_rail = v_flex()
        .when(!stacked, |d| d.w(px(rail_w)).flex_shrink_0())
        .when(stacked, |d| d.w_full())
        .gap(px(12.))
        .child(card_1)
        .child(card_2)
        .child(card_3);

    // Searchable Task Picker Popup (anchored cleanly near Right Rail Card 1)
    let popup_overlay = if show_popup {
        let query = combobox_search.read(cx).value().trim().to_lowercase();
        let candidates = model.update(cx, |m, _| m.get_or_build_combobox_candidates(palette.is_dark));
        let filtered: Vec<_> = candidates
            .iter()
            .filter(|c| {
                query.is_empty()
                    || c.title_lower.contains(&query)
                    || c.proj_name_lower.contains(&query)
            })
            .take(24)
            .cloned()
            .collect();

        let m_backdrop = model.clone();
        let m_free = model.clone();
        let search_clear = combobox_search.clone();
        let query_empty = query.is_empty();

        let mut rows = v_flex()
            .id("timer-picker-rows")
            .max_h(px(240.))
            .overflow_y_scroll()
            .gap(px(2.))
            .child(
                h_flex()
                    .id("timer-picker-free")
                    .w_full()
                    .px(px(10.))
                    .py(px(8.))
                    .rounded(px(8.))
                    .items_center()
                    .justify_between()
                    .cursor_pointer()
                    .when(active_task_id.is_none(), |d| d.bg(palette.bg_muted))
                    .hover(|s| s.bg(palette.bg_background))
                    .on_click(move |_, _, cx| {
                        m_free.update(cx, |m, cx| {
                            m.select_active_task(None, cx);
                            m.set_timer_task_menu_open(false, cx);
                        });
                    })
                    .child(
                        div()
                            .text_size(px(13.))
                            .text_color(palette.fg_primary)
                            .child("No task (free focus)"),
                    )
                    .when(active_task_id.is_none(), |d| {
                        d.child(lucide_icon(LucideIcon::Check, 13.0, palette.fg_primary))
                    }),
            );

        if filtered.is_empty() {
            rows = rows.child(
                div()
                    .py(px(20.))
                    .flex()
                    .justify_center()
                    .text_size(px(13.))
                    .text_color(palette.fg_secondary)
                    .child("No matching tasks"),
            );
        } else {
            for (idx, cand) in filtered.into_iter().enumerate() {
                let selected = active_task_id.as_deref() == Some(cand.id.as_str());
                let hovered = combobox_hovered_idx == idx;
                let m_pick = model.clone();
                let cand_id = cand.id.clone();
                let right_meta = cand
                    .dur_label
                    .clone()
                    .unwrap_or_else(|| SharedString::new_static(""));
                rows = rows.child(
                    h_flex()
                        .id(cand.drop_id.clone())
                        .w_full()
                        .px(px(10.))
                        .py(px(8.))
                        .gap(px(8.))
                        .rounded(px(8.))
                        .items_center()
                        .justify_between()
                        .cursor_pointer()
                        .when(selected || hovered, |d| d.bg(palette.bg_muted))
                        .hover(|s| s.bg(palette.bg_background))
                        .on_click(move |_, _, cx| {
                            let id_str = cand_id.clone();
                            m_pick.update(cx, |m, cx| {
                                let found = m
                                    .cached_tasks
                                    .iter()
                                    .find(|t| t.id == id_str && !t.is_deleted)
                                    .cloned();
                                if let Some(t) = found {
                                    m.select_active_task(Some(t), cx);
                                }
                                m.set_timer_task_menu_open(false, cx);
                            });
                        })
                        .child(
                            h_flex()
                                .flex_1()
                                .min_w(px(0.))
                                .items_center()
                                .gap(px(8.))
                                .child(
                                    div()
                                        .w(px(8.))
                                        .h(px(8.))
                                        .rounded_full()
                                        .bg(cand.dot_color),
                                )
                                .child(
                                    div()
                                        .text_size(px(13.))
                                        .text_color(palette.fg_primary)
                                        .child(cand.display_title.clone()),
                                ),
                        )
                        .when(!right_meta.is_empty(), |row| {
                            row.child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(palette.fg_secondary)
                                    .child(right_meta),
                            )
                        }),
                );
            }
        }

        Some(
            div()
                .id("timer-picker-backdrop")
                .absolute()
                .inset_0()
                .flex()
                .items_start()
                .justify_end()
                .pt(px(180.))
                .pr(px(36.))
                .on_click(move |_, _, cx| {
                    m_backdrop.update(cx, |m, cx| m.set_timer_task_menu_open(false, cx));
                })
                .child(
                    v_flex()
                        .id("timer-picker-popup")
                        .w(px(340.))
                        .p(px(10.))
                        .gap(px(8.))
                        .rounded(px(16.))
                        .border_1()
                        .border_color(palette.border)
                        .bg(palette.bg_card)
                        .opacity(drop_t.clamp(0.0, 1.0))
                        .shadow(vec![BoxShadow {
                            color: with_alpha(
                                gpui::black(),
                                if palette.is_dark { 0.45 } else { 0.14 },
                            ),
                            offset: point(px(0.), px(12.)),
                            blur_radius: px(28.),
                            spread_radius: px(0.),
                            inset: false,
                        }])
                        .on_click(|_, _, cx| cx.stop_propagation())
                        .child(
                            h_flex()
                                .h(px(36.))
                                .px(px(10.))
                                .gap(px(8.))
                                .items_center()
                                .rounded(px(10.))
                                .border_1()
                                .border_color(palette.border)
                                .bg(palette.bg_background)
                                .child(lucide_icon(LucideIcon::Search, 14.0, palette.fg_muted))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(0.))
                                        .text_size(px(13.))
                                        .text_color(palette.fg_primary)
                                        .child(Input::new(combobox_search)),
                                )
                                .when(!query_empty, |bar| {
                                    bar.child(
                                        div()
                                            .id("timer-picker-clear")
                                            .cursor_pointer()
                                            .on_click(move |_, win, cx| {
                                                search_clear.update(cx, |s, cx| {
                                                    s.set_value("", win, cx);
                                                });
                                            })
                                            .child(lucide_icon(
                                                LucideIcon::X,
                                                12.0,
                                                palette.fg_muted,
                                            )),
                                    )
                                }),
                        )
                        .child(rows),
                ),
        )
    } else {
        None
    };

    let studio_container = if stacked {
        v_flex()
            .w_full()
            .max_w(px(1180.))
            .mx_auto()
            .gap(px(24.))
            .child(left_stage)
            .child(right_rail)
    } else {
        h_flex()
            .w_full()
            .max_w(px(1180.))
            .mx_auto()
            .items_stretch()
            .gap(px(52.))
            .child(left_stage)
            .child(right_rail)
    };

    v_flex()
        .id("timer-studio-root")
        .relative()
        .w_full()
        .flex_1()
        .overflow_y_scroll()
        .px(px(32.))
        .py(px(24.))
        .when(need_glyph_warm, |root| {
            let faint = with_alpha(palette.fg_primary, 0.004);
            root.child(
                div()
                    .absolute()
                    .left(px(0.))
                    .top(px(0.))
                    .w(px(2.))
                    .h(px(2.))
                    .overflow_hidden()
                    .font_family("Clash Display")
                    .text_size(px(digit_fsize))
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(faint)
                    .child("0123456789"),
            )
        })
        .child(
            v_flex()
                .w_full()
                .min_h_full()
                .justify_center()
                .child(studio_container),
        )
        .when_some(popup_overlay, |root, pop| root.child(pop))
}

#[allow(clippy::too_many_arguments)]
fn render_rolling_digit(
    pos: f32,
    vel: f32,
    radix: i32,
    fsize: f32,
    col_w: f32,
    color: gpui::Hsla,
    knockout_stroke: Option<gpui::Hsla>,
    align_end: bool,
    align_bottom: bool,
    base_top: f32,
) -> impl IntoElement {
    const DIGITS: [&str; 10] = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"];
    const STROKE_OFFSETS: [(f32, f32); 8] = [
        (-4.5, 0.0),
        (4.5, 0.0),
        (0.0, -4.5),
        (0.0, 4.5),
        (-3.2, -3.2),
        (3.2, -3.2),
        (-3.2, 3.2),
        (3.2, 3.2),
    ];

    let p = -pos;
    let base_i = p.floor() as i32;
    let frac = p - (base_i as f32);
    let roll_stride = if align_bottom {
        fsize * 1.12 + base_top
    } else {
        fsize * 1.12
    };
    let line_h = if align_bottom {
        fsize * 0.80
    } else {
        fsize * 0.85
    };

    let mut col = div().relative().w(px(col_w)).h_full();
    if knockout_stroke.is_none() {
        col = col.overflow_hidden();
    }

    let has_blur = vel.abs() > 0.06;
    let blur_strength = ((vel.abs() - 0.06) / 0.65).clamp(0.0, 1.0);
    let dir = if vel > 0.0 { 1.0_f32 } else { -1.0_f32 };

    let offsets: &[i32] = if frac.abs() < 0.002 && !has_blur {
        &[0]
    } else if frac > 0.998 && !has_blur {
        &[1]
    } else {
        &[0, 1]
    };

    for &offset in offsets {
        let rel = (offset as f32) - frac;
        let val = (-(base_i + offset)).rem_euclid(radix);
        let glyph = DIGITS
            .get(val as usize)
            .copied()
            .map(SharedString::new_static)
            .unwrap_or_else(|| SharedString::from(val.to_string()));
        let top_y = base_top + rel * roll_stride;
        if let Some(stroke_col) = knockout_stroke {
            for (sx, sy) in STROKE_OFFSETS {
                col = col.child(
                    div()
                        .absolute()
                        .left(px(sx))
                        .right(px(-sx))
                        .top(px(top_y + sy))
                        .h_full()
                        .flex()
                        .when(align_bottom, |d| d.items_end())
                        .when(!align_bottom, |d| d.items_center())
                        .when(align_end, |d| d.justify_end())
                        .when(!align_end, |d| d.justify_start())
                        .text_size(px(fsize))
                        .line_height(px(line_h))
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(stroke_col)
                        .child(glyph.clone()),
                );
            }
        }
        if has_blur {
            let g_off = dir * fsize * (0.045 + 0.085 * blur_strength);
            let g_alpha = 0.22 * blur_strength;
            col = col.child(
                div()
                    .absolute()
                    .left(px(0.))
                    .right(px(0.))
                    .top(px(top_y + g_off))
                    .h_full()
                    .flex()
                    .when(align_bottom, |d| d.items_end())
                    .when(!align_bottom, |d| d.items_center())
                    .when(align_end, |d| d.justify_end())
                    .when(!align_end, |d| d.justify_start())
                    .text_size(px(fsize))
                    .line_height(px(line_h))
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(with_alpha(color, g_alpha))
                    .child(glyph.clone()),
            );
        }
        col = col.child(
            div()
                .absolute()
                .left(px(0.))
                .right(px(0.))
                .top(px(top_y))
                .h_full()
                .flex()
                .when(align_bottom, |d| d.items_end())
                .when(!align_bottom, |d| d.items_center())
                .when(align_end, |d| d.justify_end())
                .when(!align_end, |d| d.justify_start())
                .text_size(px(fsize))
                .line_height(px(line_h))
                .font_weight(gpui::FontWeight::BOLD)
                .text_color(color)
                .child(glyph),
        );
    }

    col
}
