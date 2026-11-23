use std::time::Duration;

use gpui::{
    canvas, div, hsla, point, prelude::FluentBuilder as _, px, App, BoxShadow, ClickEvent, Div,
    ElementId, InteractiveElement, IntoElement, ParentElement, PathBuilder, SharedString,
    StatefulInteractiveElement, Styled, Window,
};
use gpui_base::{h_flex, spring, Button, Checkbox, CheckboxState, Spring, Switch};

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
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let x0 = bounds.origin.x;
            let y0 = bounds.origin.y;
            let w = bounds.size.width;
            let h = bounds.size.height;
            let mut diag = PathBuilder::stroke(px(1.5));
            diag.move_to(point(x0 + w * 0.2, y0 + h * 0.8));
            diag.line_to(point(x0 + w * 0.8, y0 + h * 0.2));
            if let Ok(path) = diag.build() {
                window.paint_path(path, color);
            }
            let mut head = PathBuilder::stroke(px(1.5));
            head.move_to(point(x0 + w * 0.4, y0 + h * 0.2));
            head.line_to(point(x0 + w * 0.8, y0 + h * 0.2));
            head.line_to(point(x0 + w * 0.8, y0 + h * 0.6));
            if let Ok(path) = head.build() {
                window.paint_path(path, color);
            }
        },
    )
    .w(px(10.))
    .h(px(10.))
}

pub fn chevron_icon(up: bool, color: gpui::Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let x0 = bounds.origin.x;
            let y0 = bounds.origin.y;
            let w = bounds.size.width;
            let h = bounds.size.height;
            let mut p = PathBuilder::stroke(px(1.5));
            if up {
                p.move_to(point(x0, y0 + h * 0.85));
                p.line_to(point(x0 + w * 0.5, y0 + h * 0.15));
                p.line_to(point(x0 + w, y0 + h * 0.85));
            } else {
                p.move_to(point(x0, y0 + h * 0.15));
                p.line_to(point(x0 + w * 0.5, y0 + h * 0.85));
                p.line_to(point(x0 + w, y0 + h * 0.15));
            }
            if let Ok(path) = p.build() {
                window.paint_path(path, color);
            }
        },
    )
    .w(px(10.))
    .h(px(6.))
}

pub fn pill_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    variant: ButtonVariant,
    size: ButtonSize,
    palette: FocusPalette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Button {
    let label: SharedString = label.into();
    let is_single_char = label.chars().count() <= 1;
    let (h, px_pad, font_sz, radius) = match size {
        ButtonSize::Sm => (28.0, if is_single_char { 0.0 } else { 12.0 }, 12.0, 6.0),
        ButtonSize::Default => (34.0, if is_single_char { 0.0 } else { 16.0 }, 13.0, 8.0),
        ButtonSize::Lg => (44.0, if is_single_char { 0.0 } else { 22.0 }, 13.5, 8.0),
    };
    let (bg, hover_bg, fg, border_col) = match variant {
        ButtonVariant::Primary => (
            palette.primary,
            palette.primary_hover,
            palette.primary_fg,
            hsla(0., 0., 0., 0.),
        ),
        ButtonVariant::Secondary => (
            palette.bg_card,
            palette.bg_muted,
            palette.fg_primary,
            palette.border,
        ),
        ButtonVariant::Ghost => (
            hsla(0., 0., 0., 0.),
            palette.fill_tertiary,
            palette.fg_secondary,
            hsla(0., 0., 0., 0.),
        ),
        ButtonVariant::Destructive => (
            palette.bg_card,
            with_alpha(palette.destructive, 0.10),
            palette.destructive,
            palette.border,
        ),
        ButtonVariant::DangerFilled => (
            palette.destructive,
            with_alpha(palette.destructive, 0.85),
            rgba_u8(255, 255, 255, 255),
            hsla(0., 0., 0., 0.),
        ),
    };

    Button::new(id)
        .h(px(h))
        .px(px(px_pad))
        .rounded(px(radius))
        .bg(bg)
        .border_1()
        .border_color(border_col)
        .text_color(fg)
        .text_size(px(font_sz))
        .font_weight(gpui::FontWeight::MEDIUM)
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg))
        .on_click(on_click)
        .child(label)
}

pub fn disabled_pill_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    size: ButtonSize,
    palette: FocusPalette,
) -> gpui::Stateful<Div> {
    let label: SharedString = label.into();
    let (h, px_pad, font_sz, radius) = match size {
        ButtonSize::Sm => (28.0, 12.0, 12.0, 6.0),
        ButtonSize::Default => (34.0, 16.0, 13.0, 8.0),
        ButtonSize::Lg => (44.0, 22.0, 13.5, 8.0),
    };
    div()
        .id(id)
        .h(px(h))
        .px(px(px_pad))
        .rounded(px(radius))
        .bg(palette.bg_card)
        .border_1()
        .border_color(palette.border)
        .opacity(0.38)
        .text_color(palette.fg_muted)
        .text_size(px(font_sz))
        .font_weight(gpui::FontWeight::MEDIUM)
        .flex()
        .items_center()
        .justify_center()
        .cursor_default()
        .child(label)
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
            this.child(
                div()
                    .text_size(px(11.))
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(palette.primary_fg)
                    .child("✓"),
            )
        })
}
