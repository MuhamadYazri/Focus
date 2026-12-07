use gpui::{Hsla, Rgba};

#[derive(Debug, Clone, Copy)]
pub struct ThemeColors {
    pub bg: &'static str,
    pub surface: &'static str,
    pub surface_elevated: &'static str,
    pub ink_primary: &'static str,
    pub ink_secondary: &'static str,
    pub ink_tertiary: &'static str,
    pub border: &'static str,
    pub apple_green: &'static str,
    pub apple_blue: &'static str,
    pub apple_orange: &'static str,
    pub apple_gray: &'static str,
}

pub const LIGHT_THEME: ThemeColors = ThemeColors {
    bg: "#F4F4F4",
    surface: "#FFFFFF",
    surface_elevated: "#EBEBEB",
    ink_primary: "#111111",
    ink_secondary: "#6B6B6B",
    ink_tertiary: "#8A8A8A",
    border: "#E4E4E4",
    apple_green: "#059669",
    apple_blue: "#2563EB",
    apple_orange: "#EA580C",
    apple_gray: "#8A8A8A",
};

pub const DARK_THEME: ThemeColors = ThemeColors {
    bg: "#0A0A0A",
    surface: "#141414",
    surface_elevated: "#1C1C1C",
    ink_primary: "#F5F5F5",
    ink_secondary: "#9A9A9A",
    ink_tertiary: "#737373",
    border: "#262626",
    apple_green: "#10B981",
    apple_blue: "#3B82F6",
    apple_orange: "#F97316",
    apple_gray: "#6B6B6B",
};

#[inline]
pub fn rgba_u8(r: u8, g: u8, b: u8, a: u8) -> Hsla {
    Rgba {
        r: r as f32 / 255.0,
        g: g as f32 / 255.0,
        b: b as f32 / 255.0,
        a: a as f32 / 255.0,
    }
    .into()
}

#[inline]
pub fn with_alpha(c: Hsla, alpha: f32) -> Hsla {
    Hsla {
        a: (c.a * alpha).clamp(0.0, 1.0),
        ..c
    }
}

pub fn parse_hex_color(hex: &str) -> Hsla {
    let h = hex.trim().trim_start_matches('#');
    if h.len() >= 6 {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&h[0..2], 16),
            u8::from_str_radix(&h[2..4], 16),
            u8::from_str_radix(&h[4..6], 16),
        ) {
            return rgba_u8(r, g, b, 255);
        }
    }
    rgba_u8(17, 17, 17, 255)
}

#[derive(Debug, Clone, Copy)]
pub struct FocusPalette {
    pub is_dark: bool,
    pub bg_background: Hsla,
    pub bg_card: Hsla,
    pub bg_muted: Hsla,
    pub fg_primary: Hsla,
    pub fg_secondary: Hsla,
    pub fg_muted: Hsla,
    pub minutes_stone: Hsla,
    pub border: Hsla,
    pub primary: Hsla,
    pub primary_hover: Hsla,
    pub primary_fg: Hsla,
    pub emerald: Hsla,
    pub orange: Hsla,
    pub destructive: Hsla,
    pub link_blue: Hsla,
    pub fill_primary: Hsla,
    pub fill_secondary: Hsla,
    pub fill_tertiary: Hsla,
    pub fill_quaternary: Hsla,
    pub pill_secondary_bg: Hsla,
    pub pill_secondary_hover: Hsla,
    pub surface_active: Hsla,
    pub glass_thin: Hsla,
    pub glass_thick: Hsla,
    pub glass_rim: Hsla,
}

impl FocusPalette {
    pub fn for_dark(is_dark: bool) -> Self {
        if is_dark {
            Self {
                is_dark: true,
                bg_background: rgba_u8(10, 10, 10, 255),    // #0A0A0A
                bg_card: rgba_u8(20, 20, 20, 255),          // #141414
                bg_muted: rgba_u8(28, 28, 28, 255),         // #1C1C1C
                fg_primary: rgba_u8(245, 245, 245, 255),    // #F5F5F5
                fg_secondary: rgba_u8(154, 154, 154, 255),  // #9A9A9A
                fg_muted: rgba_u8(115, 115, 115, 255),      // #737373
                minutes_stone: rgba_u8(120, 120, 120, 255), // #787878
                border: rgba_u8(38, 38, 38, 255),           // #262626
                primary: rgba_u8(245, 245, 245, 255),       // #F5F5F5
                primary_hover: rgba_u8(224, 224, 224, 255), // #E0E0E0
                primary_fg: rgba_u8(10, 10, 10, 255),       // #0A0A0A
                emerald: rgba_u8(16, 185, 129, 255),        // #10B981
                orange: rgba_u8(249, 115, 22, 255),         // #F97316
                destructive: rgba_u8(239, 68, 68, 255),     // #EF4444
                link_blue: rgba_u8(59, 130, 246, 255),      // #3B82F6
                fill_primary: rgba_u8(245, 245, 245, 38),
                fill_secondary: rgba_u8(245, 245, 245, 24),
                fill_tertiary: rgba_u8(245, 245, 245, 14),
                fill_quaternary: rgba_u8(245, 245, 245, 8),
                pill_secondary_bg: rgba_u8(20, 20, 20, 255),
                pill_secondary_hover: rgba_u8(28, 28, 28, 255),
                surface_active: rgba_u8(245, 245, 245, 24),
                glass_thin: rgba_u8(20, 20, 20, 242),
                glass_thick: rgba_u8(20, 20, 20, 252),
                glass_rim: rgba_u8(38, 38, 38, 255),
            }
        } else {
            Self {
                is_dark: false,
                bg_background: rgba_u8(244, 244, 244, 255), // #F4F4F4
                bg_card: rgba_u8(255, 255, 255, 255),       // #FFFFFF (closer = brighter)
                bg_muted: rgba_u8(235, 235, 235, 255),      // #EBEBEB
                fg_primary: rgba_u8(17, 17, 17, 255),       // #111111
                fg_secondary: rgba_u8(107, 107, 107, 255),  // #6B6B6B
                fg_muted: rgba_u8(138, 138, 138, 255),      // #8A8A8A
                minutes_stone: rgba_u8(138, 138, 138, 255), // #8A8A8A
                border: rgba_u8(228, 228, 228, 255),        // #E4E4E4
                primary: rgba_u8(17, 17, 17, 255),          // #111111
                primary_hover: rgba_u8(38, 38, 38, 255),    // #262626
                primary_fg: rgba_u8(255, 255, 255, 255),    // #FFFFFF
                emerald: rgba_u8(5, 150, 105, 255),         // #059669
                orange: rgba_u8(234, 88, 12, 255),          // #EA580C
                destructive: rgba_u8(220, 38, 38, 255),     // #DC2626
                link_blue: rgba_u8(37, 99, 235, 255),       // #2563EB
                fill_primary: rgba_u8(17, 17, 17, 32),
                fill_secondary: rgba_u8(17, 17, 17, 20),
                fill_tertiary: rgba_u8(17, 17, 17, 12),
                fill_quaternary: rgba_u8(17, 17, 17, 6),
                pill_secondary_bg: rgba_u8(255, 255, 255, 255),
                pill_secondary_hover: rgba_u8(235, 235, 235, 255),
                surface_active: rgba_u8(17, 17, 17, 16),
                glass_thin: rgba_u8(255, 255, 255, 242),
                glass_thick: rgba_u8(255, 255, 255, 252),
                glass_rim: rgba_u8(228, 228, 228, 255),
            }
        }
    }
}
