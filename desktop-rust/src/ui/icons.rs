use eframe::egui::{self, Color32, Frame, Margin, Pos2, Rect, Rounding, Sense, Stroke, Vec2};

pub struct Icons;

impl Icons {
    /// Draw a custom vector checkbox (18x18 hit target, 16x16 box) with pointer cursor & hover glow
    pub fn checkbox(ui: &mut egui::Ui, checked: bool) -> egui::Response {
        let desired_size = Vec2::new(18.0, 18.0);
        let (rect, response) = ui.allocate_exact_size(desired_size, Sense::click());
        let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);

        if ui.is_rect_visible(rect) {
            let hover_t = ui.ctx().animate_bool_with_time(response.id.with("hover"), response.hovered(), 0.14);
            let painter = ui.painter();
            let scale = 1.0 + hover_t * 0.06;
            let box_rect = Rect::from_center_size(rect.center(), Vec2::splat(15.0 * scale));

            if checked {
                let fill_color = Color32::from_rgb(
                    (17.0 + hover_t * 25.0) as u8,
                    (17.0 + hover_t * 25.0) as u8,
                    (17.0 + hover_t * 28.0) as u8,
                );
                painter.rect_filled(box_rect, Rounding::same(3.5), fill_color);

                // Crisp vector checkmark (white)
                let c = box_rect.center();
                let p1 = Pos2::new(c.x - 4.2, c.y + 0.2);
                let p2 = Pos2::new(c.x - 1.2, c.y + 3.2);
                let p3 = Pos2::new(c.x + 4.5, c.y - 3.2);

                let check_stroke = Stroke::new(1.8_f32, Color32::WHITE);
                painter.line_segment([p1, p2], check_stroke);
                painter.line_segment([p2, p3], check_stroke);
            } else {
                let stroke_color = if hover_t > 0.01 {
                    Color32::from_rgb(120, 120, 128)
                } else {
                    Color32::from_rgb(199, 199, 204)
                };
                painter.rect_filled(box_rect, Rounding::same(3.5), Color32::WHITE);
                painter.rect_stroke(box_rect, Rounding::same(3.5), Stroke::new(1.4_f32, stroke_color));
            }
        }

        response
    }

    /// Primary circular Play/Pause button with smooth spring scale, glow ring & pointer cursor
    pub fn play_pause_button(ui: &mut egui::Ui, is_running: bool, size: f32) -> egui::Response {
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
        let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);

        if ui.is_rect_visible(rect) {
            let hover_t = ui.ctx().animate_bool_with_time(response.id.with("hover"), response.hovered(), 0.14);
            let down_t = ui.ctx().animate_bool_with_time(response.id.with("down"), response.is_pointer_button_down_on(), 0.08);
            let scale = 1.0 + hover_t * 0.05 - down_t * 0.08;

            let painter = ui.painter();
            let center = rect.center();
            let radius = (size / 2.0) * scale;

            let bg_color = if down_t > 0.5 {
                Color32::from_rgb(9, 9, 11)
            } else {
                let v = (24.0 + hover_t * 20.0) as u8;
                Color32::from_rgb(v, v, (v + 3).min(255))
            };

            // Outer hover halo + subtle drop shadow ring
            if hover_t > 0.01 {
                painter.circle_stroke(
                    center,
                    radius + 2.5 * hover_t,
                    Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(24, 24, 27, (45.0 * hover_t) as u8)),
                );
            }
            painter.circle_filled(Pos2::new(center.x, center.y + 1.5), radius, Color32::from_rgba_unmultiplied(0, 0, 0, 32));
            painter.circle_filled(center, radius, bg_color);

            if is_running {
                // Two vertical white pause bars with rounded caps
                let bar_w = (size * 0.085 * scale).max(2.5);
                let bar_h = size * 0.34 * scale;
                let gap = size * 0.095 * scale;

                let left_bar = Rect::from_min_size(
                    Pos2::new(center.x - gap / 2.0 - bar_w, center.y - bar_h / 2.0),
                    Vec2::new(bar_w, bar_h),
                );
                let right_bar = Rect::from_min_size(
                    Pos2::new(center.x + gap / 2.0, center.y - bar_h / 2.0),
                    Vec2::new(bar_w, bar_h),
                );

                painter.rect_filled(left_bar, Rounding::same(bar_w / 2.0), Color32::WHITE);
                painter.rect_filled(right_bar, Rounding::same(bar_w / 2.0), Color32::WHITE);
            } else {
                // Right-pointing play triangle (optically centered)
                let tri_h = size * 0.36 * scale;
                let tri_w = size * 0.31 * scale;
                let offset_x = size * 0.035 * scale;

                let p1 = Pos2::new(center.x - tri_w / 2.0 + offset_x, center.y - tri_h / 2.0);
                let p2 = Pos2::new(center.x + tri_w / 2.0 + offset_x, center.y);
                let p3 = Pos2::new(center.x - tri_w / 2.0 + offset_x, center.y + tri_h / 2.0);

                painter.add(egui::Shape::convex_polygon(
                    vec![p1, p2, p3],
                    Color32::WHITE,
                    Stroke::new(1.0_f32, Color32::WHITE),
                ));
            }
        }

        response
    }

    /// Subtle small play button (24x24) for task table row actions with hover scale & cursor
    pub fn small_play_button(ui: &mut egui::Ui) -> egui::Response {
        let size = 24.0;
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
        let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);

        if ui.is_rect_visible(rect) {
            let hover_t = ui.ctx().animate_bool_with_time(response.id.with("hover"), response.hovered(), 0.14);
            let scale = 1.0 + hover_t * 0.08;
            let painter = ui.painter();
            let center = rect.center();
            let radius = (size / 2.0) * scale;

            let bg_color = if hover_t > 0.5 {
                Color32::from_rgb(24, 24, 27)
            } else {
                Color32::from_rgb(244, 244, 245)
            };
            let fg_color = if hover_t > 0.5 {
                Color32::WHITE
            } else {
                Color32::from_rgb(24, 24, 27)
            };

            painter.circle_filled(center, radius, bg_color);
            painter.circle_stroke(center, radius, Stroke::new(1.0_f32, Color32::from_rgb(228, 228, 231)));

            let tri_h = 9.0 * scale;
            let tri_w = 8.0 * scale;
            let offset_x = 0.8 * scale;

            let p1 = Pos2::new(center.x - tri_w / 2.0 + offset_x, center.y - tri_h / 2.0);
            let p2 = Pos2::new(center.x + tri_w / 2.0 + offset_x, center.y);
            let p3 = Pos2::new(center.x - tri_w / 2.0 + offset_x, center.y + tri_h / 2.0);

            painter.add(egui::Shape::convex_polygon(
                vec![p1, p2, p3],
                fg_color,
                Stroke::NONE,
            ));
        }

        response
    }

    /// Circular Restart / Reset button (Smooth 28-segment circular arc + crisp filled triangle arrowhead + hover scale)
    pub fn restart_button(ui: &mut egui::Ui, size: f32) -> egui::Response {
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
        let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);

        if ui.is_rect_visible(rect) {
            let hover_t = ui.ctx().animate_bool_with_time(response.id.with("hover"), response.hovered(), 0.14);
            let down_t = ui.ctx().animate_bool_with_time(response.id.with("down"), response.is_pointer_button_down_on(), 0.08);
            let scale = 1.0 + hover_t * 0.05 - down_t * 0.07;

            let painter = ui.painter();
            let center = rect.center();
            let radius = (size / 2.0) * scale;

            let bg_v = (244.0 - hover_t * 14.0 - down_t * 10.0) as u8;
            let bg_color = Color32::from_rgb(bg_v, bg_v, (bg_v + 1).min(255));
            let stroke_col = if hover_t > 0.1 {
                Color32::from_rgb(161, 161, 170)
            } else {
                Color32::from_rgb(228, 228, 231)
            };

            painter.circle_filled(center, radius, bg_color);
            painter.circle_stroke(center, radius, Stroke::new(1.0_f32, stroke_col));

            let icon_color = Color32::from_rgb(24, 24, 27);
            let icon_r = size * 0.21 * scale;
            let stroke_w = (size * 0.048 * scale).clamp(1.5, 2.2);
            let stroke = Stroke::new(stroke_w, icon_color);

            // Counter-clockwise 285-degree smooth arc
            let start_angle = -0.35_f32 - hover_t * 0.18; // subtle rotation on hover!
            let sweep = std::f32::consts::PI * 1.55;
            let steps = 28;
            let mut pts = Vec::with_capacity(steps + 1);
            for i in 0..=steps {
                let t = i as f32 / steps as f32;
                let a = start_angle + t * sweep;
                pts.push(Pos2::new(
                    center.x + icon_r * a.cos(),
                    center.y + icon_r * a.sin(),
                ));
            }
            painter.add(egui::Shape::line(pts, stroke));

            // Filled triangle arrowhead
            let tip_angle = start_angle - 0.12;
            let tip = Pos2::new(
                center.x + icon_r * tip_angle.cos(),
                center.y + icon_r * tip_angle.sin(),
            );
            let back_angle = start_angle + 0.32;
            let base_center = Pos2::new(
                center.x + icon_r * back_angle.cos(),
                center.y + icon_r * back_angle.sin(),
            );
            let radial = Vec2::new(back_angle.cos(), back_angle.sin());
            let wing = (size * 0.085 * scale).clamp(2.4, 3.8);
            let p_outer = base_center + radial * wing;
            let p_inner = base_center - radial * wing;

            painter.add(egui::Shape::convex_polygon(
                vec![tip, p_outer, p_inner],
                icon_color,
                Stroke::NONE,
            ));
        }

        response
    }

    /// Circular Skip button (>|) with crisp geometry, 1px border, and hover animation
    pub fn skip_button(ui: &mut egui::Ui, size: f32) -> egui::Response {
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
        let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);

        if ui.is_rect_visible(rect) {
            let hover_t = ui.ctx().animate_bool_with_time(response.id.with("hover"), response.hovered(), 0.14);
            let down_t = ui.ctx().animate_bool_with_time(response.id.with("down"), response.is_pointer_button_down_on(), 0.08);
            let scale = 1.0 + hover_t * 0.05 - down_t * 0.07;

            let painter = ui.painter();
            let center = rect.center();
            let radius = (size / 2.0) * scale;

            let bg_v = (244.0 - hover_t * 14.0 - down_t * 10.0) as u8;
            let bg_color = Color32::from_rgb(bg_v, bg_v, (bg_v + 1).min(255));
            let stroke_col = if hover_t > 0.1 {
                Color32::from_rgb(161, 161, 170)
            } else {
                Color32::from_rgb(228, 228, 231)
            };

            painter.circle_filled(center, radius, bg_color);
            painter.circle_stroke(center, radius, Stroke::new(1.0_f32, stroke_col));

            let color = Color32::from_rgb(24, 24, 27);
            let tri_w = size * 0.20 * scale;
            let tri_h = size * 0.28 * scale;
            let offset_x = (-size * 0.03 + hover_t * 1.2) * scale;

            let p1 = Pos2::new(center.x - tri_w * 0.5 + offset_x, center.y - tri_h / 2.0);
            let p2 = Pos2::new(center.x + tri_w * 0.5 + offset_x, center.y);
            let p3 = Pos2::new(center.x - tri_w * 0.5 + offset_x, center.y + tri_h / 2.0);

            painter.add(egui::Shape::convex_polygon(
                vec![p1, p2, p3],
                color,
                Stroke::NONE,
            ));

            // Rounded vertical bar |
            let bar_w = (size * 0.05 * scale).clamp(1.8, 2.4);
            let bar_x = center.x + tri_w * 0.5 + offset_x + (size * 0.04 * scale);
            let bar_rect = Rect::from_center_size(
                Pos2::new(bar_x + bar_w / 2.0, center.y),
                Vec2::new(bar_w, tri_h),
            );
            painter.rect_filled(bar_rect, Rounding::same(bar_w / 2.0), color);
        }

        response
    }

    /// Apple Stepper Button (+ / -)
    pub fn stepper_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
        let size = Vec2::new(28.0, 24.0);
        let (rect, response) = ui.allocate_exact_size(size, Sense::click());

        if ui.is_rect_visible(rect) {
            let painter = ui.painter();
            let bg_color = if response.is_pointer_button_down_on() {
                Color32::from_rgb(215, 215, 220)
            } else if response.hovered() {
                Color32::from_rgb(229, 229, 234)
            } else {
                Color32::from_rgb(242, 242, 245)
            };

            painter.rect_filled(rect, Rounding::same(7.0), bg_color);
            painter.rect_stroke(rect, Rounding::same(7.0), Stroke::new(1.0_f32, Color32::from_rgb(220, 220, 226)));

            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                label,
                egui::FontId::proportional(14.0),
                Color32::from_rgb(17, 17, 17),
            );
        }

        response
    }

    /// Tactile Apple Pill Button
    pub fn pill_button(ui: &mut egui::Ui, label: &str, active: bool) -> egui::Response {
        let font_id = egui::FontId::proportional(11.0);
        let galley = ui.painter().layout_no_wrap(label.to_string(), font_id, Color32::WHITE);
        let text_size = galley.size();
        let desired_size = Vec2::new(text_size.x + 24.0, 26.0);
        let (rect, response) = ui.allocate_exact_size(desired_size, Sense::click());

        if ui.is_rect_visible(rect) {
            let painter = ui.painter();
            if active {
                let fill = if response.hovered() { Color32::from_rgb(38, 38, 42) } else { Color32::from_rgb(17, 17, 17) };
                painter.rect_filled(rect, Rounding::same(13.0), fill);
                painter.text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    label,
                    egui::FontId::proportional(11.0),
                    Color32::WHITE,
                );
            } else {
                let fill = if response.hovered() { Color32::from_rgb(229, 229, 234) } else { Color32::from_rgb(242, 242, 245) };
                painter.rect_filled(rect, Rounding::same(13.0), fill);
                painter.rect_stroke(rect, Rounding::same(13.0), Stroke::new(1.0_f32, Color32::from_rgb(229, 229, 234)));
                painter.text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    label,
                    egui::FontId::proportional(11.0),
                    Color32::from_rgb(82, 80, 76),
                );
            }
        }

        response
    }

    /// Apple Secondary Button (Crisp white surface button with subtle border)
    pub fn secondary_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
        let font_id = egui::FontId::proportional(11.0);
        let galley = ui.painter().layout_no_wrap(label.to_string(), font_id, Color32::BLACK);
        let text_size = galley.size();
        let desired_size = Vec2::new(text_size.x + 20.0, 26.0);
        let (rect, response) = ui.allocate_exact_size(desired_size, Sense::click());

        if ui.is_rect_visible(rect) {
            let painter = ui.painter();
            let fill = if response.is_pointer_button_down_on() {
                Color32::from_rgb(235, 235, 240)
            } else if response.hovered() {
                Color32::from_rgb(248, 248, 250)
            } else {
                Color32::WHITE
            };

            painter.rect_filled(rect, Rounding::same(8.0), fill);
            painter.rect_stroke(rect, Rounding::same(8.0), Stroke::new(1.0_f32, Color32::from_rgb(220, 220, 226)));
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                label,
                egui::FontId::proportional(11.0),
                Color32::from_rgb(17, 17, 17),
            );
        }

        response
    }

    /// Apple iOS/macOS Toggle Switch (40x22)
    pub fn apple_switch(ui: &mut egui::Ui, active: &mut bool) -> bool {
        let desired_size = Vec2::new(40.0, 22.0);
        let (rect, response) = ui.allocate_exact_size(desired_size, Sense::click());
        let mut toggled = false;

        if response.clicked() {
            *active = !*active;
            toggled = true;
        }

        if ui.is_rect_visible(rect) {
            let painter = ui.painter();
            let track_color = if *active {
                Color32::from_rgb(52, 199, 89)
            } else {
                Color32::from_rgb(229, 229, 234)
            };

            painter.rect_filled(rect, Rounding::same(11.0), track_color);

            let knob_x = if *active {
                rect.max.x - 11.0
            } else {
                rect.min.x + 11.0
            };

            let knob_center = Pos2::new(knob_x, rect.center().y);
            painter.circle_filled(knob_center, 9.0, Color32::WHITE);
            painter.circle_stroke(knob_center, 9.0, Stroke::new(0.5_f32, Color32::from_rgb(215, 215, 220)));
        }

        toggled
    }

    /// Vector Painted Status Dot Badge (Zero unicode characters!)
    pub fn status_dot_badge(
        ui: &mut egui::Ui,
        text: &str,
        dot_color: Color32,
        bg_color: Color32,
        text_color: Color32,
    ) {
        Frame::none()
            .fill(bg_color)
            .rounding(Rounding::same(12.0))
            .inner_margin(Margin::symmetric(8.0, 3.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (dot_rect, _) = ui.allocate_exact_size(Vec2::new(7.0, 7.0), Sense::hover());
                    ui.painter().circle_filled(dot_rect.center(), 3.5, dot_color);
                    ui.add_space(2.0);
                    ui.label(
                        egui::RichText::new(text)
                            .size(9.5)
                            .strong()
                            .color(text_color),
                    );
                });
            });
    }

    /// Tactile macOS Keycap Badge
    pub fn keycap_badge(ui: &mut egui::Ui, text: &str) {
        Frame::none()
            .fill(Color32::from_rgb(242, 242, 245))
            .rounding(Rounding::same(6.0))
            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(220, 220, 226)))
            .inner_margin(Margin::symmetric(6.0, 2.0))
            .show(ui, |ui| {
                ui.label(
                    egui::RichText::new(text)
                        .size(10.0)
                        .strong()
                        .color(Color32::from_rgb(72, 72, 74)),
                );
            });
    }

    /// Delete button with crisp red styling
    pub fn delete_button(ui: &mut egui::Ui) -> egui::Response {
        let button = egui::Button::new(
            egui::RichText::new("Delete Task")
                .size(11.0)
                .color(Color32::from_rgb(217, 56, 41)),
        )
        .fill(Color32::from_rgb(255, 235, 235))
        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(245, 195, 195)))
        .rounding(Rounding::same(8.0));

        ui.add(button)
    }

    /// Pinned indicator pill for Dynamic Island header
    pub fn draw_pinned_badge(ui: &mut egui::Ui, task_title: &str) {
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(8.0, 8.0), Sense::hover());
            ui.painter().circle_filled(rect.center(), 3.5, Color32::from_rgb(52, 199, 89));
            ui.add_space(3.0);
            ui.label(
                egui::RichText::new(format!("PINNED • {}", task_title))
                    .size(11.0)
                    .strong()
                    .color(Color32::from_rgb(17, 17, 17)),
            );
        });
    }
}
