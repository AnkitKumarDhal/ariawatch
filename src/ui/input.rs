use crate::aria2::validate_download_uri;
use std::path::Path;

/// Normalizes text entered into the Add Download form.
///
/// Supports:
/// - Leading/trailing whitespace and BOM removal.
/// - Matching single or double quote removal.
/// - Escaped quotes inside quoted input.
/// - Shell-escaped spaces in unquoted input.
///
/// Backslashes that are not escape characters are preserved.
/// This is important for Windows paths and UNC paths.

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ParsedSource {
    pub(super) value: String,
    pub(super) kind: SourceKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SourceKind {
    Empty,
    Magnet,
    Uri,
    TorrentFile,
    LinkFile,
}

pub(super) fn parse_source_input(input: &str) -> Result<ParsedSource, String> {
    let value = normalize_text_input(input)?;

    let kind = if value.is_empty() {
        SourceKind::Empty
    } else if is_supported_uri(&value) {
        // Let aria2's existing URI validator remain the authority for
        // supported schemes and whitespace validation.
        validate_download_uri(&value)?;

        if value.to_ascii_lowercase().starts_with("magnet:?") {
            SourceKind::Magnet
        } else {
            SourceKind::Uri
        }
    } else {
        let extension = Path::new(&value)
            .extension()
            .and_then(|extension| extension.to_str())
            .unwrap_or("");

        if extension.eq_ignore_ascii_case("torrent") {
            SourceKind::TorrentFile
        } else if ["txt", "links", "list"]
            .iter()
            .any(|supported| extension.eq_ignore_ascii_case(supported))
        {
            SourceKind::LinkFile
        } else {
            return Err(String::from(
                "Unsupported source. Enter a supported URL or select a .torrent, .txt, .links, or .list file",
            ));
        }
    };

    Ok(ParsedSource { value, kind })
}

fn is_supported_uri(input: &str) -> bool {
    let lower = input.to_ascii_lowercase();

    [
        "http://", "https://", "ftp://", "ftps://", "sftp://", "magnet:?",
    ]
    .iter()
    .any(|prefix| lower.starts_with(prefix))
}

pub(super) fn normalize_text_input(input: &str) -> Result<String, String> {
    let input = input.trim().trim_start_matches('\u{feff}').trim();

    if input.is_empty() {
        return Ok(String::new());
    }

    let Some(quote @ ('"' | '\'')) = input.chars().next() else {
        return Ok(normalize_unquoted(input));
    };

    normalize_quoted(input, quote)
}

fn normalize_quoted(input: &str, quote: char) -> Result<String, String> {
    let mut characters = input[quote.len_utf8()..].chars().peekable();
    let mut output = String::with_capacity(input.len());

    while let Some(character) = characters.next() {
        if character == '\\' {
            if characters.peek().is_some_and(|next| *next == quote) {
                characters.next();
                output.push(quote);
            } else {
                output.push(character);
            }
        } else if character == quote {
            if characters.any(|next| !next.is_whitespace()) {
                return Err(String::from(
                    "Unexpected characters after the closing quote",
                ));
            }

            return Ok(output);
        } else {
            output.push(character);
        }
    }

    Err(String::from("Quoted input is missing its closing quote"))
}

fn normalize_unquoted(input: &str) -> String {
    let mut characters = input.chars().peekable();
    let mut output = String::with_capacity(input.len());

    while let Some(character) = characters.next() {
        if character == '\\'
            && characters
                .peek()
                .is_some_and(|next| matches!(*next, ' ' | '\t' | '"' | '\''))
        {
            if let Some(escaped) = characters.next() {
                output.push(escaped);
            }
        } else {
            output.push(character);
        }
    }

    output
}

#[cfg(test)]
mod tests {
    use crate::ui::input::{SourceKind, parse_source_input};

    use super::normalize_text_input;

    #[test]
    fn removes_whitespace_and_leading_bom() {
        assert_eq!(
            normalize_text_input("\u{feff}  https://example.com/file.zip  ").unwrap(),
            "https://example.com/file.zip"
        );
    }

    #[test]
    fn removes_double_quotes_from_paths() {
        let input = r#""C:\Users\Ankit Kumar\Downloads\file.torrent""#;

        assert_eq!(
            normalize_text_input(input).unwrap(),
            r"C:\Users\Ankit Kumar\Downloads\file.torrent"
        );
    }

    #[test]
    fn removes_single_quotes_from_paths() {
        let input = "'/home/user/My Downloads/file.zip'";

        assert_eq!(
            normalize_text_input(input).unwrap(),
            "/home/user/My Downloads/file.zip"
        );
    }

    #[test]
    fn preserves_windows_path_separators() {
        let input = r#""\\server\share\folder\file.torrent""#;

        assert_eq!(
            normalize_text_input(input).unwrap(),
            r"\\server\share\folder\file.torrent"
        );
    }

    #[test]
    fn handles_escaped_quotes_inside_quoted_paths() {
        let input = r##""C:\folder\the \"quoted\" file.zip""##;

        assert_eq!(
            normalize_text_input(input).unwrap(),
            r##"C:\folder\the "quoted" file.zip"##
        );
    }

    #[test]
    fn handles_shell_escaped_spaces() {
        let input = r"/home/user/My\ Downloads/file.zip";

        assert_eq!(
            normalize_text_input(input).unwrap(),
            "/home/user/My Downloads/file.zip"
        );
    }

    #[test]
    fn preserves_unescaped_windows_paths() {
        let input = r"C:\Users\Ankit\Downloads\file.zip";

        assert_eq!(normalize_text_input(input).unwrap(), input);
    }

    #[test]
    fn rejects_unclosed_quotes() {
        assert!(normalize_text_input("\"/home/user/file.zip").is_err());
    }

    #[test]
    fn rejects_trailing_text_after_quotes() {
        assert!(normalize_text_input("\"/home/user/file.zip\" extra").is_err());
    }

    #[test]
    fn accepts_empty_input() {
        assert_eq!(normalize_text_input("").unwrap(), "");
    }

    #[test]
    fn classifies_supported_download_protocols() {
        for input in [
            "http://example.com/file.zip",
            "https://example.com/file.zip",
            "ftp://example.com/file.zip",
            "ftps://example.com/file.zip",
            "sftp://example.com/file.zip",
        ] {
            let parsed = parse_source_input(input).unwrap();

            assert_eq!(parsed.kind, SourceKind::Uri, "input: {input}");
            assert_eq!(parsed.value, input);
        }
    }

    #[test]
    fn classifies_magnets_case_insensitively() {
        let parsed = parse_source_input("MAGNET:?xt=urn:btih:0123456789abcdef").unwrap();

        assert_eq!(parsed.kind, SourceKind::Magnet);
    }

    #[test]
    fn classifies_local_files_by_extension() {
        let torrent =
            parse_source_input(r#""C:\Users\Ankit Kumar\Downloads\file.TORRENT""#).unwrap();

        let link_file = parse_source_input("/home/user/Downloads/links.LINKS").unwrap();

        assert_eq!(torrent.kind, SourceKind::TorrentFile);
        assert_eq!(
            torrent.value,
            r"C:\Users\Ankit Kumar\Downloads\file.TORRENT"
        );
        assert_eq!(link_file.kind, SourceKind::LinkFile);
    }

    #[test]
    fn classifies_empty_input() {
        let parsed = parse_source_input(" \u{feff} ").unwrap();

        assert_eq!(parsed.kind, SourceKind::Empty);
        assert!(parsed.value.is_empty());
    }

    #[test]
    fn rejects_unsupported_sources() {
        assert!(parse_source_input("/home/user/archive.zip").is_err());
        assert!(parse_source_input("file:///home/user/file.zip").is_err());
    }

    #[test]
    fn rejects_whitespace_inside_download_uris() {
        assert!(parse_source_input("https://example.com/my file.zip").is_err());
    }
}
