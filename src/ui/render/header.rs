use crate::{
    app_state::AppState,
    domain::download::Download,
    ui::{Theme, formatting::format_bytes},
};
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph},
};

fn aggregate_network_speeds(downloads: &[Download]) -> (u64, u64) {
    downloads
        .iter()
        .filter(|download| download.status.is_active())
        .fold(
            (0_u64, 0_u64),
            |(download_total, upload_total), download| {
                let upload_speed = download
                    .torrent
                    .as_ref()
                    .and_then(|torrent| torrent.upload_speed)
                    .unwrap_or_default();

                (
                    download_total.saturating_add(download.speed),
                    upload_total.saturating_add(upload_speed),
                )
            },
        )
}

pub(super) fn draw(frame: &mut Frame<'_>, area: Rect, state: &AppState, theme: &Theme) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme.border));

    let inner = block.inner(area);
    frame.render_widget(block, area);

    let (download_speed, upload_speed) = aggregate_network_speeds(state.downloads());

    let download_label = format!("{}/s", format_bytes(download_speed));
    let upload_label = format!("{}/s", format_bytes(upload_speed));

    let download_indicator = theme.symbols.download_arrow;
    let upload_indicator = theme.symbols.upload_arrow;

    let sections = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(33),
            Constraint::Percentage(34),
            Constraint::Percentage(33),
        ])
        .split(inner);

    // Left: application identity.
    let title = if sections[0].width >= 38 {
        Paragraph::new(Line::from(vec![
            Span::styled(
                " AriaWatch ",
                Style::default()
                    .fg(theme.accent)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled("- aria2 download monitor", Style::default().fg(theme.muted)),
        ]))
    } else {
        Paragraph::new(Span::styled(
            " AriaWatch ",
            Style::default()
                .fg(theme.accent)
                .add_modifier(Modifier::BOLD),
        ))
    };

    // Center: aggregate network speeds.
    let speeds = Paragraph::new(Line::from(vec![
        Span::styled(
            format!("{download_indicator} DL "),
            Style::default()
                .fg(theme.success)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(&download_label, Style::default().fg(theme.muted)),
        Span::raw(" | "),
        Span::styled(
            format!("{upload_indicator} UL "),
            Style::default()
                .fg(theme.accent)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(&upload_label, Style::default().fg(theme.muted)),
    ]))
    .alignment(Alignment::Center);

    // Right: active download count.
    let active = Paragraph::new(Span::styled(
        format!("{} active ", state.active_download_count()),
        Style::default()
            .fg(theme.success)
            .add_modifier(Modifier::BOLD),
    ))
    .alignment(Alignment::Right);

    frame.render_widget(title, sections[0]);
    frame.render_widget(speeds, sections[1]);
    frame.render_widget(active, sections[2]);
}

#[cfg(test)]
mod tests {
    use super::aggregate_network_speeds;
    use crate::domain::{
        download::{Download, TorrentStats},
        status::Status,
    };

    fn make_download(gid: &str, status: Status, speed: u64, upload_speed: Option<u64>) -> Download {
        Download {
            gid: gid.to_owned(),
            name: format!("{gid}.zip"),
            size: 1024,
            downloaded: 0,
            speed,
            status,
            files: Vec::new(),
            torrent: upload_speed.map(|upload_speed| TorrentStats {
                seeders: None,
                peers: None,
                upload_speed: Some(upload_speed),
                uploaded: None,
            }),
            directory: None,
            source_url: None,
            error_message: None,
        }
    }

    #[test]
    fn aggregates_download_and_upload_speeds_from_active_downloads() {
        let downloads = vec![
            // Ordinary download.
            make_download("plain", Status::Active, 1024, None),
            // A downloading torrent contributes to both directions.
            make_download("torrent", Status::Active, 2048, Some(128)),
            // A seeding torrent contributes upload speed.
            make_download("seeding", Status::Seeding, 0, Some(512)),
            // Inactive downloads must not contribute stale speeds.
            make_download("paused", Status::Paused, 4096, Some(1024)),
        ];

        assert_eq!(aggregate_network_speeds(&downloads), (3072, 640));
    }

    #[test]
    fn empty_queue_has_zero_network_speeds() {
        assert_eq!(aggregate_network_speeds(&[]), (0, 0));
    }

    #[test]
    fn aggregate_speeds_saturate_instead_of_overflowing() {
        let downloads = vec![
            make_download("first", Status::Active, u64::MAX, Some(u64::MAX)),
            make_download("second", Status::Active, 1, Some(1)),
        ];

        assert_eq!(aggregate_network_speeds(&downloads), (u64::MAX, u64::MAX));
    }
}
