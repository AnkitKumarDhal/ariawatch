use ratatui::style::Color;

use crate::{config::ThemeConfig, logging};

#[derive(Debug, Clone, Copy)]
pub(super) struct Theme {
    pub(super) border: Color,
    pub(super) accent: Color,
    pub(super) muted: Color,
    pub(super) success: Color,
    pub(super) warning: Color,
    pub(super) error: Color,
    pub(super) progress: Color,
}

impl Theme {
    // inits the theme colors
    pub(super) fn from_config(config: &ThemeConfig) -> Self {
        if config.preset.as_str() != "native" {
            logging::warn(
                "Non-native theme presets are not implemented yet; using native terminal colors",
            );
        }

        Self {
            border: resolve_color(config.colors.bright_black.as_deref(), 8),
            accent: resolve_color(config.colors.cyan.as_deref(), 6),
            muted: resolve_color(config.colors.bright_black.as_deref(), 8),
            success: resolve_color(config.colors.green.as_deref(), 2),
            warning: resolve_color(config.colors.yellow.as_deref(), 3),
            error: resolve_color(config.colors.red.as_deref(), 1),
            progress: resolve_color(config.colors.cyan.as_deref(), 6),
        }
    }
}

// returns a hex color
fn resolve_color(value: Option<&str>, default_index: u8) -> Color {
    value
        .and_then(parse_hex_color)
        .unwrap_or(Color::Indexed(default_index))
}

// this one parses the hex color
fn parse_hex_color(value: &str) -> Option<Color> {
    let value = value.strip_prefix("#").unwrap_or(value);

    if value.len() != 6 || !value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }

    let red = u8::from_str_radix(&value[0..2], 16).ok()?;
    let green = u8::from_str_radix(&value[2..4], 16).ok()?;
    let blue = u8::from_str_radix(&value[4..6], 16).ok()?;

    Some(Color::Rgb(red, green, blue))
}

#[cfg(test)]
mod tests {
    use super::Theme;
    use crate::config::ThemeConfig;
    use ratatui::style::Color;

    #[test]
    fn native_theme_uses_terminal_ansi_colors() {
        let theme = Theme::from_config(&ThemeConfig::default());

        assert_eq!(theme.border, Color::Indexed(8));
        assert_eq!(theme.accent, Color::Indexed(6));
        assert_eq!(theme.success, Color::Indexed(2));
        assert_eq!(theme.warning, Color::Indexed(3));
        assert_eq!(theme.error, Color::Indexed(1));
    }

    #[test]
    fn custom_colors_override_native_terminal_colors() {
        let mut config = ThemeConfig::default();
        config.colors.cyan = Some(String::from("#12ABEF"));

        let theme = Theme::from_config(&config);

        assert_eq!(theme.accent, Color::Rgb(0x12, 0xAB, 0xEF));
        assert_eq!(theme.progress, Color::Rgb(0x12, 0xAB, 0xEF));
    }
}
