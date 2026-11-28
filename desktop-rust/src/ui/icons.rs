use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use gpui::{canvas, px, Hsla, IntoElement, SharedString, Styled, TransformationMatrix};

pub struct Icons;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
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

impl LucideIcon {
    fn slug(self) -> &'static str {
        match self {
            Self::Plus => "plus",
            Self::Minus => "minus",
            Self::Check => "check",
            Self::Pin => "pin",
            Self::PinOff => "pin-off",
            Self::Search => "search",
            Self::X => "x",
            Self::ChevronDown => "chevron-down",
            Self::ChevronUp => "chevron-up",
            Self::ChevronLeft => "chevron-left",
            Self::ChevronRight => "chevron-right",
            Self::ChevronsUpDown => "chevrons-up-down",
            Self::ArrowUpRight => "arrow-up-right",
            Self::Maximize2 => "maximize-2",
            Self::Trash2 => "trash-2",
            Self::Play => "play",
            Self::Pause => "pause",
            Self::RotateCcw => "rotate-ccw",
            Self::SkipForward => "skip-forward",
            Self::RefreshCw => "refresh-cw",
            Self::Folder => "folder",
        }
    }

    fn svg_body(self) -> &'static str {
        match self {
            Self::Plus => r#"<path d="M5 12H19M12 5V19"/>"#,
            Self::Minus => r#"<path d="M5 12H19"/>"#,
            Self::Check => r#"<path d="M20 6L9 17L4 12"/>"#,
            Self::Pin => {
                r#"<path d="M12 17V22M5 17H19V15.2L16.2 13.4L15 10.8V6.5L16.5 5V3H7.5V5L9 6.5V10.8L7.8 13.4L5 15.2Z"/>"#
            }
            Self::PinOff => {
                r#"<path d="M12 17V22M9 9V10.8L7.8 13.4L5 15.2V17H17M15 9.3V6.5L16.5 5V3H8.5M2 2L22 22"/>"#
            }
            Self::Search => r#"<circle cx="11" cy="11" r="7.5"/><path d="M21 21L16.65 16.65"/>"#,
            Self::X => r#"<path d="M18 6L6 18M6 6L18 18"/>"#,
            Self::ChevronDown => r#"<path d="M6 9L12 15L18 9"/>"#,
            Self::ChevronUp => r#"<path d="M18 15L12 9L6 15"/>"#,
            Self::ChevronLeft => r#"<path d="M15 18L9 12L15 6"/>"#,
            Self::ChevronRight => r#"<path d="M9 18L15 12L9 6"/>"#,
            Self::ChevronsUpDown => r#"<path d="M7 15L12 20L17 15M7 9L12 4L17 9"/>"#,
            Self::ArrowUpRight => r#"<path d="M7 17L17 7M7 7H17V17"/>"#,
            Self::Maximize2 => r#"<path d="M15 3H21V9M9 21H3V15M21 3L14 10M3 21L10 14"/>"#,
            Self::Trash2 => {
                r#"<path d="M3 6H21M19 6V19.5L17.5 21H6.5L5 19.5V6M8 6V4L9.5 2.5H14.5L16 4V6M10 11V17M14 11V17"/>"#
            }
            Self::Play => r#"<path d="M6 4L20 12L6 20Z"/>"#,
            Self::Pause => r#"<path d="M6 4H10V20H6ZM14 4H18V20H14Z"/>"#,
            Self::RotateCcw => r#"<path d="M5.04 7.12A8.5 8.5 0 1 1 5.99 18.01M3 4V9.5H8.5"/>"#,
            Self::SkipForward => r#"<path d="M5 4L15 12L5 20ZM19 5V19"/>"#,
            Self::RefreshCw => {
                r#"<path d="M5.07 8A8 8 0 0 1 19.52 9.26M21 3V8.5H15.5M18.93 16A8 8 0 0 1 4.48 14.74M3 21V15.5H8.5"/>"#
            }
            Self::Folder => r#"<path d="M4 4H9.2L11.4 7H20L21.5 8.5V18.5L20 20H4L2.5 18.5V5.5Z"/>"#,
        }
    }
}

type IconSvgCache = HashMap<(LucideIcon, u32), (SharedString, &'static [u8])>;

fn cached_lucide_svg(icon: LucideIcon, sw_tenths: u32) -> (SharedString, &'static [u8]) {
    static CACHE: OnceLock<Mutex<IconSvgCache>> = OnceLock::new();
    let map = CACHE.get_or_init(|| Mutex::new(HashMap::with_capacity(64)));
    let mut guard = map.lock().unwrap();
    if let Some(entry) = guard.get(&(icon, sw_tenths)) {
        return entry.clone();
    }
    let sw = (sw_tenths as f32) / 10.0;
    let key = SharedString::from(format!("focus-lucide-{}-sw{}", icon.slug(), sw_tenths));
    let svg_str = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="{:.1}" stroke-linecap="round" stroke-linejoin="round">{}</svg>"#,
        sw,
        icon.svg_body()
    );
    let bytes: &'static [u8] = Box::leak(svg_str.into_bytes().into_boxed_slice());
    guard.insert((icon, sw_tenths), (key.clone(), bytes));
    (key, bytes)
}

pub fn lucide_icon(icon: LucideIcon, size_px: f32, color: Hsla) -> impl IntoElement {
    let stroke_w = (size_px * (2.0 / 24.0)).clamp(1.3, 2.2);
    let sw_tenths = (stroke_w * 10.0).round() as u32;
    let (cache_key, svg_bytes) = cached_lucide_svg(icon, sw_tenths);
    canvas(
        |_, _, _| {},
        move |bounds, _, window, cx| {
            let _ = window.paint_svg(
                bounds,
                cache_key.clone(),
                Some(svg_bytes),
                TransformationMatrix::unit(),
                color,
                cx,
            );
        },
    )
    .w(px(size_px))
    .h(px(size_px))
    .flex_shrink_0()
}
