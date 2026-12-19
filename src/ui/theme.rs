use ratatui::style::Color;

use crate::config::{ThemeConfig, ThemePreset};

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
        let mut theme = preset_theme(config.preset);

        theme.border = resolve_color(config.colors.bright_black.as_deref(), theme.border);
        theme.accent = resolve_color(config.colors.cyan.as_deref(), theme.accent);
        theme.muted = resolve_color(config.colors.bright_black.as_deref(), theme.muted);
        theme.success = resolve_color(config.colors.green.as_deref(), theme.success);
        theme.warning = resolve_color(config.colors.yellow.as_deref(), theme.warning);
        theme.error = resolve_color(config.colors.red.as_deref(), theme.error);
        theme.progress = resolve_color(config.colors.cyan.as_deref(), theme.progress);

        theme
    }
}

// checks if the overridden optino actualy exists and is a real color, uses the fallback value otherwise
fn resolve_color(value: Option<&str>, fallback: Color) -> Color {
    value.and_then(parse_hex_color).unwrap_or(fallback)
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

fn preset_theme(preset: ThemePreset) -> Theme {
    match preset {
        ThemePreset::Native => Theme {
            border: Color::Indexed(8),
            accent: Color::Indexed(6),
            muted: Color::Indexed(8),
            success: Color::Indexed(2),
            warning: Color::Indexed(3),
            error: Color::Indexed(1),
            progress: Color::Indexed(6),
        },
        ThemePreset::CatppuccinMocha => Theme {
            border: Color::Rgb(108, 112, 134),
            accent: Color::Rgb(203, 166, 247),
            muted: Color::Rgb(108, 112, 134),
            success: Color::Rgb(166, 227, 161),
            warning: Color::Rgb(249, 226, 175),
            error: Color::Rgb(243, 139, 168),
            progress: Color::Rgb(148, 226, 213),
        },
        ThemePreset::TokyoNightDark => Theme {
            border: Color::Rgb(86, 95, 137),
            accent: Color::Rgb(125, 207, 255),
            muted: Color::Rgb(86, 95, 137),
            success: Color::Rgb(158, 206, 106),
            warning: Color::Rgb(224, 175, 104),
            error: Color::Rgb(247, 118, 142),
            progress: Color::Rgb(122, 162, 247),
        },
        ThemePreset::Everforest => Theme {
            border: Color::Rgb(122, 132, 120),
            accent: Color::Rgb(131, 192, 146),
            muted: Color::Rgb(122, 132, 120),
            success: Color::Rgb(167, 192, 128),
            warning: Color::Rgb(219, 188, 127),
            error: Color::Rgb(230, 126, 128),
            progress: Color::Rgb(127, 187, 179),
        },
        ThemePreset::Dracula => Theme {
            border: Color::Rgb(98, 114, 164),
            accent: Color::Rgb(139, 233, 253),
            muted: Color::Rgb(98, 114, 164),
            success: Color::Rgb(80, 250, 123),
            warning: Color::Rgb(241, 250, 140),
            error: Color::Rgb(255, 85, 85),
            progress: Color::Rgb(139, 233, 253),
        },
        ThemePreset::GruvboxDark => Theme {
            border: Color::Rgb(146, 131, 116),
            accent: Color::Rgb(142, 192, 124),
            muted: Color::Rgb(146, 131, 116),
            success: Color::Rgb(184, 187, 38),
            warning: Color::Rgb(250, 189, 47),
            error: Color::Rgb(251, 73, 52),
            progress: Color::Rgb(131, 165, 152),
        },
        ThemePreset::RosePine => Theme {
            border: Color::Rgb(110, 106, 134),
            accent: Color::Rgb(196, 167, 231),
            muted: Color::Rgb(110, 106, 134),
            success: Color::Rgb(49, 116, 143),
            warning: Color::Rgb(246, 193, 119),
            error: Color::Rgb(235, 111, 146),
            progress: Color::Rgb(156, 207, 216),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::Theme;
    use crate::config::{ThemeConfig, ThemePreset};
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

    #[test]
    fn named_presets_use_their_own_palette_colors() {
        let presets = [
            (
                ThemePreset::CatppuccinMocha,
                Color::Rgb(203, 166, 247),
                Color::Rgb(243, 139, 168),
            ),
            (
                ThemePreset::TokyoNightDark,
                Color::Rgb(125, 207, 255),
                Color::Rgb(247, 118, 142),
            ),
            (
                ThemePreset::Everforest,
                Color::Rgb(131, 192, 146),
                Color::Rgb(230, 126, 128),
            ),
            (
                ThemePreset::Dracula,
                Color::Rgb(139, 233, 253),
                Color::Rgb(255, 85, 85),
            ),
            (
                ThemePreset::GruvboxDark,
                Color::Rgb(142, 192, 124),
                Color::Rgb(251, 73, 52),
            ),
            (
                ThemePreset::RosePine,
                Color::Rgb(196, 167, 231),
                Color::Rgb(235, 111, 146),
            ),
        ];

        for (preset, expected_accent, expected_error) in presets {
            let config = ThemeConfig {
                preset,
                ..ThemeConfig::default()
            };

            let theme = Theme::from_config(&config);

            assert_eq!(theme.accent, expected_accent);
            assert_eq!(theme.error, expected_error);
        }
    }

    #[test]
    fn custom_colors_override_the_selected_preset() {
        let mut config = ThemeConfig {
            preset: ThemePreset::Dracula,
            ..ThemeConfig::default()
        };

        config.colors.red = Some(String::from("#12ABEF"));
        config.colors.bright_black = Some(String::from("#445566"));

        let theme = Theme::from_config(&config);

        assert_eq!(theme.error, Color::Rgb(18, 171, 239));
        assert_eq!(theme.border, Color::Rgb(68, 85, 102));
    }
}
