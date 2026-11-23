use std::f32::consts::PI;

use gpui::{canvas, point, px, Hsla, IntoElement, PathBuilder, Pixels, Point, Styled, Window};

pub struct Icons;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LucideIcon {
    Plus,
    Minus,
    Check,
    Pin,
    PinOff,
    Search,
    X,
    ChevronDown,
    ChevronUp,
    ChevronLeft,
    ChevronRight,
    ChevronsUpDown,
    ArrowUpRight,
    Maximize2,
    Trash2,
    Play,
    Pause,
    RotateCcw,
    SkipForward,
    RefreshCw,
    Folder,
}

fn map_pt(bounds: gpui::Bounds<Pixels>, gx: f32, gy: f32) -> Point<Pixels> {
    point(
        bounds.origin.x + bounds.size.width * (gx / 24.0),
        bounds.origin.y + bounds.size.height * (gy / 24.0),
    )
}

fn paint_polyline(
    window: &mut Window,
    bounds: gpui::Bounds<Pixels>,
    color: Hsla,
    stroke_w: f32,
    pts: &[(f32, f32)],
    closed: bool,
) {
    if pts.len() < 2 {
        return;
    }
    let mut pb = PathBuilder::stroke(px(stroke_w));
    pb.move_to(map_pt(bounds, pts[0].0, pts[0].1));
    for &(x, y) in &pts[1..] {
        pb.line_to(map_pt(bounds, x, y));
    }
    if closed {
        pb.line_to(map_pt(bounds, pts[0].0, pts[0].1));
    }
    if let Ok(path) = pb.build() {
        window.paint_path(path, color);
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_arc(
    window: &mut Window,
    bounds: gpui::Bounds<Pixels>,
    color: Hsla,
    stroke_w: f32,
    cx: f32,
    cy: f32,
    r: f32,
    start_deg: f32,
    end_deg: f32,
    steps: usize,
) {
    let steps = steps.max(4);
    let mut pb = PathBuilder::stroke(px(stroke_w));
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let deg = start_deg + (end_deg - start_deg) * t;
        let rad = deg * (PI / 180.0);
        let gx = cx + r * rad.cos();
        let gy = cy + r * rad.sin();
        if i == 0 {
            pb.move_to(map_pt(bounds, gx, gy));
        } else {
            pb.line_to(map_pt(bounds, gx, gy));
        }
    }
    if let Ok(path) = pb.build() {
        window.paint_path(path, color);
    }
}

pub fn lucide_icon(icon: LucideIcon, size_px: f32, color: Hsla) -> impl IntoElement {
    let stroke_w = (size_px * (2.0 / 24.0)).clamp(1.3, 2.2);
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| match icon {
            LucideIcon::Plus => {
                paint_polyline(
                    window,
                    bounds,
                    color,
                    stroke_w,
                    &[(5., 12.), (19., 12.)],
                    false,
                );
                paint_polyline(
                    window,
                    bounds,
                    color,
                    stroke_w,
                    &[(12., 5.), (12., 19.)],
                    false,
                );
            }
            LucideIcon::Minus => {
                paint_polyline(
                    window,
                    bounds,
                    color,
                    stroke_w,
                    &[(5., 12.), (19., 12.)],
                    false,
                );
            }
            LucideIcon::Check => {
                paint_polyline(
                    window,
                    bounds,
                    color,
                    stroke_w,
                    &[(20., 6.), (9., 17.), (4., 12.)],
                    false,
                );
            }
            LucideIcon::Pin => {
                // Upright Lucide pushpin: needle + cap/body silhouette
                paint_polyline(
                    window,
                    bounds,
                    color,
                    stroke_w,
                    &[(12., 17.), (12., 22.)],
                    false,
                );
                paint_polyline(
                    window,
                    bounds,
                    color,
                    stroke_w,
                    &[
                        (5., 17.),
                        (19., 17.),
                        (19., 15.2),
                        (16.2, 13.4),
                        (15., 10.8),
                        (15., 6.5),
                        (16.5, 5.0),
                        (16.5, 3.0),
                        (7.5, 3.0),
                        (7.5, 5.0),
                        (9., 6.5),
                        (9., 10.8),
                        (7.8, 13.4),
                        (5., 15.2),
                    ],
                    true,
                );
            }
            LucideIcon::PinOff => {
                // Pushpin with diagonal slash
                paint_polyline(
                    window,
                    bounds,
                    color,
                    stroke_w,
                    &[(12., 17.), (12., 22.)],
                    false,
                );
                paint_polyline(
                    window,
                    bounds,
                    color,
                    stroke_w,
                    &[
                        (9., 9.),
                        (9., 10.8),
                        (7.8, 13.4),
                        (5., 15.2),
                        (5., 17.),
                        (17., 17.),
                    ],
                    false,
                );
                paint_polyline(
                    window,
                    bounds,
                    color,
                    stroke_w,
                    &[(15., 9.3), (15., 6.5), (16.5, 5.0), (16.5, 3.0), (8.5, 3.0)],
                    false,
                );
                paint_polyline(
                    window,
                    bounds,
                    color,
                    stroke_w,
                    &[(2., 2.), (22., 22.)],
                    false,
                );
            }
            LucideIcon::Search => {
                paint_arc(window, bounds, color, stroke_w, 11., 11., 7.5, 0., 360., 24);
                paint_polyline(
                    window,
                    bounds,
                    color,
                    stroke_w,
                    &[(21., 21.), (16.65, 16.65)],
                    false,
                );
            }
            LucideIcon::X => {
                paint_polyline(
                    window,
                    bounds,
                    color,
                    stroke_w,
                    &[(18., 6.), (6., 18.)],
                    false,
                );
                paint_polyline(
                    window,
                    bounds,
                    color,
                    stroke_w,
                    &[(6., 6.), (18., 18.)],
                    false,
                );
            }
            LucideIcon::ChevronDown => {
                paint_polyline(
                    window,
                    bounds,
                    color,
                    stroke_w,
                    &[(6., 9.), (12., 15.), (18., 9.)],
                    false,
                );
            }
            LucideIcon::ChevronUp => {
                paint_polyline(
                    window,
                    bounds,
                    color,
                    stroke_w,
                    &[(18., 15.), (12., 9.), (6., 15.)],
                    false,
                );
            }
            LucideIcon::ChevronLeft => {
                paint_polyline(
                    window,
                    bounds,
                    color,
                    stroke_w,
                    &[(15., 18.), (9., 12.), (15., 6.)],
                    false,
                );
            }
            LucideIcon::ChevronRight => {
                paint_polyline(
                    window,
                    bounds,
                    color,
                    stroke_w,
                    &[(9., 18.), (15., 12.), (9., 6.)],
                    false,
                );
            }
            LucideIcon::ChevronsUpDown => {
                paint_polyline(
                    window,
                    bounds,
                    color,
                    stroke_w,
                    &[(7., 15.), (12., 20.), (17., 15.)],
                    false,
                );
                paint_polyline(
                    window,
                    bounds,
                    color,
                    stroke_w,
                    &[(7., 9.), (12., 4.), (17., 9.)],
                    false,
                );
            }
            LucideIcon::ArrowUpRight => {
                paint_polyline(
                    window,
                    bounds,
                    color,
                    stroke_w,
                    &[(7., 17.), (17., 7.)],
                    false,
                );
                paint_polyline(
                    window,
                    bounds,
                    color,
                    stroke_w,
                    &[(7., 7.), (17., 7.), (17., 17.)],
                    false,
                );
            }
            LucideIcon::Maximize2 => {
                paint_polyline(
                    window,
                    bounds,
                    color,
                    stroke_w,
                    &[(15., 3.), (21., 3.), (21., 9.)],
                    false,
                );
                paint_polyline(
                    window,
                    bounds,
                    color,
                    stroke_w,
                    &[(9., 21.), (3., 21.), (3., 15.)],
                    false,
                );
                paint_polyline(
                    window,
                    bounds,
                    color,
                    stroke_w,
                    &[(21., 3.), (14., 10.)],
                    false,
                );
                paint_polyline(
                    window,
                    bounds,
                    color,
                    stroke_w,
                    &[(3., 21.), (10., 14.)],
                    false,
                );
            }
            LucideIcon::Trash2 => {
                paint_polyline(
                    window,
                    bounds,
                    color,
                    stroke_w,
                    &[(3., 6.), (21., 6.)],
                    false,
                );
                paint_polyline(
                    window,
                    bounds,
                    color,
                    stroke_w,
                    &[
                        (19., 6.),
                        (19., 19.5),
                        (17.5, 21.),
                        (6.5, 21.),
                        (5., 19.5),
                        (5., 6.),
                    ],
                    false,
                );
                paint_polyline(
                    window,
                    bounds,
                    color,
                    stroke_w,
                    &[
                        (8., 6.),
                        (8., 4.),
                        (9.5, 2.5),
                        (14.5, 2.5),
                        (16., 4.),
                        (16., 6.),
                    ],
                    false,
                );
                paint_polyline(
                    window,
                    bounds,
                    color,
                    stroke_w,
                    &[(10., 11.), (10., 17.)],
                    false,
                );
                paint_polyline(
                    window,
                    bounds,
                    color,
                    stroke_w,
                    &[(14., 11.), (14., 17.)],
                    false,
                );
            }
            LucideIcon::Play => {
                paint_polyline(
                    window,
                    bounds,
                    color,
                    stroke_w,
                    &[(6., 4.), (20., 12.), (6., 20.)],
                    true,
                );
            }
            LucideIcon::Pause => {
                paint_polyline(
                    window,
                    bounds,
                    color,
                    stroke_w,
                    &[(6., 4.), (10., 4.), (10., 20.), (6., 20.)],
                    true,
                );
                paint_polyline(
                    window,
                    bounds,
                    color,
                    stroke_w,
                    &[(14., 4.), (18., 4.), (18., 20.), (14., 20.)],
                    true,
                );
            }
            LucideIcon::RotateCcw => {
                paint_arc(
                    window, bounds, color, stroke_w, 12., 12., 8.5, -145., 135., 20,
                );
                paint_polyline(
                    window,
                    bounds,
                    color,
                    stroke_w,
                    &[(3., 4.), (3., 9.5), (8.5, 9.5)],
                    false,
                );
            }
            LucideIcon::SkipForward => {
                paint_polyline(
                    window,
                    bounds,
                    color,
                    stroke_w,
                    &[(5., 4.), (15., 12.), (5., 20.)],
                    true,
                );
                paint_polyline(
                    window,
                    bounds,
                    color,
                    stroke_w,
                    &[(19., 5.), (19., 19.)],
                    false,
                );
            }
            LucideIcon::RefreshCw => {
                paint_arc(
                    window, bounds, color, stroke_w, 12., 12., 8., -150., -20., 12,
                );
                paint_polyline(
                    window,
                    bounds,
                    color,
                    stroke_w,
                    &[(21., 3.), (21., 8.5), (15.5, 8.5)],
                    false,
                );
                paint_arc(window, bounds, color, stroke_w, 12., 12., 8., 30., 160., 12);
                paint_polyline(
                    window,
                    bounds,
                    color,
                    stroke_w,
                    &[(3., 21.), (3., 15.5), (8.5, 15.5)],
                    false,
                );
            }
            LucideIcon::Folder => {
                paint_polyline(
                    window,
                    bounds,
                    color,
                    stroke_w,
                    &[
                        (4., 4.),
                        (9.2, 4.),
                        (11.4, 7.),
                        (20., 7.),
                        (21.5, 8.5),
                        (21.5, 18.5),
                        (20., 20.),
                        (4., 20.),
                        (2.5, 18.5),
                        (2.5, 5.5),
                    ],
                    true,
                );
            }
        },
    )
    .w(px(size_px))
    .h(px(size_px))
    .flex_shrink_0()
}
