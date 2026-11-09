use eframe::egui::{
    self, Align, Color32, Frame, Layout, Margin, Pos2, Rect, Rounding, Sense, Stroke, Vec2,
};

/// Exact Zinc Design Tokens from rust-ui.com (shadcn/ui for Rust)
#[derive(Debug, Clone, Copy)]
pub struct RustUiTheme {
    pub bg_background: Color32,
    pub bg_card: Color32,
    pub bg_muted: Color32,
    pub bg_accent: Color32,
    pub fg_primary: Color32,
    pub fg_secondary: Color32,
    pub fg_muted: Color32,
    pub border: Color32,
    pub border_focus: Color32,
    pub primary: Color32,
    pub primary_fg: Color32,
    pub destructive: Color32,
    pub destructive_bg: Color32,
    pub emerald: Color32,
    pub emerald_bg: Color32,
    pub is_dark: bool,
}

impl RustUiTheme {
    /// Zinc Light Mode (matches rust-ui.com light theme)
    pub fn light() -> Self {
        Self {
            bg_background: Color32::from_rgb(250, 250, 250), // #FAFAFA (Zinc 50)
            bg_card: Color32::WHITE,                         // #FFFFFF
            bg_muted: Color32::from_rgb(244, 244, 245),      // #F4F4F5 (Zinc 100)
            bg_accent: Color32::from_rgb(228, 228, 231),     // #E4E4E7 (Zinc 200)
            fg_primary: Color32::from_rgb(9, 9, 11),         // #09090B (Zinc 950)
            fg_secondary: Color32::from_rgb(63, 63, 70),     // #3F3F46 (Zinc 700)
            fg_muted: Color32::from_rgb(113, 113, 122),      // #71717A (Zinc 500)
            border: Color32::from_rgb(228, 228, 231),        // #E4E4E7 (Zinc 200)
            border_focus: Color32::from_rgb(24, 24, 27),     // #18181B (Zinc 900)
            primary: Color32::from_rgb(24, 24, 27),          // #18181B (Zinc 900)
            primary_fg: Color32::from_rgb(250, 250, 250),    // #FAFAFA
            destructive: Color32::from_rgb(239, 68, 68),     // #EF4444 (Red 500)
            destructive_bg: Color32::from_rgb(254, 242, 242),// #FEF2F2
            emerald: Color32::from_rgb(16, 185, 129),        // #10B981 (Emerald 500)
            emerald_bg: Color32::from_rgb(236, 253, 245),    // #ECFDF5
            is_dark: false,
        }
    }

    /// Zinc Dark Mode (matches rust-ui.com #18181b showcase)
    pub fn dark() -> Self {
        Self {
            bg_background: Color32::from_rgb(9, 9, 11),       // #09090B (Zinc 950)
            bg_card: Color32::from_rgb(24, 24, 27),          // #18181B (Zinc 900)
            bg_muted: Color32::from_rgb(39, 39, 42),         // #27272A (Zinc 800)
            bg_accent: Color32::from_rgb(63, 63, 70),        // #3F3F46 (Zinc 700)
            fg_primary: Color32::from_rgb(250, 250, 250),    // #FAFAFA (Zinc 50)
            fg_secondary: Color32::from_rgb(212, 212, 216),  // #D4D4D8 (Zinc 300)
            fg_muted: Color32::from_rgb(161, 161, 170),      // #A1A1AA (Zinc 400)
            border: Color32::from_rgb(39, 39, 42),           // #27272A (Zinc 800)
            border_focus: Color32::from_rgb(212, 212, 216),  // #D4D4D8
            primary: Color32::from_rgb(250, 250, 250),       // #FAFAFA
            primary_fg: Color32::from_rgb(24, 24, 27),       // #18181B
            destructive: Color32::from_rgb(248, 113, 113),   // #F87171 (Red 400)
            destructive_bg: Color32::from_rgb(69, 10, 10),    // #450A0A
            emerald: Color32::from_rgb(52, 211, 153),        // #34D399 (Emerald 400)
            emerald_bg: Color32::from_rgb(6, 78, 59),        // #064E3B
            is_dark: true,
        }
    }

    pub fn for_dark_mode(is_dark: bool) -> Self {
        if is_dark {
            Self::dark()
        } else {
            Self::light()
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonVariant {
    Primary,
    Secondary,
    Outline,
    Ghost,
    Destructive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonSize {
    Sm,
    Default,
    Lg,
    Icon,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadgeVariant {
    Default,
    Secondary,
    Outline,
    Emerald,
    Destructive,
}

pub struct RustUi;

impl RustUi {
    /// `<Card class="bg-card text-card-foreground rounded-xl border border-border shadow-xs p-5">`
    pub fn card<R>(
        ui: &mut egui::Ui,
        theme: &RustUiTheme,
        add_contents: impl FnOnce(&mut egui::Ui) -> R,
    ) -> R {
        Frame::none()
            .fill(theme.bg_card)
            .rounding(Rounding::same(12.0))
            .stroke(Stroke::new(1.0_f32, theme.border))
            .inner_margin(Margin::same(18.0))
            .show(ui, add_contents)
            .inner
    }

    /// Card with custom inner margin for tight lists or dense headers
    pub fn card_with_margin<R>(
        ui: &mut egui::Ui,
        theme: &RustUiTheme,
        margin: Margin,
        add_contents: impl FnOnce(&mut egui::Ui) -> R,
    ) -> R {
        Frame::none()
            .fill(theme.bg_card)
            .rounding(Rounding::same(12.0))
            .stroke(Stroke::new(1.0_f32, theme.border))
            .inner_margin(margin)
            .show(ui, add_contents)
            .inner
    }

    /// `<CardHeader>` + `<CardTitle>` + `<CardDescription>` with optional right-aligned action slot
    pub fn card_header(
        ui: &mut egui::Ui,
        theme: &RustUiTheme,
        title: &str,
        description: Option<&str>,
        right_slot: Option<impl FnOnce(&mut egui::Ui)>,
    ) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    egui::RichText::new(title)
                        .size(15.0)
                        .strong()
                        .color(theme.fg_primary),
                );
                if let Some(desc) = description {
                    ui.label(
                        egui::RichText::new(desc)
                            .size(11.5)
                            .color(theme.fg_muted),
                    );
                }
            });

            if let Some(slot) = right_slot {
                ui.with_layout(Layout::right_to_left(Align::Center), slot);
            }
        });
    }

    /// Crisp 1px horizontal separator line in theme.border
    pub fn separator(ui: &mut egui::Ui, theme: &RustUiTheme) {
        ui.add_space(4.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
        ui.painter().line_segment(
            [rect.min, Pos2::new(rect.max.x, rect.min.y)],
            Stroke::new(1.0_f32, theme.border),
        );
        ui.add_space(4.0);
    }

    /// `<Button variant={variant} size={size}>` with smooth hover/press animation & pointer cursor
    pub fn button(
        ui: &mut egui::Ui,
        theme: &RustUiTheme,
        label: &str,
        variant: ButtonVariant,
        size: ButtonSize,
    ) -> egui::Response {
        let (height, font_size, pad_x) = match size {
            ButtonSize::Sm => (28.0, 11.0, 10.0),
            ButtonSize::Default => (34.0, 12.0, 14.0),
            ButtonSize::Lg => (40.0, 13.0, 18.0),
            ButtonSize::Icon => (28.0, 12.0, 0.0),
        };

        let desired_size = if size == ButtonSize::Icon {
            Vec2::splat(height)
        } else {
            let font_id = egui::FontId::proportional(font_size);
            let galley = ui.painter().layout_no_wrap(label.to_string(), font_id, Color32::WHITE);
            Vec2::new(galley.size().x + pad_x * 2.0, height)
        };

        let (rect, response) = ui.allocate_exact_size(desired_size, Sense::click());
        let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);

        if ui.is_rect_visible(rect) {
            let hover_t = ui.ctx().animate_bool_with_time(response.id.with("hover"), response.hovered(), 0.14);
            let down_t = ui.ctx().animate_bool_with_time(response.id.with("down"), response.is_pointer_button_down_on(), 0.08);
            let draw_rect = rect.expand(hover_t * 0.5 - down_t * 1.0);

            let painter = ui.painter();
            let rounding = Rounding::same(6.0); // rounded-md

            let (fill, stroke, text_color) = match variant {
                ButtonVariant::Primary => {
                    let fill = if down_t > 0.5 {
                        theme.primary
                    } else if hover_t > 0.01 {
                        if theme.is_dark {
                            Color32::from_rgb(228, 228, 231)
                        } else {
                            Color32::from_rgb(48, 48, 54)
                        }
                    } else {
                        theme.primary
                    };
                    (fill, Stroke::NONE, theme.primary_fg)
                }
                ButtonVariant::Secondary => {
                    let fill = if hover_t > 0.01 { theme.bg_accent } else { theme.bg_muted };
                    let border_col = if hover_t > 0.01 { theme.border_focus } else { theme.border };
                    (fill, Stroke::new(1.0_f32, border_col), theme.fg_primary)
                }
                ButtonVariant::Outline => {
                    let fill = if hover_t > 0.01 { theme.bg_muted } else { Color32::TRANSPARENT };
                    let border_col = if hover_t > 0.01 { theme.border_focus } else { theme.border };
                    (fill, Stroke::new(1.0_f32, border_col), theme.fg_primary)
                }
                ButtonVariant::Ghost => {
                    let fill = if hover_t > 0.01 { theme.bg_muted } else { Color32::TRANSPARENT };
                    (fill, Stroke::NONE, theme.fg_primary)
                }
                ButtonVariant::Destructive => {
                    let fill = if hover_t > 0.01 {
                        Color32::from_rgb(220, 38, 38)
                    } else {
                        theme.destructive
                    };
                    (fill, Stroke::NONE, Color32::WHITE)
                }
            };

            painter.rect_filled(draw_rect, rounding, fill);
            if stroke != Stroke::NONE {
                painter.rect_stroke(draw_rect, rounding, stroke);
            }

            painter.text(
                draw_rect.center(),
                egui::Align2::CENTER_CENTER,
                label,
                egui::FontId::proportional(font_size),
                text_color,
            );
        }

        response
    }

    /// `<Button class="flex-1">` with explicit width, smooth hover/press animation & pointer cursor
    pub fn button_with_width(
        ui: &mut egui::Ui,
        theme: &RustUiTheme,
        label: &str,
        variant: ButtonVariant,
        size: ButtonSize,
        width: f32,
    ) -> egui::Response {
        let (height, font_size) = match size {
            ButtonSize::Sm => (28.0, 11.0),
            ButtonSize::Default => (34.0, 12.0),
            ButtonSize::Lg => (38.0, 12.5),
            ButtonSize::Icon => (28.0, 12.0),
        };

        let (rect, response) = ui.allocate_exact_size(Vec2::new(width.max(40.0), height), Sense::click());
        let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);

        if ui.is_rect_visible(rect) {
            let hover_t = ui.ctx().animate_bool_with_time(response.id.with("hover"), response.hovered(), 0.14);
            let down_t = ui.ctx().animate_bool_with_time(response.id.with("down"), response.is_pointer_button_down_on(), 0.08);
            let draw_rect = rect.expand(hover_t * 0.5 - down_t * 1.0);

            let painter = ui.painter();
            let rounding = Rounding::same(6.0);

            let (fill, stroke, text_color) = match variant {
                ButtonVariant::Primary => {
                    let fill = if down_t > 0.5 {
                        theme.primary
                    } else if hover_t > 0.01 {
                        if theme.is_dark {
                            Color32::from_rgb(228, 228, 231)
                        } else {
                            Color32::from_rgb(48, 48, 54)
                        }
                    } else {
                        theme.primary
                    };
                    (fill, Stroke::NONE, theme.primary_fg)
                }
                ButtonVariant::Secondary => {
                    let fill = if hover_t > 0.01 { theme.bg_accent } else { theme.bg_muted };
                    let border_col = if hover_t > 0.01 { theme.border_focus } else { theme.border };
                    (fill, Stroke::new(1.0_f32, border_col), theme.fg_primary)
                }
                ButtonVariant::Outline => {
                    let fill = if hover_t > 0.01 { theme.bg_muted } else { Color32::TRANSPARENT };
                    let border_col = if hover_t > 0.01 { theme.border_focus } else { theme.border };
                    (fill, Stroke::new(1.0_f32, border_col), theme.fg_primary)
                }
                ButtonVariant::Ghost => {
                    let fill = if hover_t > 0.01 { theme.bg_muted } else { Color32::TRANSPARENT };
                    (fill, Stroke::NONE, theme.fg_primary)
                }
                ButtonVariant::Destructive => {
                    let fill = if hover_t > 0.01 {
                        Color32::from_rgb(220, 38, 38)
                    } else {
                        theme.destructive
                    };
                    (fill, Stroke::NONE, Color32::WHITE)
                }
            };

            painter.rect_filled(draw_rect, rounding, fill);
            if stroke != Stroke::NONE {
                painter.rect_stroke(draw_rect, rounding, stroke);
            }

            painter.text(
                draw_rect.center(),
                egui::Align2::CENTER_CENTER,
                label,
                egui::FontId::proportional(font_size),
                text_color,
            );
        }

        response
    }

    /// `<TabsList class="bg-muted p-1 rounded-lg">` + `<TabsTrigger class="rounded-md px-3 py-1.5">` with hover transition & pointer cursor
    pub fn tabs_list<T: Copy + PartialEq>(
        ui: &mut egui::Ui,
        theme: &RustUiTheme,
        items: &[(T, &str)],
        active_val: &mut T,
    ) -> bool {
        let mut changed = false;

        Frame::none()
            .fill(theme.bg_muted)
            .rounding(Rounding::same(8.0)) // rounded-lg
            .inner_margin(Margin::same(3.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    for &(val, label) in items {
                        let is_active = *active_val == val;
                        let font_id = egui::FontId::proportional(11.0);
                        let galley = ui.painter().layout_no_wrap(label.to_string(), font_id, Color32::WHITE);
                        let desired_size = Vec2::new(galley.size().x + 20.0, 28.0);
                        let (rect, response) = ui.allocate_exact_size(desired_size, Sense::click());
                        let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);

                        if response.clicked() && !is_active {
                            *active_val = val;
                            changed = true;
                        }

                        if ui.is_rect_visible(rect) {
                            let hover_t = ui.ctx().animate_bool_with_time(response.id.with("tab_hover"), response.hovered(), 0.14);
                            let painter = ui.painter();
                            let rounding = Rounding::same(6.0); // rounded-md

                            if is_active {
                                painter.rect_filled(rect, rounding, theme.bg_card);
                                painter.rect_stroke(rect, rounding, Stroke::new(1.0_f32, theme.border));
                                painter.text(
                                    rect.center(),
                                    egui::Align2::CENTER_CENTER,
                                    label,
                                    egui::FontId::proportional(11.0),
                                    theme.fg_primary,
                                );
                            } else {
                                if hover_t > 0.01 {
                                    painter.rect_filled(rect, rounding, theme.bg_accent);
                                }
                                let text_col = if hover_t > 0.2 { theme.fg_primary } else { theme.fg_muted };
                                painter.text(
                                    rect.center(),
                                    egui::Align2::CENTER_CENTER,
                                    label,
                                    egui::FontId::proportional(11.0),
                                    text_col,
                                );
                            }
                        }
                    }
                });
            });

        changed
    }

    /// `<Badge variant={variant}>` with optional painted circle dot
    pub fn badge(
        ui: &mut egui::Ui,
        theme: &RustUiTheme,
        label: &str,
        variant: BadgeVariant,
        dot_color: Option<Color32>,
    ) {
        let (fill, stroke, text_color) = match variant {
            BadgeVariant::Default => (theme.primary, Stroke::NONE, theme.primary_fg),
            BadgeVariant::Secondary => (theme.bg_muted, Stroke::NONE, theme.fg_secondary),
            BadgeVariant::Outline => (Color32::TRANSPARENT, Stroke::new(1.0_f32, theme.border), theme.fg_primary),
            BadgeVariant::Emerald => (theme.emerald_bg, Stroke::NONE, theme.emerald),
            BadgeVariant::Destructive => (theme.destructive_bg, Stroke::NONE, theme.destructive),
        };

        Frame::none()
            .fill(fill)
            .rounding(Rounding::same(6.0)) // rounded-md
            .stroke(stroke)
            .inner_margin(Margin::symmetric(8.0, 3.5))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if let Some(dot) = dot_color {
                        let (dot_rect, _) = ui.allocate_exact_size(Vec2::new(7.0, 7.0), Sense::hover());
                        ui.painter().circle_filled(dot_rect.center(), 3.5, dot);
                        ui.add_space(2.0);
                    }
                    ui.label(
                        egui::RichText::new(label)
                            .size(10.0)
                            .strong()
                            .color(text_color),
                    );
                });
            });
    }

    /// `<InputGroup>`: symmetrical height (32px) input field + right-aligned action button that NEVER overflows!
    pub fn input_group(
        ui: &mut egui::Ui,
        theme: &RustUiTheme,
        text_buf: &mut String,
        hint: &str,
        button_label: &str,
    ) -> bool {
        let mut committed = false;
        let control_h = 32.0_f32;

        // Subtract 2px safety margin so the right button never touches or clips against a parent ScrollArea
        let row_w = (ui.available_width() - 2.0).max(80.0);
        let font_id = egui::FontId::proportional(11.5);
        let galley = ui.painter().layout_no_wrap(button_label.to_string(), font_id, Color32::WHITE);
        let btn_w = (galley.size().x + 24.0).max(36.0);
        let gap = 8.0_f32;
        let input_w = (row_w - btn_w - gap).max(40.0);

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;

            // Left: Symmetrical 32px height text box with focus & hover ring
            let (box_rect, box_resp) = ui.allocate_exact_size(Vec2::new(input_w, control_h), Sense::hover());
            ui.painter().rect_filled(box_rect, Rounding::same(6.0), theme.bg_card);

            let inner_rect = Rect::from_min_max(
                Pos2::new(box_rect.min.x + 10.0, box_rect.min.y + 7.0),
                Pos2::new(box_rect.max.x - 10.0, box_rect.max.y - 5.0),
            );
            let mut child_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(inner_rect)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            let text_edit = egui::TextEdit::singleline(text_buf)
                .hint_text(hint)
                .frame(false)
                .desired_width(inner_rect.width());
            let resp = child_ui.add(text_edit);

            let border_col = if resp.has_focus() || box_resp.hovered() {
                theme.border_focus
            } else {
                theme.border
            };
            let border_w = if resp.has_focus() { 1.5_f32 } else { 1.0_f32 };
            ui.painter().rect_stroke(box_rect, Rounding::same(6.0), Stroke::new(border_w, border_col));

            if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                committed = true;
            }

            ui.add_space(gap);

            // Right: Symmetrical 32px height button at exact same Y with pointer cursor & hover effect
            let (btn_rect, btn_resp) = ui.allocate_exact_size(Vec2::new(btn_w, control_h), Sense::click());
            let btn_resp = btn_resp.on_hover_cursor(egui::CursorIcon::PointingHand);
            if ui.is_rect_visible(btn_rect) {
                let hover_t = ui.ctx().animate_bool_with_time(btn_resp.id.with("hover"), btn_resp.hovered(), 0.14);
                let fill = if hover_t > 0.01 {
                    if theme.is_dark {
                        Color32::from_rgb(228, 228, 231)
                    } else {
                        Color32::from_rgb(48, 48, 54)
                    }
                } else {
                    theme.primary
                };
                ui.painter().rect_filled(btn_rect, Rounding::same(6.0), fill);
                ui.painter().text(
                    btn_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    button_label,
                    egui::FontId::proportional(11.5),
                    theme.primary_fg,
                );
            }
            if btn_resp.clicked() {
                committed = true;
            }
        });

        committed
    }

    /// `<Switch class="h-5 w-9 rounded-full">` with smooth animated sliding knob & pointer cursor
    pub fn switch(ui: &mut egui::Ui, theme: &RustUiTheme, checked: &mut bool) -> bool {
        let desired_size = Vec2::new(36.0, 20.0);
        let (rect, response) = ui.allocate_exact_size(desired_size, Sense::click());
        let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
        let mut toggled = false;

        if response.clicked() {
            *checked = !*checked;
            toggled = true;
        }

        if ui.is_rect_visible(rect) {
            let anim_t = ui.ctx().animate_bool_with_time(response.id.with("switch_anim"), *checked, 0.16);
            let painter = ui.painter();
            let rounding = Rounding::same(10.0);

            let track_color = if *checked {
                theme.primary
            } else if response.hovered() {
                theme.border_focus
            } else {
                theme.bg_accent
            };

            painter.rect_filled(rect, rounding, track_color);

            let min_x = rect.min.x + 10.0;
            let max_x = rect.max.x - 10.0;
            let knob_x = min_x + (max_x - min_x) * anim_t;

            let knob_center = Pos2::new(knob_x, rect.center().y);
            painter.circle_filled(knob_center, 8.0, theme.bg_card);
            painter.circle_stroke(
                knob_center,
                8.0,
                Stroke::new(0.5_f32, if theme.is_dark { Color32::from_rgb(60, 60, 65) } else { Color32::from_rgb(210, 210, 215) }),
            );
        }

        toggled
    }

    /// `<Checkbox class="size-4 rounded-[4px]">` with hover animation & pointer cursor
    pub fn checkbox(ui: &mut egui::Ui, theme: &RustUiTheme, checked: bool) -> egui::Response {
        let desired_size = Vec2::new(18.0, 18.0);
        let (rect, response) = ui.allocate_exact_size(desired_size, Sense::click());
        let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);

        if ui.is_rect_visible(rect) {
            let hover_t = ui.ctx().animate_bool_with_time(response.id.with("cb_hover"), response.hovered(), 0.14);
            let painter = ui.painter();
            let box_rect = Rect::from_center_size(rect.center(), Vec2::splat(15.0 + hover_t * 0.8));
            let rounding = Rounding::same(4.0);

            if checked {
                painter.rect_filled(box_rect, rounding, theme.primary);

                // Crisp vector checkmark
                let c = box_rect.center();
                let p1 = Pos2::new(c.x - 4.2, c.y + 0.2);
                let p2 = Pos2::new(c.x - 1.2, c.y + 3.2);
                let p3 = Pos2::new(c.x + 4.5, c.y - 3.2);

                let check_stroke = Stroke::new(1.8_f32, theme.primary_fg);
                painter.line_segment([p1, p2], check_stroke);
                painter.line_segment([p2, p3], check_stroke);
            } else {
                let stroke_color = if hover_t > 0.01 {
                    theme.border_focus
                } else {
                    theme.border
                };
                painter.rect_filled(box_rect, rounding, theme.bg_card);
                painter.rect_stroke(box_rect, rounding, Stroke::new(1.4_f32, stroke_color));
            }
        }

        response
    }

    /// `<Progress class="h-2 w-full rounded-full bg-muted">`
    pub fn progress(
        ui: &mut egui::Ui,
        theme: &RustUiTheme,
        fraction: f32,
        height: f32,
        fill_color: Color32,
    ) {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
        let rounding = Rounding::same(height / 2.0);

        ui.painter().rect_filled(rect, rounding, theme.bg_muted);
        let fill_w = (rect.width() * fraction.clamp(0.0, 1.0)).max(0.0);
        if fill_w > 0.0 {
            let fill_rect = Rect::from_min_size(rect.min, Vec2::new(fill_w, height));
            ui.painter().rect_filled(fill_rect, rounding, fill_color);
        }
    }

    /// Segmented progress bar for pomodoro drums/targets
    pub fn segmented_progress(
        ui: &mut egui::Ui,
        theme: &RustUiTheme,
        completed: i32,
        total: i32,
        fill_color: Color32,
    ) {
        let height = 6.0;
        let total = total.max(1);
        let avail_w = ui.available_width();
        let gap = 4.0;
        let seg_w = ((avail_w - (gap * (total - 1) as f32)) / total as f32).max(4.0);

        ui.horizontal(|ui| {
            for i in 0..total {
                let (rect, _) = ui.allocate_exact_size(Vec2::new(seg_w, height), Sense::hover());
                let color = if i < completed {
                    fill_color
                } else {
                    theme.bg_muted
                };
                ui.painter().rect_filled(rect, Rounding::same(3.0), color);
                if i < total - 1 {
                    ui.add_space(gap);
                }
            }
        });
    }

    /// Compact `[ - ]  25 min  [ + ]` stepper control
    pub fn stepper(
        ui: &mut egui::Ui,
        theme: &RustUiTheme,
        value: &mut i32,
        min: i32,
        max: i32,
        suffix: &str,
    ) -> bool {
        let mut changed = false;

        ui.horizontal(|ui| {
            if Self::button(ui, theme, "-", ButtonVariant::Outline, ButtonSize::Sm).clicked() && *value > min {
                *value -= 1;
                changed = true;
            }

            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(format!("{} {}", *value, suffix))
                    .size(12.0)
                    .strong()
                    .color(theme.fg_primary),
            );
            ui.add_space(4.0);

            if Self::button(ui, theme, "+", ButtonVariant::Outline, ButtonSize::Sm).clicked() && *value < max {
                *value += 1;
                changed = true;
            }
        });

        changed
    }
}
