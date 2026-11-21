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
    bg: "#EAE6DF",
    surface: "#F5F2EC",
    surface_elevated: "#FAF8F4",
    ink_primary: "#171513",
    ink_secondary: "#5E584F",
    ink_tertiary: "#857E73",
    border: "#DDD7CD",
    apple_green: "#2D6A4F",
    apple_blue: "#2B5B84",
    apple_orange: "#C86D1E",
    apple_gray: "#8C867B",
};

pub const DARK_THEME: ThemeColors = ThemeColors {
    bg: "#141311",
    surface: "#1C1A18",
    surface_elevated: "#262421",
    ink_primary: "#EFECE6",
    ink_secondary: "#A6A096",
    ink_tertiary: "#7E786E",
    border: "#2C2925",
    apple_green: "#4CA976",
    apple_blue: "#5890C4",
    apple_orange: "#E89242",
    apple_gray: "#6E6960",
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
    rgba_u8(23, 21, 19, 255)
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
                bg_background: rgba_u8(20, 19, 17, 255), // #141311
                bg_card: rgba_u8(28, 26, 24, 255),       // #1C1A18
                bg_muted: rgba_u8(38, 36, 33, 255),      // #262421
                fg_primary: rgba_u8(239, 236, 230, 255), // #EFECE6
                fg_secondary: rgba_u8(166, 160, 150, 255), // #A6A096
                fg_muted: rgba_u8(126, 120, 110, 255),   // #7E786E
                minutes_stone: rgba_u8(110, 105, 96, 255), // #6E6960
                border: rgba_u8(44, 41, 37, 255),        // #2C2925
                primary: rgba_u8(239, 236, 230, 255),    // #EFECE6
                primary_hover: rgba_u8(224, 220, 212, 255), // #E0DCD4
                primary_fg: rgba_u8(20, 19, 17, 255),    // #141311
                emerald: rgba_u8(76, 169, 118, 255),     // #4CA976
                orange: rgba_u8(232, 146, 66, 255),      // #E89242
                destructive: rgba_u8(224, 106, 80, 255), // #E06A50
                link_blue: rgba_u8(88, 144, 196, 255),   // #5890C4
                fill_primary: rgba_u8(239, 236, 230, 38),
                fill_secondary: rgba_u8(239, 236, 230, 24),
                fill_tertiary: rgba_u8(239, 236, 230, 14),
                fill_quaternary: rgba_u8(239, 236, 230, 8),
                pill_secondary_bg: rgba_u8(28, 26, 24, 255),
                pill_secondary_hover: rgba_u8(38, 36, 33, 255),
                surface_active: rgba_u8(239, 236, 230, 24),
                glass_thin: rgba_u8(28, 26, 24, 240),
                glass_thick: rgba_u8(28, 26, 24, 252),
                glass_rim: rgba_u8(44, 41, 37, 255),
            }
        } else {
            Self {
                is_dark: false,
                bg_background: rgba_u8(234, 230, 223, 255), // #EAE6DF
                bg_card: rgba_u8(245, 242, 236, 255),       // #F5F2EC
                bg_muted: rgba_u8(226, 221, 212, 255),      // #E2DDD4
                fg_primary: rgba_u8(23, 21, 19, 255),       // #171513
                fg_secondary: rgba_u8(94, 88, 79, 255),     // #5E584F
                fg_muted: rgba_u8(133, 126, 115, 255),      // #857E73
                minutes_stone: rgba_u8(140, 134, 123, 255), // #8C867B
                border: rgba_u8(221, 215, 205, 255),        // #DDD7CD
                primary: rgba_u8(23, 21, 19, 255),          // #171513
                primary_hover: rgba_u8(46, 42, 38, 255),    // #2E2A26
                primary_fg: rgba_u8(255, 255, 255, 255),    // #FFFFFF
                emerald: rgba_u8(45, 106, 79, 255),         // #2D6A4F
                orange: rgba_u8(200, 109, 30, 255),         // #C86D1E
                destructive: rgba_u8(184, 74, 50, 255),     // #B84A32
                link_blue: rgba_u8(43, 91, 132, 255),       // #2B5B84
                fill_primary: rgba_u8(23, 21, 19, 32),
                fill_secondary: rgba_u8(23, 21, 19, 20),
                fill_tertiary: rgba_u8(23, 21, 19, 12),
                fill_quaternary: rgba_u8(23, 21, 19, 6),
                pill_secondary_bg: rgba_u8(245, 242, 236, 255),
                pill_secondary_hover: rgba_u8(234, 230, 223, 255),
                surface_active: rgba_u8(23, 21, 19, 16),
                glass_thin: rgba_u8(245, 242, 236, 240),
                glass_thick: rgba_u8(245, 242, 236, 252),
                glass_rim: rgba_u8(221, 215, 205, 255),
            }
        }
    }
}
