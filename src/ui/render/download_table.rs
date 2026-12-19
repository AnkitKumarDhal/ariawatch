use crate::{
    app_state::AppState,
    domain::status::Status,
    ui::{Theme, formatting::format_bytes, theme::ANSI_BRIGHT_GREEN},
};
use ratatui::{
    Frame,
    layout::{Constraint, Rect},
    style::{Modifier, Style},
    widgets::{Block, Borders, Cell, Row, Table},
};

// responsive layout constants
const WIDE_COLUMNS: [Constraint; 5] = [
    Constraint::Percentage(40),
    Constraint::Percentage(16),
    Constraint::Percentage(12),
    Constraint::Percentage(16),
    Constraint::Percentage(16),
];

const MEDIUM_COLUMNS: [Constraint; 4] = [
    Constraint::Percentage(46),
    Constraint::Percentage(18),
    Constraint::Percentage(18),
    Constraint::Percentage(18),
];

const COMPACT_COLUMNS: [Constraint; 3] = [
    Constraint::Percentage(60),
    Constraint::Percentage(20),
    Constraint::Percentage(20),
];

const MINIMAL_COLUMNS: [Constraint; 2] = [Constraint::Percentage(72), Constraint::Percentage(28)];

fn column_constraints(width: u16) -> &'static [Constraint] {
    match width {
        110.. => &WIDE_COLUMNS,
        80.. => &MEDIUM_COLUMNS,
        60.. => &COMPACT_COLUMNS,
        _ => &MINIMAL_COLUMNS,
    }
}

pub(super) fn draw(frame: &mut Frame<'_>, area: Rect, state: &AppState, theme: &Theme) {
    let columns = column_constraints(area.width);
    let show_progress = columns.len() >= 3;
    let show_speed = columns.len() >= 4;
    let show_remaining = columns.len() >= 5;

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

    let table_header = Row::new(headers).style(
        Style::default()
            .fg(theme.accent)
            .add_modifier(Modifier::BOLD),
    );

    let selected_download = state.selected_download();
    let selected_gid = selected_download.map(|download| download.gid.as_str());

    let selected_index = selected_gid.and_then(|gid| {
        state
            .downloads()
            .iter()
            .position(|download| download.gid.as_str() == gid)
    });

    let visible_rows = area.height.saturating_sub(3) as usize;

    let first_visible_index = selected_index
        .map(|index| index.saturating_add(1).saturating_sub(visible_rows))
        .unwrap_or(0);

    let rows = state
        .downloads()
        .iter()
        .skip(first_visible_index)
        .take(visible_rows)
        .map(|download| {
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

            let is_selected = Some(download.gid.as_str()) == selected_gid;

            let download_name = if download.files.len() > 1 {
                format!("{} ({} files)", download.name, download.files.len())
            } else {
                download.name.clone()
            };

            // this is the cursor hehe
            let name = if is_selected {
                format!("▶ {download_name}")
            } else {
                format!("  {download_name}")
            };

            let status_style = match download.status {
                Status::Active => Style::default().fg(theme.success),
                Status::Seeding => Style::default().fg(theme.ansi[ANSI_BRIGHT_GREEN]),
                Status::Waiting => Style::default().fg(theme.warning),
                Status::Error => Style::default().fg(theme.error),
                Status::Paused | Status::Complete | Status::Removed => {
                    Style::default().fg(theme.muted)
                }
            };

            let mut cells = vec![
                Cell::from(name),
                Cell::from(download.status.label()).style(status_style),
            ];

            if show_progress {
                cells.push(Cell::from(progress));
            }

            if show_speed {
                cells.push(Cell::from(speed));
            }

            if show_remaining {
                cells.push(Cell::from(remaining))
            }

            let row = Row::new(cells);

            if is_selected {
                row.style(theme.selected_style())
            } else {
                row
            }
        });

    let table = Table::new(rows, columns)
        .header(table_header)
        .column_spacing(1)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(theme.border))
                .title(format!(" Downloads ({}) ", state.download_count()))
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
    use super::column_constraints;

    #[test]
    fn wide_terminal_shows_all_columns() {
        assert_eq!(column_constraints(120).len(), 5);
        assert_eq!(column_constraints(110).len(), 5);
    }

    #[test]
    fn medium_terminal_hides_remaining_column() {
        assert_eq!(column_constraints(109).len(), 4);
        assert_eq!(column_constraints(80).len(), 4);
    }

    #[test]
    fn compact_terminal_shows_progress_without_speed() {
        assert_eq!(column_constraints(79).len(), 3);
        assert_eq!(column_constraints(60).len(), 3);
    }

    #[test]
    fn narrow_terminal_keeps_only_name_and_status() {
        assert_eq!(column_constraints(59).len(), 2);
        assert_eq!(column_constraints(40).len(), 2);
    }
}
