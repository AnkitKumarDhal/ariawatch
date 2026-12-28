use std::{collections::HashSet, time::SystemTime};

use crate::{
    app_state::{AppState, QueueFilter, QueueGroup},
    domain::{batch::BatchGroup, download::Download, status::Status},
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
    widgets::{Block, Borders, Cell, List, ListItem, Row, Table},
};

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
        .into_iter()
        .map(|filter| {
            let label = format!("{:<9} ({})", filter.label(), state.filter_count(filter));
            let item = ListItem::new(label);

            if state.filter() == filter {
                item.style(theme.selected_style())
            } else {
                item.style(Style::default().fg(theme.muted))
            }
        })
        .collect::<Vec<_>>();

    let border_color = if focused { theme.accent } else { theme.border };

    let sidebar = List::new(items).block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(border_color))
            .title(" Filters ")
            .title_style(Style::default().fg(theme.accent)),
    );

    frame.render_widget(sidebar, area);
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

fn group_header(label: String, column_count: u16, style: Style) -> Row<'static> {
    Row::new([Cell::from(label).column_span(column_count)]).style(style)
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

    let row = Row::new(cells);

    if is_selected {
        row.style(theme.selected_style())
    } else {
        row
    }
}

fn ordered_batch_children<'a>(
    group: &BatchGroup,
    downloads: &'a [Download],
    matching_gids: &HashSet<&str>,
) -> Option<Vec<&'a Download>> {
    let children = group
        .child_gids
        .iter()
        .filter_map(|gid| downloads.iter().find(|download| download.gid == *gid))
        .collect::<Vec<_>>();

    if !children
        .iter()
        .any(|download| matching_gids.contains(download.gid.as_str()))
    {
        return None;
    }

    let mut matching = Vec::new();
    let mut remaining = Vec::new();

    for download in children {
        if matching_gids.contains(download.gid.as_str()) {
            matching.push(download);
        } else {
            remaining.push(download);
        }
    }

    matching.extend(remaining);
    Some(matching)
}

// top hierarchy renderer
pub(super) fn draw(
    frame: &mut Frame<'_>,
    area: Rect,
    state: &AppState,
    filter_focused: bool,
    queue_focused: bool,
    theme: &Theme,
) {
    if area.width >= 100 {
        let sections = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Length(20), Constraint::Min(0)])
            .split(area);

        draw_filter_sidebar(frame, sections[0], state, filter_focused, theme);
        draw_download_table(frame, sections[1], state, queue_focused, theme);
    } else {
        draw_download_table(frame, area, state, queue_focused, theme);
    }
}

// download table renderer
fn draw_download_table(
    frame: &mut Frame<'_>,
    area: Rect,
    state: &AppState,
    queue_focused: bool,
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

    let selected_gid = state
        .selected_download()
        .map(|download| download.gid.as_str());

    let downloads = state.filtered_downloads().collect::<Vec<_>>();
    let matching_gids = downloads
        .iter()
        .map(|download| download.gid.as_str())
        .collect::<HashSet<_>>();
    let batch_groups = state.active_batch_groups().collect::<Vec<_>>();
    let grouped_gids = batch_groups
        .iter()
        .flat_map(|group| group.child_gids.iter().map(String::as_str))
        .collect::<HashSet<_>>();

    let mut rows = Vec::new();
    let mut selected_row_index = None;

    let column_count = columns.len() as u16;
    let now = SystemTime::now();

    for group in batch_groups {
        let Some(children) = ordered_batch_children(group, state.downloads(), &matching_gids)
        else {
            continue;
        };

        let aggregate = group.aggregate(state.downloads());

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

        let selected_in_batch = selected_gid
            .is_some_and(|gid| group.child_gids.iter().any(|child_gid| child_gid == gid));

        if selected_in_batch {
            selected_row_index = Some(rows.len());
        }

        let group_style = if selected_in_batch {
            theme.selected_style()
        } else {
            Style::default()
                .fg(theme.accent)
                .add_modifier(Modifier::BOLD)
        };

        let status_summary = group.status_summary(state.downloads());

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
                "  Batch: {} ({}/{}) | ",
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

        for download in children {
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

    let standalone_downloads = downloads
        .iter()
        .copied()
        .filter(|download| !grouped_gids.contains(download.gid.as_str()))
        .collect::<Vec<_>>();

    let mut status_start = 0;

    while status_start < standalone_downloads.len() {
        let status = standalone_downloads[status_start].status;
        let group = QueueGroup::from_status(status);

        let mut status_end = status_start + 1;

        while status_end < standalone_downloads.len()
            && QueueGroup::from_status(standalone_downloads[status_end].status) == group
        {
            status_end += 1;
        }

        let status_count = status_end - status_start;
        let collapsed = state.is_group_collapsed(group);

        let selected_in_group = selected_gid.is_some_and(|gid| {
            standalone_downloads[status_start..status_end]
                .iter()
                .any(|download| download.gid == gid)
        });

        if selected_in_group {
            selected_row_index = Some(rows.len());
        }

        let selection_marker = if selected_in_group && collapsed {
            theme.symbols.queue_cursor
        } else {
            " "
        };

        let collapse_marker = if collapsed {
            theme.symbols.group_collapsed
        } else {
            theme.symbols.group_expanded
        };

        rows.push(group_header(
            format!(
                "{selection_marker} {collapse_marker} {} ({status_count})",
                group.label()
            ),
            column_count,
            queue_status_style(status, theme),
        ));

        if !collapsed {
            for download in &standalone_downloads[status_start..status_end] {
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

        status_start = status_end;
    }

    let row_capacity = area.height.saturating_sub(3) as usize;

    let first_visible_index = selected_row_index
        .map(|index| index.saturating_add(1).saturating_sub(row_capacity))
        .unwrap_or(0);

    let visible_rows = rows
        .into_iter()
        .skip(first_visible_index)
        .take(row_capacity);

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

    let table = Table::new(visible_rows, columns)
        .header(table_header)
        .column_spacing(1)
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
                ),
        );

    frame.render_widget(table, area);
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::column_constraints;
    use crate::{
        app_state::QueueGroup,
        config::ThemeConfig,
        domain::{batch::BatchGroup, download::Download, status::Status},
        ui::{
            Theme,
            render::download_table::{ordered_batch_children, row_selection_prefix},
        },
    };

    fn make_download(gid: &str, status: Status) -> Download {
        Download {
            gid: gid.to_owned(),
            name: format!("{gid}.zip"),
            size: 1024,
            downloaded: 0,
            speed: 0,
            status,
            files: Vec::new(),
            torrent: None,
            directory: None,
            source_url: None,
            error_message: None,
        }
    }

    #[test]
    fn active_and_seeding_share_the_active_queue_group() {
        assert_eq!(QueueGroup::from_status(Status::Active), QueueGroup::Active);
        assert_eq!(QueueGroup::from_status(Status::Seeding), QueueGroup::Active);
    }

    #[test]
    fn waiting_and_paused_have_distinct_queue_groups() {
        assert_eq!(
            QueueGroup::from_status(Status::Waiting),
            QueueGroup::Waiting
        );
        assert_eq!(QueueGroup::from_status(Status::Paused), QueueGroup::Paused);
    }

    #[test]
    fn terminal_statuses_have_separate_queue_groups() {
        assert_eq!(
            QueueGroup::from_status(Status::Complete),
            QueueGroup::Completed
        );
        assert_eq!(QueueGroup::from_status(Status::Error), QueueGroup::Error);
        assert_eq!(
            QueueGroup::from_status(Status::Removed),
            QueueGroup::Removed
        );
    }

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
    fn matching_batch_children_are_promoted_without_hiding_siblings() {
        let group = BatchGroup {
            id: 1,
            name: String::from("video-parts"),
            created_at: String::from("2026-12-25 12:00:00"),
            removed_at: None,
            child_gids: vec![
                String::from("paused"),
                String::from("active"),
                String::from("waiting"),
            ],
        };

        let downloads = vec![
            make_download("active", Status::Active),
            make_download("paused", Status::Paused),
            make_download("waiting", Status::Waiting),
        ];

        let matching = HashSet::from(["active", "waiting"]);

        let ordered = ordered_batch_children(&group, &downloads, &matching).unwrap();

        let gids = ordered
            .iter()
            .map(|download| download.gid.as_str())
            .collect::<Vec<_>>();

        assert_eq!(gids, vec!["active", "waiting", "paused"]);
    }

    #[test]
    fn batch_group_is_hidden_when_no_child_matches() {
        let group = BatchGroup {
            id: 1,
            name: String::from("video-parts"),
            created_at: String::from("2026-12-25 12:00:00"),
            removed_at: None,
            child_gids: vec![String::from("active"), String::from("paused")],
        };

        let downloads = vec![
            make_download("active", Status::Active),
            make_download("paused", Status::Paused),
        ];

        let matching = HashSet::from(["unknown-gid"]);

        assert!(ordered_batch_children(&group, &downloads, &matching).is_none());
    }
}
