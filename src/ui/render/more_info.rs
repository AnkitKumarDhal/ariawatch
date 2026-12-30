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
    widgets::{
        Block, Borders, Gauge, HighlightSpacing, List, ListItem, ListState, Paragraph, Scrollbar,
        ScrollbarOrientation, ScrollbarState, Tabs,
    },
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

fn draw_files(
    frame: &mut Frame<'_>,
    area: Rect,
    state: &AppState,
    selected_file_index: usize,
    theme: &Theme,
) {
    if area.width == 0 || area.height == 0 {
        return;
    }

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

    let highlight_symbol = format!("{} ", theme.symbols.list_cursor);
    let highlight_width = UnicodeWidthStr::width(highlight_symbol.as_str());

    let items = download
        .files
        .iter()
        .enumerate()
        .map(|(index, file)| {
            let value = format!(
                "{}/{} {} {} {} / {}",
                index + 1,
                file_count,
                file.path,
                theme.symbols.separator,
                format_bytes(file.downloaded),
                format_bytes(file.size),
            );

            let value = truncate_to_width(
                &value,
                usize::from(area.width).saturating_sub(highlight_width),
                theme.symbols.ellipsis,
            );

            ListItem::new(value)
        })
        .collect::<Vec<_>>();

    let list = List::new(items)
        .style(Style::default().fg(theme.ansi[ANSI_WHITE]))
        .highlight_style(theme.selected_style())
        .highlight_symbol(highlight_symbol)
        .highlight_spacing(HighlightSpacing::Always)
        .scroll_padding(usize::from(area.height / 2));

    let mut list_state = ListState::default().with_selected(Some(selected_index));

    frame.render_stateful_widget(list, area, &mut list_state);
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

fn paragraph_scroll_window(
    entry_count: usize,
    scroll_from_newest: usize,
    visible_rows: usize,
) -> (usize, u16) {
    if entry_count == 0 || visible_rows == 0 {
        return (0, 0);
    }

    let max_scroll = entry_count.saturating_sub(visible_rows);
    let content_offset = max_scroll.saturating_sub(scroll_from_newest.min(max_scroll));
    let window_start = content_offset.saturating_sub(usize::from(u16::MAX));
    let paragraph_offset =
        u16::try_from(content_offset.saturating_sub(window_start)).unwrap_or(u16::MAX);

    (window_start, paragraph_offset)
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

    // Reserve the rightmost column for the scrollbar only
    // when the content actually exceeds the viewport.
    let show_scrollbar = entries.len() > usize::from(area.height) && area.width > 1;

    let (text_area, scrollbar_area) = if show_scrollbar {
        let columns = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Min(0), Constraint::Length(1)])
            .split(area);

        (columns[0], Some(columns[1]))
    } else {
        (area, None)
    };

    let visible_rows = usize::from(text_area.height);

    let (window_start, paragraph_offset) =
        paragraph_scroll_window(entries.len(), scroll, visible_rows);

    // This is also the global top-origin position used by
    // the scrollbar, not the local Paragraph offset.
    let scrollbar_position = window_start + usize::from(paragraph_offset);

    let lines = entries
        .iter()
        .skip(window_start)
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
                usize::from(text_area.width)
                    .saturating_sub(UnicodeWidthStr::width(prefix.as_str())),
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

    let paragraph = Paragraph::new(lines).scroll((paragraph_offset, 0));

    frame.render_widget(paragraph, text_area);

    if let Some(scrollbar_area) = scrollbar_area {
        let scrollbar = Scrollbar::new(ScrollbarOrientation::VerticalRight)
            .begin_symbol(None)
            .end_symbol(None)
            .thumb_symbol(theme.symbols.list_cursor)
            .track_symbol(Some(theme.symbols.separator))
            .thumb_style(
                Style::default()
                    .fg(theme.accent)
                    .add_modifier(Modifier::BOLD),
            )
            .track_style(Style::default().fg(theme.border));

        let mut scrollbar_state = ScrollbarState::new(entries.len())
            .position(scrollbar_position)
            .viewport_content_length(visible_rows);

        frame.render_stateful_widget(scrollbar, scrollbar_area, &mut scrollbar_state);
    }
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
    use super::{paragraph_scroll_window, truncate_to_width};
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
    fn log_scroll_starts_at_newest_entries() {
        assert_eq!(paragraph_scroll_window(20, 0, 5), (0, 15));
    }

    #[test]
    fn log_scroll_moves_toward_older_entries() {
        assert_eq!(paragraph_scroll_window(20, 3, 5), (0, 12));
    }

    #[test]
    fn log_scroll_clamps_to_oldest_entries() {
        assert_eq!(paragraph_scroll_window(20, usize::MAX, 5), (0, 0));
    }

    #[test]
    fn log_scroll_handles_short_and_empty_logs() {
        assert_eq!(paragraph_scroll_window(3, 0, 5), (0, 0));
        assert_eq!(paragraph_scroll_window(0, 0, 5), (0, 0));
        assert_eq!(paragraph_scroll_window(5, 0, 0), (0, 0));
    }

    #[test]
    fn log_scroll_supports_more_than_u16_max_entries() {
        let (start, offset) = paragraph_scroll_window(70_000, 0, 5);

        assert_eq!(start, 4_460);
        assert_eq!(offset, u16::MAX);
    }
}
