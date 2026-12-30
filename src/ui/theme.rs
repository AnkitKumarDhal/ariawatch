use crate::config::{ThemeConfig, ThemePreset};
use ratatui::style::{Color, Modifier, Style};

// ALL the ansi colors that can be overridden
pub(super) const ANSI_BLACK: usize = 0;
pub(super) const ANSI_RED: usize = 1;
pub(super) const ANSI_GREEN: usize = 2;
pub(super) const ANSI_YELLOW: usize = 3;
pub(super) const ANSI_BLUE: usize = 4;
pub(super) const ANSI_MAGENTA: usize = 5;
pub(super) const ANSI_CYAN: usize = 6;
pub(super) const ANSI_WHITE: usize = 7;
pub(super) const ANSI_BRIGHT_BLACK: usize = 8;
pub(super) const ANSI_BRIGHT_RED: usize = 9;
pub(super) const ANSI_BRIGHT_GREEN: usize = 10;
pub(super) const ANSI_BRIGHT_YELLOW: usize = 11;
pub(super) const ANSI_BRIGHT_BLUE: usize = 12;
pub(super) const ANSI_BRIGHT_MAGENTA: usize = 13;
pub(super) const ANSI_BRIGHT_CYAN: usize = 14;
pub(super) const ANSI_BRIGHT_WHITE: usize = 15;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Symbols {
    pub(super) queue_cursor: &'static str,
    pub(super) list_cursor: &'static str,
    pub(super) group_collapsed: &'static str,
    pub(super) group_expanded: &'static str,

    pub(super) folder: &'static str,
    pub(super) torrent: &'static str,
    pub(super) file: &'static str,

    pub(super) success: &'static str,
    pub(super) failure: &'static str,
    pub(super) bullet: &'static str,
    pub(super) ellipsis: &'static str,

    pub(super) separator: &'static str,
    pub(super) up_down: &'static str,
    pub(super) icon_gap: &'static str,

    pub(super) download_arrow: &'static str,
    pub(super) upload_arrow: &'static str,
}

const UNICODE_SYMBOLS: Symbols = Symbols {
    queue_cursor: "▶",
    list_cursor: "›",
    group_collapsed: "▸",
    group_expanded: "▾",

    folder: "󰉋",
    torrent: "󰆧",
    file: "󰈙",

    success: "✓",
    failure: "✕",
    bullet: "•",
    ellipsis: "…",

    separator: "·",
    up_down: "↑/↓",
    icon_gap: "\u{2002}",

    download_arrow: "↓",
    upload_arrow: "↑",
};

const ASCII_SYMBOLS: Symbols = Symbols {
    queue_cursor: ">",
    list_cursor: ">",
    group_collapsed: "+",
    group_expanded: "-",

    folder: "[D]",
    torrent: "[T]",
    file: "[F]",

    success: "OK",
    failure: "X",
    bullet: "*",
    ellipsis: "...",

    separator: "|",
    up_down: "Up/Down",
    icon_gap: " ",

    download_arrow: "v",
    upload_arrow: "^",
};

#[derive(Debug, Clone, Copy)]
pub(super) struct Theme {
    pub(super) border: Color,
    pub(super) accent: Color,
    pub(super) muted: Color,
    pub(super) success: Color,
    pub(super) warning: Color,
    pub(super) error: Color,
    pub(super) progress: Color,
    pub(super) ansi: [Color; 16],
    pub(super) symbols: Symbols,
}

impl Theme {
    // inits the theme colors
    pub(super) fn from_config(config: &ThemeConfig) -> Self {
        let mut theme = preset_theme(config.preset);

        theme.symbols = if config.ascii_fallback {
            ASCII_SYMBOLS
        } else {
            UNICODE_SYMBOLS
        };

        let overrides = [
            (ANSI_BLACK, config.colors.black.as_deref()),
            (ANSI_RED, config.colors.red.as_deref()),
            (ANSI_GREEN, config.colors.green.as_deref()),
            (ANSI_YELLOW, config.colors.yellow.as_deref()),
            (ANSI_BLUE, config.colors.blue.as_deref()),
            (ANSI_MAGENTA, config.colors.magenta.as_deref()),
            (ANSI_CYAN, config.colors.cyan.as_deref()),
            (ANSI_WHITE, config.colors.white.as_deref()),
            (ANSI_BRIGHT_BLACK, config.colors.bright_black.as_deref()),
            (ANSI_BRIGHT_RED, config.colors.bright_red.as_deref()),
            (ANSI_BRIGHT_GREEN, config.colors.bright_green.as_deref()),
            (ANSI_BRIGHT_YELLOW, config.colors.bright_yellow.as_deref()),
            (ANSI_BRIGHT_BLUE, config.colors.bright_blue.as_deref()),
            (ANSI_BRIGHT_MAGENTA, config.colors.bright_magenta.as_deref()),
            (ANSI_BRIGHT_CYAN, config.colors.bright_cyan.as_deref()),
            (ANSI_BRIGHT_WHITE, config.colors.bright_white.as_deref()),
        ];

        for (index, value) in overrides {
            theme.ansi[index] = resolve_color(value, theme.ansi[index]);
        }

        theme.border = theme.ansi[ANSI_BRIGHT_BLACK];
        theme.muted = theme.ansi[ANSI_BRIGHT_BLACK];

        theme.success = resolve_color(config.colors.green.as_deref(), theme.success);
        theme.warning = resolve_color(config.colors.yellow.as_deref(), theme.warning);
        theme.error = resolve_color(config.colors.red.as_deref(), theme.error);
        theme.accent = resolve_color(config.colors.cyan.as_deref(), theme.accent);

        theme.progress = resolve_color(
            config.colors.bright_cyan.as_deref(),
            resolve_color(config.colors.cyan.as_deref(), theme.progress),
        );

        theme
    }

    pub(super) fn selected_style(&self) -> Style {
        let background = if matches!(self.ansi[ANSI_BLACK], Color::Indexed(_)) {
            self.ansi[ANSI_BRIGHT_BLACK]
        } else {
            self.ansi[ANSI_BLACK]
        };
        Style::default()
            .fg(self.ansi[ANSI_BRIGHT_WHITE])
            .bg(background)
            .add_modifier(Modifier::BOLD)
    }
}

// checks if the overridden optino actualy exists and is a real color, uses the fallback value otherwise
fn resolve_color(value: Option<&str>, fallback: Color) -> Color {
    value.and_then(parse_hex_color).unwrap_or(fallback)
}

// this one parses the hex color
fn parse_hex_color(value: &str) -> Option<Color> {
    let hex = value.strip_prefix('#').unwrap_or(value);
    if hex.len() != 6 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }

    format!("#{hex}").parse::<Color>().ok()
}

// converts r,g,b value into actual Color value
const fn rgb(red: u8, green: u8, blue: u8) -> Color {
    Color::Rgb(red, green, blue)
}

// the ansi palette for the preset colors
fn preset_ansi_palette(preset: ThemePreset) -> [Color; 16] {
    match preset {
        ThemePreset::Native => std::array::from_fn(|index| Color::Indexed(index as u8)),

        ThemePreset::CatppuccinMocha => [
            rgb(69, 71, 90),
            rgb(243, 139, 168),
            rgb(166, 227, 161),
            rgb(249, 226, 175),
            rgb(137, 180, 250),
            rgb(245, 194, 231),
            rgb(148, 226, 213),
            rgb(186, 194, 222),
            rgb(108, 112, 134),
            rgb(243, 139, 168),
            rgb(166, 227, 161),
            rgb(249, 226, 175),
            rgb(137, 180, 250),
            rgb(245, 194, 231),
            rgb(148, 226, 213),
            rgb(205, 214, 244),
        ],
        ThemePreset::TokyoNightDark => [
            rgb(26, 27, 38),
            rgb(247, 118, 142),
            rgb(158, 206, 106),
            rgb(224, 175, 104),
            rgb(122, 162, 247),
            rgb(187, 154, 247),
            rgb(125, 207, 255),
            rgb(169, 177, 214),
            rgb(86, 95, 137),
            rgb(247, 118, 142),
            rgb(158, 206, 106),
            rgb(224, 175, 104),
            rgb(122, 162, 247),
            rgb(187, 154, 247),
            rgb(125, 207, 255),
            rgb(192, 202, 245),
        ],
        ThemePreset::Everforest => [
            rgb(45, 53, 59),
            rgb(230, 126, 128),
            rgb(167, 192, 128),
            rgb(219, 188, 127),
            rgb(127, 187, 179),
            rgb(214, 153, 182),
            rgb(131, 192, 146),
            rgb(211, 198, 170),
            rgb(122, 132, 120),
            rgb(230, 126, 128),
            rgb(167, 192, 128),
            rgb(219, 188, 127),
            rgb(127, 187, 179),
            rgb(214, 153, 182),
            rgb(131, 192, 146),
            rgb(211, 198, 170),
        ],
        ThemePreset::Dracula => [
            rgb(40, 42, 54),
            rgb(255, 85, 85),
            rgb(80, 250, 123),
            rgb(241, 250, 140),
            rgb(189, 147, 249),
            rgb(255, 121, 198),
            rgb(139, 233, 253),
            rgb(248, 248, 242),
            rgb(98, 114, 164),
            rgb(255, 85, 85),
            rgb(80, 250, 123),
            rgb(241, 250, 140),
            rgb(189, 147, 249),
            rgb(255, 121, 198),
            rgb(139, 233, 253),
            rgb(248, 248, 242),
        ],
        ThemePreset::GruvboxDark => [
            rgb(40, 40, 40),
            rgb(204, 36, 29),
            rgb(152, 151, 26),
            rgb(215, 153, 33),
            rgb(69, 133, 136),
            rgb(177, 98, 134),
            rgb(104, 157, 106),
            rgb(168, 153, 132),
            rgb(146, 131, 116),
            rgb(251, 73, 52),
            rgb(184, 187, 38),
            rgb(250, 189, 47),
            rgb(131, 165, 152),
            rgb(211, 134, 155),
            rgb(142, 192, 124),
            rgb(235, 219, 178),
        ],
        ThemePreset::RosePine => [
            rgb(38, 35, 58),
            rgb(235, 111, 146),
            rgb(49, 116, 143),
            rgb(246, 193, 119),
            rgb(156, 207, 216),
            rgb(196, 167, 231),
            rgb(156, 207, 216),
            rgb(224, 222, 244),
            rgb(110, 106, 134),
            rgb(235, 111, 146),
            rgb(49, 116, 143),
            rgb(246, 193, 119),
            rgb(156, 207, 216),
            rgb(196, 167, 231),
            rgb(156, 207, 216),
            rgb(224, 222, 244),
        ],
    }
}

fn preset_theme(preset: ThemePreset) -> Theme {
    let ansi = preset_ansi_palette(preset);

    match preset {
        ThemePreset::Native => Theme {
            border: Color::Indexed(8),
            accent: Color::Indexed(6),
            muted: Color::Indexed(8),
            success: Color::Indexed(2),
            warning: Color::Indexed(3),
            error: Color::Indexed(1),
            progress: Color::Indexed(6),
            ansi,
            symbols: UNICODE_SYMBOLS,
        },
        ThemePreset::CatppuccinMocha => Theme {
            border: Color::Rgb(108, 112, 134),
            accent: Color::Rgb(203, 166, 247),
            muted: Color::Rgb(108, 112, 134),
            success: Color::Rgb(166, 227, 161),
            warning: Color::Rgb(249, 226, 175),
            error: Color::Rgb(243, 139, 168),
            progress: Color::Rgb(148, 226, 213),
            ansi,
            symbols: UNICODE_SYMBOLS,
        },
        ThemePreset::TokyoNightDark => Theme {
            border: Color::Rgb(86, 95, 137),
            accent: Color::Rgb(125, 207, 255),
            muted: Color::Rgb(86, 95, 137),
            success: Color::Rgb(158, 206, 106),
            warning: Color::Rgb(224, 175, 104),
            error: Color::Rgb(247, 118, 142),
            progress: Color::Rgb(122, 162, 247),
            ansi,
            symbols: UNICODE_SYMBOLS,
        },
        ThemePreset::Everforest => Theme {
            border: Color::Rgb(122, 132, 120),
            accent: Color::Rgb(131, 192, 146),
            muted: Color::Rgb(122, 132, 120),
            success: Color::Rgb(167, 192, 128),
            warning: Color::Rgb(219, 188, 127),
            error: Color::Rgb(230, 126, 128),
            progress: Color::Rgb(127, 187, 179),
            ansi,
            symbols: UNICODE_SYMBOLS,
        },
        ThemePreset::Dracula => Theme {
            border: Color::Rgb(98, 114, 164),
            accent: Color::Rgb(139, 233, 253),
            muted: Color::Rgb(98, 114, 164),
            success: Color::Rgb(80, 250, 123),
            warning: Color::Rgb(241, 250, 140),
            error: Color::Rgb(255, 85, 85),
            progress: Color::Rgb(139, 233, 253),
            ansi,
            symbols: UNICODE_SYMBOLS,
        },
        ThemePreset::GruvboxDark => Theme {
            border: Color::Rgb(146, 131, 116),
            accent: Color::Rgb(142, 192, 124),
            muted: Color::Rgb(146, 131, 116),
            success: Color::Rgb(184, 187, 38),
            warning: Color::Rgb(250, 189, 47),
            error: Color::Rgb(251, 73, 52),
            progress: Color::Rgb(131, 165, 152),
            ansi,
            symbols: UNICODE_SYMBOLS,
        },
        ThemePreset::RosePine => Theme {
            border: Color::Rgb(110, 106, 134),
            accent: Color::Rgb(196, 167, 231),
            muted: Color::Rgb(110, 106, 134),
            success: Color::Rgb(49, 116, 143),
            warning: Color::Rgb(246, 193, 119),
            error: Color::Rgb(235, 111, 146),
            progress: Color::Rgb(156, 207, 216),
            ansi,
            symbols: UNICODE_SYMBOLS,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::Theme;
    use crate::{
        config::{ThemeConfig, ThemePreset},
        ui::theme::parse_hex_color,
    };
    use ratatui::style::{Color, Modifier, Style};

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

    #[test]
    fn native_theme_exposes_all_terminal_ansi_colors() {
        let theme = Theme::from_config(&ThemeConfig::default());

        let expected = std::array::from_fn(|index| Color::Indexed(index as u8));

        assert_eq!(theme.ansi, expected);
    }

    #[test]
    fn custom_colors_override_all_ansi_palette_slots() {
        let mut config = ThemeConfig::default();

        config.colors.black = Some(String::from("#010203"));
        config.colors.red = Some(String::from("#111213"));
        config.colors.green = Some(String::from("#212223"));
        config.colors.yellow = Some(String::from("#313233"));
        config.colors.blue = Some(String::from("#414243"));
        config.colors.magenta = Some(String::from("#515253"));
        config.colors.cyan = Some(String::from("#616263"));
        config.colors.white = Some(String::from("#717273"));
        config.colors.bright_black = Some(String::from("#818283"));
        config.colors.bright_red = Some(String::from("#919293"));
        config.colors.bright_green = Some(String::from("#A1A2A3"));
        config.colors.bright_yellow = Some(String::from("#B1B2B3"));
        config.colors.bright_blue = Some(String::from("#C1C2C3"));
        config.colors.bright_magenta = Some(String::from("#D1D2D3"));
        config.colors.bright_cyan = Some(String::from("#E1E2E3"));
        config.colors.bright_white = Some(String::from("#F1F2F3"));

        let theme = Theme::from_config(&config);

        assert_eq!(
            theme.ansi,
            [
                Color::Rgb(1, 2, 3),
                Color::Rgb(17, 18, 19),
                Color::Rgb(33, 34, 35),
                Color::Rgb(49, 50, 51),
                Color::Rgb(65, 66, 67),
                Color::Rgb(81, 82, 83),
                Color::Rgb(97, 98, 99),
                Color::Rgb(113, 114, 115),
                Color::Rgb(129, 130, 131),
                Color::Rgb(145, 146, 147),
                Color::Rgb(161, 162, 163),
                Color::Rgb(177, 178, 179),
                Color::Rgb(193, 194, 195),
                Color::Rgb(209, 210, 211),
                Color::Rgb(225, 226, 227),
                Color::Rgb(241, 242, 243),
            ]
        );

        assert_eq!(theme.progress, Color::Rgb(225, 226, 227));
    }

    #[test]
    fn native_selection_uses_bright_black_for_visible_contrast() {
        let theme = Theme::from_config(&ThemeConfig::default());

        let expected = Style::default()
            .fg(Color::Indexed(15))
            .bg(Color::Indexed(8))
            .add_modifier(Modifier::BOLD);

        assert_eq!(theme.selected_style(), expected);
    }

    #[test]
    fn everforest_selection_preserves_its_existing_background() {
        let config = ThemeConfig {
            preset: ThemePreset::Everforest,
            ..ThemeConfig::default()
        };

        let theme = Theme::from_config(&config);

        let expected = Style::default()
            .fg(Color::Rgb(211, 198, 170))
            .bg(Color::Rgb(45, 53, 59))
            .add_modifier(Modifier::BOLD);

        assert_eq!(theme.selected_style(), expected);
    }

    #[test]
    fn ascii_fallback_uses_ascii_symbols() {
        let config = ThemeConfig {
            ascii_fallback: true,
            ..ThemeConfig::default()
        };

        let symbols = Theme::from_config(&config).symbols;

        let all_symbols = [
            symbols.queue_cursor,
            symbols.list_cursor,
            symbols.group_collapsed,
            symbols.group_expanded,
            symbols.folder,
            symbols.torrent,
            symbols.file,
            symbols.success,
            symbols.failure,
            symbols.bullet,
            symbols.ellipsis,
            symbols.separator,
            symbols.up_down,
            symbols.icon_gap,
            symbols.download_arrow,
            symbols.upload_arrow,
        ];

        assert!(
            all_symbols.iter().all(|symbol| symbol.is_ascii()),
            "ASCII fallback contains a non-ASCII symbol"
        );

        assert_eq!(symbols.folder, "[D]");
        assert_eq!(symbols.torrent, "[T]");
        assert_eq!(symbols.file, "[F]");
        assert_eq!(symbols.group_collapsed, "+");
        assert_eq!(symbols.group_expanded, "-");
        assert_eq!(symbols.download_arrow, "v");
        assert_eq!(symbols.upload_arrow, "^");
    }

    #[test]
    fn unicode_symbols_remain_the_default() {
        let symbols = Theme::from_config(&ThemeConfig::default()).symbols;

        assert_eq!(symbols.queue_cursor, "▶");
        assert_eq!(symbols.list_cursor, "›");
        assert_eq!(symbols.group_collapsed, "▸");
        assert_eq!(symbols.group_expanded, "▾");
        assert_eq!(symbols.folder, "󰉋");
        assert_eq!(symbols.download_arrow, "↓");
        assert_eq!(symbols.upload_arrow, "↑");
    }

    #[test]
    fn parses_six_digit_hex_colors() {
        assert_eq!(
            parse_hex_color("#12ABEF"),
            Some(Color::Rgb(0x12, 0xAB, 0xEF))
        );

        assert_eq!(
            parse_hex_color("12ABEF"),
            Some(Color::Rgb(0x12, 0xAB, 0xEF))
        );
    }

    #[test]
    fn accepts_lowercase_hex_colors() {
        assert_eq!(parse_hex_color("#abcdef"), Some(Color::Rgb(171, 205, 239)));
    }

    #[test]
    fn rejects_invalid_hex_color_formats() {
        assert_eq!(parse_hex_color("#FFF"), None);
        assert_eq!(parse_hex_color("#12345"), None);
        assert_eq!(parse_hex_color("#1234567"), None);
        assert_eq!(parse_hex_color("#GGGGGG"), None);
        assert_eq!(parse_hex_color("red"), None);
        assert_eq!(parse_hex_color("#12 456"), None);
        assert_eq!(parse_hex_color("#+f+f+f"), None);
    }
}
