use std::sync::OnceLock;

use gpui::{canvas, px, Hsla, IntoElement, SharedString, Styled, TransformationMatrix};

pub struct Icons;

#[repr(usize)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LucideIcon {
    Plus = 0,
    Minus = 1,
    Check = 2,
    Pin = 3,
    PinOff = 4,
    Search = 5,
    X = 6,
    ChevronDown = 7,
    ChevronUp = 8,
    ChevronLeft = 9,
    ChevronRight = 10,
    ChevronsUpDown = 11,
    ArrowUpRight = 12,
    Maximize2 = 13,
    Trash2 = 14,
    Play = 15,
    Pause = 16,
    RotateCcw = 17,
    SkipForward = 18,
    RefreshCw = 19,
    Folder = 20,
    Lock = 21,
    LockOpen = 22,
    Volume2 = 23,
    VolumeX = 24,
    Trees = 25,
    CloudRain = 26,
    Waves = 27,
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
            Self::Lock => "lock",
            Self::LockOpen => "lock-open",
            Self::Volume2 => "volume-2",
            Self::VolumeX => "volume-x",
            Self::Trees => "trees",
            Self::CloudRain => "cloud-rain",
            Self::Waves => "waves",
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
            Self::Lock => {
                r#"<rect x="3" y="11" width="18" height="11" rx="2" ry="2"/><path d="M7 11V7a5 5 0 0 1 10 0v4"/>"#
            }
            Self::LockOpen => {
                r#"<rect x="3" y="11" width="18" height="11" rx="2" ry="2"/><path d="M7 11V7a5 5 0 0 1 9.9-1"/>"#
            }
            Self::Volume2 => {
                r#"<polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5"/><path d="M15.54 8.46a5 5 0 0 1 0 7.07"/><path d="M19.07 4.93a10 10 0 0 1 0 14.14"/>"#
            }
            Self::VolumeX => {
                r#"<polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5"/><line x1="22" y1="9" x2="16" y2="15"/><line x1="16" y1="9" x2="22" y2="15"/>"#
            }
            Self::Trees => {
                r#"<path d="M10 10v.2A3 3 0 0 1 8.9 16H5a3 3 0 0 1-1-5.8V10a3 3 0 0 1 6 0Z"/><path d="M7 16v6"/><path d="M13 19v3"/><path d="M12 19h8.3a1 1 0 0 0 .7-1.7L18 14h.3a1 1 0 0 0 .7-1.7L16 9h.2a1 1 0 0 0 .8-1.7L13 3l-1.4 1.5"/>"#
            }
            Self::CloudRain => {
                r#"<path d="M4 14.899A7 7 0 1 1 15.71 8h1.79a4.5 4.5 0 0 1 2.5 8.242"/><path d="M16 14v6"/><path d="M8 14v6"/><path d="M12 16v6"/>"#
            }
            Self::Waves => {
                r#"<path d="M2 6c.6.5 1.2 1 2.5 1C7 7 7 5 9.5 5c2.6 0 2.4 2 5 2 2.5 0 2.5-2 5-2 1.3 0 1.9.5 2.5 1"/><path d="M2 12c.6.5 1.2 1 2.5 1 2.5 0 2.5-2 5-2 2.6 0 2.4 2 5 2 2.5 0 2.5-2 5-2 1.3 0 1.9.5 2.5 1"/><path d="M2 18c.6.5 1.2 1 2.5 1 2.5 0 2.5-2 5-2 2.6 0 2.4 2 5 2 2.5 0 2.5-2 5-2 1.3 0 1.9.5 2.5 1"/>"#
            }
        }
    }
}

const ICON_COUNT: usize = 28;
const SW_MIN_TENTHS: u32 = 13;
const SW_BUCKETS: usize = 10; // 13..=22
type CachedSvgSlot = OnceLock<(SharedString, &'static [u8])>;

fn cached_lucide_svg(icon: LucideIcon, sw_tenths: u32) -> (SharedString, &'static [u8]) {
    static CACHE: [[CachedSvgSlot; SW_BUCKETS]; ICON_COUNT] =
        [const { [const { OnceLock::new() }; SW_BUCKETS] }; ICON_COUNT];
    let clamped_sw = sw_tenths.clamp(SW_MIN_TENTHS, SW_MIN_TENTHS + (SW_BUCKETS as u32) - 1);
    let sw_idx = (clamped_sw - SW_MIN_TENTHS) as usize;
    CACHE[icon as usize][sw_idx]
        .get_or_init(|| {
            let sw = (clamped_sw as f32) / 10.0;
            let key =
                SharedString::from(format!("focus-lucide-{}-sw{}", icon.slug(), clamped_sw));
            let svg_str = format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="{:.1}" stroke-linecap="round" stroke-linejoin="round">{}</svg>"#,
                sw,
                icon.svg_body()
            );
            let bytes: &'static [u8] = Box::leak(svg_str.into_bytes().into_boxed_slice());
            (key, bytes)
        })
        .clone()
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
