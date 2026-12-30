use crate::{
    app_state::{AppState, QueueEntryId, QueueEntryKind, QueueFilter},
    domain::{download::Download, status::Status},
    ui::{
        Theme,
        formatting::{format_bytes, format_relative_time},
        theme::ANSI_BRIGHT_GREEN,
    },
};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Cell, List, ListItem, ListState, Row, Table, TableState},
};
use std::time::SystemTime;

// responsive layout constants
const WIDE_COLUMNS: [Constraint; 6] = [
    Constraint::Percentage(30),
    Constraint::Percentage(14),
    Constraint::Percentage(12),
    Constraint::Percentage(14),
    Constraint::Percentage(15),
    Constraint::Percentage(15),
];

const MEDIUM_WIDE_COLUMNS: [Constraint; 5] = [
    Constraint::Percentage(34),
    Constraint::Percentage(16),
    Constraint::Percentage(13),
    Constraint::Percentage(17),
    Constraint::Percentage(20),
];

const MEDIUM_COLUMNS: [Constraint; 4] = [
    Constraint::Percentage(48),
    Constraint::Percentage(20),
    Constraint::Percentage(16),
    Constraint::Percentage(16),
];

const COMPACT_COLUMNS: [Constraint; 3] = [
    Constraint::Percentage(56),
    Constraint::Percentage(22),
    Constraint::Percentage(22),
];

const MINIMAL_COLUMNS: [Constraint; 2] = [Constraint::Percentage(72), Constraint::Percentage(28)];

fn column_constraints(width: u16) -> &'static [Constraint] {
    match width {
        110.. => &WIDE_COLUMNS,
        90.. => &MEDIUM_WIDE_COLUMNS,
        80.. => &MEDIUM_COLUMNS,
        60.. => &COMPACT_COLUMNS,
        _ => &MINIMAL_COLUMNS,
    }
}

fn draw_filter_sidebar(
    frame: &mut Frame<'_>,
    area: Rect,
    state: &AppState,
    focused: bool,
    theme: &Theme,
) {
    let items = QueueFilter::ALL
        .iter()
        .map(|filter| {
            let label = format!("{:<9} ({})", filter.label(), state.filter_count(*filter));

            ListItem::new(label)
        })
        .collect::<Vec<_>>();

    let selected_index = QueueFilter::ALL
        .iter()
        .position(|filter| *filter == state.filter());

    let mut list_state = ListState::default().with_selected(selected_index);

    let border_color = if focused { theme.accent } else { theme.border };

    let sidebar = List::new(items)
        .style(Style::default().fg(theme.muted))
        .highlight_style(theme.selected_style())
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(border_color))
                .title(" Filters ")
                .title_style(Style::default().fg(theme.accent)),
        );

    frame.render_stateful_widget(sidebar, area, &mut list_state);
}

fn queue_status_style(status: Status, theme: &Theme) -> Style {
    let color = match status {
        Status::Active | Status::Seeding => theme.success,
        Status::Waiting => theme.warning,
        Status::Error => theme.error,
        Status::Paused | Status::Complete | Status::Removed => theme.muted,
    };

    Style::default().fg(color).add_modifier(Modifier::BOLD)
}

struct DownloadRowOptions<'a> {
    added: &'a str,
    show_added: bool,
    selected_gid: Option<&'a str>,
    show_progress: bool,
    show_speed: bool,
    show_remaining: bool,
    is_marked: bool,
    is_batch_child: bool,
}

fn row_selection_prefix(theme: &Theme, is_selected: bool) -> String {
    if is_selected {
        format!("{} ", theme.symbols.queue_cursor)
    } else {
        theme.symbols.icon_gap.repeat(2)
    }
}

fn download_row(
    download: &Download,
    options: DownloadRowOptions<'_>,
    theme: &Theme,
) -> Row<'static> {
    let progress = match download.percentage_downloaded() {
        Some(percent) => format!("{percent:.1}%"),
        None => String::from("N/A"),
    };

    let speed = if download.status == Status::Seeding {
        download
            .torrent
            .as_ref()
            .and_then(|torrent| torrent.upload_speed)
            .map(|speed| format!("UL {}/s", format_bytes(speed)))
            .unwrap_or_else(|| String::from("UL N/A"))
    } else {
        format!("{}/s", format_bytes(download.speed))
    };

    let remaining = format_bytes(download.remaining_bytes());
    let is_selected = Some(download.gid.as_str()) == options.selected_gid;

    let download_name = if download.is_multi_file() {
        format!("{} ({} files)", download.name, download.files.len())
    } else {
        download.name.clone()
    };

    let mark_indicator = if options.is_marked { "[x]" } else { "[ ]" };
    let indentation = if options.is_batch_child { "  " } else { "" };

    let name = format!(
        "{indentation}{}{mark_indicator} {download_name}",
        row_selection_prefix(theme, is_selected)
    );

    let status_style = match download.status {
        Status::Active => Style::default().fg(theme.success),
        Status::Seeding => Style::default().fg(theme.ansi[ANSI_BRIGHT_GREEN]),
        Status::Waiting => Style::default().fg(theme.warning),
        Status::Error => Style::default().fg(theme.error),
        Status::Paused | Status::Complete | Status::Removed => Style::default().fg(theme.muted),
    };

    let mut cells = vec![
        Cell::from(name),
        Cell::from(download.status.label()).style(status_style),
    ];

    if options.show_progress {
        cells.push(Cell::from(progress));
    }

    if options.show_speed {
        cells.push(Cell::from(speed));
    }

    if options.show_remaining {
        cells.push(Cell::from(remaining));
    }

    if options.show_added {
        cells.push(Cell::from(options.added.to_owned()));
    }

    Row::new(cells)
}

// top hierarchy renderer
pub(super) fn draw(
    frame: &mut Frame<'_>,
    area: Rect,
    state: &AppState,
    filter_focused: bool,
    queue_focused: bool,
    queue_table_state: &mut TableState,
    theme: &Theme,
) {
    if area.width >= 100 {
        let sections = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Length(20), Constraint::Min(0)])
            .split(area);

        draw_filter_sidebar(frame, sections[0], state, filter_focused, theme);
        draw_download_table(
            frame,
            sections[1],
            state,
            queue_focused,
            queue_table_state,
            theme,
        );
    } else {
        draw_download_table(frame, area, state, queue_focused, queue_table_state, theme);
    }
}

// download table renderer
fn draw_download_table(
    frame: &mut Frame<'_>,
    area: Rect,
    state: &AppState,
    queue_focused: bool,
    queue_table_state: &mut TableState,
    theme: &Theme,
) {
    let columns = column_constraints(area.width);
    let show_progress = columns.len() >= 4;
    let show_speed = columns.len() >= 5;
    let show_remaining = columns.len() >= 6;
    let show_added = columns.len() >= 3;

    let mut headers = vec![Cell::from("  Name"), Cell::from("Status")];

    if show_progress {
        headers.push(Cell::from("Progress"));
    }

    if show_speed {
        headers.push(Cell::from("Speed"));
    }

    if show_remaining {
        headers.push(Cell::from("Remaining"));
    }

    if show_added {
        headers.push(Cell::from("Added"));
    }

    let table_header = Row::new(headers).style(
        Style::default()
            .fg(theme.accent)
            .add_modifier(Modifier::BOLD),
    );

    let selected_entry = state.selected_entry_id();

    let selected_gid = state
        .selected_download()
        .map(|download| download.gid.as_str());

    let downloads = state.filtered_downloads().collect::<Vec<_>>();
    let queue_entries = state.queue_entries();

    let mut rows = Vec::new();
    let mut selected_row_index = None;

    let column_count = columns.len() as u16;
    let now = SystemTime::now();

    for entry in &queue_entries {
        match &entry.kind {
            QueueEntryKind::Batch {
                group,
                children,
                aggregate,
                status_summary,
            } => {
                let batch_collapsed = state.is_batch_collapsed(group.id);

                let collapse_marker = if batch_collapsed {
                    theme.symbols.group_collapsed
                } else {
                    theme.symbols.group_expanded
                };

                let progress = aggregate
                    .percentage_downloaded()
                    .map(|percentage| format!("{percentage:.1}%"))
                    .unwrap_or_else(|| String::from("N/A"));

                let aggregate_summary = format!(
                    "{} / {} ({progress}) | DL {}/s | UL {}/s",
                    format_bytes(aggregate.downloaded),
                    format_bytes(aggregate.size),
                    format_bytes(aggregate.download_speed),
                    format_bytes(aggregate.upload_speed)
                );

                let parent_is_selected = selected_entry == Some(&QueueEntryId::Batch(group.id));

                if parent_is_selected {
                    selected_row_index = Some(rows.len());
                }

                let group_style = Style::default()
                    .fg(theme.accent)
                    .add_modifier(Modifier::BOLD);

                let representative_label = status_summary
                    .representative_status
                    .map(|status| status.label())
                    .unwrap_or("Unknown");

                let representative_style = status_summary
                    .representative_status
                    .map(|status| queue_status_style(status, theme))
                    .unwrap_or_else(|| {
                        Style::default()
                            .fg(theme.muted)
                            .add_modifier(Modifier::BOLD)
                    });

                let mut header_spans = vec![
                    Span::raw(format!(
                        "  {} Batch: {} ({}/{}) | ",
                        collapse_marker,
                        group.name,
                        children.len(),
                        group.child_gids.len()
                    )),
                    Span::styled(representative_label, representative_style),
                ];

                if status_summary.error_count > 0 {
                    header_spans.push(Span::styled(
                        format!(" !{}", status_summary.error_count),
                        Style::default()
                            .fg(theme.error)
                            .add_modifier(Modifier::BOLD),
                    ));
                }

                header_spans.push(Span::raw(format!(" | {aggregate_summary}")));

                rows.push(
                    Row::new([Cell::from(Line::from(header_spans)).column_span(column_count)])
                        .style(group_style),
                );

                if !batch_collapsed {
                    for download in children.iter().copied() {
                        if Some(download.gid.as_str()) == selected_gid {
                            selected_row_index = Some(rows.len());
                        }

                        let added = if show_added {
                            format_relative_time(state.first_seen_at(&download.gid), &now)
                        } else {
                            String::new()
                        };

                        rows.push(download_row(
                            download,
                            DownloadRowOptions {
                                added: &added,
                                show_added,
                                selected_gid,
                                show_progress,
                                show_speed,
                                show_remaining,
                                is_marked: state.is_marked(&download.gid),
                                is_batch_child: true,
                            },
                            theme,
                        ));
                    }
                }
            }

            QueueEntryKind::Standalone(download) => {
                if Some(download.gid.as_str()) == selected_gid {
                    selected_row_index = Some(rows.len());
                }

                let added = if show_added {
                    format_relative_time(state.first_seen_at(&download.gid), &now)
                } else {
                    String::new()
                };

                rows.push(download_row(
                    download,
                    DownloadRowOptions {
                        added: &added,
                        show_added,
                        selected_gid,
                        show_progress,
                        show_speed,
                        show_remaining,
                        is_marked: state.is_marked(&download.gid),
                        is_batch_child: false,
                    },
                    theme,
                ));
            }
        }
    }

    queue_table_state.select(selected_row_index);

    let border_color = if queue_focused {
        theme.accent
    } else {
        theme.border
    };

    let separator = theme.symbols.separator;

    let marked_suffix = if state.marked_count() > 0 {
        format!(" {separator} {} marked", state.marked_count())
    } else {
        String::new()
    };

    let sort_suffix = format!(" {separator} {}", state.sort_mode().label());

    let search_suffix = if state.search_query().is_empty() {
        String::new()
    } else {
        format!(" {separator} /{}", state.search_query())
    };

    let table = Table::new(rows, columns)
        .header(table_header)
        .column_spacing(1)
        .row_highlight_style(theme.selected_style())
        .highlight_symbol("")
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(border_color))
                .title(if state.filter() == QueueFilter::All {
                    format!(
                        " Downloads ({}){marked_suffix}{sort_suffix}{search_suffix} ",
                        downloads.len()
                    )
                } else {
                    format!(
                        " Downloads ({}/{} {separator} {}){marked_suffix}{sort_suffix}{search_suffix}",
                        downloads.len(),
                        state.download_count(),
                        state.filter().label(),
                    )
                })
                .title_style(
                    Style::default()
                        .fg(theme.accent)
                        .add_modifier(Modifier::BOLD),
                )
        );

    frame.render_stateful_widget(table, area, queue_table_state);
}

#[cfg(test)]
mod tests {
    use ratatui::{
        Terminal,
        backend::TestBackend,
        layout::Constraint,
        style::Style,
        widgets::{Row, Table, TableState},
    };

    use super::column_constraints;
    use crate::{
        config::ThemeConfig,
        ui::{Theme, render::download_table::row_selection_prefix},
    };

    #[test]
    fn wide_terminal_shows_all_six_columns() {
        assert_eq!(column_constraints(120).len(), 6);
        assert_eq!(column_constraints(110).len(), 6);
    }

    #[test]
    fn medium_wide_terminal_shows_five_columns() {
        assert_eq!(column_constraints(109).len(), 5);
        assert_eq!(column_constraints(90).len(), 5);
    }

    #[test]
    fn medium_terminal_shows_four_columns() {
        assert_eq!(column_constraints(89).len(), 4);
        assert_eq!(column_constraints(80).len(), 4);
    }

    #[test]
    fn compact_terminal_shows_three_columns() {
        assert_eq!(column_constraints(79).len(), 3);
        assert_eq!(column_constraints(60).len(), 3);
    }

    #[test]
    fn minimal_terminal_keeps_two_columns() {
        assert_eq!(column_constraints(59).len(), 2);
        assert_eq!(column_constraints(40).len(), 2);
    }

    #[test]
    fn ascii_fallback_uses_ascii_spacing_for_unselected_rows() {
        let config = ThemeConfig {
            ascii_fallback: true,
            ..ThemeConfig::default()
        };

        let theme = Theme::from_config(&config);
        let prefix = row_selection_prefix(&theme, false);

        assert_eq!(prefix, "  ");
        assert!(prefix.is_ascii());
    }

    #[test]
    fn table_state_keeps_selected_row_visible() {
        let backend = TestBackend::new(30, 8);
        let mut terminal = Terminal::new(backend).unwrap();

        let mut state = TableState::default();
        state.select(Some(19));

        terminal
            .draw(|frame| {
                let rows = (0..20).map(|index| Row::new([index.to_string()]));

                let table = Table::new(rows, [Constraint::Length(20)])
                    .header(Row::new(["Name"]))
                    .row_highlight_style(Style::default())
                    .highlight_symbol("");

                frame.render_stateful_widget(table, frame.area(), &mut state);
            })
            .unwrap();

        assert_eq!(state.selected(), Some(19));
        assert!(state.offset() > 0);

        // Moving back to the first row should restore the
        // viewport to the top.
        state.select(Some(0));

        terminal
            .draw(|frame| {
                let rows = (0..20).map(|index| Row::new([index.to_string()]));

                let table = Table::new(rows, [Constraint::Length(20)])
                    .header(Row::new(["Name"]))
                    .row_highlight_style(Style::default())
                    .highlight_symbol("");

                frame.render_stateful_widget(table, frame.area(), &mut state);
            })
            .unwrap();

        assert_eq!(state.offset(), 0);
    }
}
