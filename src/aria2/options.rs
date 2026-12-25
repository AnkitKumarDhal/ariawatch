use serde_json::{Map, Value};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DownloadOptions {
    directory: Option<String>,
    max_dl_limit: Option<String>,
    max_connections_per_server: Option<u8>,
    split: Option<u32>,
    output_filename: Option<String>,
}

impl DownloadOptions {
    pub fn from_inputs(
        directory: &str,
        max_dl_limit: &str,
        max_connections_per_server: &str,
        split: &str,
        output_filename: &str,
    ) -> Result<Self, String> {
        let directory = directory.trim();
        if directory.contains('\0') {
            return Err(String::from("Destination contains invalid null character"));
        }
        let directory = if directory.is_empty() {
            None
        } else {
            Some(directory.to_owned())
        };

        let max_dl_limit = max_dl_limit.trim();
        let max_dl_limit = if max_dl_limit.is_empty() {
            None
        } else {
            Some(Self::normalize_speed_limit(max_dl_limit)?)
        };

        let max_connections_per_server = max_connections_per_server.trim();
        let max_connections_per_server = if max_connections_per_server.is_empty() {
            None
        } else {
            let value = max_connections_per_server
                .parse::<u8>()
                .map_err(|_| String::from("Connections per server must be a whole number"))?;

            if !(1..=16).contains(&value) {
                return Err(String::from(
                    "Connections per server must be between 1 and 16",
                ));
            }

            Some(value)
        };

        let split = split.trim();
        let split = if split.is_empty() {
            None
        } else {
            let value = split
                .parse::<u32>()
                .map_err(|_| String::from("Split must be a whole number"))?;

            if value == 0 {
                return Err(String::from("Split must be greater than 0"));
            }

            Some(value)
        };

        let output_filename = output_filename.trim();
        let output_filename = if output_filename.is_empty() {
            None
        } else {
            let invalid = output_filename == "."
                || output_filename == ".."
                || output_filename.chars().any(|character| {
                    character.is_control()
                        || matches!(
                            character,
                            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*'
                        )
                });

            if invalid {
                return Err(String::from(
                    "Custom filename contains invalid characters or a directory path",
                ));
            }

            Some(output_filename.to_owned())
        };

        Ok(Self {
            directory,
            max_dl_limit,
            max_connections_per_server,
            split,
            output_filename,
        })
    }

    fn normalize_speed_limit(value: &str) -> Result<String, String> {
        let numeric_length = value.bytes().take_while(u8::is_ascii_digit).count();

        if numeric_length == 0 {
            return Err(String::from(
                "Speed limit must be a number followed by K or M",
            ));
        }

        let (number, suffix) = value.split_at(numeric_length);
        number
            .parse::<u64>()
            .map_err(|_| String::from("Speed limit is outside the supported numeric range"))?;

        if !matches!(suffix, "" | "K" | "k" | "M" | "m") {
            return Err(String::from("Speed limit suffix must be K or M"));
        }

        Ok(format!("{number}{}", suffix.to_ascii_uppercase()))
    }

    pub fn is_empty(&self) -> bool {
        self.directory.is_none()
            && self.max_dl_limit.is_none()
            && self.max_connections_per_server.is_none()
            && self.split.is_none()
            && self.output_filename.is_none()
    }

    fn base_rpc_options(&self) -> Map<String, Value> {
        let mut options = Map::new();

        if let Some(directory) = &self.directory {
            options.insert(String::from("dir"), Value::String(directory.clone()));
        }

        if let Some(limit) = &self.max_dl_limit {
            options.insert(
                String::from("max-download-limit"),
                Value::String(limit.clone()),
            );
        }

        options
    }

    pub(crate) fn as_rpc_options(&self) -> Map<String, Value> {
        let mut options = self.base_rpc_options();
        if let Some(connections) = self.max_connections_per_server {
            options.insert(
                String::from("max-connection-per-server"),
                Value::String(connections.to_string()),
            );
        }

        if let Some(split) = self.split {
            options.insert(String::from("split"), Value::String(split.to_string()));
        }

        if let Some(filename) = &self.output_filename {
            options.insert(String::from("out"), Value::String(filename.clone()));
        };

        options
    }

    pub(crate) fn as_torrent_rpc_options(&self) -> Map<String, Value> {
        self.base_rpc_options()
    }

    pub(crate) fn is_torrent_empty(&self) -> bool {
        self.directory.is_none() && self.max_dl_limit.is_none()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadDefaults {
    pub directory: String,
    pub max_download_limit: String,
    pub max_connections_per_server: String,
    pub split: String,
}

impl Default for DownloadDefaults {
    fn default() -> Self {
        Self {
            // A temporary fallback for LoopState tests.
            // The running application replaces this with aria2's real values.
            directory: String::from("Downloads"),
            max_download_limit: String::from("0"),
            max_connections_per_server: String::from("1"),
            split: String::from("5"),
        }
    }
}

impl DownloadDefaults {
    pub(crate) fn from_global_options(value: &Value) -> Result<Self, String> {
        let options = value
            .as_object()
            .ok_or_else(|| String::from("aria2.getGlobalOption returned an invalid object"))?;

        let directory = options
            .get("dir")
            .and_then(Value::as_str)
            .filter(|value| !value.trim().is_empty())
            .ok_or_else(|| String::from("aria2 did not report its global download directory"))?;

        let max_download_limit = options
            .get("max-download-limit")
            .and_then(Value::as_str)
            .unwrap_or("0");

        let max_connections_per_server = options
            .get("max-connection-per-server")
            .and_then(Value::as_str)
            .unwrap_or("16");

        let split = options
            .get("split")
            .and_then(Value::as_str)
            .filter(|value| !value.trim().is_empty())
            .unwrap_or("16");

        Ok(Self {
            directory: directory.to_owned(),
            max_download_limit: max_download_limit.to_owned(),
            max_connections_per_server: max_connections_per_server.to_owned(),
            split: split.to_owned(),
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::aria2::options::{DownloadDefaults, DownloadOptions};

    #[test]
    fn accepts_destination_and_speed_limit() {
        let options =
            DownloadOptions::from_inputs("/mnt/storage/Downloads", "2m", "4", "5", "renamed.zip")
                .unwrap();
        let rpc = options.as_rpc_options();

        assert_eq!(rpc["dir"], "/mnt/storage/Downloads");
        assert_eq!(rpc["max-download-limit"], "2M");
        assert_eq!(rpc["max-connection-per-server"], "4");
        assert_eq!(rpc["out"], "renamed.zip");
    }

    #[test]
    fn empty_inputs_leave_aria2_defaults_unchanged() {
        let options = DownloadOptions::from_inputs("", "", "", "", "").unwrap();

        assert!(options.is_empty());
        assert!(options.as_rpc_options().is_empty());
    }

    #[test]
    fn accepts_unrestricted_speed_limit() {
        let options = DownloadOptions::from_inputs("", "0", "", "", "").unwrap();

        assert_eq!(options.as_rpc_options()["max-download-limit"], "0");
    }

    #[test]
    fn rejects_invalid_speed_limit_suffix() {
        assert!(DownloadOptions::from_inputs("", "2MB", "", "", "").is_err());
        assert!(DownloadOptions::from_inputs("", "512KB", "", "", "").is_err());
    }

    #[test]
    fn rejects_non_numeric_speed_limit() {
        assert!(DownloadOptions::from_inputs("", "fast", "", "", "").is_err());
        assert!(DownloadOptions::from_inputs("", "M", "", "", "").is_err());
    }

    #[test]
    fn preserves_spaces_in_destination() {
        let options =
            DownloadOptions::from_inputs("/mnt/storage/My Downloads", "", "", "", "").unwrap();
        assert_eq!(options.as_rpc_options()["dir"], "/mnt/storage/My Downloads");
    }

    #[test]
    fn rejects_invalid_connection_counts() {
        assert!(DownloadOptions::from_inputs("", "", "0", "", "").is_err());
        assert!(DownloadOptions::from_inputs("", "", "17", "", "").is_err());
        assert!(DownloadOptions::from_inputs("", "", "many", "", "").is_err());
    }

    #[test]
    fn torrent_options_exclude_http_connection_limit() {
        let options = DownloadOptions::from_inputs("", "2M", "4", "", "").unwrap();
        let rpc = options.as_torrent_rpc_options();

        assert_eq!(rpc["max-download-limit"], "2M");
        assert!(!rpc.contains_key("max-connection-per-server"));
    }

    #[test]
    fn rejects_invalid_output_filenames() {
        assert!(DownloadOptions::from_inputs("", "", "", "../file.zip", "").is_err());
        assert!(DownloadOptions::from_inputs("", "", "", "folder/file.zip", "").is_err());
        assert!(DownloadOptions::from_inputs("", "", "", "folder\\file.zip", "").is_err());
        assert!(DownloadOptions::from_inputs("", "", "", ".", "").is_err());
    }

    #[test]
    fn trims_custom_output_filename() {
        let options = DownloadOptions::from_inputs("", "", "", "", "  renamed.zip  ").unwrap();

        assert_eq!(options.as_rpc_options()["out"], "renamed.zip");
    }

    #[test]
    fn torrent_options_exclude_custom_filename() {
        let options = DownloadOptions::from_inputs("", "", "", "", "renamed.zip").unwrap();

        let rpc = options.as_torrent_rpc_options();

        assert!(!rpc.contains_key("out"));
    }

    #[test]
    fn parses_actual_aria2_global_download_defaults() {
        let value = serde_json::json!({
            "dir": "/mnt/storage/Downloads",
            "max-download-limit": "0",
            "max-connection-per-server": "1"
        });

        let defaults = DownloadDefaults::from_global_options(&value).unwrap();

        assert_eq!(defaults.directory, "/mnt/storage/Downloads");
        assert_eq!(defaults.max_download_limit, "0");
        assert_eq!(defaults.max_connections_per_server, "1");
    }

    #[test]
    fn rejects_global_options_without_a_download_directory() {
        let value = serde_json::json!({
            "max-download-limit": "0",
            "max-connection-per-server": "1"
        });

        assert!(DownloadDefaults::from_global_options(&value).is_err());
    }

    #[test]
    fn accepts_custom_split_count() {
        let options = DownloadOptions::from_inputs("", "", "", "16", "").unwrap();

        assert_eq!(options.as_rpc_options()["split"], "16");
    }

    #[test]
    fn rejects_invalid_split_counts() {
        for value in ["0", "many", "-1", "4294967296"] {
            assert!(
                DownloadOptions::from_inputs("", "", "", value, "").is_err(),
                "accepted invalid split count: {value}"
            );
        }
    }

    #[test]
    fn split_is_excluded_from_torrent_options() {
        let options = DownloadOptions::from_inputs("", "", "", "16", "").unwrap();

        assert!(options.is_torrent_empty());
        assert!(!options.as_torrent_rpc_options().contains_key("split"));
    }
}
