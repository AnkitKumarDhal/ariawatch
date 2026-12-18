use crate::config::UserConfig;
use std::{
    fs::{self, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

#[cfg(unix)]
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};

#[cfg(windows)]
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};

#[cfg(windows)]
const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;

#[cfg(windows)]
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0000_0400;

#[cfg(unix)]
const CONFIG_DIR_MODE: u32 = 0o700;

#[cfg(unix)]
const CONFIG_FILE_MODE: u32 = 0o600;

#[cfg(unix)]
fn is_reparse_point(metadata: &fs::Metadata) -> bool {
    metadata.file_type().is_symlink()
}

#[cfg(windows)]
fn is_reparse_point(metadata: &fs::Metadata) -> bool {
    metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

// the name says it all lmao
fn default_config_contents(config: &UserConfig) -> Result<String, String> {
    let directory = toml::Value::String(config.downloads.directory.to_string_lossy().into_owned());

    Ok(format!(
        r##"# AriaWatch configuration
# Changes take effect the next time AriaWatch is launched.

[downloads]
# Default directory for new downloads.
directory = {directory}


[theme]
# Available: native, catppuccin-mocha, tokyo-night-dark,
# dracula, gruvbox-dark, everforest, rose-pine
preset = "{}"

# Use ASCII symbols instead of Unicode symbols.
ascii-fallback = {}


[theme.colors]
# Optional ANSI color overrides.
# Specify only the colors you want to customize.
# Values must use hexadecimal RGB format.
#
# black = "#000000"
# red = "#FF0000"
# green = "#00FF00"
# yellow = "#FFFF00"
# blue = "#0000FF"
# magenta = "#FF00FF"
# cyan = "#00FFFF"
# white = "#FFFFFF"
# bright-black = "#808080"
# bright-red = "#FF5555"
# bright-green = "#50FA7B"
# bright-yellow = "#F1FA8C"
# bright-blue = "#BD93F9"
# bright-magenta = "#FF79C6"
# bright-cyan = "#8BE9FD"
# bright-white = "#FFFFFF"


[aria2]
# Maximum number of concurrent downloads.
max-concurrent-downloads = {}

# Maximum overall download speed in bytes per second.
# 0 means unlimited.
max-overall-download-limit = {}

# Maximum overall upload speed in bytes per second.
# 0 means unlimited.
max-overall-upload-limit = {}

# Automatically adjust concurrent downloads according to bandwidth.
optimize-concurrent-downloads = {}


[aria2.options]
# Additional engine-wide aria2 options can be specified here.
# Use option names without the leading "--".
# Do not put per-download options in this section.
"##,
        config.theme.preset.as_str(),
        config.theme.ascii_fallback,
        config.aria2.max_concurrent_downloads,
        config.aria2.max_overall_download_limit,
        config.aria2.max_overall_upload_limit,
        config.aria2.optimize_concurrent_downloads,
    ))
}

// checks if the system-provided download directory exists, or else use ~/Downloads
fn resolve_default_download_directory(
    downloads_directory: Option<PathBuf>,
    home_directory: Option<PathBuf>,
) -> PathBuf {
    downloads_directory
        .or_else(|| home_directory.map(|home| home.join("Downloads")))
        .unwrap_or_else(|| PathBuf::from("Downloads"))
}

fn default_download_directory() -> PathBuf {
    resolve_default_download_directory(dirs::download_dir(), dirs::home_dir())
}

// this loads the config file, and creates a default file if one does not exist, that too with default settings (pretty neat feature imo)
pub fn load_or_create(path: &Path) -> Result<UserConfig, String> {
    let parent = parent_dir(path)?;
    prepare_config_dir(parent)?;

    match fs::symlink_metadata(path) {
        Ok(_) => read_config(path),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            let mut config = UserConfig::default();

            // use the default download directory
            config.downloads.directory = default_download_directory();

            let contents = default_config_contents(&config)?;

            if create_default_file(path, &contents)? {
                Ok(config)
            } else {
                read_config(path)
            }
        }

        Err(error) => Err(format!(
            "Could not inspect config file {}: {error}",
            path.display()
        )),
    }
}

// this one serializes (writes it into temp) and *atomically* replaces it with the existing file (so
// that there are no broken files that are a result of the operation being somehow, by some godzilla
// attack, being stopped midway)
pub fn save(path: &Path, config: &UserConfig) -> Result<(), String> {
    let parent = parent_dir(path)?;
    prepare_config_dir(parent)?;
    validate_existing_file(path)?;

    config
        .validate()
        .map_err(|error| format!("Invalid config: {error}"))?;

    let contents = toml::to_string_pretty(config)
        .map_err(|error| format!("Could not serialize config: {error}"))?;

    let temporary_path = write_temporary_file(path, &contents)?;

    if let Err(error) = fs::rename(&temporary_path, path) {
        let _ = fs::remove_file(&temporary_path);
        return Err(format!(
            "Could not save config file {}: {error}",
            path.display()
        ));
    }

    Ok(())
}

// this just extracts the parent directory
fn parent_dir(path: &Path) -> Result<&Path, String> {
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .ok_or_else(|| String::from("Config file must be inside the ariawatch config directory"))?;

    if parent.file_name() != Some(std::ffi::OsStr::new("ariawatch")) {
        return Err(String::from(
            "Config file must be inside the ariawatch config directory",
        ));
    }

    Ok(parent)
}

// this one creates the config directory, verifies all that shi about it (type, ownership, permissions)
fn prepare_config_dir(path: &Path) -> Result<(), String> {
    fs::create_dir_all(path).map_err(|error| {
        format!(
            "Could not create configuration directory {}: {error}",
            path.display()
        )
    })?;

    let metadata = fs::symlink_metadata(path).map_err(|error| {
        format!(
            "Could not inspect configuration directory {}: {error}",
            path.display()
        )
    })?;

    if is_reparse_point(&metadata) || !metadata.is_dir() {
        return Err(format!(
            "Configuration path must be a real directory: {}",
            path.display()
        ));
    }

    #[cfg(unix)]
    {
        let current_uid = unsafe { libc::geteuid() };

        if metadata.uid() != current_uid {
            return Err(format!(
                "Configuration directory is not owned by the current user: {}",
                path.display()
            ));
        }

        fs::set_permissions(path, fs::Permissions::from_mode(CONFIG_DIR_MODE)).map_err(
            |error| {
                format!(
                    "Could not secure configuration directory {}: {error}",
                    path.display()
                )
            },
        )?;
    }

    Ok(())
}

// checks whether a file is a regular file owned by the current user, is not a symlink and has no
// additional hard links
fn validate_file_metadata(path: &Path, metadata: &fs::Metadata) -> Result<(), String> {
    if is_reparse_point(metadata) {
        return Err(format!(
            "Configuration path must not be a symlink: {}",
            path.display()
        ));
    }

    if !metadata.is_file() {
        return Err(format!(
            "Configuration path is not a regular file: {}",
            path.display()
        ));
    }

    #[cfg(unix)]
    {
        let current_uid = unsafe { libc::geteuid() };

        if metadata.uid() != current_uid {
            return Err(format!(
                "Configuration directory is not owned by the current user: {}",
                path.display()
            ));
        }

        if metadata.nlink() != 1 {
            return Err(format!(
                "Configuration file must not have multiple hard link: {}",
                path.display()
            ));
        }
    }

    Ok(())
}

// checks whether an existing config file is safe (to use)
fn validate_existing_file(path: &Path) -> Result<(), String> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => validate_file_metadata(path, &metadata),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!(
            "Could not inspect configuration file {}: {error}",
            path.display()
        )),
    }
}

// *safely* opens, validates, reads, and extracts the toml config
fn read_config(path: &Path) -> Result<UserConfig, String> {
    let metadata = fs::symlink_metadata(path).map_err(|error| {
        format!(
            "Could not inspect configuration file {}: {error}",
            path.display()
        )
    })?;

    validate_file_metadata(path, &metadata)?;

    let mut options = OpenOptions::new();
    options.read(true);

    #[cfg(unix)]
    options.custom_flags(libc::O_CLOEXEC | libc::O_NOFOLLOW);

    #[cfg(windows)]
    options.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);

    let mut file = options
        .open(path)
        .map_err(|error| format!("COuld not open config file {}: {error}", path.display()))?;

    let metadata = file.metadata().map_err(|error| {
        format!(
            "Could not inspect opened config file {}: {error}",
            path.display()
        )
    })?;

    validate_file_metadata(path, &metadata)?;

    #[cfg(unix)]
    file.set_permissions(fs::Permissions::from_mode(CONFIG_FILE_MODE))
        .map_err(|error| format!("Could not secure config file: {error}"))?;

    let mut contents = String::new();

    file.read_to_string(&mut contents)
        .map_err(|error| format!("Could not read config file {}: {error}", path.display()))?;

    let config: UserConfig = toml::from_str(&contents)
        .map_err(|error| format!("Invalid config in {}: {error}", path.display()))?;

    config
        .validate()
        .map_err(|error| format!("Invalid config in {}: {error}", path.display()))?;

    Ok(config)
}

// creates the initial default config without overwriting the file created *concurrently* by another process
fn create_default_file(path: &Path, contents: &str) -> Result<bool, String> {
    let temporary_path = write_temporary_file(path, contents)?;
    let result = fs::hard_link(&temporary_path, path);
    let cleanup = fs::remove_file(&temporary_path);

    if let Err(error) = cleanup {
        return Err(format!(
            "Could not remove temporary config file {}: {error}",
            temporary_path.display()
        ));
    }

    match result {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => Ok(false),

        Err(error) => Err(format!(
            "Could not create config file {}: {error}",
            path.display()
        )),
    }
}

// writes config contents to a uniquely named temp file with restrictive permissions
fn write_temporary_file(path: &Path, contents: &str) -> Result<PathBuf, String> {
    let parent = parent_dir(path)?;
    let file_name = path.file_name().unwrap().to_string_lossy();

    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();

    let temporary_path = parent.join(format!(
        ".{file_name}.{}.{timestamp}.tmp",
        std::process::id()
    ));

    let mut options = OpenOptions::new();

    options.write(true).create_new(true);

    #[cfg(unix)]
    options
        .mode(CONFIG_FILE_MODE)
        .custom_flags(libc::O_CLOEXEC | libc::O_NOFOLLOW);

    #[cfg(windows)]
    options.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);

    let mut file = options.open(&temporary_path).map_err(|error| {
        format!(
            "Could not create temporary config file {}: {error}",
            path.display()
        )
    })?;

    let result = file
        .write_all(contents.as_bytes())
        .and_then(|()| file.sync_all());

    if let Err(error) = result {
        drop(file);
        let _ = fs::remove_file(&temporary_path);
        return Err(format!("COuld not write temporary config file: {error}"));
    }

    drop(file);

    Ok(temporary_path)
}

#[cfg(test)]
mod tests {
    use super::super::user::DownloadsConfig;
    use super::{default_download_directory, load_or_create, save};
    use crate::config::UserConfig;
    use std::{
        fs,
        path::PathBuf,
        time::{SystemTime, UNIX_EPOCH},
    };

    fn test_path() -> (PathBuf, PathBuf) {
        let unique_id = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();

        let root = std::env::temp_dir().join(format!(
            "ariawatch-config-test-{}-{unique_id}",
            std::process::id()
        ));

        fs::create_dir(&root).unwrap();

        let config_path = root.join("ariawatch").join("config.toml");

        (root, config_path)
    }

    #[test]
    fn creates_default_configuration_when_file_is_missing() {
        let (root, path) = test_path();

        let config = load_or_create(&path).unwrap();

        let expected_directory = default_download_directory();

        assert_eq!(config.downloads.directory, expected_directory);
        assert!(path.is_file());

        let contents = fs::read_to_string(&path).unwrap();
        assert!(contents.contains("# AriaWatch configuration"));
        assert!(contents.contains("[downloads]"));
        assert!(contents.contains("[theme]"));
        assert!(contents.contains("[theme.colors]"));
        assert!(contents.contains("[aria2]"));
        assert!(contents.contains("[aria2.options]"));
        assert!(contents.contains("# Maximum number of concurrent downloads."));

        let saved_config: UserConfig = toml::from_str(&contents).unwrap();
        assert_eq!(saved_config, config);

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn falls_back_to_home_downloads_directory() {
        let directory =
            super::resolve_default_download_directory(None, Some(PathBuf::from("/home/test")));

        assert_eq!(directory, PathBuf::from("/home/test/Downloads"));
    }

    #[test]
    fn loads_existing_configuration() {
        let (root, path) = test_path();

        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "[downloads]\ndirectory = \"Documents/Downloads\"\n").unwrap();

        let config = load_or_create(&path).unwrap();

        assert_eq!(
            config.downloads.directory,
            PathBuf::from("Documents/Downloads")
        );

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn missing_directory_field_uses_default() {
        let (root, path) = test_path();

        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "[downloads]\n").unwrap();

        let config = load_or_create(&path).unwrap();

        assert_eq!(config.downloads, DownloadsConfig::default());

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn saves_and_loads_configuration() {
        let (root, path) = test_path();

        let config = UserConfig {
            downloads: DownloadsConfig {
                directory: PathBuf::from("/mnt/storage/downloads"),
            },
            ..UserConfig::default()
        };

        save(&path, &config).unwrap();

        let loaded = load_or_create(&path).unwrap();

        assert_eq!(loaded, config);

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn malformed_configuration_is_not_overwritten() {
        let (root, path) = test_path();

        fs::create_dir_all(path.parent().unwrap()).unwrap();

        let original = "this is not valid TOML = [";
        fs::write(&path, original).unwrap();

        assert!(load_or_create(&path).is_err());

        assert_eq!(fs::read_to_string(&path).unwrap(), original);

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_unknown_toml_fields() {
        let (root, path) = test_path();

        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(
            &path,
            "[unknown]\nenabled = true\n\
             [downloads]\ndirectory = \"Documents\"\nunknown_option = 42\n",
        )
        .unwrap();

        assert!(load_or_create(&path).is_err());

        fs::remove_dir_all(root).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn creates_private_configuration_permissions() {
        use std::os::unix::fs::PermissionsExt;

        let (root, path) = test_path();

        load_or_create(&path).unwrap();

        let directory_mode = fs::metadata(path.parent().unwrap())
            .unwrap()
            .permissions()
            .mode()
            & 0o777;

        let file_mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;

        assert_eq!(directory_mode, 0o700);
        assert_eq!(file_mode, 0o600);

        fs::remove_dir_all(root).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn rejects_configuration_file_symlinks() {
        use std::os::unix::fs::symlink;

        let (root, path) = test_path();

        fs::create_dir_all(path.parent().unwrap()).unwrap();

        let target = root.join("target.toml");
        fs::write(&target, "[downloads]\ndirectory = \"Downloads\"\n").unwrap();

        symlink(&target, &path).unwrap();

        assert!(load_or_create(&path).is_err());

        // The symlink target must remain untouched.
        assert!(target.is_file());

        fs::remove_dir_all(root).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn rejects_configuration_files_with_multiple_hard_links() {
        let (root, path) = test_path();

        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "[downloads]\ndirectory = \"Downloads\"\n").unwrap();

        let second_link = root.join("second-link.toml");
        fs::hard_link(&path, &second_link).unwrap();

        assert!(load_or_create(&path).is_err());

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_paths_outside_application_config_directory() {
        use std::path::Path;

        assert!(load_or_create(Path::new("config.toml")).is_err());
        assert!(load_or_create(Path::new("/tmp/config.toml")).is_err());
    }

    #[test]
    fn replaces_existing_configuration_without_leaving_temporary_files() {
        let (root, path) = test_path();

        let first_config = UserConfig {
            downloads: DownloadsConfig {
                directory: PathBuf::from("First"),
            },
            ..UserConfig::default()
        };

        let second_config = UserConfig {
            downloads: DownloadsConfig {
                directory: PathBuf::from("Second"),
            },
            ..UserConfig::default()
        };

        save(&path, &first_config).unwrap();
        save(&path, &second_config).unwrap();

        let loaded = load_or_create(&path).unwrap();

        assert_eq!(loaded, second_config);

        let temporary_files = fs::read_dir(path.parent().unwrap())
            .unwrap()
            .filter_map(Result::ok)
            .filter(|entry| entry.file_name().to_string_lossy().ends_with(".tmp"))
            .count();

        assert_eq!(temporary_files, 0);

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_invalid_configuration_values() {
        let (root, path) = test_path();

        fs::create_dir_all(path.parent().unwrap()).unwrap();

        fs::write(&path, "[aria2]\nmax-concurrent-downloads = 0\n").unwrap();

        assert!(load_or_create(&path).is_err());

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn refuses_to_save_invalid_aria2_options() {
        let (root, path) = test_path();

        let mut config = UserConfig::default();
        config
            .aria2
            .options
            .insert(String::from("dir"), String::from("/tmp"));

        assert!(save(&path, &config).is_err());
        assert!(!path.exists());

        fs::remove_dir_all(root).unwrap();
    }
}
