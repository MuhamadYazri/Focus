use std::time::Duration;

use gpui::{
    canvas, div, hsla, linear_color_stop, linear_gradient, point, prelude::FluentBuilder as _, px,
    App, BoxShadow, ClickEvent, Div, ElementId, InteractiveElement, IntoElement, ParentElement,
    PathBuilder, SharedString, StatefulInteractiveElement, Styled, Window,
};
use gpui_base::{h_flex, spring, Button, Checkbox, CheckboxState, Spring, Switch};

use crate::ui::icons::{lucide_icon, LucideIcon};
use crate::ui::theme::{rgba_u8, with_alpha, FocusPalette};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonVariant {
    Primary,
    Secondary,
    Ghost,
    Destructive,
    DangerFilled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonSize {
    Sm,
    Default,
    Lg,
}

pub fn with_scroll_fade_masks(
    scroll_el: impl IntoElement,
    show_top: bool,
    show_bottom: bool,
    fade_color: gpui::Hsla,
    top_h: f32,
    bottom_h: f32,
) -> Div {
    div()
        .relative()
        .w_full()
        .flex()
        .flex_col()
        .overflow_hidden()
        .child(scroll_el)
        .when(show_top, |wrap| {
            wrap.child(
                div()
                    .absolute()
                    .left(px(0.))
                    .right(px(0.))
                    .top(px(0.))
                    .h(px(top_h))
                    .bg(linear_gradient(
                        180.0,
                        linear_color_stop(fade_color, 0.0),
                        linear_color_stop(with_alpha(fade_color, 0.0), 1.0),
                    )),
            )
        })
        .when(show_bottom, |wrap| {
            wrap.child(
                div()
                    .absolute()
                    .left(px(0.))
                    .right(px(0.))
                    .bottom(px(0.))
                    .h(px(bottom_h))
                    .bg(linear_gradient(
                        180.0,
                        linear_color_stop(with_alpha(fade_color, 0.0), 0.0),
                        linear_color_stop(fade_color, 1.0),
                    )),
            )
        })
}

pub fn liquid_glass_card(palette: FocusPalette, radius: f32) -> Div {
    let base = div()
        .bg(palette.bg_card)
        .border_1()
        .border_color(palette.border)
        .rounded(px(radius));
    if palette.is_dark {
        base
    } else {
        base.shadow(vec![BoxShadow {
            color: rgba_u8(23, 21, 19, 14),
            offset: point(px(0.), px(4.)),
            blur_radius: px(14.),
            spread_radius: px(0.),
            inset: false,
        }])
    }
}

pub fn external_arrow_icon(color: gpui::Hsla) -> impl IntoElement {
    lucide_icon(LucideIcon::ArrowUpRight, 13.0, color)
}

pub fn chevron_icon(up: bool, color: gpui::Hsla) -> impl IntoElement {
    lucide_icon(
        if up {
            LucideIcon::ChevronUp
        } else {
            LucideIcon::ChevronDown
        },
        13.0,
        color,
    )
}

fn glyph_to_lucide(label: &str) -> Option<LucideIcon> {
    match label {
        "+" => Some(LucideIcon::Plus),
        "−" | "-" => Some(LucideIcon::Minus),
        "‹" => Some(LucideIcon::ChevronLeft),
        "›" => Some(LucideIcon::ChevronRight),
        "×" => Some(LucideIcon::X),
        "✓" => Some(LucideIcon::Check),
        _ => None,
    }
}

// From Uiverse.io by shah1345 - https://uiverse.io/shah1345/spicy-liger-32
// MIT License, Copyright (c) shah1345 (Shah Newaz)
type ButtonClickHandler = std::rc::Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct SpicyLigerButton {
    id: ElementId,
    label: SharedString,
    variant: ButtonVariant,
    size: ButtonSize,
    palette: FocusPalette,
    style: gpui::StyleRefinement,
    on_click: ButtonClickHandler,
}

impl gpui::Styled for SpicyLigerButton {
    fn style(&mut self) -> &mut gpui::StyleRefinement {
        &mut self.style
    }
}

pub fn mix_rgb(a: gpui::Hsla, b: gpui::Hsla, t: f32) -> gpui::Hsla {
    let t = t.clamp(0.0, 1.0);
    let ra = gpui::Rgba::from(a);
    let rb = gpui::Rgba::from(b);
    gpui::Hsla::from(gpui::Rgba {
        r: ra.r + (rb.r - ra.r) * t,
        g: ra.g + (rb.g - ra.g) * t,
        b: ra.b + (rb.b - ra.b) * t,
        a: ra.a + (rb.a - ra.a) * t,
    })
}

pub fn tactile_3d_lip_height(size: ButtonSize) -> f32 {
    match size {
        ButtonSize::Sm => 2.5_f32,
        ButtonSize::Default => 3.0_f32,
        ButtonSize::Lg => 4.0_f32,
    }
}

pub fn neumorphic_button_shadows(
    size: ButtonSize,
    variant: ButtonVariant,
    palette: FocusPalette,
    inset: bool,
    is_dark_surface: bool,
) -> Vec<BoxShadow> {
    if matches!(variant, ButtonVariant::Ghost) {
        return Vec::new();
    }
    let lip_h = tactile_3d_lip_height(size);
    let active_lip_h = if inset { 1.0_f32 } else { lip_h };
    let lip_color = if is_dark_surface {
        if palette.is_dark && matches!(variant, ButtonVariant::Primary) {
            rgba_u8(184, 176, 163, 255) // #B8B0A3
        } else if matches!(variant, ButtonVariant::DangerFilled) {
            rgba_u8(122, 36, 23, 255) // #7A2417
        } else if palette.is_dark {
            rgba_u8(16, 15, 13, 255) // #100F0D
        } else {
            rgba_u8(8, 7, 6, 255) // #080706
        }
    } else if palette.is_dark {
        rgba_u8(16, 15, 13, 255) // #100F0D
    } else {
        rgba_u8(207, 200, 188, 255) // #CFC8BC
    };
    let top_rim_col =
        if is_dark_surface && !(palette.is_dark && matches!(variant, ButtonVariant::Primary)) {
            rgba_u8(255, 255, 255, 48)
        } else {
            rgba_u8(255, 255, 255, 210)
        };
    let ambient_alpha = if inset {
        if palette.is_dark {
            40
        } else {
            14
        }
    } else if palette.is_dark {
        90
    } else {
        28
    };
    vec![
        // Layer 1: Hard-edge 3D bottom keycap lip
        BoxShadow {
            color: lip_color,
            offset: point(px(0.), px(active_lip_h)),
            blur_radius: px(0.),
            spread_radius: px(0.),
            inset: false,
        },
        // Layer 2: Soft ambient drop shadow underneath the lip
        BoxShadow {
            color: rgba_u8(0, 0, 0, ambient_alpha),
            offset: point(px(0.), px(active_lip_h + 2.0)),
            blur_radius: px(if inset { 3.0 } else { 6.0 }),
            spread_radius: px(0.),
            inset: false,
        },
        // Layer 3: Crisp 1px top inner specular rim highlight
        BoxShadow {
            color: top_rim_col,
            offset: point(px(0.), px(1.0)),
            blur_radius: px(0.),
            spread_radius: px(0.),
            inset: true,
        },
    ]
}

#[allow(clippy::too_many_arguments)]
fn paint_clipped_wave_dome(
    x0: f32,
    y0: f32,
    w: f32,
    h: f32,
    radius: f32,
    t: f32,
    center_frac: f32,
    color: gpui::Hsla,
    window: &mut Window,
) {
    if t <= 0.001 || w <= 1.0 || h <= 1.0 {
        return;
    }
    let r = (radius - 0.25).min(w * 0.5).min(h * 0.5).max(0.0);
    let dome_h = h * 0.44;
    let span_x = (w * 0.78).max(1.0);
    let center_x = w * center_frac;
    const STEPS: usize = 32;
    let mut top_pts: [(f32, f32); STEPS + 1] = [(0.0, 0.0); STEPS + 1];
    let mut bot_pts: [(f32, f32); STEPS + 1] = [(0.0, 0.0); STEPS + 1];
    let mut any_visible = false;

    for i in 0..=STEPS {
        let x_rel = (i as f32 / STEPS as f32) * w;
        let dx_corner = if x_rel < r {
            r - x_rel
        } else if x_rel > w - r {
            x_rel - (w - r)
        } else {
            0.0
        };
        let dy_corner = r - (r * r - dx_corner * dx_corner).max(0.0).sqrt();
        let y_top_bound = dy_corner;
        let y_bot_bound = (h - dy_corner).max(y_top_bound);

        let u = ((x_rel - center_x) / span_x).clamp(-1.0, 1.0);
        let arch = 1.0 - u * u;
        let raw_y = h * (1.0 - t) + dome_h * (1.0 - t) * (1.0 - arch) - dome_h * t * arch;
        let y_top = raw_y.clamp(y_top_bound, y_bot_bound);
        if y_bot_bound - y_top > 0.10 {
            any_visible = true;
        }
        top_pts[i] = (x0 + x_rel, y0 + y_top);
        bot_pts[i] = (x0 + x_rel, y0 + y_bot_bound);
    }

    if !any_visible {
        return;
    }

    let mut builder = PathBuilder::fill();
    builder.move_to(point(px(top_pts[0].0), px(top_pts[0].1)));
    for &(px_x, px_y) in &top_pts[1..] {
        builder.line_to(point(px(px_x), px(px_y)));
    }
    for &(px_x, px_y) in bot_pts.iter().rev() {
        builder.line_to(point(px(px_x), px(px_y)));
    }
    builder.close();
    if let Ok(path) = builder.build() {
        window.paint_path(path, color);
    }
}

impl gpui::RenderOnce for SpicyLigerButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let icon_opt = glyph_to_lucide(self.label.as_ref());
        let is_single_char = icon_opt.is_some() || self.label.chars().count() <= 1;
        let (h, px_pad, font_sz, icon_sz, radius) = match self.size {
            ButtonSize::Sm => (
                28.0_f32,
                if is_single_char { 0.0 } else { 12.0 },
                12.0_f32,
                13.0_f32,
                6.0_f32,
            ),
            ButtonSize::Default => (
                34.0_f32,
                if is_single_char { 0.0 } else { 16.0 },
                13.0_f32,
                14.0_f32,
                8.0_f32,
            ),
            ButtonSize::Lg => (
                44.0_f32,
                if is_single_char { 0.0 } else { 22.0 },
                13.5_f32,
                15.0_f32,
                8.0_f32,
            ),
        };

        let hover_state_id = gpui::ElementId::NamedChild(
            std::sync::Arc::new(self.id.clone()),
            SharedString::from("spicy-hover"),
        );
        let hovered_entity = window.use_keyed_state(hover_state_id, cx, |_, _| false);
        let is_hovered = *hovered_entity.read(cx);

        let wave_target = if is_hovered { 1.0_f32 } else { 0.0_f32 };
        let wave_spring_id = SharedString::from(format!("{:?}-spicy-wave", self.id));
        let wave_t = spring(
            wave_spring_id,
            wave_target,
            Spring::new(Duration::from_millis(190)).with_damping(0.90),
            window,
            cx,
        )
        .clamp(0.0, 1.0);
        let norm_t = (wave_t / 0.97).clamp(0.0, 1.0);

        let is_primary = matches!(self.variant, ButtonVariant::Primary);
        let is_primary_or_sec = matches!(
            self.variant,
            ButtonVariant::Primary | ButtonVariant::Secondary
        );
        let sel_target = if is_primary { 1.0_f32 } else { 0.0_f32 };
        let sel_spring_id = SharedString::from(format!("{:?}-spicy-sel", self.id));
        let sel_t = spring(
            sel_spring_id,
            sel_target,
            Spring::new(Duration::from_millis(190)).with_damping(0.88),
            window,
            cx,
        )
        .clamp(0.0, 1.0);
        if (wave_t - wave_target).abs() > 0.005 || (sel_t - sel_target).abs() > 0.005 {
            window.request_animation_frame();
        }
        let sel_norm_t = (sel_t / 0.97).clamp(0.0, 1.0);
        let sel_before_t = (sel_norm_t * 1.14).clamp(0.0, 1.0);
        let sel_after_t = ((sel_norm_t - 0.05) / 0.95).clamp(0.0, 1.0);

        let palette = self.palette;
        let (base_bg, base_fg, base_border, wave_col, hover_fg, hover_border) = if is_primary_or_sec
        {
            let pri_wave = if palette.is_dark {
                rgba_u8(214, 122, 46, 255)
            } else {
                rgba_u8(200, 109, 30, 255)
            };
            let (sec_wave, sec_hover_fg) = if palette.is_dark {
                (rgba_u8(62, 57, 51, 255), palette.fg_primary)
            } else {
                (rgba_u8(74, 68, 61, 255), rgba_u8(250, 248, 244, 255))
            };
            let locking_from_hover =
                is_primary && !is_hovered && norm_t > 0.01 && sel_norm_t < 0.999;
            let rest_unselected_bg = if locking_from_hover {
                sec_wave
            } else {
                palette.bg_card
            };
            let bg = mix_rgb(
                rest_unselected_bg,
                palette.primary,
                ((sel_after_t - 0.85) / 0.15).clamp(0.0, 1.0),
            );
            let fg = if locking_from_hover {
                palette.primary_fg
            } else {
                mix_rgb(
                    palette.fg_primary,
                    palette.primary_fg,
                    ((sel_norm_t - 0.15) / 0.65).clamp(0.0, 1.0),
                )
            };
            let border = mix_rgb(palette.border, palette.primary, sel_norm_t);
            let use_pri_hover = is_hovered && sel_t > 0.85;
            let wave = if use_pri_hover { pri_wave } else { sec_wave };
            let h_fg = if use_pri_hover {
                rgba_u8(255, 255, 255, 255)
            } else {
                sec_hover_fg
            };
            (bg, fg, border, wave, h_fg, wave)
        } else {
            match self.variant {
                ButtonVariant::Ghost => (
                    hsla(0., 0., 0., 0.),
                    palette.fg_secondary,
                    hsla(0., 0., 0., 0.),
                    palette.fill_secondary,
                    palette.fg_primary,
                    palette.border,
                ),
                ButtonVariant::Destructive => (
                    palette.bg_card,
                    palette.destructive,
                    palette.border,
                    palette.destructive,
                    rgba_u8(255, 255, 255, 255),
                    palette.destructive,
                ),
                ButtonVariant::DangerFilled => {
                    let dark_red = rgba_u8(152, 48, 30, 255);
                    (
                        palette.destructive,
                        rgba_u8(255, 255, 255, 255),
                        palette.destructive,
                        dark_red,
                        rgba_u8(255, 255, 255, 255),
                        dark_red,
                    )
                }
                ButtonVariant::Primary | ButtonVariant::Secondary => unreachable!(),
            }
        };

        let fg = mix_rgb(base_fg, hover_fg, ((norm_t - 0.15) / 0.65).clamp(0.0, 1.0));
        let border_col = mix_rgb(base_border, hover_border, norm_t);
        let is_dark_rest = palette.is_dark
            || matches!(
                self.variant,
                ButtonVariant::Primary | ButtonVariant::DangerFilled
            );
        let is_dark_active = is_dark_rest || norm_t > 0.25;
        let rest_shadows =
            neumorphic_button_shadows(self.size, self.variant, palette, false, is_dark_rest);
        let active_shadows =
            neumorphic_button_shadows(self.size, self.variant, palette, true, is_dark_active);

        let before_t = (norm_t * 1.16).clamp(0.0, 1.0);
        let after_t = ((norm_t - 0.06) / 0.94).clamp(0.0, 1.0);
        let before_bg = mix_rgb(
            with_alpha(palette.fg_primary, 0.08),
            with_alpha(wave_col, 0.44),
            before_t,
        );

        let effective_bg = mix_rgb(base_bg, wave_col, ((after_t - 0.85) / 0.15).clamp(0.0, 1.0));
        let on_click = self.on_click;
        let hovered_for_cb = hovered_entity.clone();
        let hovered_for_click = hovered_entity;

        let press_dy = (tactile_3d_lip_height(self.size) - 1.0).max(0.0);
        let mut btn = Button::new(self.id)
            .relative()
            .overflow_hidden()
            .h(px(h))
            .when(is_single_char, |b| b.min_w(px(h)).w(px(h)))
            .px(px(px_pad))
            .rounded(px(radius))
            .bg(effective_bg)
            .shadow(rest_shadows)
            .text_color(fg)
            .text_size(px(font_sz))
            .font_weight(gpui::FontWeight::MEDIUM)
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .on_hover(move |hovered, _, cx| {
                hovered_for_cb.update(cx, |v, cx| {
                    if *v != *hovered {
                        *v = *hovered;
                        cx.notify();
                    }
                });
            })
            .active(move |s| s.top(px(press_dy)).shadow(active_shadows.clone()))
            .on_click(move |ev, win, cx| {
                hovered_for_click.update(cx, |v, _| *v = false);
                on_click(ev, win, cx);
            });

        let locking_from_hover = is_primary && !is_hovered && norm_t > 0.01 && sel_norm_t < 0.999;
        let show_sel_wave = is_primary_or_sec && sel_before_t > 0.001 && sel_after_t < 0.999;
        let show_hov_wave = !locking_from_hover && before_t > 0.001 && after_t < 0.999;
        if show_sel_wave || show_hov_wave {
            let sel_before_col = with_alpha(palette.primary, 0.38);
            let sel_after_col = palette.primary;
            let paint_hov_under_sel = is_primary && !is_hovered;
            btn = btn.child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _| {
                        let x0 = f32::from(bounds.origin.x);
                        let y0 = f32::from(bounds.origin.y);
                        let bw = f32::from(bounds.size.width);
                        let bh = f32::from(bounds.size.height);
                        if paint_hov_under_sel && show_hov_wave {
                            paint_clipped_wave_dome(
                                x0, y0, bw, bh, radius, before_t, 0.50, before_bg, window,
                            );
                            paint_clipped_wave_dome(
                                x0, y0, bw, bh, radius, after_t, 0.55, wave_col, window,
                            );
                        }
                        if show_sel_wave {
                            paint_clipped_wave_dome(
                                x0,
                                y0,
                                bw,
                                bh,
                                radius,
                                sel_before_t,
                                0.50,
                                sel_before_col,
                                window,
                            );
                            paint_clipped_wave_dome(
                                x0,
                                y0,
                                bw,
                                bh,
                                radius,
                                sel_after_t,
                                0.55,
                                sel_after_col,
                                window,
                            );
                        }
                        if !paint_hov_under_sel && show_hov_wave {
                            paint_clipped_wave_dome(
                                x0, y0, bw, bh, radius, before_t, 0.50, before_bg, window,
                            );
                            paint_clipped_wave_dome(
                                x0, y0, bw, bh, radius, after_t, 0.55, wave_col, window,
                            );
                        }
                    },
                )
                .absolute()
                .inset_0(),
            );
        }

        let content = div()
            .relative()
            .flex()
            .items_center()
            .justify_center()
            .child(if let Some(icon) = icon_opt {
                lucide_icon(icon, icon_sz, fg).into_any_element()
            } else {
                div().child(self.label).into_any_element()
            });

        let border_overlay = div()
            .absolute()
            .inset_0()
            .rounded(px(radius))
            .border_1()
            .border_color(border_col);

        btn = btn.child(content).child(border_overlay);
        gpui::Refineable::refine(btn.style(), &self.style);
        btn
    }
}

pub fn pill_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    variant: ButtonVariant,
    size: ButtonSize,
    palette: FocusPalette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> SpicyLigerButton {
    SpicyLigerButton {
        id: id.into(),
        label: label.into(),
        variant,
        size,
        palette,
        style: gpui::StyleRefinement::default(),
        on_click: std::rc::Rc::new(on_click),
    }
}

pub fn disabled_pill_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    size: ButtonSize,
    palette: FocusPalette,
) -> gpui::Stateful<Div> {
    let label: SharedString = label.into();
    let icon_opt = glyph_to_lucide(label.as_ref());
    let is_single_char = icon_opt.is_some() || label.chars().count() <= 1;
    let (h, px_pad, font_sz, icon_sz, radius) = match size {
        ButtonSize::Sm => (
            28.0,
            if is_single_char { 0.0 } else { 12.0 },
            12.0,
            13.0,
            6.0,
        ),
        ButtonSize::Default => (
            34.0,
            if is_single_char { 0.0 } else { 16.0 },
            13.0,
            14.0,
            8.0,
        ),
        ButtonSize::Lg => (
            44.0,
            if is_single_char { 0.0 } else { 22.0 },
            13.5,
            15.0,
            8.0,
        ),
    };
    let base = div()
        .id(id)
        .h(px(h))
        .when(is_single_char, |b| b.min_w(px(h)).w(px(h)))
        .px(px(px_pad))
        .rounded(px(radius))
        .bg(palette.bg_card)
        .border_1()
        .border_color(palette.border)
        .shadow(neumorphic_button_shadows(
            size,
            ButtonVariant::Secondary,
            palette,
            false,
            palette.is_dark,
        ))
        .opacity(0.38)
        .text_color(palette.fg_muted)
        .text_size(px(font_sz))
        .font_weight(gpui::FontWeight::MEDIUM)
        .flex()
        .items_center()
        .justify_center()
        .cursor_default();
    if let Some(icon) = icon_opt {
        base.child(lucide_icon(icon, icon_sz, palette.fg_muted))
    } else {
        base.child(label)
    }
}

#[allow(clippy::too_many_arguments)]
pub fn segmented_pills(
    id: impl Into<SharedString>,
    labels: &[&'static str],
    selected_idx: usize,
    item_width: f32,
    height: f32,
    palette: FocusPalette,
    window: &mut Window,
    cx: &mut App,
    on_select: impl Fn(usize, &mut Window, &mut App) + Clone + 'static,
) -> impl IntoElement {
    let base_id: SharedString = id.into();
    let pad = 3.0_f32;
    let target_x = pad + (selected_idx as f32) * item_width;
    let spring_x = spring(
        SharedString::from(format!("{}-spring-x", base_id)),
        target_x,
        Spring::new(Duration::from_millis(320)).with_damping(0.68),
        window,
        cx,
    );
    let total_w = pad * 2.0 + item_width * (labels.len() as f32);

    let mut row = h_flex()
        .relative()
        .size_full()
        .px(px(pad - 1.0))
        .items_center();

    for (idx, &lbl) in labels.iter().enumerate() {
        let is_sel = idx == selected_idx;
        let cb = on_select.clone();
        let btn_id = SharedString::from(format!("{}-item-{}", base_id, idx));
        let hov_state_id = SharedString::from(format!("{}-item-hov-{}", base_id, idx));
        let hov_ent = window.use_keyed_state(hov_state_id, cx, |_, _| false);
        let is_hov = *hov_ent.read(cx);
        let hov_t = spring(
            SharedString::from(format!("{}-item-hov-sp-{}", base_id, idx)),
            if is_hov && !is_sel { 1.0_f32 } else { 0.0_f32 },
            Spring::new(Duration::from_millis(180)).with_damping(0.86),
            window,
            cx,
        )
        .clamp(0.0, 1.0);
        let thumb_cx = spring_x + item_width * 0.5;
        let item_cx = pad + (idx as f32) * item_width + item_width * 0.5;
        let sel_prox = (1.0 - ((thumb_cx - item_cx).abs() / item_width)).clamp(0.0, 1.0);
        let base_txt_col = mix_rgb(palette.fg_secondary, palette.fg_primary, hov_t * 0.85);
        let txt_col = mix_rgb(base_txt_col, palette.primary_fg, sel_prox);
        let item_bg = with_alpha(palette.fill_secondary, hov_t * 0.55 * (1.0 - sel_prox));
        let hov_for_cb = hov_ent.clone();

        row = row.child(
            div()
                .id(btn_id)
                .w(px(item_width))
                .h(px(height - pad * 2.0))
                .rounded(px(6.))
                .bg(item_bg)
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .text_size(px(12.5))
                .font_weight(if is_sel {
                    gpui::FontWeight::MEDIUM
                } else {
                    gpui::FontWeight::NORMAL
                })
                .text_color(txt_col)
                .on_hover(move |hovered, _, cx| {
                    hov_for_cb.update(cx, |v, cx| {
                        if *v != *hovered {
                            *v = *hovered;
                            cx.notify();
                        }
                    });
                })
                .active(|s| s.opacity(0.76))
                .on_click(move |_, win, cx| cb(idx, win, cx))
                .child(lbl),
        );
    }

    div()
        .id(base_id)
        .relative()
        .w(px(total_w))
        .h(px(height))
        .px(px(2.))
        .pt(px(2.))
        .pb(px(4.))
        .rounded(px(8.))
        .bg(palette.bg_card)
        .border_1()
        .border_color(palette.border)
        .child(
            // Sliding GPU-animated 6px thumb (nested inside 8px outer track)
            div()
                .absolute()
                .left(px(spring_x - 1.0))
                .top(px(pad - 1.0))
                .w(px(item_width))
                .h(px(height - pad * 2.0))
                .rounded(px(6.))
                .bg(palette.primary)
                .shadow(vec![
                    BoxShadow {
                        color: if palette.is_dark {
                            rgba_u8(184, 176, 163, 255)
                        } else {
                            rgba_u8(8, 7, 6, 255)
                        },
                        offset: point(px(0.), px(2.)),
                        blur_radius: px(0.),
                        spread_radius: px(0.),
                        inset: false,
                    },
                    BoxShadow {
                        color: rgba_u8(255, 255, 255, 48),
                        offset: point(px(0.), px(1.)),
                        blur_radius: px(0.),
                        spread_radius: px(0.),
                        inset: true,
                    },
                ]),
        )
        .child(row)
}

pub fn apple_switch(
    id: impl Into<SharedString>,
    checked: bool,
    palette: FocusPalette,
    window: &mut Window,
    cx: &mut App,
    on_change: impl Fn(bool, &ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let base_id: SharedString = id.into();
    let knob_x = spring(
        SharedString::from(format!("{}-knob", base_id)),
        if checked { 21.0_f32 } else { 3.0_f32 },
        Spring::new(Duration::from_millis(180)).with_damping(0.82),
        window,
        cx,
    );
    let check_t = ((knob_x - 3.0) / 18.0).clamp(0.0, 1.0);
    let hov_id = SharedString::from(format!("{}-sw-hov", base_id));
    let hov_ent = window.use_keyed_state(hov_id, cx, |_, _| false);
    let is_hov = *hov_ent.read(cx);
    let hov_t = spring(
        SharedString::from(format!("{}-sw-hov-sp", base_id)),
        if is_hov { 1.0_f32 } else { 0.0_f32 },
        Spring::new(Duration::from_millis(180)).with_damping(0.86),
        window,
        cx,
    )
    .clamp(0.0, 1.0);

    let off_track = mix_rgb(palette.bg_muted, palette.fill_secondary, hov_t * 0.65);
    let on_track = mix_rgb(palette.primary, palette.primary_hover, hov_t * 0.45);
    let track_col = mix_rgb(off_track, on_track, check_t);
    let border_col = mix_rgb(palette.border, palette.primary, check_t);
    let off_knob = if palette.is_dark {
        palette.fg_secondary
    } else {
        rgba_u8(255, 255, 255, 255)
    };
    let knob_col = mix_rgb(off_knob, palette.primary_fg, check_t);
    let knob_w = 18.0 + 1.5 * hov_t;
    let knob_left = knob_x - (0.75 * hov_t * check_t);
    let hov_for_cb = hov_ent.clone();

    Switch::new(base_id)
        .checked(checked)
        .w(px(44.))
        .h(px(24.))
        .rounded_full()
        .bg(track_col)
        .border_1()
        .border_color(border_col)
        .shadow(vec![gpui::BoxShadow {
            color: rgba_u8(0, 0, 0, if checked { 75 } else { 32 }),
            offset: gpui::point(px(0.), px(1.5)),
            blur_radius: px(2.0),
            spread_radius: px(0.),
            inset: true,
        }])
        .relative()
        .cursor_pointer()
        .on_hover(move |hovered, _, cx| {
            hov_for_cb.update(cx, |v, cx| {
                if *v != *hovered {
                    *v = *hovered;
                    cx.notify();
                }
            });
        })
        .active(|s| s.opacity(0.84))
        .on_change(on_change)
        .child(
            div()
                .absolute()
                .left(px(knob_left))
                .top(px(2.))
                .w(px(knob_w))
                .h(px(18.))
                .rounded_full()
                .bg(knob_col)
                .shadow(vec![
                    gpui::BoxShadow {
                        color: rgba_u8(0, 0, 0, 52),
                        offset: gpui::point(px(0.), px(1.5)),
                        blur_radius: px(0.0),
                        spread_radius: px(0.),
                        inset: false,
                    },
                    gpui::BoxShadow {
                        color: rgba_u8(0, 0, 0, 35),
                        offset: gpui::point(px(0.), px(2.5)),
                        blur_radius: px(4.0),
                        spread_radius: px(0.),
                        inset: false,
                    },
                ]),
        )
}

type CheckboxChangeHandler = std::rc::Rc<dyn Fn(bool, &ClickEvent, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct AnimatedCheckbox {
    id: ElementId,
    checked: bool,
    palette: FocusPalette,
    on_change: CheckboxChangeHandler,
}

impl gpui::RenderOnce for AnimatedCheckbox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let chk_sp_id = SharedString::from(format!("{:?}-chk-sp", self.id));
        let chk_t = spring(
            chk_sp_id,
            if self.checked { 1.0_f32 } else { 0.0_f32 },
            Spring::new(Duration::from_millis(180)).with_damping(0.80),
            window,
            cx,
        )
        .clamp(0.0, 1.0);

        let hov_state_id = gpui::ElementId::NamedChild(
            std::sync::Arc::new(self.id.clone()),
            SharedString::from("chk-hov"),
        );
        let hov_ent = window.use_keyed_state(hov_state_id, cx, |_, _| false);
        let is_hov = *hov_ent.read(cx);
        let hov_t = spring(
            SharedString::from(format!("{:?}-chk-hov-sp", self.id)),
            if is_hov { 1.0_f32 } else { 0.0_f32 },
            Spring::new(Duration::from_millis(160)).with_damping(0.86),
            window,
            cx,
        )
        .clamp(0.0, 1.0);

        let palette = self.palette;
        let off_bg = with_alpha(palette.fill_secondary, hov_t * 0.55);
        let bg_col = mix_rgb(off_bg, palette.primary, chk_t);
        let off_border = mix_rgb(palette.fg_muted, palette.fg_primary, hov_t * 0.65);
        let border_col = mix_rgb(off_border, palette.primary, chk_t);
        let icon_sz = (12.0 * (0.45 + 0.55 * chk_t)).max(5.0);
        let icon_col = with_alpha(palette.primary_fg, chk_t);
        let on_change = self.on_change;
        let hov_for_cb = hov_ent.clone();

        Checkbox::new(self.id)
            .checked(self.checked)
            .w(px(18.))
            .h(px(18.))
            .rounded(px(5.))
            .border_1()
            .border_color(border_col)
            .bg(bg_col)
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .on_hover(move |hovered, _, cx| {
                hov_for_cb.update(cx, |v, cx| {
                    if *v != *hovered {
                        *v = *hovered;
                        cx.notify();
                    }
                });
            })
            .active(|s| s.opacity(0.78))
            .on_change(move |st, ev, win, cx| {
                on_change(matches!(st, CheckboxState::Checked), ev, win, cx);
            })
            .when(chk_t > 0.02, |this| {
                this.child(lucide_icon(LucideIcon::Check, icon_sz, icon_col))
            })
    }
}

pub fn apple_checkbox(
    id: impl Into<ElementId>,
    checked: bool,
    palette: FocusPalette,
    on_change: impl Fn(bool, &ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    AnimatedCheckbox {
        id: id.into(),
        checked,
        palette,
        on_change: std::rc::Rc::new(on_change),
    }
}
