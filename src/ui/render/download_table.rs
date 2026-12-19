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

pub(super) fn draw(frame: &mut Frame<'_>, area: Rect, state: &AppState, theme: &Theme) {
    let table_header = Row::new(["  Name", "Status", "Progress", "Speed", "Remaining"]).style(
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

            let row = Row::new(vec![
                Cell::from(name),
                Cell::from(download.status.label()).style(status_style),
                Cell::from(progress),
                Cell::from(speed),
                Cell::from(remaining),
            ]);

            if is_selected {
                row.style(theme.selected_style())
            } else {
                row
            }
        });

    let table = Table::new(
        rows,
        [
            Constraint::Percentage(40),
            Constraint::Percentage(16),
            Constraint::Percentage(12),
            Constraint::Percentage(16),
            Constraint::Percentage(16),
        ],
    )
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
