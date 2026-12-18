// this guy right here, it is the home for the user config handling
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

// the 3 enums below this are all for themes,,, well i thought to give 6 preset themes, with the
// native one being the default, it takes the colros of the terminal itself
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum ThemePreset {
    #[default]
    Native,
    CatppuccinMocha,
    TokyoNightDark,
    Everforest,
    Dracula,
    GruvboxDark,
    RosePine,
}

// the way it will be written in the config.toml file
impl ThemePreset {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Native => "native",
            Self::CatppuccinMocha => "catppuccin-mocha",
            Self::TokyoNightDark => "tokyo-night-dark",
            Self::GruvboxDark => "gruvbox-dark",
            Self::RosePine => "rose-pine",
            Self::Dracula => "dracula",
            Self::Everforest => "everforest",
        }
    }
}

// validation of colors
fn is_valid_hex_color(value: &str) -> bool {
    let value = value.strip_prefix("#").unwrap_or(value);
    value.len() == 6 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct ThemeColors {
    pub black: Option<String>,
    pub red: Option<String>,
    pub green: Option<String>,
    pub yellow: Option<String>,
    pub blue: Option<String>,
    pub magenta: Option<String>,
    pub cyan: Option<String>,
    pub white: Option<String>,
    pub bright_black: Option<String>,
    pub bright_red: Option<String>,
    pub bright_green: Option<String>,
    pub bright_yellow: Option<String>,
    pub bright_blue: Option<String>,
    pub bright_magenta: Option<String>,
    pub bright_cyan: Option<String>,
    pub bright_white: Option<String>,
}

impl ThemeColors {
    fn validate(&self) -> Result<(), String> {
        let colors = [
            ("black", &self.black),
            ("red", &self.red),
            ("green", &self.green),
            ("yellow", &self.yellow),
            ("blue", &self.blue),
            ("magenta", &self.magenta),
            ("cyan", &self.cyan),
            ("white", &self.white),
            ("bright-black", &self.bright_black),
            ("bright-red", &self.bright_red),
            ("bright-green", &self.bright_green),
            ("bright-yellow", &self.bright_yellow),
            ("bright-blue", &self.bright_blue),
            ("bright-magenta", &self.bright_magenta),
            ("bright-cyan", &self.bright_cyan),
            ("bright-white", &self.bright_white),
        ];

        for (name, color) in colors {
            if let Some(color) = color
                && !is_valid_hex_color(color)
            {
                return Err(format!("Invalid theme color for '{name}': {color}"));
            }
        }

        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct ThemeConfig {
    pub preset: ThemePreset,
    // this ascii fallback is for wehn the terminal cannot show the glyphs
    pub ascii_fallback: bool,
    pub colors: ThemeColors,
}

impl ThemeConfig {
    fn validate(&self) -> Result<(), String> {
        self.colors.validate()
    }
}

// these are the default aria2 global settings options, and this might increase in future
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct Aria2Config {
    pub max_concurrent_downloads: u32,
    pub max_overall_download_limit: u64,
    pub max_overall_upload_limit: u64,
    pub optimize_concurrent_downloads: bool,
    pub options: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct UserConfig {
    pub downloads: DownloadsConfig,
    pub theme: ThemeConfig,
    pub aria2: Aria2Config,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DownloadsConfig {
    pub directory: PathBuf,
}

impl Default for DownloadsConfig {
    fn default() -> Self {
        Self {
            directory: PathBuf::from("Downloads"),
        }
    }
}

impl Default for Aria2Config {
    fn default() -> Self {
        Self {
            max_concurrent_downloads: 5,
            max_overall_download_limit: 0,
            max_overall_upload_limit: 0,
            optimize_concurrent_downloads: false,
            options: BTreeMap::new(),
        }
    }
}

// options that are already managed
const MANAGED_ARIA2_OPTIONS: &[&str] = &[
    "dir",
    "no-conf",
    "daemon",
    "stop-with-process",
    "enable-rpc",
    "input-file",
    "save-session",
    "save-session-interval",
    "bt-save-metadata",
    "bt-load-saved-metadata",
    "continue",
    "quiet",
    "summary-interval",
    "max-concurrent-downloads",
    "max-overall-download-limit",
    "max-overall-upload-limit",
    "optimize-concurrent-downloads",
];

// these cannot be applied through the global options method of aria2
const NON_GLOBAL_ARIA2_OPTIONS: &[&str] = &["checksum", "index-out", "out", "pause", "select-file"];

fn is_valid_aria2_option_name(name: &str) -> bool {
    !name.is_empty()
        && name.split('-').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
        })
}

impl Aria2Config {
    fn validate(&self) -> Result<(), String> {
        if self.max_concurrent_downloads == 0 {
            return Err(String::from(
                "Max. concurrent downloads must be greater than 0",
            ));
        }

        // validates if the options provided are actually manageable and valid
        for name in self.options.keys() {
            if !is_valid_aria2_option_name(name) {
                return Err(format!(
                    "Invalid aria2 option name '{name}': use lowercase kebab-case without '--'"
                ));
            }

            if name.starts_with("rpc-") || MANAGED_ARIA2_OPTIONS.contains(&name.as_str()) {
                return Err(format!("Ariawatch manages '{name}' option separately"));
            }

            if NON_GLOBAL_ARIA2_OPTIONS.contains(&name.as_str()) {
                return Err(format!("aria2 option '{name}' is not manageable globally"));
            }
        }

        Ok(())
    }
}

impl DownloadsConfig {
    // Resolves the configured directory according to the user's home directory
    // in the config file, relative directories are automatically expanded to the home
    // directory/specified directory
    // Absolute directories are preserved as they are
    pub fn resolve_directory(&self, home_dir: &Path) -> PathBuf {
        if self.directory.is_absolute() {
            return self.directory.clone();
        }

        if self.directory == Path::new("~") {
            return home_dir.to_path_buf();
        }

        if let Ok(relative_path) = self.directory.strip_prefix("~/") {
            return home_dir.join(relative_path);
        }

        home_dir.join(&self.directory)
    }
}

impl UserConfig {
    pub fn validate(&self) -> Result<(), String> {
        self.theme.validate()?;
        self.aria2.validate()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{Aria2Config, DownloadsConfig, ThemePreset, UserConfig};
    use std::path::PathBuf;

    fn config_with_option(name: &str) -> UserConfig {
        let mut config = UserConfig::default();
        config
            .aria2
            .options
            .insert(name.to_owned(), String::from("1"));

        config
    }

    #[test]
    fn default_configuration_uses_downloads_directory() {
        let config = UserConfig::default();

        assert_eq!(config.downloads.directory, PathBuf::from("Downloads"));
    }

    #[test]
    fn missing_downloads_section_uses_default_configuration() {
        let config: UserConfig = serde_json::from_str("{}").unwrap();

        assert_eq!(config, UserConfig::default());
    }

    #[test]
    fn missing_directory_field_uses_default_directory() {
        let config: UserConfig = serde_json::from_str(r#"{"downloads":{}}"#).unwrap();

        assert_eq!(config.downloads, DownloadsConfig::default());
    }

    #[test]
    fn resolves_relative_directory_against_home_directory() {
        let config = DownloadsConfig {
            directory: PathBuf::from("Documents/Downloads"),
        };

        let resolved = config.resolve_directory(&PathBuf::from("/home/test"));

        assert_eq!(resolved, PathBuf::from("/home/test/Documents/Downloads"));
    }

    #[test]
    fn preserves_absolute_download_directory() {
        let config = DownloadsConfig {
            directory: PathBuf::from("/mnt/storage/downloads"),
        };

        let resolved = config.resolve_directory(&PathBuf::from("/home/test"));

        assert_eq!(resolved, PathBuf::from("/mnt/storage/downloads"));
    }

    #[test]
    fn rejects_unknown_configuration_fields() {
        assert!(serde_json::from_str::<UserConfig>(r#"{"unknown_setting":true}"#).is_err());
        assert!(
            serde_json::from_str::<UserConfig>(
                r#"{"downloads":{"directory":"Documents","unknown_option":"ignored"}}"#
            )
            .is_err()
        );
    }

    #[test]
    fn resolves_home_directory_shorthand() {
        let config = DownloadsConfig {
            directory: PathBuf::from("~"),
        };

        let resolved = config.resolve_directory(&PathBuf::from("/home/test"));

        assert_eq!(resolved, PathBuf::from("/home/test"));
    }

    #[test]
    fn resolves_tilde_prefixed_download_directory() {
        let config = DownloadsConfig {
            directory: PathBuf::from("~/Downloads"),
        };

        let resolved = config.resolve_directory(&PathBuf::from("/home/test"));

        assert_eq!(resolved, PathBuf::from("/home/test/Downloads"));
    }

    #[test]
    fn does_not_expand_named_user_shorthand() {
        let config = DownloadsConfig {
            directory: PathBuf::from("~anotheruser/Downloads"),
        };

        let resolved = config.resolve_directory(&PathBuf::from("/home/test"));

        assert_eq!(resolved, PathBuf::from("/home/test/~anotheruser/Downloads"));
    }

    #[test]
    fn default_theme_uses_native_preset() {
        let config = UserConfig::default();

        assert_eq!(config.theme.preset, ThemePreset::Native);
        assert!(!config.theme.ascii_fallback);
    }

    #[test]
    fn default_aria2_configuration_uses_engine_defaults() {
        let config = Aria2Config::default();

        assert_eq!(config.max_concurrent_downloads, 5);
        assert_eq!(config.max_overall_download_limit, 0);
        assert_eq!(config.max_overall_upload_limit, 0);
        assert!(!config.optimize_concurrent_downloads);
        assert!(config.options.is_empty());
    }

    #[test]
    fn rejects_invalid_theme_colors() {
        let config: UserConfig = toml::from_str(
            r##"
        [theme.colors]
        red = "#GGGGGG"
        "##,
        )
        .unwrap();

        assert!(config.validate().is_err());
    }

    #[test]
    fn accepts_valid_theme_colors() {
        let config: UserConfig = toml::from_str(
            r##"
        [theme.colors]
        red = "#FF5555"
        blue = "#0000FF"
        "##,
        )
        .unwrap();

        assert!(config.validate().is_ok());
    }

    #[test]
    fn rejects_zero_concurrent_downloads() {
        let config: UserConfig = toml::from_str(
            r#"
        [aria2]
        max-concurrent-downloads = 0
        "#,
        )
        .unwrap();

        assert!(config.validate().is_err());
    }

    #[test]
    fn accepts_custom_global_aria2_options() {
        let config = config_with_option("split");

        assert!(config.validate().is_ok());
    }

    #[test]
    fn rejects_malformed_aria2_option_names() {
        let config = config_with_option("--split");

        assert!(config.validate().is_err());
    }

    #[test]
    fn rejects_ariawatch_managed_aria2_options() {
        for name in [
            "dir",
            "save-session",
            "max-concurrent-downloads",
            "max-overall-download-limit",
            "max-overall-upload-limit",
            "optimize-concurrent-downloads",
        ] {
            let config = config_with_option(name);

            assert!(
                config.validate().is_err(),
                "accepted reserved option: {name}"
            );
        }
    }

    #[test]
    fn rejects_non_global_aria2_options() {
        for name in ["checksum", "index-out", "out", "pause", "select-file"] {
            let config = config_with_option(name);

            assert!(
                config.validate().is_err(),
                "accepted non-global option: {name}"
            );
        }
    }

    #[test]
    fn rejects_rpc_options_managed_by_ariawatch() {
        for name in [
            "rpc-secret",
            "rpc-listen-port",
            "rpc-listen-all",
            "rpc-allow-origin-all",
            "rpc-secure",
        ] {
            let config = config_with_option(name);

            assert!(
                config.validate().is_err(),
                "accepted reserved RPC option: {name}"
            );
        }
    }
}
