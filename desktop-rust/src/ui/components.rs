use std::time::Duration;

use gpui::{
    div, hsla, linear_color_stop, linear_gradient, point, prelude::FluentBuilder as _, px, App,
    BoxShadow, ClickEvent, Div, ElementId, InteractiveElement, IntoElement, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, Window,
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

fn mix_hsla(a: gpui::Hsla, b: gpui::Hsla, t: f32) -> gpui::Hsla {
    let t = t.clamp(0.0, 1.0);
    hsla(
        a.h + (b.h - a.h) * t,
        a.s + (b.s - a.s) * t,
        a.l + (b.l - a.l) * t,
        a.a + (b.a - a.a) * t,
    )
}

pub fn neumorphic_button_shadows(
    size: ButtonSize,
    variant: ButtonVariant,
    palette: FocusPalette,
    inset: bool,
) -> Vec<BoxShadow> {
    if matches!(variant, ButtonVariant::Ghost) && !inset {
        return Vec::new();
    }
    let (d, blur) = match size {
        ButtonSize::Sm => {
            if inset {
                (2.0_f32, 5.0_f32)
            } else {
                (2.5_f32, 6.0_f32)
            }
        }
        ButtonSize::Default => {
            if inset {
                (2.5_f32, 7.0_f32)
            } else {
                (3.5_f32, 8.0_f32)
            }
        }
        ButtonSize::Lg => {
            if inset {
                (3.5_f32, 10.0_f32)
            } else {
                (5.0_f32, 11.0_f32)
            }
        }
    };
    let (dark_shadow, light_shadow) = if palette.is_dark {
        (rgba_u8(6, 5, 5, 195), rgba_u8(48, 44, 40, 140))
    } else {
        // Warm Archival Stone adapted from #c5c5c5 / #ffffff
        (rgba_u8(194, 187, 176, 215), rgba_u8(255, 253, 249, 235))
    };
    vec![
        BoxShadow {
            color: dark_shadow,
            offset: point(px(d), px(d)),
            blur_radius: px(blur),
            spread_radius: px(0.),
            inset,
        },
        BoxShadow {
            color: light_shadow,
            offset: point(px(-d), px(-d)),
            blur_radius: px(blur),
            spread_radius: px(0.),
            inset,
        },
    ]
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

        let wave_spring_id = SharedString::from(format!("{:?}-spicy-wave", self.id));
        let wave_t = spring(
            wave_spring_id,
            if is_hovered { 1.0_f32 } else { 0.0_f32 },
            Spring::new(Duration::from_millis(420)).with_damping(0.84),
            window,
            cx,
        )
        .clamp(0.0, 1.0);

        let palette = self.palette;
        let (base_bg, base_fg, base_border, wave_col, hover_fg, hover_border) = match self.variant {
            ButtonVariant::Primary => {
                let wave = if palette.is_dark {
                    rgba_u8(214, 122, 46, 255)
                } else {
                    rgba_u8(200, 109, 30, 255)
                };
                (
                    palette.primary,
                    palette.primary_fg,
                    palette.primary,
                    wave,
                    rgba_u8(255, 255, 255, 255),
                    wave,
                )
            }
            ButtonVariant::Secondary => (
                palette.bg_card,
                palette.fg_primary,
                palette.border,
                palette.primary,
                palette.primary_fg,
                palette.primary,
            ),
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
        };

        let fg = mix_hsla(base_fg, hover_fg, (wave_t * 1.25).clamp(0.0, 1.0));
        let border_col = mix_hsla(base_border, hover_border, wave_t);
        let active_fg = mix_hsla(fg, palette.fg_muted, 0.45);
        let rest_shadows = neumorphic_button_shadows(self.size, self.variant, palette, false);
        let active_shadows = neumorphic_button_shadows(self.size, self.variant, palette, true);

        // Estimate width for the rising circular/elliptical wave blobs (.button2:before & .button2:after)
        let est_w = if is_single_char {
            h
        } else {
            (self.label.chars().count() as f32) * (font_sz * 0.62) + px_pad * 2.0
        }
        .max(h)
        .max(46.0);

        // :before blob — top: 100% -> -35%, scaleX: 1.25 -> 0.8, scaleY: 1.0 -> 1.3
        let before_scale_x = 1.25 + (0.85 - 1.25) * wave_t;
        let before_scale_y = 1.0 + (1.35 - 1.0) * wave_t;
        let before_w = est_w * 1.45 * before_scale_x;
        let before_h = h * 1.85 * before_scale_y;
        let before_top = h * (1.0 + (-0.42 - 1.0) * wave_t);
        let before_left = (est_w - before_w) * 0.5;
        let before_bg = mix_hsla(
            with_alpha(palette.fg_primary, 0.06),
            wave_col,
            (wave_t * 1.15).clamp(0.0, 1.0),
        );

        // :after blob — top: 180% -> -45%, scaleX: 1.45 -> 0.8, scaleY: 1.0 -> 1.3
        let after_scale_x = 1.45 + (0.90 - 1.45) * wave_t;
        let after_scale_y = 1.0 + (1.35 - 1.0) * wave_t;
        let after_w = est_w * 1.65 * after_scale_x;
        let after_h = h * 1.95 * after_scale_y;
        let after_top = h * (1.80 + (-0.52 - 1.80) * wave_t);
        let after_left = est_w * 0.55 - after_w * 0.5;

        let on_click = self.on_click;
        let hovered_for_cb = hovered_entity.clone();

        let mut btn = Button::new(self.id)
            .relative()
            .overflow_hidden()
            .h(px(h))
            .px(px(px_pad))
            .rounded(px(radius))
            .bg(base_bg)
            .border_1()
            .border_color(border_col)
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
            .active(move |s| s.text_color(active_fg).shadow(active_shadows.clone()))
            .on_click(move |ev, win, cx| on_click(ev, win, cx));

        if wave_t > 0.002 {
            btn = btn
                .child(
                    div()
                        .absolute()
                        .left(px(before_left))
                        .top(px(before_top))
                        .w(px(before_w))
                        .h(px(before_h))
                        .rounded(px(before_w.max(before_h)))
                        .bg(before_bg),
                )
                .child(
                    div()
                        .absolute()
                        .left(px(after_left))
                        .top(px(after_top))
                        .w(px(after_w))
                        .h(px(after_h))
                        .rounded(px(after_w.max(after_h)))
                        .bg(wave_col),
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

        btn = btn.child(content);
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

    div()
        .id(base_id.clone())
        .relative()
        .w(px(total_w))
        .h(px(height))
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
                .bg(palette.primary),
        )
        .child(
            h_flex()
                .relative()
                .size_full()
                .px(px(pad - 1.0))
                .items_center()
                .children(labels.iter().enumerate().map(|(idx, &lbl)| {
                    let is_sel = idx == selected_idx;
                    let cb = on_select.clone();
                    let btn_id = SharedString::from(format!("{}-item-{}", base_id, idx));
                    div()
                        .id(btn_id)
                        .w(px(item_width))
                        .h(px(height - pad * 2.0))
                        .rounded(px(6.))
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
                        .text_color(if is_sel {
                            palette.primary_fg
                        } else {
                            palette.fg_secondary
                        })
                        .on_click(move |_, win, cx| cb(idx, win, cx))
                        .child(lbl)
                })),
        )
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
        Spring::new(Duration::from_millis(240)).with_damping(0.82),
        window,
        cx,
    );
    let track_col = if checked {
        palette.primary
    } else {
        palette.bg_muted
    };
    let knob_col = if checked {
        palette.primary_fg
    } else if palette.is_dark {
        palette.fg_secondary
    } else {
        rgba_u8(255, 255, 255, 255)
    };

    Switch::new(base_id)
        .checked(checked)
        .w(px(44.))
        .h(px(24.))
        .rounded_full()
        .bg(track_col)
        .border_1()
        .border_color(if checked {
            palette.primary
        } else {
            palette.border
        })
        .relative()
        .cursor_pointer()
        .on_change(on_change)
        .child(
            div()
                .absolute()
                .left(px(knob_x))
                .top(px(2.))
                .w(px(18.))
                .h(px(18.))
                .rounded_full()
                .bg(knob_col),
        )
}

pub fn apple_checkbox(
    id: impl Into<ElementId>,
    checked: bool,
    palette: FocusPalette,
    on_change: impl Fn(bool, &ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    Checkbox::new(id)
        .checked(checked)
        .w(px(18.))
        .h(px(18.))
        .rounded(px(5.))
        .border_1()
        .border_color(if checked {
            palette.primary
        } else {
            palette.fg_muted
        })
        .bg(if checked {
            palette.primary
        } else {
            hsla(0., 0., 0., 0.)
        })
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .on_change(move |st, ev, win, cx| {
            on_change(matches!(st, CheckboxState::Checked), ev, win, cx);
        })
        .when(checked, |this| {
            this.child(lucide_icon(LucideIcon::Check, 12.0, palette.primary_fg))
        })
}
