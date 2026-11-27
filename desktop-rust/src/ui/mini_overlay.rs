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

/// Renders the Mini Island interior (pinned 42px->34px drag header, animated task label collapse,
/// inline expand button, progress hairline, and staggered transport bar) inside the unified morphing shell.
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
    let label_t = 1.0 - smoothstep(0.0, 0.72, eff_idle);
    let label_full_w = (display_label.chars().count() as f32 * 7.8).clamp(36.0, 170.0);

    let h_e = smoothstep(0.18, 1.0, e);
    let arrow_t = smoothstep(0.18, 0.55, e);
    let div_t = smoothstep(0.42, 0.76, h_e);
    let t_start = smoothstep(0.48, 0.85, h_e);
    let t_side = smoothstep(0.55, 0.94, h_e);

    let model_drag = model.clone();
    let model_exp = model.clone();
    let model_reset = model.clone();
    let model_play = model.clone();
    let model_skip = model;

    v_flex()
        .size_full()
        .justify_start()
        .when(content_alpha < 0.999, |d| d.opacity(content_alpha))
        .child(
            // Pinned top header row (42px -> 34px in idle micro-pill, 0px jitter)
            h_flex()
                .id("mini-header-drag")
                .h(px(42.0 - 8.0 * eff_idle))
                .flex_shrink_0()
                .w_full()
                .px(px(16.0 - 4.0 * eff_idle))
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
                .child(
                    h_flex()
                        .gap(px(9.0 * label_t))
                        .items_center()
                        .child(div().w(px(8.)).h(px(8.)).rounded_full().bg(if is_running {
                            accent
                        } else {
                            with_alpha(accent, 0.76)
                        }))
                        .when(label_t > 0.01, |row| {
                            row.child(
                                div()
                                    .w(px(label_full_w * label_t))
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .when(label_t < 0.999, |d| d.opacity(label_t))
                                    .text_size(px(13.0))
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(palette.fg_primary)
                                    .child(display_label),
                            )
                        }),
                )
                .child(
                    h_flex()
                        .items_center()
                        .child(
                            div()
                                .min_w(px(44.))
                                .flex()
                                .justify_end()
                                .text_size(px(13.5))
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(palette.fg_primary)
                                .child(time_text),
                        )
                        .when(arrow_t > 0.01, |row| {
                            row.child(
                                div()
                                    .id("mini-expand-btn")
                                    .w(px(24.0 * arrow_t))
                                    .h(px(24.))
                                    .ml(px(6.0 * arrow_t))
                                    .overflow_hidden()
                                    .rounded_full()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .when(arrow_t < 0.999, |d| d.opacity(arrow_t))
                                    .text_size(px(12.))
                                    .text_color(palette.fg_secondary)
                                    .when(is_mini_mode, |btn| {
                                        btn.cursor_pointer()
                                            .hover(|s| {
                                                s.bg(palette.fill_secondary)
                                                    .text_color(palette.fg_primary)
                                            })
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
                                        LucideIcon::ArrowUpRight,
                                        13.0,
                                        palette.fg_secondary,
                                    )),
                            )
                        }),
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
                        // Staggered bottom transport bar unfolding downward with 2D fan-out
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
