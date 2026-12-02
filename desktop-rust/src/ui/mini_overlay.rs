use gpui::{
    canvas, div, prelude::FluentBuilder as _, px, Entity, InteractiveElement, IntoElement,
    MouseButton, ParentElement, SharedString, StatefulInteractiveElement, Styled,
    TransformationMatrix,
};
use gpui_base::h_flex;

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

/// Renders the exact Tauri MiniIsland 260x44 pill interior:
/// - Status dot + static fixed-width Clash Display countdown (0px tick jitter)
/// - Vertical hairline divider + truncated task/mode context label
/// - 32x32 SVG circular progress ring around 24x24 Play/Pause circle + Maximize2 Expand button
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
        expand_t: _,
        idle_t: _,
        content_alpha,
        center_x,
        top_y,
    } = props;

    let model_drag = model.clone();
    let model_exp = model.clone();
    let model_quick_play = model;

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

    // Quantize progress ring to 1% buckets for lightweight SVG painting
    let prog_pct = (prog.clamp(0.0, 1.0) * 100.0).round() as u32;
    let ring_r = 14.5_f32;
    let ring_circ = 2.0 * std::f32::consts::PI * ring_r;
    let ring_offset = ring_circ * (1.0 - (prog_pct as f32 / 100.0));
    let track_color = palette.border;
    let arc_color = dot_color;

    let track_svg_key = SharedString::new_static("mini-ring-track");
    let track_svg_bytes: &'static [u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32" fill="none"><circle cx="16" cy="16" r="14.5" stroke="black" stroke-width="1.75"/></svg>"#;

    let arc_svg_key = SharedString::from(format!("mini-ring-arc-{prog_pct}"));
    let arc_svg_str = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32" fill="none"><circle cx="16" cy="16" r="14.5" stroke="black" stroke-width="1.75" stroke-linecap="round" stroke-dasharray="{:.2}" stroke-dashoffset="{:.2}" transform="rotate(-90 16 16)"/></svg>"#,
        ring_circ, ring_offset
    );

    h_flex()
        .id("mini-header-drag")
        .size_full()
        .pl(px(14.))
        .pr(px(8.))
        .gap(px(10.))
        .items_center()
        .justify_between()
        .when(content_alpha < 0.999, |d| d.opacity(content_alpha))
        .when(is_mini_mode, |row| {
            row.cursor_grab().on_mouse_down(
                MouseButton::Left,
                move |ev: &gpui::MouseDownEvent, win, cx| {
                    if ev.click_count >= 2 {
                        model_drag.update(cx, |m, cx| m.toggle_mini_mode(false, cx));
                        return;
                    }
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
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_size(px(17.5))
                        .text_color(palette.fg_primary)
                        .child(div().w(px(12.)).flex().justify_center().child(m0))
                        .child(div().w(px(12.)).flex().justify_center().child(m1))
                        .child(
                            div()
                                .w(px(6.))
                                .flex()
                                .justify_center()
                                .text_size(px(15.))
                                .text_color(with_alpha(palette.fg_primary, 0.45))
                                .child(":"),
                        )
                        .child(div().w(px(12.)).flex().justify_center().child(s0))
                        .child(div().w(px(12.)).flex().justify_center().child(s1)),
                )
                .child(
                    div()
                        .w(px(1.))
                        .h(px(14.))
                        .flex_shrink_0()
                        .bg(palette.border),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .truncate()
                        .text_size(px(12.))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(palette.fg_secondary)
                        .child(display_label),
                ),
        )
        // Right: Play/Pause with 32x32 SVG progress ring + Maximize2 Expand button
        .child(
            h_flex()
                .flex_shrink_0()
                .items_center()
                .gap(px(4.))
                .child(
                    div()
                        .relative()
                        .w(px(32.))
                        .h(px(32.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            canvas(
                                |_, _, _| {},
                                move |bounds, _, window, cx| {
                                    let _ = window.paint_svg(
                                        bounds,
                                        track_svg_key.clone(),
                                        Some(track_svg_bytes),
                                        TransformationMatrix::unit(),
                                        track_color,
                                        cx,
                                    );
                                    if prog_pct > 0 {
                                        let _ = window.paint_svg(
                                            bounds,
                                            arc_svg_key.clone(),
                                            Some(arc_svg_str.as_bytes()),
                                            TransformationMatrix::unit(),
                                            arc_color,
                                            cx,
                                        );
                                    }
                                },
                            )
                            .absolute()
                            .inset_0(),
                        )
                        .child(
                            div()
                                .id("mini-quick-play-btn")
                                .relative()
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
                        ),
                )
                .child(
                    div()
                        .id("mini-expand-btn")
                        .w(px(28.))
                        .h(px(28.))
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
                                    model_exp.update(cx, |m, cx| m.toggle_mini_mode(false, cx));
                                })
                        })
                        .child(lucide_icon(
                            LucideIcon::Maximize2,
                            13.0,
                            palette.fg_secondary,
                        )),
                ),
        )
}
