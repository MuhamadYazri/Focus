use std::time::Duration;

use gpui::{
    div, prelude::FluentBuilder as _, px, App, Entity, InteractiveElement, IntoElement,
    ParentElement, SharedString, StatefulInteractiveElement, Styled, Window,
};
use gpui_base::{h_flex, spring, v_flex, Spring};

use crate::service::timer::TimerMode;
use crate::ui::components::{
    chevron_icon, liquid_glass_card, pill_button, ButtonSize, ButtonVariant,
};
use crate::ui::model::FocusModel;
use crate::ui::state::{
    ensure_contrast_hex, parse_subtasks, timer_dropdown_candidates, truncate_chars,
};
use crate::ui::theme::{parse_hex_color, FocusPalette};

pub fn render_timer_tab(
    model: Entity<FocusModel>,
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
    struct ActiveSubtaskPill {
        task_id: String,
        next: Option<(String, String)>,
        step_num: usize,
        total: usize,
    }
    let active_subtask_pill_data: Option<ActiveSubtaskPill> =
        m.timer_state.active_task.as_ref().and_then(|t| {
            let subs = parse_subtasks(&t.subtasks_json);
            if subs.is_empty() {
                None
            } else {
                let total = subs.len();
                let next = subs
                    .iter()
                    .enumerate()
                    .find(|(_, s)| !s.completed)
                    .map(|(idx, s)| (idx + 1, (s.id.clone(), s.title.clone())));
                match next {
                    Some((step_num, pair)) => Some(ActiveSubtaskPill {
                        task_id: t.id.clone(),
                        next: Some(pair),
                        step_num,
                        total,
                    }),
                    None => Some(ActiveSubtaskPill {
                        task_id: t.id.clone(),
                        next: None,
                        step_num: total,
                        total,
                    }),
                }
            }
        });

    let menu_open = m.timer_task_menu_open;
    let candidates: Vec<(String, String, Option<i32>, String)> =
        timer_dropdown_candidates(&m.cached_tasks)
            .into_iter()
            .map(|t| {
                let color = t
                    .project_id
                    .as_deref()
                    .and_then(|pid| {
                        m.cached_projects
                            .iter()
                            .find(|p| p.id == pid && !p.is_deleted)
                    })
                    .map(|p| p.color.clone())
                    .unwrap_or_else(|| "#171513".to_string());
                (t.id.clone(), t.title.clone(), t.duration_minutes, color)
            })
            .collect();

    let total_secs = time_left as i32;

    let min_tens_pos = spring(
        "timer-wheel-min-tens",
        (total_secs / 600) as f32,
        Spring::new(Duration::from_millis(240)).with_damping(0.84),
        window,
        cx,
    );
    let min_ones_pos = spring(
        "timer-wheel-min-ones",
        (total_secs / 60) as f32,
        Spring::new(Duration::from_millis(240)).with_damping(0.84),
        window,
        cx,
    );
    let sec_tens_pos = spring(
        "timer-wheel-sec-tens",
        (total_secs / 10) as f32,
        Spring::new(Duration::from_millis(240)).with_damping(0.84),
        window,
        cx,
    );
    let sec_ones_pos = spring(
        "timer-wheel-sec-ones",
        total_secs as f32,
        Spring::new(Duration::from_millis(240)).with_damping(0.84),
        window,
        cx,
    );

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

    let min_fsize = ((vh - 240.0) * 0.44).clamp(132.0, 232.0);
    let sec_fsize = (min_fsize * 0.948).clamp(124.0, 220.0);
    let min_crop_mb = -(min_fsize * 0.24);

    v_flex()
        .w_full()
        .flex_1()
        .relative()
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
                        .child(
                            h_flex()
                                .id("timer-task-selector")
                                .max_w_full()
                                .gap(px(10.))
                                .items_center()
                                .cursor_pointer()
                                .on_click(move |_, _, cx| {
                                    model_menu_toggle.update(cx, |m, cx| {
                                        m.timer_task_menu_open = !m.timer_task_menu_open;
                                        cx.notify();
                                    });
                                })
                                .child(
                                    div()
                                        .min_w(px(0.))
                                        .truncate()
                                        .text_size(px(if compact_h { 24. } else { 28. }))
                                        .font_weight(gpui::FontWeight::MEDIUM)
                                        .text_color(palette.fg_primary)
                                        .child(active_title),
                                )
                                .child(
                                    div()
                                        .flex_shrink_0()
                                        .pt(px(3.))
                                        .child(chevron_icon(menu_open, palette.fg_muted)),
                                ),
                        )
                        .child(
                            div()
                                .max_w_full()
                                .truncate()
                                .text_size(px(14.))
                                .font_weight(gpui::FontWeight::NORMAL)
                                .text_color(palette.fg_secondary)
                                .child(subtitle),
                        )
                        .when_some(active_subtask_pill_data, |col, pill| {
                            let ActiveSubtaskPill {
                                task_id: tid,
                                next: next_opt,
                                step_num,
                                total,
                            } = pill;
                            let m_sub = model.clone();
                            col.child(match next_opt {
                                Some((sid, stitle)) => h_flex()
                                    .id("timer-active-subtask-pill")
                                    .mt(px(4.))
                                    .h(px(28.))
                                    .max_w(px(360.))
                                    .px(px(10.))
                                    .gap(px(8.))
                                    .rounded(px(8.))
                                    .bg(palette.bg_card)
                                    .border_1()
                                    .border_color(palette.border)
                                    .items_center()
                                    .cursor_pointer()
                                    .hover(|s| s.bg(palette.bg_muted))
                                    .on_click(move |_, _, cx| {
                                        m_sub.update(cx, |m, cx| m.toggle_subtask(&tid, &sid, cx));
                                    })
                                    .child(
                                        div()
                                            .w(px(12.))
                                            .h(px(12.))
                                            .flex_shrink_0()
                                            .rounded(px(3.))
                                            .border_1()
                                            .border_color(palette.fg_muted),
                                    )
                                    .child(
                                        div()
                                            .min_w(px(0.))
                                            .truncate()
                                            .text_size(px(12.))
                                            .text_color(palette.fg_primary)
                                            .child(format!(
                                                "Step {} of {} · {}",
                                                step_num, total, stitle
                                            )),
                                    )
                                    .into_any_element(),
                                None => h_flex()
                                    .id("timer-active-subtask-pill")
                                    .mt(px(4.))
                                    .h(px(28.))
                                    .px(px(10.))
                                    .gap(px(6.))
                                    .rounded(px(8.))
                                    .bg(palette.bg_card)
                                    .border_1()
                                    .border_color(palette.border)
                                    .items_center()
                                    .child(
                                        div()
                                            .text_size(px(12.))
                                            .text_color(palette.fg_secondary)
                                            .child(format!("All {} subtasks completed ✓", total)),
                                    )
                                    .into_any_element(),
                            })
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
        // 4. Floating Task Dropdown Popover (anchored under TaskSelector)
        .when(menu_open, |this| {
            let drop_t = spring(
                "timer-task-dropdown-open",
                1.0_f32,
                Spring::new(Duration::from_millis(240)).with_damping(0.75),
                window,
                cx,
            );
            let is_none = active_task_id.is_none();
            let card_bg_rgb = if palette.is_dark {
                (28, 26, 24)
            } else {
                (245, 242, 236)
            };
            let mut rows = v_flex()
                .id("timer-task-picker-list")
                .w_full()
                .max_h(px(220.))
                .overflow_y_scroll()
                .gap(px(4.))
                .pb(px(2.))
                .child(
                    h_flex()
                        .id("timer-drop-none")
                        .w_full()
                        .h(px(36.))
                        .flex_shrink_0()
                        .px(px(12.))
                        .rounded(px(8.))
                        .items_center()
                        .justify_between()
                        .cursor_pointer()
                        .bg(if is_none {
                            palette.primary
                        } else {
                            palette.bg_background
                        })
                        .when(!is_none, |d| d.hover(|s| s.bg(palette.bg_muted)))
                        .on_click(move |_, _, cx| {
                            model_no_task.update(cx, |m, cx| m.select_active_task(None, cx));
                        })
                        .child(
                            div()
                                .text_size(px(13.))
                                .font_weight(if is_none {
                                    gpui::FontWeight::MEDIUM
                                } else {
                                    gpui::FontWeight::NORMAL
                                })
                                .text_color(if is_none {
                                    palette.primary_fg
                                } else {
                                    palette.fg_secondary
                                })
                                .child("No task · Free focus"),
                        ),
                );

            for (tid, title, dur, hex) in candidates {
                let is_sel = active_task_id.as_deref() == Some(tid.as_str());
                let model_pick = model.clone();
                let tid_clone = tid.clone();
                let dot_col = if is_sel {
                    palette.primary_fg
                } else {
                    let guarded = ensure_contrast_hex(&hex, card_bg_rgb, 3.0, palette.is_dark);
                    parse_hex_color(&guarded)
                };
                rows = rows.child(
                    h_flex()
                        .id(SharedString::from(format!("timer-drop-{}", tid)))
                        .w_full()
                        .h(px(36.))
                        .flex_shrink_0()
                        .px(px(12.))
                        .rounded(px(8.))
                        .items_center()
                        .justify_between()
                        .cursor_pointer()
                        .bg(if is_sel {
                            palette.primary
                        } else {
                            gpui::hsla(0., 0., 0., 0.)
                        })
                        .when(!is_sel, |d| d.hover(|s| s.bg(palette.bg_muted)))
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
                                        .font_weight(if is_sel {
                                            gpui::FontWeight::MEDIUM
                                        } else {
                                            gpui::FontWeight::NORMAL
                                        })
                                        .text_color(if is_sel {
                                            palette.primary_fg
                                        } else {
                                            palette.fg_primary
                                        })
                                        .child(truncate_chars(&title, 24)),
                                ),
                        )
                        .when_some(dur, |r, d| {
                            r.child(
                                div()
                                    .text_size(px(12.))
                                    .font_weight(if is_sel {
                                        gpui::FontWeight::MEDIUM
                                    } else {
                                        gpui::FontWeight::NORMAL
                                    })
                                    .text_color(if is_sel {
                                        palette.primary_fg
                                    } else {
                                        palette.fg_muted
                                    })
                                    .child(format!("{}m", d)),
                            )
                        }),
                );
            }

            this.child(
                liquid_glass_card(palette, 12.0)
                    .occlude()
                    .absolute()
                    .left(px(pad_x))
                    .top(px(
                        (if compact_h { 62. } else { 68. }) + (1.0 - drop_t) * -6.0
                    ))
                    .w(px(320.))
                    .p(px(8.))
                    .gap(px(4.))
                    .opacity(drop_t.clamp(0.0, 1.0))
                    .child(
                        div()
                            .flex_shrink_0()
                            .px(px(8.))
                            .pt(px(4.))
                            .pb(px(2.))
                            .text_size(px(12.))
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(palette.fg_muted)
                            .child("Switch task"),
                    )
                    .child(rows),
            )
        })
}

#[allow(clippy::too_many_arguments)]
fn render_rolling_digit(
    pos: f32,
    radix: i32,
    fsize: f32,
    col_w: f32,
    color: gpui::Hsla,
    align_end: bool,
    align_bottom: bool,
    base_top: f32,
) -> impl IntoElement {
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

    for offset in -1..=1 {
        let rel = (offset as f32) - frac;
        let val = (-(base_i + offset)).rem_euclid(radix);
        let top_y = base_top + rel * roll_stride;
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
                .child(val.to_string()),
        );
    }

    col
}
