use std::path::Path;

use crate::{
    app_state::AppState,
    domain::{batch::BatchGroup, status::Status},
    logging::{SessionLogEntry, SessionLogLevel},
    ui::{
        InspectorTab, Theme,
        formatting::{format_bytes, format_duration},
        theme::{ANSI_BLACK, ANSI_BLUE, ANSI_BRIGHT_MAGENTA, ANSI_MAGENTA, ANSI_WHITE},
    },
};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Gauge, Paragraph, Tabs},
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

fn draw_inspector_tabs(
    frame: &mut Frame<'_>,
    area: Rect,
    active_tab: InspectorTab,
    focused: bool,
    theme: &Theme,
) {
    let selected_index = InspectorTab::ALL
        .iter()
        .position(|tab| *tab == active_tab)
        .unwrap_or(0);

    let titles = InspectorTab::ALL.map(|tab| Line::from(format!("  {}  ", tab.label())));

    let highlight_style = if focused {
        Style::default()
            .fg(theme.ansi[ANSI_BLACK])
            .bg(theme.accent)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default()
            .fg(theme.accent)
            .add_modifier(Modifier::BOLD)
    };

    let tabs = Tabs::new(titles)
        .select(selected_index)
        .style(Style::default().fg(theme.muted))
        .highlight_style(highlight_style)
        .divider(Span::styled(
            theme.symbols.separator,
            Style::default().fg(theme.border),
        ))
        .padding("", "");

    frame.render_widget(tabs, area);
}

fn visible_file_range(
    file_count: usize,
    selected_index: usize,
    visible_rows: usize,
) -> std::ops::Range<usize> {
    if file_count == 0 || visible_rows == 0 {
        return 0..0;
    }

    let selected_index = selected_index.min(file_count - 1);

    let first = selected_index
        .saturating_sub(visible_rows / 2)
        .min(file_count.saturating_sub(visible_rows));

    first..(first + visible_rows).min(file_count)
}

fn draw_files(
    frame: &mut Frame<'_>,
    area: Rect,
    state: &AppState,
    selected_file_index: usize,
    theme: &Theme,
) {
    let Some(download) = state.selected_download() else {
        frame.render_widget(
            Paragraph::new(Span::styled(
                "No download selected.",
                Style::default().fg(theme.muted),
            )),
            area,
        );
        return;
    };

    if download.files.is_empty() {
        frame.render_widget(
            Paragraph::new(Span::styled(
                "No file entries available.",
                Style::default().fg(theme.muted),
            )),
            area,
        );
        return;
    }

    let file_count = download.files.len();
    let selected_index = selected_file_index.min(file_count - 1);

    let visible_range = visible_file_range(file_count, selected_index, usize::from(area.height));

    if visible_range.is_empty() {
        return;
    }

    let lines = download
        .files
        .iter()
        .enumerate()
        .skip(visible_range.start)
        .take(visible_range.len())
        .map(|(index, file)| {
            let marker = if index == selected_index {
                theme.symbols.list_cursor
            } else {
                " "
            };

            let value = format!(
                "{} {}/{} {} {} {} / {}",
                marker,
                index + 1,
                file_count,
                file.path,
                theme.symbols.separator,
                format_bytes(file.downloaded),
                format_bytes(file.size),
            );

            let value = truncate_to_width(&value, usize::from(area.width), theme.symbols.ellipsis);

            let style = if index == selected_index {
                theme.selected_style()
            } else {
                Style::default().fg(theme.ansi[ANSI_WHITE])
            };

            Line::from(Span::styled(value, style))
        })
        .collect::<Vec<_>>();

    frame.render_widget(Paragraph::new(lines), area);
}

fn draw_batch_overview(
    frame: &mut Frame<'_>,
    details_area: Rect,
    gauge_area: Rect,
    group: &BatchGroup,
    state: &AppState,
    theme: &Theme,
) {
    let aggregate = group.aggregate(state.downloads());
    let summary = group.status_summary(state.downloads());

    let available_count = group
        .child_gids
        .iter()
        .filter(|gid| {
            state
                .downloads()
                .iter()
                .any(|download| download.gid.as_str() == gid.as_str())
        })
        .count();

    let status = summary
        .representative_status
        .map(|status| status.label())
        .unwrap_or("Unknown");

    let mut details = vec![
        Line::from(format!(
            "Items: {available_count}/{}  |  Status: {status}",
            group.child_gids.len()
        )),
        Line::from(format!(
            "Downloaded: {} / {}",
            format_bytes(aggregate.downloaded),
            format_bytes(aggregate.size)
        )),
        Line::from(format!(
            "Download: {}/s  |  Upload: {}/s",
            format_bytes(aggregate.download_speed),
            format_bytes(aggregate.upload_speed)
        )),
    ];

    if summary.error_count > 0 {
        details.push(Line::from(Span::styled(
            format!("Failed children: {}", summary.error_count),
            Style::default()
                .fg(theme.error)
                .add_modifier(Modifier::BOLD),
        )));
    }

    frame.render_widget(
        Paragraph::new(details).style(Style::default().fg(theme.ansi[ANSI_WHITE])),
        details_area,
    );

    let progress = aggregate.percentage_downloaded();
    let ratio = progress.unwrap_or(0.0).clamp(0.0, 100.0) / 100.0;

    let label = progress
        .map(|percent| format!("{percent:.1}%"))
        .unwrap_or_else(|| String::from("N/A"));

    let gauge = Gauge::default()
        .gauge_style(Style::default().fg(theme.progress))
        .ratio(ratio)
        .label(label);

    frame.render_widget(gauge, gauge_area);
}

fn visible_log_range(
    entry_count: usize,
    scroll: usize,
    visible_rows: usize,
) -> std::ops::Range<usize> {
    if entry_count == 0 || visible_rows == 0 {
        return 0..0;
    }

    let max_scroll = entry_count.saturating_sub(visible_rows);
    let scroll = scroll.min(max_scroll);

    let end = entry_count.saturating_sub(scroll);
    let start = end.saturating_sub(visible_rows);

    start..end
}

fn draw_session_log(
    frame: &mut Frame<'_>,
    area: Rect,
    entries: &[SessionLogEntry],
    scroll: usize,
    theme: &Theme,
) {
    if area.width == 0 || area.height == 0 {
        return;
    }

    if entries.is_empty() {
        frame.render_widget(
            Paragraph::new("No messages in this session yet.")
                .style(Style::default().fg(theme.muted)),
            area,
        );
        return;
    }

    let visible_range = visible_log_range(entries.len(), scroll, usize::from(area.height));

    let lines = entries[visible_range]
        .iter()
        .map(|entry| {
            let (label, color) = match entry.level {
                SessionLogLevel::Info => ("INFO", theme.muted),
                SessionLogLevel::Warning => ("WARN", theme.warning),
                SessionLogLevel::Error => ("ERROR", theme.error),
                SessionLogLevel::Message => ("MSG", theme.accent),
            };

            let elapsed = entry.elapsed.as_secs();
            let prefix = format!(
                "+{:02}:{:02}:{:02} {:<5} ",
                elapsed / 3600,
                (elapsed / 60) % 60,
                elapsed % 60,
                label,
            );

            let message = truncate_to_width(
                &entry.message,
                usize::from(area.width).saturating_sub(UnicodeWidthStr::width(prefix.as_str())),
                theme.symbols.ellipsis,
            );

            Line::from(vec![
                Span::styled(
                    prefix,
                    Style::default().fg(color).add_modifier(Modifier::BOLD),
                ),
                Span::styled(message, Style::default().fg(theme.ansi[ANSI_WHITE])),
            ])
        })
        .collect::<Vec<_>>();

    frame.render_widget(Paragraph::new(lines), area);
}

pub(super) struct InspectorDrawContext<'a> {
    pub(super) state: &'a AppState,
    pub(super) focused: bool,
    pub(super) inspector_tab: InspectorTab,
    pub(super) selected_file_index: usize,
    pub(super) session_log: &'a [SessionLogEntry],
    pub(super) session_log_scroll: usize,
    pub(super) theme: &'a Theme,
}

pub(super) fn draw(frame: &mut Frame<'_>, area: Rect, context: InspectorDrawContext<'_>) {
    let InspectorDrawContext {
        state,
        focused,
        inspector_tab,
        selected_file_index,
        session_log,
        session_log_scroll,
        theme,
    } = context;

    let selected_download = state.selected_download();
    let selected_batch = state.selected_batch_group();

    let details_title = if inspector_tab == InspectorTab::SessionLog {
        String::from(" Session Log ")
    } else {
        selected_download
            .map(|download| format!(" Inspector: {} ", download.name))
            .or_else(|| selected_batch.map(|group| format!(" Inspector: {} ", group.name)))
            .unwrap_or_else(|| String::from(" Inspector "))
    };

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

    let inspector_sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Min(0)])
        .split(details_inner);

    draw_inspector_tabs(frame, inspector_sections[0], inspector_tab, focused, theme);

    if inspector_tab == InspectorTab::SessionLog {
        draw_session_log(
            frame,
            inspector_sections[1],
            session_log,
            session_log_scroll,
            theme,
        );
        return;
    }

    if inspector_tab == InspectorTab::Files {
        if selected_batch.is_some() {
            frame.render_widget(
                Paragraph::new("Select an individual batch child to inspect its files.")
                    .style(Style::default().fg(theme.muted)),
                inspector_sections[1],
            );
        } else {
            draw_files(
                frame,
                inspector_sections[1],
                state,
                selected_file_index,
                theme,
            );
        }
        return;
    }

    let details_sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(0), Constraint::Length(1)])
        .split(inspector_sections[1]);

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
    } else if let Some(group) = selected_batch {
        draw_batch_overview(
            frame,
            details_sections[0],
            details_sections[1],
            group,
            state,
            theme,
        );
    } else {
        frame.render_widget(
            Paragraph::new(Span::styled(
                "Select a download or batch group to inspect.",
                Style::default().fg(theme.muted),
            )),
            details_sections[0],
        );
    }
}

#[cfg(test)]
mod tests {
    use crate::ui::render::more_info::{visible_file_range, visible_log_range};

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

    #[test]
    fn file_viewport_keeps_selected_file_visible_near_bottom() {
        assert_eq!(visible_file_range(10, 8, 4), 6..10);
    }

    #[test]
    fn file_viewport_keeps_selected_file_visible_near_top() {
        assert_eq!(visible_file_range(10, 1, 4), 0..4);
    }

    #[test]
    fn file_viewport_handles_lists_shorter_than_the_panel() {
        assert_eq!(visible_file_range(3, 2, 8), 0..3);
    }

    #[test]
    fn file_viewport_handles_empty_lists_and_zero_height() {
        assert_eq!(visible_file_range(0, 0, 5), 0..0);
        assert_eq!(visible_file_range(5, 2, 0), 0..0);
    }

    #[test]
    fn log_viewport_shows_newest_entries_by_default() {
        assert_eq!(visible_log_range(20, 0, 5), 15..20);
    }

    #[test]
    fn log_viewport_scrolls_toward_older_entries() {
        assert_eq!(visible_log_range(20, 3, 5), 12..17);
    }

    #[test]
    fn log_viewport_clamps_to_oldest_entry() {
        assert_eq!(visible_log_range(20, usize::MAX, 5), 0..5);
    }

    #[test]
    fn log_viewport_handles_short_and_empty_logs() {
        assert_eq!(visible_log_range(3, 0, 5), 0..3);
        assert_eq!(visible_log_range(0, 0, 5), 0..0);
        assert_eq!(visible_log_range(5, 0, 0), 0..0);
    }
}
