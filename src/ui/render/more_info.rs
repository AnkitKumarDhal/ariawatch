use std::path::Path;

use crate::{
    app_state::AppState,
    domain::status::Status,
    ui::{
        Theme,
        formatting::{format_bytes, format_duration},
        theme::{ANSI_BLUE, ANSI_BRIGHT_MAGENTA, ANSI_MAGENTA, ANSI_WHITE},
    },
};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Gauge, Paragraph},
};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

// for truncating the name
fn truncate_to_width(value: &str, max_width: usize, ellipsis: &str) -> String {
    if UnicodeWidthStr::width(value) <= max_width {
        return value.to_owned();
    }

    if max_width == 0 {
        return String::new();
    }

    let mut suffix = String::new();
    let mut suffix_width = 0;

    for character in ellipsis.chars() {
        let character_width = UnicodeWidthChar::width(character).unwrap_or(0);
        if suffix_width + character_width > max_width {
            break;
        }

        suffix.push(character);
        suffix_width += character_width;
    }

    let target_width = max_width - suffix_width;
    let mut result = String::new();
    let mut width = 0;

    for character in value.chars() {
        let character_width = UnicodeWidthChar::width(character).unwrap_or(0);

        if width + character_width > target_width {
            break;
        }

        result.push(character);
        width += character_width;
    }

    result.push_str(&suffix);
    result
}

fn detail_line(label: &str, value: &str, content_width: usize, ellipsis: &str) -> String {
    format!(
        "{label}{}",
        truncate_to_width(
            value,
            content_width.saturating_sub(UnicodeWidthStr::width(label)),
            ellipsis
        )
    )
}

pub(super) fn draw(
    frame: &mut Frame<'_>,
    area: Rect,
    state: &AppState,
    focused: bool,
    selected_file_index: usize,
    theme: &Theme,
) {
    let selected_download = state.selected_download();

    let details_title = selected_download
        .map(|download| format!(" Inspector: {} ", download.name))
        .unwrap_or_else(|| String::from(" Inspector "));

    let border_color = if focused { theme.accent } else { theme.border };

    let details_block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(border_color))
        .title(details_title)
        .title_style(
            Style::default()
                .fg(theme.accent)
                .add_modifier(Modifier::BOLD),
        );

    let details_inner = details_block.inner(area);
    frame.render_widget(details_block, area);

    let details_sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(0), Constraint::Length(1)])
        .split(details_inner);

    if let Some(download) = selected_download {
        let content_width = usize::from(details_sections[0].width);
        let eta = if download.status == Status::Seeding {
            String::from("-")
        } else {
            format_duration(download.estimated_remaining_seconds())
        };

        let mut details = vec![
            Line::from(format!(
                "Status: {}  |  ETA: {}",
                download.status.label(),
                eta
            )),
            Line::from(format!(
                "Downloaded: {} / {}  |  Remaining: {}",
                format_bytes(download.downloaded),
                format_bytes(download.size),
                format_bytes(download.remaining_bytes())
            )),
        ];

        if let Some(torrent) = &download.torrent {
            let upload_speed = torrent
                .upload_speed
                .map(|speed| format!("{}/s", format_bytes(speed)))
                .unwrap_or_else(|| String::from("N/A"));
            let uploaded = torrent
                .uploaded
                .map(format_bytes)
                .unwrap_or_else(|| String::from("N/A"));
            let seeders = torrent
                .seeders
                .map(|count| count.to_string())
                .unwrap_or_else(|| String::from("N/A"));
            let peers = torrent
                .peers
                .map(|count| count.to_string())
                .unwrap_or_else(|| String::from("N/A"));

            details.extend([
                Line::from(format!(
                    "Download: {}/s  |  Upload: {}",
                    format_bytes(download.speed),
                    upload_speed
                )),
                Line::from(Span::styled(
                    format!("Uploaded: {}", uploaded),
                    Style::default().fg(theme.ansi[ANSI_MAGENTA]),
                )),
                Line::from(Span::styled(
                    format!("Seeders: {}  |  Peers: {}", seeders, peers),
                    Style::default().fg(theme.ansi[ANSI_BRIGHT_MAGENTA]),
                )),
            ]);
        } else {
            details.push(Line::from(format!(
                "Speed: {}/s",
                format_bytes(download.speed)
            )));
        }

        if download.files.len() > 1 {
            let file_index = selected_file_index.min(download.files.len() - 1);
            let file = &download.files[file_index];

            let path = Path::new(&file.path);

            let displayed_path = download
                .directory
                .as_deref()
                .and_then(|directory| path.strip_prefix(directory).ok())
                .unwrap_or(path);

            let file_value = format!(
                "{} {} {} / {}",
                displayed_path.display(),
                theme.symbols.separator,
                format_bytes(file.downloaded),
                format_bytes(file.size)
            );

            let label = format!("File: {}/{}: ", file_index + 1, download.files.len());

            details.push(Line::from(detail_line(
                &label,
                &file_value,
                content_width,
                theme.symbols.ellipsis,
            )));
        }

        details.extend([
            Line::from(detail_line(
                "Destination: ",
                download.directory.as_deref().unwrap_or("N/A"),
                content_width,
                theme.symbols.ellipsis,
            )),
            Line::from(Span::styled(
                detail_line(
                    "Source URI: ",
                    download.source_url.as_deref().unwrap_or("N/A"),
                    content_width,
                    theme.symbols.ellipsis,
                ),
                Style::default().fg(theme.ansi[ANSI_BLUE]),
            )),
        ]);

        if let Some(error) = download
            .error_message
            .as_deref()
            .filter(|message| !message.trim().is_empty())
        {
            details.push(Line::from(detail_line(
                "Error: ",
                error,
                content_width,
                theme.symbols.ellipsis,
            )));
        }

        frame.render_widget(
            Paragraph::new(details).style(Style::default().fg(theme.ansi[ANSI_WHITE])),
            details_sections[0],
        );

        let progress = download.percentage_downloaded();
        let ratio = progress.unwrap_or(0.0).clamp(0.0, 100.0) / 100.0;
        let label = progress
            .map(|percent| format!("{percent:.1}%"))
            .unwrap_or_else(|| String::from("N/A"));

        let gauge = Gauge::default()
            .gauge_style(Style::default().fg(theme.progress))
            .ratio(ratio)
            .label(label);
        frame.render_widget(gauge, details_sections[1]);
    } else {
        frame.render_widget(
            Paragraph::new(Span::styled(
                "No downloads to inspect yet.",
                Style::default().fg(theme.muted),
            )),
            details_sections[0],
        );
    }
}

#[cfg(test)]
mod tests {
    use super::truncate_to_width;
    use unicode_width::UnicodeWidthStr;

    #[test]
    fn keeps_text_that_fits() {
        assert_eq!(truncate_to_width("ariawatch", 9, "…"), "ariawatch");
    }

    #[test]
    fn truncates_long_text_with_ellipsis() {
        assert_eq!(truncate_to_width("abcdefgh", 4, "…"), "abc…");
    }

    #[test]
    fn handles_wide_unicode_characters() {
        let result = truncate_to_width("界abc", 4, "…");

        assert_eq!(result, "界a…");
        assert_eq!(UnicodeWidthStr::width(result.as_str()), 4);
    }

    #[test]
    fn handles_zero_width_limit() {
        assert_eq!(truncate_to_width("ariawatch", 0, "…"), "");
    }

    #[test]
    fn truncates_using_ascii_ellipsis() {
        assert_eq!(truncate_to_width("abcdefgh", 4, "..."), "a...");
    }

    #[test]
    fn ascii_ellipsis_respects_small_widths() {
        assert_eq!(truncate_to_width("abcdefgh", 2, "..."), "..");
    }
}
