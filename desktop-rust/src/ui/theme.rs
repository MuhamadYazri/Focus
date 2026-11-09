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
    bg: "#F6F6F7",
    surface: "#FFFFFF",
    surface_elevated: "#FFFFFF",
    ink_primary: "#111111",
    ink_secondary: "#6E6E73",
    ink_tertiary: "#8A8680",
    border: "#E5E5EA",
    apple_green: "#34C759",
    apple_blue: "#2F6FEB",
    apple_orange: "#E37400",
    apple_gray: "#8A8680",
};

pub const DARK_THEME: ThemeColors = ThemeColors {
    bg: "#121211",
    surface: "#1C1C1E",
    surface_elevated: "#2C2C2E",
    ink_primary: "#F5F5F7",
    ink_secondary: "#A1A1A6",
    ink_tertiary: "#636366",
    border: "#38383A",
    apple_green: "#30D158",
    apple_blue: "#0A84FF",
    apple_orange: "#FF9F0A",
    apple_gray: "#8E8E93",
};
