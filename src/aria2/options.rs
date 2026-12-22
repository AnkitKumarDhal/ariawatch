use serde_json::{Map, Value};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DownloadOptions {
    directory: Option<String>,
    max_dl_limit: Option<String>,
}

impl DownloadOptions {
    pub fn from_inputs(directory: &str, max_dl_limit: &str) -> Result<Self, String> {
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

        Ok(Self {
            directory,
            max_dl_limit,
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
        self.directory.is_none() && self.max_dl_limit.is_none()
    }

    pub(crate) fn as_rpc_options(&self) -> Map<String, Value> {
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
}

#[cfg(test)]
mod tests {
    use super::DownloadOptions;

    #[test]
    fn accepts_destination_and_speed_limit() {
        let options = DownloadOptions::from_inputs("/mnt/storage/Downloads", "2m").unwrap();
        let rpc = options.as_rpc_options();

        assert_eq!(rpc["dir"], "/mnt/storage/Downloads");
        assert_eq!(rpc["max-download-limit"], "2M");
    }

    #[test]
    fn empty_inputs_leave_aria2_defaults_unchanged() {
        let options = DownloadOptions::from_inputs("", "").unwrap();

        assert!(options.is_empty());
        assert!(options.as_rpc_options().is_empty());
    }

    #[test]
    fn accepts_unrestricted_speed_limit() {
        let options = DownloadOptions::from_inputs("", "0").unwrap();

        assert_eq!(options.as_rpc_options()["max-download-limit"], "0");
    }

    #[test]
    fn rejects_invalid_speed_limit_suffix() {
        assert!(DownloadOptions::from_inputs("", "2MB").is_err());
        assert!(DownloadOptions::from_inputs("", "512KB").is_err());
    }

    #[test]
    fn rejects_non_numeric_speed_limit() {
        assert!(DownloadOptions::from_inputs("", "fast").is_err());
        assert!(DownloadOptions::from_inputs("", "M").is_err());
    }

    #[test]
    fn preserves_spaces_in_destination() {
        let options = DownloadOptions::from_inputs("/mnt/storage/My Downloads", "").unwrap();
        assert_eq!(options.as_rpc_options()["dir"], "/mnt/storage/My Downloads");
    }
}
