use gpui::{
    div, prelude::FluentBuilder as _, px, Entity, InteractiveElement, IntoElement, MouseButton,
    ParentElement, SharedString, StatefulInteractiveElement, Styled,
};
use gpui_base::{h_flex, v_flex};

use crate::ui::components::{pill_button, ButtonSize, ButtonVariant};
use crate::ui::icons::{lucide_icon, LucideIcon};
use crate::ui::model::FocusModel;
use crate::ui::theme::{with_alpha, FocusPalette};

pub struct MiniIslandProps<'a> {
    pub model: Entity<FocusModel>,
    pub palette: &'a FocusPalette,
    pub accent: gpui::Hsla,
    pub is_mini_mode: bool,
    pub is_running: bool,
    pub prog: f32,
    pub display_label: String,
    pub time_text: String,
    pub expand_t: f32,
    pub idle_t: f32,
    pub content_alpha: f32,
    pub center_x: f32,
    pub top_y: f32,
}

pub fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Renders the Tauri-parity Mini Island interior:
/// - Static fixed-width Clash Display countdown digits (0px tick jitter)
/// - Status dot + countdown + vertical hairline divider + active task/mode label
/// - Inline Play/Pause circle + Maximize2 expand button
/// - 5s idle ghost dimming (opacity -> 0.42, instant wake on hover)
/// - Smooth hover-expanded progress bar + Reset / Start / Skip transport drawer
pub fn render_mini_island_content(props: MiniIslandProps<'_>) -> impl IntoElement {
    let MiniIslandProps {
        model,
        palette,
        accent,
        is_mini_mode,
        is_running,
        prog,
        display_label,
        time_text,
        expand_t,
        idle_t,
        content_alpha,
        center_x,
        top_y,
    } = props;

    let e = expand_t.clamp(0.0, 1.0);
    let eff_idle = (idle_t * (1.0 - e)).clamp(0.0, 1.0);
    // Ghost dimming to 0.42 opacity after 5s idle, waking cleanly to 1.0 on hover/interaction
    let ghost_opacity = content_alpha * (1.0 - 0.58 * eff_idle);
    let label_t = 1.0 - smoothstep(0.0, 0.72, eff_idle);
    let label_full_w = (display_label.chars().count() as f32 * 7.2).clamp(32.0, 136.0);

    let h_e = smoothstep(0.18, 1.0, e);
    let div_t = smoothstep(0.42, 0.76, h_e);
    let t_start = smoothstep(0.48, 0.85, h_e);
    let t_side = smoothstep(0.55, 0.94, h_e);

    let model_drag = model.clone();
    let model_exp = model.clone();
    let model_quick_play = model.clone();
    let model_reset = model.clone();
    let model_play = model.clone();
    let model_skip = model;

    // Split MM:SS into fixed-width digit slots so ticks never jitter horizontally
    let mut parts = time_text.split(':');
    let mins_str = parts.next().unwrap_or("00");
    let secs_str = parts.next().unwrap_or("00");
    let m0 = mins_str.chars().next().unwrap_or('0').to_string();
    let m1 = mins_str.chars().nth(1).unwrap_or('0').to_string();
    let s0 = secs_str.chars().next().unwrap_or('0').to_string();
    let s1 = secs_str.chars().nth(1).unwrap_or('0').to_string();

    let dot_color = if is_running {
        accent
    } else {
        palette.fg_muted
    };

    v_flex()
        .size_full()
        .justify_start()
        .when(ghost_opacity < 0.999, |d| d.opacity(ghost_opacity))
        .child(
            // Pinned top pill row (44px -> 36px in idle micro-pill)
            h_flex()
                .id("mini-header-drag")
                .h(px(44.0 - 8.0 * eff_idle))
                .flex_shrink_0()
                .w_full()
                .pl(px(14.0 - 2.0 * eff_idle))
                .pr(px(8.0))
                .gap(px(8.))
                .items_center()
                .justify_between()
                .when(is_mini_mode, |row| {
                    row.cursor_grab().on_mouse_down(
                        MouseButton::Left,
                        move |ev: &gpui::MouseDownEvent, win, cx| {
                            crate::ui::app::set_window_input_region(win, None);
                            crate::ui::app::set_x11_window_maximized(win, false);
                            model_drag.update(cx, |m, cx| {
                                if !m.is_mini_mode {
                                    return;
                                }
                                m.mini_drag_anchor = Some((
                                    f32::from(ev.position.x),
                                    f32::from(ev.position.y),
                                    center_x,
                                    top_y,
                                ));
                                cx.notify();
                            });
                        },
                    )
                })
                // Left: Status dot + static-width Clash Display countdown + divider + context label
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
                                .bg(dot_color),
                        )
                        .child(
                            h_flex()
                                .flex_shrink_0()
                                .items_center()
                                .font_family("Clash Display")
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_size(px(17.0))
                                .text_color(palette.fg_primary)
                                .child(
                                    div()
                                        .w(px(11.5))
                                        .flex()
                                        .justify_center()
                                        .child(m0),
                                )
                                .child(
                                    div()
                                        .w(px(11.5))
                                        .flex()
                                        .justify_center()
                                        .child(m1),
                                )
                                .child(
                                    div()
                                        .w(px(6.0))
                                        .flex()
                                        .justify_center()
                                        .text_size(px(14.5))
                                        .text_color(with_alpha(palette.fg_primary, 0.45))
                                        .child(":"),
                                )
                                .child(
                                    div()
                                        .w(px(11.5))
                                        .flex()
                                        .justify_center()
                                        .child(s0),
                                )
                                .child(
                                    div()
                                        .w(px(11.5))
                                        .flex()
                                        .justify_center()
                                        .child(s1),
                                ),
                        )
                        .when(label_t > 0.01, |row| {
                            row.child(
                                div()
                                    .w(px(1.))
                                    .h(px(14.))
                                    .flex_shrink_0()
                                    .bg(palette.border)
                                    .when(label_t < 0.999, |d| d.opacity(label_t)),
                            )
                            .child(
                                div()
                                    .w(px(label_full_w * label_t))
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .when(label_t < 0.999, |d| d.opacity(label_t))
                                    .text_size(px(12.0))
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(palette.fg_secondary)
                                    .child(display_label),
                            )
                        }),
                )
                // Right: Inline Play/Pause circle + Maximize2 Expand button
                .child(
                    h_flex()
                        .flex_shrink_0()
                        .items_center()
                        .gap(px(4.))
                        .child(
                            div()
                                .id("mini-quick-play-btn")
                                .w(px(24.))
                                .h(px(24.))
                                .rounded_full()
                                .bg(palette.primary)
                                .flex()
                                .items_center()
                                .justify_center()
                                .when(is_mini_mode, |btn| {
                                    btn.cursor_pointer()
                                        .hover(|s| s.bg(palette.primary_hover))
                                        .active(|s| s.opacity(0.8))
                                        .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                            cx.stop_propagation();
                                        })
                                        .on_click(move |_, _, cx| {
                                            model_quick_play
                                                .update(cx, |m, cx| m.toggle_timer(cx));
                                        })
                                })
                                .child(lucide_icon(
                                    if is_running {
                                        LucideIcon::Pause
                                    } else {
                                        LucideIcon::Play
                                    },
                                    11.0,
                                    palette.primary_fg,
                                )),
                        )
                        .child(
                            div()
                                .id("mini-expand-btn")
                                .w(px(26.))
                                .h(px(26.))
                                .rounded_full()
                                .flex()
                                .items_center()
                                .justify_center()
                                .when(is_mini_mode, |btn| {
                                    btn.cursor_pointer()
                                        .hover(|s| s.bg(palette.fill_secondary))
                                        .active(|s| s.opacity(0.75))
                                        .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                            cx.stop_propagation();
                                        })
                                        .on_click(move |_, _, cx| {
                                            model_exp.update(cx, |m, cx| {
                                                m.toggle_mini_mode(false, cx)
                                            });
                                        })
                                })
                                .child(lucide_icon(
                                    LucideIcon::Maximize2,
                                    13.0,
                                    palette.fg_secondary,
                                )),
                        ),
                ),
        )
        .when(div_t > 0.01, |this| {
            this.child(
                v_flex()
                    .w_full()
                    .px(px(14.))
                    .pt(px(2.))
                    .gap(px(2.))
                    .child(
                        // Session progress hairline
                        div()
                            .w_full()
                            .h(px(2.))
                            .rounded_full()
                            .bg(palette.fill_secondary)
                            .overflow_hidden()
                            .when(div_t < 0.999, |d| d.opacity(div_t))
                            .child(
                                div()
                                    .h_full()
                                    .w(gpui::relative(prog))
                                    .rounded_full()
                                    .bg(accent),
                            ),
                    )
                    .child(
                        // Staggered bottom transport bar unfolding downward
                        h_flex()
                            .w_full()
                            .justify_center()
                            .items_start()
                            .gap(px(2.0 + 12.0 * t_side))
                            .child(
                                div()
                                    .when(t_side < 0.999, |d| d.opacity(t_side))
                                    .mt(px(11.0 * t_side))
                                    .child(pill_button(
                                        "mini-btn-reset",
                                        "Reset",
                                        ButtonVariant::Ghost,
                                        ButtonSize::Sm,
                                        *palette,
                                        move |_, _, cx| {
                                            model_reset.update(cx, |m, cx| m.restart_timer(cx));
                                        },
                                    )),
                            )
                            .child(
                                div()
                                    .when(t_start < 0.999, |d| d.opacity(t_start))
                                    .mt(px(11.0 * t_start))
                                    .child(pill_button(
                                        "mini-btn-play",
                                        SharedString::from(if is_running {
                                            "Pause"
                                        } else {
                                            "Start"
                                        }),
                                        ButtonVariant::Primary,
                                        ButtonSize::Sm,
                                        *palette,
                                        move |_, _, cx| {
                                            model_play.update(cx, |m, cx| m.toggle_timer(cx));
                                        },
                                    )),
                            )
                            .child(
                                div()
                                    .when(t_side < 0.999, |d| d.opacity(t_side))
                                    .mt(px(11.0 * t_side))
                                    .child(pill_button(
                                        "mini-btn-skip",
                                        "Skip",
                                        ButtonVariant::Ghost,
                                        ButtonSize::Sm,
                                        *palette,
                                        move |_, _, cx| {
                                            model_skip.update(cx, |m, cx| m.skip_timer(cx));
                                        },
                                    )),
                            ),
                    ),
            )
        })
}
