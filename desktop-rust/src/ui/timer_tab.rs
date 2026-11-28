use std::time::Duration;

use gpui::{
    div, hsla, point, prelude::FluentBuilder as _, px, App, BoxShadow, Entity, InteractiveElement,
    IntoElement, ParentElement, SharedString, StatefulInteractiveElement, Styled, Window,
};
use gpui_base::{h_flex, input::InputState, spring, v_flex, Input, Spring};

use crate::service::timer::TimerMode;
use crate::ui::components::{
    liquid_glass_card, mix_rgb, pill_button, with_scroll_fade_masks, ButtonSize, ButtonVariant,
};
use crate::ui::icons::{lucide_icon, LucideIcon};
use crate::ui::model::FocusModel;
use crate::ui::state::{parse_subtasks, truncate_chars};
use crate::ui::theme::{rgba_u8, with_alpha, FocusPalette};

pub fn render_timer_tab(
    model: Entity<FocusModel>,
    combobox_search: &Entity<InputState>,
    palette: FocusPalette,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let m = model.read(cx);
    let viewport = if m.last_workspace_size.width >= px(200.) {
        m.last_workspace_size
    } else {
        window.viewport_size()
    };
    let vh: f32 = viewport.height.into();
    let compact_w = viewport.width < px(960.);
    let compact_h = vh < 760.0;
    let pad_x = if compact_w { 24.0_f32 } else { 32.0_f32 };
    let mode = m.timer_state.mode;
    let is_running = m.timer_state.is_running;
    let time_left = m.timer_state.time_left;
    let completed_pomos_cycle = m.timer_state.cycle_count as i32;
    let long_break_interval = m.cached_settings.long_break_interval.max(1);

    let active_task_id = m.timer_state.active_task.as_ref().map(|t| t.id.clone());
    let (active_title, subtitle) = match &m.timer_state.active_task {
        Some(t) => {
            let proj_name = t
                .project_id
                .as_deref()
                .and_then(|pid| {
                    m.cached_projects
                        .iter()
                        .find(|p| p.id == pid && !p.is_deleted)
                })
                .map(|p| p.name.as_str())
                .unwrap_or("Task");
            let meta = format!(
                "{} · {} of {} pomodoros",
                proj_name, t.completed_pomos, t.estimated_pomos
            );
            (truncate_chars(&t.title, 28), meta)
        }
        None => {
            let title = match mode {
                TimerMode::Work => "Focus".to_string(),
                TimerMode::ShortBreak => "Short break".to_string(),
                TimerMode::LongBreak => "Long break".to_string(),
            };
            let cycle_num = completed_pomos_cycle.clamp(1, long_break_interval);
            let meta = match mode {
                TimerMode::Work => {
                    format!(
                        "Free focus · {} of {} pomodoros",
                        cycle_num, long_break_interval
                    )
                }
                TimerMode::ShortBreak | TimerMode::LongBreak => {
                    format!("Cycle {} of {} completed", cycle_num, long_break_interval)
                }
            };
            (title, meta)
        }
    };

    let hold_sub: Option<(String, String, String)> =
        m.timer_subtask_hold
            .as_ref()
            .and_then(|(htid, hsid, htitle, hat)| {
                if hat.elapsed() < Duration::from_secs(3)
                    && active_task_id.as_deref() == Some(htid.as_str())
                {
                    Some((htid.clone(), hsid.clone(), htitle.clone()))
                } else {
                    None
                }
            });

    // (task_id, sub_id, raw_title, is_checked)
    let live_subtask_pill: Option<(String, String, String, bool)> =
        m.timer_state.active_task.as_ref().and_then(|t| {
            let subs = parse_subtasks(&t.subtasks_json);
            if subs.is_empty() {
                return None;
            }
            if let Some((htid, hsid, htitle)) = &hold_sub {
                if htid == &t.id && subs.iter().any(|s| s.id == *hsid && s.completed) {
                    return Some((t.id.clone(), hsid.clone(), htitle.clone(), true));
                }
            }
            subs.into_iter()
                .find(|s| !s.completed)
                .map(|s| (t.id.clone(), s.id, s.title, false))
        });

    let menu_open = m.timer_task_menu_open;
    let combobox_opened_at = m.combobox_opened_at;
    let combobox_hovered_idx = m.combobox_hovered_idx;
    let active_task_swapped_at = m.active_task_swapped_at;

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

    let model_menu_toggle = model.clone();
    let model_no_task = model.clone();
    let model_reset = model.clone();
    let model_play = model.clone();
    let model_skip = model.clone();

    let primary_label = if is_running {
        "Pause"
    } else if mode == TimerMode::Work {
        "Start"
    } else {
        "Start break"
    };

    let min_fsize = ((vh - 240.0) * 0.44).clamp(132.0, 232.0).round();
    let sec_fsize = (min_fsize * 0.948).clamp(124.0, 220.0).round();
    let min_crop_mb = -(min_fsize * 0.24);

    let warm_key = (min_fsize as u32, sec_fsize as u32);
    let glyph_warm_state = window.use_keyed_state("timer-glyph-warm-key", cx, |_, _| (0u32, 0u32));
    let need_glyph_warm = *glyph_warm_state.read(cx) != warm_key;
    if need_glyph_warm {
        glyph_warm_state.update(cx, |k, _| *k = warm_key);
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

    v_flex()
        .w_full()
        .flex_1()
        .relative()
        .when(need_glyph_warm, |root| {
            // Pre-rasterize all 0-9 glyphs into GPUI's glyph atlas on frame 1 so the first
            // 10 seconds of countdown never suffer 20-49ms glyph-upload stalls.
            let faint = with_alpha(palette.fg_primary, 0.004);
            root.child(
                div()
                    .absolute()
                    .left(px(0.))
                    .top(px(0.))
                    .w(px(2.))
                    .h(px(2.))
                    .overflow_hidden()
                    .child(
                        div()
                            .text_size(px(min_fsize))
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(faint)
                            .child("0123456789"),
                    )
                    .child(
                        div()
                            .text_size(px(sec_fsize))
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(faint)
                            .child("0123456789"),
                    ),
            )
        })
        // 1. Left-aligned Task Selector Header
        .child(
            div()
                .relative()
                .w_full()
                .px(px(pad_x))
                .pt(px(if vh < 680.0 {
                    14.
                } else if compact_h {
                    18.
                } else {
                    24.
                }))
                .pb(px(if vh < 680.0 {
                    10.
                } else if compact_h {
                    12.
                } else {
                    18.
                }))
                .child(
                    v_flex()
                        .max_w_full()
                        .items_start()
                        .gap(px(4.))
                        .child({
                            let swap_elapsed = active_task_swapped_at
                                .map(|t| t.elapsed().as_secs_f32())
                                .unwrap_or(1.0);
                            let raw_swap = (swap_elapsed / 0.34).clamp(0.0, 1.0);
                            if raw_swap < 1.0 {
                                window.request_animation_frame();
                            }
                            let swap_t = 1.0 - (1.0 - raw_swap).powi(3);
                            let search_ent_open = combobox_search.clone();
                            let sel_hov_state =
                                window.use_keyed_state("timer-task-sel-hov-st", cx, |_, _| false);
                            let is_sel_hov = *sel_hov_state.read(cx);
                            let sel_hov_t = spring(
                                "timer-task-sel-hov-sp",
                                if is_sel_hov || menu_open {
                                    1.0_f32
                                } else {
                                    0.0_f32
                                },
                                Spring::new(Duration::from_millis(180)).with_damping(0.88),
                                window,
                                cx,
                            )
                            .clamp(0.0, 1.0);
                            let chevron_col =
                                mix_rgb(palette.fg_muted, palette.fg_primary, sel_hov_t);
                            h_flex()
                                .id("timer-task-selector")
                                .max_w_full()
                                .gap(px(10.))
                                .items_center()
                                .cursor_pointer()
                                .active(|s| s.opacity(0.78))
                                .on_hover(move |hov, _, cx| {
                                    sel_hov_state.update(cx, |v, cx| {
                                        if *v != *hov {
                                            *v = *hov;
                                            cx.notify();
                                        }
                                    });
                                })
                                .on_mouse_down(gpui::MouseButton::Left, move |_, win, cx| {
                                    cx.stop_propagation();
                                    let next_open =
                                        !model_menu_toggle.read(cx).timer_task_menu_open;
                                    if next_open {
                                        search_ent_open
                                            .update(cx, |s, cx| s.set_value("", win, cx));
                                    }
                                    model_menu_toggle.update(cx, |m, cx| {
                                        m.set_timer_task_menu_open(next_open, cx);
                                    });
                                })
                                .child(
                                    div()
                                        .relative()
                                        .top(px(7.0 * (1.0 - swap_t)))
                                        .when(swap_t < 0.999, |d| d.opacity(swap_t.clamp(0.0, 1.0)))
                                        .min_w(px(0.))
                                        .truncate()
                                        .text_size(px(if compact_h { 24. } else { 28. }))
                                        .font_weight(gpui::FontWeight::MEDIUM)
                                        .text_color(palette.fg_primary)
                                        .child(active_title),
                                )
                                .child(div().flex_shrink_0().pt(px(2.0 - 1.2 * sel_hov_t)).child(
                                    lucide_icon(LucideIcon::ChevronsUpDown, 16.0, chevron_col),
                                ))
                        })
                        .child(
                            div()
                                .max_w_full()
                                .truncate()
                                .text_size(px(14.))
                                .font_weight(gpui::FontWeight::NORMAL)
                                .text_color(palette.fg_secondary)
                                .child(subtitle),
                        )
                        .child({
                            let last_pill_state =
                                window.use_keyed_state("timer-subtask-pill-last", cx, |_, _| {
                                    None::<(String, String, String, bool)>
                                });
                            if let Some(ref cur) = live_subtask_pill {
                                last_pill_state.update(cx, |st, _| {
                                    if st.as_ref() != Some(cur) {
                                        *st = Some(cur.clone());
                                    }
                                });
                            }
                            let vis_target = if live_subtask_pill.is_some() {
                                1.0_f32
                            } else {
                                0.0_f32
                            };
                            let vis_t = spring(
                                "timer-subtask-pill-vis",
                                vis_target,
                                Spring::new(Duration::from_millis(180)).with_damping(0.88),
                                window,
                                cx,
                            )
                            .clamp(0.0, 1.0);
                            if (vis_t - vis_target).abs() > 0.005 {
                                window.request_animation_frame();
                            }
                            if live_subtask_pill.is_none() && vis_t <= 0.01 {
                                last_pill_state.update(cx, |st, _| *st = None);
                            }

                            let effective_pill = live_subtask_pill.or_else(|| {
                                if vis_t > 0.01 {
                                    last_pill_state.read(cx).clone()
                                } else {
                                    None
                                }
                            });

                            let sub_hov_state =
                                window
                                    .use_keyed_state("timer-subtask-pill-hov-st", cx, |_, _| false);
                            let is_sub_hov = *sub_hov_state.read(cx) && vis_target > 0.5;
                            let sub_hov_t = spring(
                                "timer-subtask-pill-hov-sp",
                                if is_sub_hov { 1.0_f32 } else { 0.0_f32 },
                                Spring::new(Duration::from_millis(180)).with_damping(0.88),
                                window,
                                cx,
                            )
                            .clamp(0.0, 1.0);
                            if (sub_hov_t - if is_sub_hov { 1.0_f32 } else { 0.0_f32 }).abs()
                                > 0.005
                            {
                                window.request_animation_frame();
                            }

                            let chk_target = if effective_pill
                                .as_ref()
                                .is_some_and(|(_, _, _, checked)| *checked)
                            {
                                1.0_f32
                            } else {
                                0.0_f32
                            };
                            let chk_t = spring(
                                "timer-subtask-chk-sp",
                                chk_target,
                                Spring::new(Duration::from_millis(180)).with_damping(0.86),
                                window,
                                cx,
                            )
                            .clamp(0.0, 1.0);
                            if (chk_t - chk_target).abs() > 0.005 {
                                window.request_animation_frame();
                            }

                            match effective_pill {
                                Some((tid, sid, raw_stitle, _)) => {
                                    let m_sub = model.clone();
                                    let pill_bg =
                                        mix_rgb(palette.bg_card, palette.bg_muted, sub_hov_t);
                                    let unck_border =
                                        mix_rgb(palette.fg_muted, palette.fg_primary, sub_hov_t);
                                    let chk_fill = if palette.is_dark {
                                        palette.primary
                                    } else {
                                        rgba_u8(46, 42, 38, 255) // #2E2A26
                                    };
                                    let box_bg = mix_rgb(hsla(0., 0., 0., 0.), chk_fill, chk_t);
                                    let box_border = mix_rgb(unck_border, chk_fill, chk_t);
                                    let label_fg =
                                        mix_rgb(palette.fg_primary, palette.fg_muted, chk_t * 0.72);
                                    let lip_col = if palette.is_dark {
                                        rgba_u8(16, 15, 13, 255) // #100F0D
                                    } else {
                                        rgba_u8(207, 200, 188, 255) // #CFC8BC
                                    };
                                    let display_sub = truncate_chars(&raw_stitle, 36);
                                    let interactive = vis_target > 0.5;

                                    div()
                                        .mt(px(4.0 * vis_t))
                                        .h(px(33.0 * vis_t))
                                        .when(vis_t < 0.999, |d| d.overflow_hidden().opacity(vis_t))
                                        .child(
                                            h_flex()
                                                .id("timer-active-subtask-pill")
                                                .relative()
                                                .h(px(30.))
                                                .max_w(px(360.))
                                                .px(px(12.))
                                                .gap(px(8.))
                                                .rounded(px(8.))
                                                .bg(pill_bg)
                                                .border_1()
                                                .border_color(palette.border)
                                                .shadow(vec![BoxShadow {
                                                    color: lip_col,
                                                    offset: point(px(0.), px(2.)),
                                                    blur_radius: px(0.5),
                                                    spread_radius: px(0.),
                                                    inset: false,
                                                }])
                                                .items_center()
                                                .when(interactive, |p| {
                                                    p.cursor_pointer()
                                                        .active(move |s| {
                                                            s.top(px(1.)).shadow(vec![BoxShadow {
                                                                color: lip_col,
                                                                offset: point(px(0.), px(1.)),
                                                                blur_radius: px(0.5),
                                                                spread_radius: px(0.),
                                                                inset: false,
                                                            }])
                                                        })
                                                        .on_hover(move |hov, _, cx| {
                                                            sub_hov_state.update(cx, |v, cx| {
                                                                if *v != *hov {
                                                                    *v = *hov;
                                                                    cx.notify();
                                                                }
                                                            });
                                                        })
                                                        .on_click(move |_, _, cx| {
                                                            m_sub.update(cx, |m, cx| {
                                                                m.click_timer_subtask_pill(
                                                                    &tid,
                                                                    &sid,
                                                                    &raw_stitle,
                                                                    cx,
                                                                );
                                                            });
                                                        })
                                                })
                                                .child(
                                                    div()
                                                        .w(px(14.))
                                                        .h(px(14.))
                                                        .flex_shrink_0()
                                                        .rounded(px(4.))
                                                        .bg(box_bg)
                                                        .border_1()
                                                        .border_color(box_border)
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .when(chk_t > 0.05, |b| {
                                                            b.child(lucide_icon(
                                                                LucideIcon::Check,
                                                                10.0,
                                                                with_alpha(
                                                                    palette.primary_fg,
                                                                    chk_t,
                                                                ),
                                                            ))
                                                        }),
                                                )
                                                .child(
                                                    div()
                                                        .min_w(px(0.))
                                                        .truncate()
                                                        .text_size(px(12.5))
                                                        .font_weight(gpui::FontWeight::MEDIUM)
                                                        .text_color(label_fg)
                                                        .child(display_sub),
                                                ),
                                        )
                                        .into_any_element()
                                }
                                None => div().w(px(0.)).h(px(0.)).into_any_element(),
                            }
                        }),
                ),
        )
        // 2. 2-Tier Los Angeles Cropped Architectural Hairline Clock
        .child(
            v_flex()
                .w_full()
                .flex_1()
                // Hairline Top
                .child(div().w_full().h(px(1.)).bg(palette.border))
                // Tier 1: Minutes (full-height rolling column, cropped ~25% at bottom edge into Mid Hairline)
                .child(
                    div()
                        .relative()
                        .w_full()
                        .flex_1()
                        .overflow_hidden()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            h_flex()
                                .h_full()
                                .items_center()
                                .justify_center()
                                .gap(px(8.))
                                .child(render_rolling_digit(
                                    min_tens_pos,
                                    min_tens_vel,
                                    10,
                                    min_fsize,
                                    min_fsize * 0.64,
                                    palette.minutes_stone,
                                    true,
                                    true,
                                    -min_crop_mb,
                                ))
                                .child(render_rolling_digit(
                                    min_ones_pos,
                                    min_ones_vel,
                                    10,
                                    min_fsize,
                                    min_fsize * 0.64,
                                    palette.minutes_stone,
                                    false,
                                    true,
                                    -min_crop_mb,
                                )),
                        )
                        .child(
                            div()
                                .absolute()
                                .top(px(12.))
                                .right(px(pad_x))
                                .text_size(px(13.))
                                .font_weight(gpui::FontWeight::NORMAL)
                                .text_color(palette.fg_muted)
                                .child("min"),
                        ),
                )
                // Hairline Mid + 4px Side Calibration Notches
                .child(
                    div()
                        .relative()
                        .w_full()
                        .h(px(1.))
                        .bg(palette.border)
                        .child(
                            div()
                                .absolute()
                                .left(px(0.))
                                .top(px(-3.))
                                .w(px(6.))
                                .h(px(7.))
                                .bg(palette.minutes_stone),
                        )
                        .child(
                            div()
                                .absolute()
                                .right(px(0.))
                                .top(px(-3.))
                                .w(px(6.))
                                .h(px(7.))
                                .bg(palette.minutes_stone),
                        ),
                )
                // Tier 2: Seconds (Tens & Ones rolling filmstrip)
                .child(
                    div()
                        .relative()
                        .w_full()
                        .flex_1()
                        .overflow_hidden()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            div()
                                .absolute()
                                .top(px(12.))
                                .right(px(pad_x))
                                .text_size(px(13.))
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(palette.fg_primary)
                                .child("sec"),
                        )
                        .child(
                            h_flex()
                                .h_full()
                                .items_center()
                                .justify_center()
                                .gap(px(8.))
                                .child(render_rolling_digit(
                                    sec_tens_pos,
                                    sec_tens_vel,
                                    6,
                                    sec_fsize,
                                    sec_fsize * 0.64,
                                    palette.fg_primary,
                                    true,
                                    false,
                                    0.0,
                                ))
                                .child(render_rolling_digit(
                                    sec_ones_pos,
                                    sec_ones_vel,
                                    10,
                                    sec_fsize,
                                    sec_fsize * 0.64,
                                    palette.fg_primary,
                                    false,
                                    false,
                                    0.0,
                                )),
                        ),
                )
                // Hairline Bot
                .child(div().w_full().h(px(1.)).bg(palette.border)),
        )
        // 3. Centered Transport Controls Footer (Reset | Start/Pause | Skip)
        .child(
            h_flex()
                .w_full()
                .h(px(if vh < 680.0 {
                    88.
                } else if compact_h {
                    104.
                } else {
                    132.
                }))
                .flex_shrink_0()
                .items_center()
                .justify_center()
                .gap(px(12.))
                .child(
                    pill_button(
                        "timer-btn-reset",
                        "Reset",
                        ButtonVariant::Secondary,
                        ButtonSize::Lg,
                        palette,
                        move |_, _, cx| {
                            model_reset.update(cx, |m, cx| m.restart_timer(cx));
                        },
                    )
                    .w(px(92.)),
                )
                .child(
                    pill_button(
                        "timer-btn-play",
                        primary_label,
                        ButtonVariant::Primary,
                        ButtonSize::Lg,
                        palette,
                        move |_, _, cx| {
                            model_play.update(cx, |m, cx| m.toggle_timer(cx));
                        },
                    )
                    .w(px(128.)),
                )
                .child(
                    pill_button(
                        "timer-btn-skip",
                        "Skip",
                        ButtonVariant::Secondary,
                        ButtonSize::Lg,
                        palette,
                        move |_, _, cx| {
                            model_skip.update(cx, |m, cx| m.skip_timer(cx));
                        },
                    )
                    .w(px(92.)),
                ),
        )
        // 4. Floating Animated Combobox Popover (anchored directly on root relative v_flex)
        .when(show_popup, |this| {
            let candidates = model.update(cx, |m, _| {
                m.get_or_build_combobox_candidates(palette.is_dark)
            });
            let raw_val = combobox_search.read(cx).value();
            let trimmed_val = raw_val.trim();
            let query_empty = trimmed_val.is_empty();
            let query = if query_empty {
                String::new()
            } else {
                trimmed_val.to_lowercase()
            };
            let filtered: Vec<&crate::ui::model::CachedComboboxCandidate> = candidates
                .iter()
                .filter(|c| {
                    query_empty
                        || c.title_lower.contains(&query)
                        || c.proj_name_lower.contains(&query)
                })
                .collect();

            let is_none = active_task_id.is_none();
            let open_elapsed = combobox_opened_at
                .map(|t| t.elapsed().as_secs_f32())
                .unwrap_or(1.0);
            let check_elapsed = active_task_swapped_at
                .map(|t| t.elapsed().as_secs_f32())
                .unwrap_or(1.0);
            let raw_check = (check_elapsed / 0.26).clamp(0.0, 1.0);
            if raw_check < 1.0 {
                window.request_animation_frame();
            }
            let check_t = 1.0 - (1.0 - raw_check).powi(3);

            let show_free_focus = query_empty || "free focus no task".contains(&query);
            let total_rows = (if show_free_focus { 1 } else { 0 }) + filtered.len();
            let clamped_hov = if total_rows == 0 {
                0
            } else {
                combobox_hovered_idx.min(total_rows - 1)
            };
            let hl_target = clamped_hov as f32;
            let hl_idx = spring(
                "combobox-hl-idx",
                hl_target,
                Spring::new(Duration::from_millis(180)).with_damping(0.88),
                window,
                cx,
            );
            if (hl_idx - hl_target).abs() > 0.005 {
                window.request_animation_frame();
            }

            let drop_clamped = drop_t.clamp(0.0, 1.0);
            let mut any_row_animating = false;
            let mut stagger_for = |row_idx: usize| -> (f32, f32) {
                let close_dx = (1.0 - drop_clamped) * 6.0;
                if !query_empty {
                    return (close_dx, drop_clamped);
                }
                let denom = (total_rows.max(10)) as f32;
                let delay_s = (row_idx as f32) * 0.033 * (10.0 / denom).sqrt();
                let raw = ((open_elapsed - delay_s) / 0.26).clamp(0.0, 1.0);
                if raw < 1.0 {
                    any_row_animating = true;
                }
                let eased = 1.0 - (1.0 - raw).powi(3);
                (
                    10.0 * (1.0 - eased) + close_dx,
                    (eased * drop_clamped).clamp(0.0, 1.0),
                )
            };

            let mut rows_inner = v_flex().relative().w_full().gap(px(0.));

            let mut row_cursor = 0usize;
            if show_free_focus {
                let (ml_px, row_op) = stagger_for(row_cursor);
                let idx_here = row_cursor;
                row_cursor += 1;
                let m_hov0 = model.clone();
                rows_inner = rows_inner.child(
                    h_flex()
                        .id("timer-drop-none")
                        .relative()
                        .w_full()
                        .h(px(44.))
                        .py(px(4.))
                        .when(ml_px.abs() > 0.05, |d| d.ml(px(ml_px)))
                        .when(row_op < 0.999, |d| d.opacity(row_op))
                        .flex_shrink_0()
                        .px(px(12.))
                        .rounded(px(8.))
                        .items_center()
                        .justify_between()
                        .cursor_pointer()
                        .active(|s| s.opacity(0.78))
                        .on_hover(move |hov, _, cx| {
                            if *hov {
                                m_hov0.update(cx, |m, cx| {
                                    if m.combobox_hovered_idx != idx_here {
                                        m.combobox_hovered_idx = idx_here;
                                        cx.notify();
                                    }
                                });
                            }
                        })
                        .on_click(move |_, _, cx| {
                            model_no_task.update(cx, |m, cx| m.select_active_task(None, cx));
                        })
                        .child(
                            div()
                                .text_size(px(13.))
                                .font_weight(gpui::FontWeight::NORMAL)
                                .text_color(if is_none {
                                    palette.fg_primary
                                } else {
                                    palette.fg_secondary
                                })
                                .child("No task · Free focus"),
                        )
                        .when(is_none, |r| {
                            r.child(
                                div()
                                    .relative()
                                    .top(px(3.0 * (1.0 - check_t)))
                                    .when(check_t < 0.999, |d| d.opacity(check_t))
                                    .child(lucide_icon(
                                        LucideIcon::Check,
                                        13.5,
                                        palette.fg_primary,
                                    )),
                            )
                        }),
                );
            }

            for cand in filtered {
                let tid = &cand.id;
                let drop_id = cand.drop_id.clone();
                let display_title = cand.display_title.clone();
                let dur_label = cand.dur_label.clone();
                let dot_col = cand.dot_color;
                let pinned = cand.pinned;
                let is_sel = active_task_id.as_deref() == Some(tid.as_str());
                let model_pick = model.clone();
                let m_hov = model.clone();
                let tid_clone = tid.clone();
                let idx_here = row_cursor;
                let (ml_px, row_op) = stagger_for(row_cursor);
                row_cursor += 1;
                rows_inner = rows_inner.child(
                    h_flex()
                        .id(drop_id)
                        .relative()
                        .w_full()
                        .h(px(44.))
                        .py(px(4.))
                        .when(ml_px.abs() > 0.05, |d| d.ml(px(ml_px)))
                        .when(row_op < 0.999, |d| d.opacity(row_op))
                        .flex_shrink_0()
                        .px(px(12.))
                        .rounded(px(8.))
                        .items_center()
                        .justify_between()
                        .gap(px(8.))
                        .cursor_pointer()
                        .active(|s| s.opacity(0.78))
                        .on_hover(move |hov, _, cx| {
                            if *hov {
                                m_hov.update(cx, |m, cx| {
                                    if m.combobox_hovered_idx != idx_here {
                                        m.combobox_hovered_idx = idx_here;
                                        cx.notify();
                                    }
                                });
                            }
                        })
                        .on_click(move |_, _, cx| {
                            model_pick.update(cx, |m, cx| {
                                let found =
                                    m.cached_tasks.iter().find(|t| t.id == tid_clone).cloned();
                                m.select_active_task(found, cx);
                            });
                        })
                        .child(
                            h_flex()
                                .flex_1()
                                .min_w(px(0.))
                                .gap(px(8.))
                                .items_center()
                                .child(
                                    div()
                                        .w(px(8.))
                                        .h(px(8.))
                                        .flex_shrink_0()
                                        .rounded_full()
                                        .bg(dot_col),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(0.))
                                        .truncate()
                                        .text_size(px(13.))
                                        .font_weight(gpui::FontWeight::NORMAL)
                                        .text_color(palette.fg_primary)
                                        .child(display_title),
                                ),
                        )
                        .child(
                            h_flex()
                                .flex_shrink_0()
                                .items_center()
                                .gap(px(6.))
                                .when(pinned, |r| {
                                    r.child(lucide_icon(LucideIcon::Pin, 11.0, palette.fg_muted))
                                })
                                .when_some(dur_label, |r, lbl| {
                                    r.child(
                                        div()
                                            .text_size(px(12.))
                                            .font_weight(gpui::FontWeight::NORMAL)
                                            .text_color(palette.fg_muted)
                                            .child(lbl),
                                    )
                                })
                                .when(is_sel, |r| {
                                    r.child(
                                        div()
                                            .relative()
                                            .top(px(3.0 * (1.0 - check_t)))
                                            .when(check_t < 0.999, |d| d.opacity(check_t))
                                            .child(lucide_icon(
                                                LucideIcon::Check,
                                                13.5,
                                                palette.fg_primary,
                                            )),
                                    )
                                }),
                        ),
                );
            }

            if any_row_animating {
                window.request_animation_frame();
            }

            if total_rows == 0 {
                rows_inner = rows_inner.child(
                    div()
                        .w_full()
                        .py(px(18.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(12.5))
                        .text_color(palette.fg_muted)
                        .child("No matching tasks — clear search"),
                );
            }

            let rows_container = div()
                .relative()
                .w_full()
                .pb(px(if total_rows > 5 { 14. } else { 0. }))
                .when(total_rows > 0, |c| {
                    c.child(
                        div()
                            .absolute()
                            .left(px(0.))
                            .right(px(0.))
                            .top(px(4.0 + hl_idx * 44.0))
                            .h(px(36.))
                            .rounded(px(8.))
                            .bg(with_alpha(palette.bg_muted, 0.92 * drop_clamped)),
                    )
                })
                .child(rows_inner);

            let has_cb_overflow = total_rows > 5;
            let rows_scroll = div()
                .id("timer-task-picker-list")
                .w_full()
                .max_h(px(244.))
                .overflow_y_scroll()
                .child(rows_container);
            let rows = with_scroll_fade_masks(
                rows_scroll,
                has_cb_overflow,
                has_cb_overflow,
                palette.bg_card,
                14.0,
                28.0,
            );

            let clear_target = if !query_empty { 1.0_f32 } else { 0.0_f32 };
            let clear_t = spring(
                "timer-cb-clear-open",
                clear_target,
                Spring::new(Duration::from_millis(160)).with_damping(0.88),
                window,
                cx,
            )
            .clamp(0.0, 1.0);
            if (clear_t - clear_target).abs() > 0.005 {
                window.request_animation_frame();
            }

            let search_clear_ent = combobox_search.clone();
            let m_backdrop = model.clone();
            this.when(menu_open, |el| {
                el.child(
                    div()
                        .id("timer-cb-backdrop")
                        .occlude()
                        .absolute()
                        .inset_0()
                        .on_mouse_down(gpui::MouseButton::Left, move |_, _, cx| {
                            cx.stop_propagation();
                            m_backdrop.update(cx, |m, cx| m.set_timer_task_menu_open(false, cx));
                        }),
                )
            })
            .child(
                liquid_glass_card(palette, 12.0)
                    .occlude()
                    .absolute()
                    .left(px(pad_x))
                    .top(px(
                        (if compact_h { 62. } else { 68. }) - (1.0 - drop_clamped) * 10.0
                    ))
                    .w(px(332.))
                    .p(px(8.))
                    .gap(px(6.))
                    .when(drop_clamped < 0.999, |d| d.opacity(drop_clamped))
                    .child(
                        h_flex()
                            .w_full()
                            .h(px(34.))
                            .px(px(10.))
                            .gap(px(8.))
                            .rounded(px(8.))
                            .bg(palette.bg_background)
                            .border_1()
                            .border_color(palette.border)
                            .items_center()
                            .child(lucide_icon(LucideIcon::Search, 14.0, palette.fg_muted))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .text_size(px(13.))
                                    .text_color(palette.fg_primary)
                                    .child(Input::new(combobox_search)),
                            )
                            .when(!query_empty || clear_t > 0.01, |bar| {
                                bar.child(
                                    div()
                                        .id("timer-cb-clear")
                                        .w(px(20.0 * clear_t))
                                        .h(px(20.))
                                        .overflow_hidden()
                                        .rounded(px(4.))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .when(clear_t < 0.999, |d| d.opacity(clear_t))
                                        .cursor_pointer()
                                        .hover(|s| s.bg(palette.bg_muted))
                                        .active(|s| s.opacity(0.76))
                                        .on_click(move |_, win, cx| {
                                            search_clear_ent.update(cx, |s, cx| {
                                                s.set_value("", win, cx);
                                            });
                                        })
                                        .child(lucide_icon(LucideIcon::X, 12.0, palette.fg_muted)),
                                )
                            }),
                    )
                    .child(rows),
            )
        })
}

#[allow(clippy::too_many_arguments)]
fn render_rolling_digit(
    pos: f32,
    vel: f32,
    radix: i32,
    fsize: f32,
    col_w: f32,
    color: gpui::Hsla,
    align_end: bool,
    align_bottom: bool,
    base_top: f32,
) -> impl IntoElement {
    const DIGITS: [&str; 10] = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"];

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

    let mut col = div().relative().w(px(col_w)).h_full().overflow_hidden();

    let has_blur = vel.abs() > 0.06;
    let blur_strength = ((vel.abs() - 0.06) / 0.65).clamp(0.0, 1.0);
    let dir = if vel > 0.0 { 1.0_f32 } else { -1.0_f32 };

    let offsets: &[i32] = if frac.abs() < 0.002 && !has_blur {
        &[0]
    } else if frac > 0.998 && !has_blur {
        &[1]
    } else {
        // Since frac = p - p.floor() is always in [0.0, 1.0), offset = -1 has rel in (-2.0, -1.0]
        // and is 100% clipped above the box; only [0, 1] can ever intersect the viewport.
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
