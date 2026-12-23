use reqwest::{
    StatusCode,
    blocking::Client,
    header::{CONTENT_DISPOSITION, CONTENT_LENGTH, CONTENT_RANGE, CONTENT_TYPE, RANGE},
    redirect::Policy,
};
use std::{fs, path::Path, sync::mpsc, time::Duration};

use crate::{
    aria2::validate_download_uri,
    link_file::parse_link_file,
    ui::input::{SourceKind, parse_source_input},
};

#[derive(Debug, Clone)]
pub(super) struct SourcePreview {
    pub(super) source: String,
    pub(super) state: SourcePreviewState,
}

#[derive(Debug, Clone)]
pub(super) enum SourcePreviewState {
    Empty,
    Checking,
    Magnet,
    TorrentFile { filename: String, size: u64 },
    Direct(LinkCheckResult),
    LinkFile { entries: Vec<LinkPreviewEntry> },
    Invalid(String),
}

#[derive(Debug, Clone)]
pub(super) struct LinkPreviewEntry {
    pub(super) url: String,
    pub(super) result: LinkCheckResult,
}

#[derive(Debug, Clone)]
pub(super) enum LinkCheckResult {
    DirectFile(DirectFileInfo),
    WebPage {
        status: u16,
        final_url: String,
        content_type: String,
    },
    Unavailable(String),
    Unverified(String),
}

#[derive(Debug, Clone)]
pub(super) struct DirectFileInfo {
    pub(super) status: u16,
    pub(super) final_url: String,
    pub(super) filename: String,
    pub(super) content_type: String,
    pub(super) size: Option<u64>,
}

impl LinkCheckResult {
    pub(super) fn is_usable(&self) -> bool {
        matches!(self, Self::DirectFile(_) | Self::Unverified(_))
    }

    pub(super) fn failure_message(&self) -> String {
        match self {
            Self::WebPage {
                status, final_url, ..
            } => {
                format!("HTTP {status} returned a web page instead of a direct file: {final_url}")
            }
            Self::Unavailable(message) => message.clone(),
            Self::DirectFile(_) | Self::Unverified(_) => String::new(),
        }
    }
}

impl SourcePreview {
    pub(super) fn empty() -> Self {
        Self {
            source: String::new(),
            state: SourcePreviewState::Empty,
        }
    }

    pub(super) fn checking(source: String) -> Self {
        Self {
            source,
            state: SourcePreviewState::Checking,
        }
    }

    pub(super) fn invalid(source: String, message: String) -> Self {
        Self {
            source,
            state: SourcePreviewState::Invalid(message),
        }
    }

    pub(super) fn inspect(source: &str) -> Self {
        let parsed = match parse_source_input(source) {
            Ok(parsed) => parsed,
            Err(error) => {
                return Self::invalid(source.to_owned(), error);
            }
        };

        let source_owned = parsed.value.clone();

        if parsed.kind == SourceKind::Empty {
            return Self::empty();
        }

        if parsed.kind == SourceKind::Magnet {
            return Self {
                source: source_owned,
                state: SourcePreviewState::Magnet,
            };
        }

        if parsed.kind == SourceKind::Uri {
            let lower = parsed.value.to_ascii_lowercase();

            let result = if lower.starts_with("http://") || lower.starts_with("https://") {
                match build_client() {
                    Ok(client) => inspect_http_url(&client, &parsed.value),
                    Err(error) => LinkCheckResult::Unavailable(error),
                }
            } else {
                LinkCheckResult::Unverified(String::from(
                    "aria2 supports this protocol, but automatic inspection currently checks HTTP(S) only",
                ))
            };

            return Self {
                source: source_owned,
                state: SourcePreviewState::Direct(result),
            };
        }

        let path = Path::new(&parsed.value);

        let metadata = match fs::metadata(path) {
            Ok(metadata) if metadata.is_file() => metadata,
            Ok(_) => {
                return Self::invalid(
                    source_owned,
                    String::from("The selected source is not a regular file"),
                );
            }
            Err(error) => {
                return Self::invalid(
                    source_owned,
                    format!("Could not access source file: {error}"),
                );
            }
        };

        if parsed.kind == SourceKind::TorrentFile {
            return Self {
                source: source_owned,
                state: SourcePreviewState::TorrentFile {
                    filename: path
                        .file_name()
                        .map(|name| name.to_string_lossy().into_owned())
                        .unwrap_or_else(|| String::from("Torrent file")),
                    size: metadata.len(),
                },
            };
        }

        let contents = match fs::read_to_string(path) {
            Ok(contents) => contents,
            Err(error) => {
                return Self::invalid(source_owned, format!("Could not read link file: {error}"));
            }
        };

        let links = match parse_link_file(&contents) {
            Ok(links) => links,
            Err(error) => {
                return Self::invalid(source_owned, error);
            }
        };

        let entries = inspect_links(&links);

        Self {
            source: source_owned,
            state: SourcePreviewState::LinkFile { entries },
        }
    }

    // Returns the validated links for a link file, if applicable.
    // A direct URL returns None because it is submitted individually.
    pub(super) fn validate_for_submission(
        &self,
        source: &str,
    ) -> Result<Option<Vec<String>>, String> {
        if self.source != source {
            return Err(String::from(
                "Source inspection is not ready for the current input",
            ));
        }

        match &self.state {
            SourcePreviewState::Direct(result) => {
                if result.is_usable() {
                    Ok(None)
                } else {
                    Err(result.failure_message())
                }
            }

            SourcePreviewState::LinkFile { entries } => {
                let invalid = entries
                    .iter()
                    .filter(|entry| !entry.result.is_usable())
                    .collect::<Vec<_>>();

                if !invalid.is_empty() {
                    let first_error = invalid[0].result.failure_message();

                    return Err(format!(
                        "{} of {} links failed inspection. First problem: {}",
                        invalid.len(),
                        entries.len(),
                        first_error
                    ));
                }

                Ok(Some(
                    entries.iter().map(|entry| entry.url.clone()).collect(),
                ))
            }

            SourcePreviewState::Empty => Err(String::from("Enter a source first")),

            SourcePreviewState::Checking => Err(String::from(
                "Source is still being inspected. Please wait and try again",
            )),

            SourcePreviewState::Invalid(message) => Err(message.clone()),

            SourcePreviewState::Magnet | SourcePreviewState::TorrentFile { .. } => Ok(None),
        }
    }

    pub(super) fn suggested_filename(&self) -> Option<String> {
        let filename = match &self.state {
            SourcePreviewState::Direct(LinkCheckResult::DirectFile(info)) => {
                Some(info.filename.as_str())
            }

            SourcePreviewState::LinkFile { entries } if entries.len() == 1 => {
                match &entries[0].result {
                    LinkCheckResult::DirectFile(info) => Some(info.filename.as_str()),
                    _ => None,
                }
            }

            _ => None,
        }?;

        if filename.is_empty() || filename == "Unknown filename" {
            return None;
        }

        // Content-Disposition filenames may contain path components.
        // Retain only the filename itself.
        let filename = filename.rsplit(['/', '\\']).next()?.trim();

        if filename.is_empty()
            || filename.chars().any(|character| {
                character.is_control()
                    || matches!(
                        character,
                        '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*'
                    )
            })
        {
            return None;
        }

        Some(filename.to_owned())
    }
}

fn build_client() -> Result<Client, String> {
    Client::builder()
        .connect_timeout(Duration::from_secs(3))
        .timeout(Duration::from_secs(6))
        .redirect(Policy::limited(8))
        .user_agent(concat!("AriaWatch/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|error| format!("Could not create source inspector: {error}"))
}

fn inspect_links(links: &[String]) -> Vec<LinkPreviewEntry> {
    let client = match build_client() {
        Ok(client) => client,
        Err(error) => {
            return links
                .iter()
                .map(|url| LinkPreviewEntry {
                    url: url.clone(),
                    result: LinkCheckResult::Unavailable(error.clone()),
                })
                .collect();
        }
    };

    // Four concurrent checks avoid making a large link file take one timeout per URL.
    let worker_count = links.len().min(4);
    let mut ordered: Vec<Option<LinkPreviewEntry>> = (0..links.len()).map(|_| None).collect();

    std::thread::scope(|scope| {
        let (sender, receiver) = mpsc::channel();

        for worker_index in 0..worker_count {
            let sender = sender.clone();
            let client = client.clone();

            scope.spawn(move || {
                for index in (worker_index..links.len()).step_by(worker_count) {
                    let url = links[index].clone();
                    let result = inspect_uri(&client, &url);

                    if sender
                        .send((index, LinkPreviewEntry { url, result }))
                        .is_err()
                    {
                        break;
                    }
                }
            });
        }

        drop(sender);

        for (index, entry) in receiver {
            ordered[index] = Some(entry);
        }
    });

    ordered.into_iter().flatten().collect()
}

fn inspect_uri(client: &Client, uri: &str) -> LinkCheckResult {
    let lower = uri.to_ascii_lowercase();

    if lower.starts_with("http://") || lower.starts_with("https://") {
        inspect_http_url(client, uri)
    } else if validate_download_uri(uri).is_ok() {
        LinkCheckResult::Unverified(String::from(
            "Supported by aria2; this protocol is not checked by the HTTP inspector",
        ))
    } else {
        LinkCheckResult::Unavailable(String::from("Unsupported download URI"))
    }
}

fn inspect_http_url(client: &Client, uri: &str) -> LinkCheckResult {
    let response = match client.head(uri).send() {
        Ok(response)
            if response.status() == StatusCode::METHOD_NOT_ALLOWED
                || response.status() == StatusCode::NOT_IMPLEMENTED =>
        {
            match client.get(uri).header(RANGE, "bytes=0-0").send() {
                Ok(response) => response,
                Err(error) => {
                    return LinkCheckResult::Unavailable(format!("Could not inspect URL: {error}"));
                }
            }
        }

        Ok(response) => response,

        Err(error) => {
            return LinkCheckResult::Unavailable(format!("Could not reach URL: {error}"));
        }
    };

    let status = response.status().as_u16();
    let final_url = response.url().to_string();

    let headers = response.headers();

    let content_type = headers
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("unknown")
        .to_owned();

    let disposition = headers
        .get(CONTENT_DISPOSITION)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);

    if !(200..300).contains(&status) {
        return LinkCheckResult::Unavailable(format!("HTTP {status} returned for {final_url}"));
    }

    let filename = disposition
        .as_deref()
        .and_then(filename_from_disposition)
        .or_else(|| {
            response.url().path_segments().and_then(|mut segments| {
                segments
                    .rfind(|segment| !segment.is_empty())
                    .map(str::to_owned)
            })
        })
        .unwrap_or_else(|| String::from("Unknown filename"));

    let is_attachment = disposition
        .as_deref()
        .is_some_and(|value| value.to_ascii_lowercase().contains("attachment"));

    let is_html = {
        let content_type = content_type.to_ascii_lowercase();
        content_type.contains("text/html") || content_type.contains("application/xhtml+xml")
    };

    if is_html && !is_attachment {
        return LinkCheckResult::WebPage {
            status,
            final_url,
            content_type,
        };
    }

    let size = headers
        .get(CONTENT_RANGE)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split_once('/'))
        .and_then(|(_, total)| total.parse::<u64>().ok())
        .or_else(|| {
            headers
                .get(CONTENT_LENGTH)
                .and_then(|value| value.to_str().ok())
                .and_then(|value| value.parse::<u64>().ok())
        });

    LinkCheckResult::DirectFile(DirectFileInfo {
        status,
        final_url,
        filename,
        content_type,
        size,
    })
}

fn filename_from_disposition(value: &str) -> Option<String> {
    value.split(';').skip(1).find_map(|parameter| {
        let (key, value) = parameter.trim().split_once('=')?;

        if !key.eq_ignore_ascii_case("filename") && !key.eq_ignore_ascii_case("filename*") {
            return None;
        }

        let value = value.trim().trim_matches('"');
        let value = value.rsplit("''").next().unwrap_or(value);

        (!value.is_empty()).then(|| value.to_owned())
    })
}

#[cfg(test)]
mod tests {
    use super::filename_from_disposition;

    #[test]
    fn reads_quoted_content_disposition_filename() {
        assert_eq!(
            filename_from_disposition("attachment; filename=\"archive.zip\""),
            Some(String::from("archive.zip"))
        );
    }

    #[test]
    fn reads_extended_content_disposition_filename() {
        assert_eq!(
            filename_from_disposition("attachment; filename*=UTF-8''archive%20file.zip"),
            Some(String::from("archive%20file.zip"))
        );
    }

    #[test]
    fn ignores_content_disposition_without_filename() {
        assert_eq!(filename_from_disposition("inline"), None);
    }

    #[test]
    fn normalizes_quoted_magnet_before_previewing() {
        let input = "\"MAGNET:?xt=urn:btih:0123456789abcdef\"";

        let preview = super::SourcePreview::inspect(input);

        assert_eq!(preview.source, "MAGNET:?xt=urn:btih:0123456789abcdef");

        assert!(matches!(preview.state, super::SourcePreviewState::Magnet));
    }

    #[test]
    fn rejects_malformed_quoted_source_during_preview() {
        let input = "\"magnet:?xt=urn:btih:0123456789abcdef";

        let preview = super::SourcePreview::inspect(input);

        assert!(matches!(
            preview.state,
            super::SourcePreviewState::Invalid(ref message)
                if message.contains("missing its closing quote")
        ));
    }
}
