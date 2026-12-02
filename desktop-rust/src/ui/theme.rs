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
    bg: "#EFEFEF",
    surface: "#FAFAFA",
    surface_elevated: "#FFFFFF",
    ink_primary: "#141414",
    ink_secondary: "#595959",
    ink_tertiary: "#808080",
    border: "#DEDEDE",
    apple_green: "#2D6A4F",
    apple_blue: "#2B5B84",
    apple_orange: "#C86D1E",
    apple_gray: "#8A8A8A",
};

pub const DARK_THEME: ThemeColors = ThemeColors {
    bg: "#121212",
    surface: "#1A1A1A",
    surface_elevated: "#242424",
    ink_primary: "#F2F2F2",
    ink_secondary: "#A1A1A1",
    ink_tertiary: "#787878",
    border: "#2B2B2B",
    apple_green: "#4CA976",
    apple_blue: "#5890C4",
    apple_orange: "#E89242",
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
    rgba_u8(20, 20, 20, 255)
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
                bg_background: rgba_u8(18, 18, 18, 255), // #121212
                bg_card: rgba_u8(26, 26, 26, 255),       // #1A1A1A
                bg_muted: rgba_u8(36, 36, 36, 255),      // #242424
                fg_primary: rgba_u8(242, 242, 242, 255), // #F2F2F2
                fg_secondary: rgba_u8(161, 161, 161, 255), // #A1A1A1
                fg_muted: rgba_u8(120, 120, 120, 255),   // #787878
                minutes_stone: rgba_u8(107, 107, 107, 255), // #6B6B6B
                border: rgba_u8(43, 43, 43, 255),        // #2B2B2B
                primary: rgba_u8(242, 242, 242, 255),    // #F2F2F2
                primary_hover: rgba_u8(222, 222, 222, 255), // #DEDEDE
                primary_fg: rgba_u8(18, 18, 18, 255),    // #121212
                emerald: rgba_u8(76, 169, 118, 255),     // #4CA976 (action/status)
                orange: rgba_u8(232, 146, 66, 255),      // #E89242 (action accent)
                destructive: rgba_u8(224, 106, 80, 255), // #E06A50 (destructive action)
                link_blue: rgba_u8(88, 144, 196, 255),   // #5890C4
                fill_primary: rgba_u8(242, 242, 242, 38),
                fill_secondary: rgba_u8(242, 242, 242, 24),
                fill_tertiary: rgba_u8(242, 242, 242, 14),
                fill_quaternary: rgba_u8(242, 242, 242, 8),
                pill_secondary_bg: rgba_u8(26, 26, 26, 255),
                pill_secondary_hover: rgba_u8(36, 36, 36, 255),
                surface_active: rgba_u8(242, 242, 242, 24),
                glass_thin: rgba_u8(26, 26, 26, 240),
                glass_thick: rgba_u8(26, 26, 26, 252),
                glass_rim: rgba_u8(43, 43, 43, 255),
            }
        } else {
            Self {
                is_dark: false,
                bg_background: rgba_u8(239, 239, 239, 255), // #EFEFEF
                bg_card: rgba_u8(250, 250, 250, 255),       // #FAFAFA
                bg_muted: rgba_u8(228, 228, 228, 255),      // #E4E4E4
                fg_primary: rgba_u8(20, 20, 20, 255),       // #141414
                fg_secondary: rgba_u8(89, 89, 89, 255),     // #595959
                fg_muted: rgba_u8(128, 128, 128, 255),      // #808080
                minutes_stone: rgba_u8(138, 138, 138, 255), // #8A8A8A
                border: rgba_u8(222, 222, 222, 255),        // #DEDEDE
                primary: rgba_u8(23, 23, 23, 255),          // #171717
                primary_hover: rgba_u8(43, 43, 43, 255),    // #2B2B2B
                primary_fg: rgba_u8(255, 255, 255, 255),    // #FFFFFF
                emerald: rgba_u8(45, 106, 79, 255),         // #2D6A4F (action/status)
                orange: rgba_u8(200, 109, 30, 255),         // #C86D1E (action accent)
                destructive: rgba_u8(184, 74, 50, 255),     // #B84A32 (destructive action)
                link_blue: rgba_u8(43, 91, 132, 255),       // #2B5B84
                fill_primary: rgba_u8(20, 20, 20, 32),
                fill_secondary: rgba_u8(20, 20, 20, 20),
                fill_tertiary: rgba_u8(20, 20, 20, 12),
                fill_quaternary: rgba_u8(20, 20, 20, 6),
                pill_secondary_bg: rgba_u8(250, 250, 250, 255),
                pill_secondary_hover: rgba_u8(239, 239, 239, 255),
                surface_active: rgba_u8(20, 20, 20, 16),
                glass_thin: rgba_u8(250, 250, 250, 240),
                glass_thick: rgba_u8(250, 250, 250, 252),
                glass_rim: rgba_u8(222, 222, 222, 255),
            }
        }
    }
}
