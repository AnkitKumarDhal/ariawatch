use std::path::Path;

use crate::{
    domain::download::Download,
    history::HistoryEntry,
    ui::{
        Theme, TorrentPreparation, TorrentPreparationSource, TorrentSelection,
        formatting::{format_bytes, format_duration},
        theme::{ANSI_BRIGHT_BLUE, ANSI_BRIGHT_RED, ANSI_BRIGHT_YELLOW},
    },
};
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Cell, Clear, Paragraph, Row, Table, Wrap},
};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

// layout of the central box that shows the quit options
fn centered_rect(percent_x: u16, percent_y: u16, area: Rect) -> Rect {
    let vertical_padding = (100 - percent_y) / 2;
    let horizontal_padding = (100 - percent_x) / 2;

    let vertical = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage(vertical_padding),
            Constraint::Percentage(percent_y),
            Constraint::Percentage(100 - vertical_padding - percent_y),
        ])
        .split(area);

    let horizontal = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(horizontal_padding),
            Constraint::Percentage(percent_x),
            Constraint::Percentage(100 - horizontal_padding - percent_x),
        ])
        .split(vertical[1]);

    horizontal[1]
}

// auto-height adjustment rectangle
fn centered_rect_with_height(percent_x: u16, height: u16, area: Rect) -> Rect {
    let width = (u32::from(area.width) * u32::from(percent_x) / 100) as u16;
    let height = height.min(area.height);

    Rect::new(
        area.x + area.width.saturating_sub(width) / 2,
        area.y + area.height.saturating_sub(height) / 2,
        width,
        height,
    )
}

// adds ellipsis to the beginning when the URI is too long
fn visible_input(input: &str, max_width: usize) -> String {
    if UnicodeWidthStr::width(input) <= max_width {
        return input.to_owned();
    }

    if max_width == 0 {
        return String::new();
    }

    let target_width = max_width - 1;
    let mut suffix = Vec::new();
    let mut width = 0;

    for character in input.chars().rev() {
        let character_width = UnicodeWidthChar::width(character).unwrap_or(0);

        if width + character_width > target_width {
            break;
        }

        suffix.push(character);
        width += character_width;
    }

    let mut visible = String::from("…");
    visible.extend(suffix.into_iter().rev());
    visible
}

// this just draws the thing above
pub(super) fn draw_exit_dialog(frame: &mut Frame<'_>, selected: usize, theme: &Theme) {
    //responsive layout
    let narrow = frame.area().width < 120;

    // auto height calculation
    let dialog_width = (u32::from(frame.area().width) * 40 / 100) as u16;
    let content_width = usize::from(dialog_width.saturating_sub(2)).max(1);

    let prompt_lines = "What should happen to your downloads?"
        .len()
        .div_ceil(content_width);

    let option_lines = if narrow { 3 } else { 1 };
    let content_lines = 1 + prompt_lines + 1 + option_lines;
    let dialog_height = (content_lines + 3) as u16;

    let area = centered_rect_with_height(40, dialog_height, frame.area());
    frame.render_widget(Clear, area);

    let option_label_width = "[C / Esc] Cancel".len();

    let option = |label: &str, index: usize| {
        let marker = if selected == index { "›" } else { " " };

        let label = if narrow {
            format!("{label:<width$}", width = option_label_width)
        } else {
            label.to_owned()
        };

        let style = if selected == index {
            theme.selected_style()
        } else {
            Style::default()
        };

        Span::styled(format!("{marker} {label}"), style)
    };

    let mut lines = vec![
        Line::from(""),
        Line::from("What should happen to your downloads?"),
        Line::from(""),
    ];

    if narrow {
        lines.extend([
            Line::from(vec![option("[L] Leave", 0)]),
            Line::from(vec![option("[S] Stop aria2", 1)]),
            Line::from(vec![option("[C / Esc] Cancel", 2)]),
        ]);
    } else {
        lines.push(Line::from(vec![
            option("[L] Leave", 0),
            Span::raw("   "),
            option("[S] Stop aria2", 1),
            Span::raw("   "),
            option("[C / Esc] Cancel", 2),
        ]));
    }

    let dialog = Paragraph::new(lines)
        .alignment(Alignment::Center)
        .wrap(Wrap { trim: true })
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(theme.border))
                .title(" Exit AriaWatch ")
                .title_alignment(Alignment::Center)
                .title_style(Style::default().fg(theme.accent)),
        );

    frame.render_widget(dialog, area);
}

// this draws the add download dialog
pub(super) fn draw_add_dialog(frame: &mut Frame<'_>, input: &str, theme: &Theme) {
    let prompt = "URL, magnet URI, local .torrent path, or plain-text link file";

    let dialog_width = (u32::from(frame.area().width) * 65 / 100) as u16;
    let content_width = usize::from(dialog_width.saturating_sub(2)).max(1);

    let prompt_lines = UnicodeWidthStr::width(prompt).div_ceil(content_width);
    let dialog_height = (prompt_lines + 9) as u16;

    let area = centered_rect_with_height(65, dialog_height, frame.area());
    frame.render_widget(Clear, area);

    let dialog_block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme.border))
        .title(" Add Download ")
        .title_alignment(Alignment::Center)
        .title_style(Style::default().fg(theme.accent));

    let dialog_inner = dialog_block.inner(area);
    frame.render_widget(dialog_block, area);

    let sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Length(prompt_lines as u16),
            Constraint::Length(1),
            Constraint::Length(3),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .split(dialog_inner);

    let prompt_widget = Paragraph::new(prompt)
        .alignment(Alignment::Center)
        .wrap(Wrap { trim: true });

    frame.render_widget(prompt_widget, sections[1]);

    let input_columns = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Length(5),
            Constraint::Min(0),
            Constraint::Length(5),
        ])
        .split(sections[3]);

    let input_area = input_columns[1];

    let input_block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme.accent));

    let input_inner = input_block.inner(input_area);
    frame.render_widget(input_block, input_area);

    let input_width = usize::from(input_inner.width).saturating_sub(3);
    let displayed_input = visible_input(input, input_width);

    let input_widget = Paragraph::new(format!("> {displayed_input}_")).alignment(Alignment::Left);
    frame.render_widget(input_widget, input_inner);

    let instructions = Paragraph::new("Enter: add    Esc: cancel")
        .alignment(Alignment::Center)
        .style(Style::default().fg(theme.muted));

    frame.render_widget(instructions, sections[5]);
}

// draws the remove download dialog
pub(super) fn draw_remove_dialog(
    frame: &mut Frame<'_>,
    download_name: Option<&str>,
    delete_files: bool,
    theme: &Theme,
) {
    let area = centered_rect(50, 28, frame.area());
    frame.render_widget(Clear, area);

    let title = if delete_files {
        " Remove Download and Delete Files "
    } else {
        " Remove Download "
    };

    let warning = if delete_files {
        "Downloaded files in the managed directory will be permanently deleted."
    } else {
        "The aria2 entry will be removed, but downloaded files will remain."
    };

    let dialog = Paragraph::new(vec![
        Line::from(format!(
            "Selected: {}",
            download_name.unwrap_or("No download selected")
        )),
        Line::from(""),
        Line::from(Span::styled(
            warning,
            Style::default().fg(theme.ansi[if delete_files {
                ANSI_BRIGHT_RED
            } else {
                ANSI_BRIGHT_YELLOW
            }]),
        )),
        Line::from(""),
        Line::from("Enter / Y: confirm    Esc / N: cancel"),
    ])
    .alignment(Alignment::Center)
    .wrap(Wrap { trim: true })
    .block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(theme.border))
            .title(title)
            .title_alignment(Alignment::Center)
            .title_style(
                Style::default()
                    .fg(theme.accent)
                    .add_modifier(Modifier::BOLD),
            ),
    );

    frame.render_widget(dialog, area);
}

// draws the history dialogbox
pub(super) fn draw_history_dialog(
    frame: &mut Frame<'_>,
    entries: &[HistoryEntry],
    selected_index: usize,
    theme: &Theme,
) {
    let area = centered_rect(86, 76, frame.area());
    frame.render_widget(Clear, area);

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme.border))
        .title(format!(" Download History ({})", entries.len()))
        .title_style(
            Style::default()
                .fg(theme.accent)
                .add_modifier(Modifier::BOLD),
        )
        .title_alignment(Alignment::Center);

    let inner = block.inner(area);
    frame.render_widget(block, area);

    let sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(0), Constraint::Length(1)])
        .split(inner);

    if entries.is_empty() {
        frame.render_widget(
            Paragraph::new("No download history yet.").alignment(Alignment::Center),
            sections[0],
        );
    } else {
        let visible_rows = (sections[0].height.saturating_sub(1).max(1)) as usize;
        let start = selected_index
            .saturating_add(1)
            .saturating_sub(visible_rows);

        let rows = entries
            .iter()
            .enumerate()
            .skip(start)
            .take(visible_rows)
            .map(|(index, entry)| {
                let file_summary = if entry.failed_file_deletions > 0 {
                    format!(
                        "{} deleted / {} failed",
                        entry.deleted_files, entry.failed_file_deletions
                    )
                } else if entry.deleted_files > 0 {
                    format!("{} deleted", entry.deleted_files)
                } else {
                    String::from("-")
                };

                let row = Row::new(vec![
                    Cell::from(entry.id.to_string()),
                    Cell::from(entry.name.as_str()),
                    Cell::from(entry.status.as_str()),
                    Cell::from(entry.last_seen_at.as_str()),
                    Cell::from(file_summary),
                ]);

                if index == selected_index {
                    row.style(theme.selected_style())
                } else {
                    row
                }
            });

        let table = Table::new(
            rows,
            [
                Constraint::Percentage(7),
                Constraint::Percentage(33),
                Constraint::Percentage(15),
                Constraint::Percentage(25),
                Constraint::Percentage(20),
            ],
        )
        .header(
            Row::new(["ID", "Name", "Status", "Last Seen", "File Deletion"]).style(
                Style::default()
                    .fg(theme.accent)
                    .add_modifier(Modifier::BOLD),
            ),
        );

        frame.render_widget(table, sections[0]);
    }

    frame.render_widget(
        Paragraph::new("↑/↓ or j/k: navigate  ·  r: refresh  ·  h/Esc: close")
            .alignment(Alignment::Center)
            .style(Style::default().fg(theme.muted)),
        sections[1],
    );
}

// draws the torrent file-selection dialog
pub(super) fn draw_torrent_selection_dialog(
    frame: &mut Frame<'_>,
    selection: &TorrentSelection,
    theme: &Theme,
) {
    let area = centered_rect(88, 80, frame.area());
    frame.render_widget(Clear, area);

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme.border))
        .title(format!(
            " Select Torrent Files ({}/{})",
            selection.selected_count(),
            selection.files().len()
        ))
        .title_style(
            Style::default()
                .fg(theme.accent)
                .add_modifier(Modifier::BOLD),
        )
        .title_alignment(Alignment::Center);

    let inner = block.inner(area);
    frame.render_widget(block, area);

    let sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Min(0),
            Constraint::Length(2),
        ])
        .split(inner);

    let summary = Paragraph::new(format!("Torrent GID: {}", selection.gid()))
        .style(Style::default().fg(theme.ansi[ANSI_BRIGHT_BLUE]));
    frame.render_widget(summary, sections[0]);

    let visible_rows = sections[1].height.saturating_sub(1).max(1) as usize;
    let first_visible_index = selection
        .cursor()
        .saturating_add(1)
        .saturating_sub(visible_rows);

    let rows = selection
        .files()
        .iter()
        .enumerate()
        .skip(first_visible_index)
        .take(visible_rows)
        .map(|(index, file)| {
            let checkbox = if file.selected { "[x]" } else { "[ ]" };

            let row = Row::new(vec![
                Cell::from(format!("{checkbox} {}", file.path)),
                Cell::from(format_bytes(file.length)),
                Cell::from(format_bytes(file.completed_length)),
            ]);

            if index == selection.cursor() {
                row.style(theme.selected_style())
            } else {
                row
            }
        });

    let table = Table::new(
        rows,
        [
            Constraint::Percentage(66),
            Constraint::Percentage(17),
            Constraint::Percentage(17),
        ],
    )
    .header(
        Row::new(["    File", "Size", "Completed"]).style(
            Style::default()
                .fg(theme.accent)
                .add_modifier(Modifier::BOLD),
        ),
    )
    .column_spacing(1);

    frame.render_widget(table, sections[1]);

    let footer = match selection.action() {
        Some(super::TorrentSelectionAction::Applying) => {
            "Applying file selection and starting download..."
        }
        Some(super::TorrentSelectionAction::Cancelling) => "Cancelling torrent...",
        None => {
            "↑/↓ or j/k: move  ·  Space: toggle  ·  a: select all  ·  n: deselect all  ·  Enter: start  ·  Esc: cancel"
        }
    };

    frame.render_widget(
        Paragraph::new(footer)
            .alignment(Alignment::Center)
            .style(Style::default().fg(theme.muted)),
        sections[2],
    );
}

// displays the progress of asyn torrent prep operation
pub(super) fn draw_torrent_prep_dialog(
    frame: &mut Frame<'_>,
    preparation: &TorrentPreparation,
    theme: &Theme,
) {
    let area = centered_rect(62, 36, frame.area());
    frame.render_widget(Clear, area);

    let spinner_frames = ["|", "/", "-", "\\"];
    let elapsed = preparation.elapsed();
    let spinner_index = ((elapsed.as_millis() / 150) % 4) as usize;
    let spinner = spinner_frames[spinner_index];

    let (title, description) = match preparation.source() {
        TorrentPreparationSource::Magnet => (
            " Preparing Magnet Torrent ",
            "Waiting for torrent metadata from the swarm...",
        ),
        TorrentPreparationSource::LocalFile => {
            (" Preparing Torrent File ", "Reading torrent metadata...")
        }
    };

    let mut lines = vec![
        Line::from(""),
        Line::from(Span::styled(
            format!("{spinner} {description}"),
            Style::default()
                .fg(theme.accent)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(format!(
            "Elapsed: {}",
            format_duration(Some(elapsed.as_secs()))
        )),
    ];

    if let Some(gid) = preparation.metadata_gid() {
        lines.push(Line::from(format!("Metadata GID: {gid}")));
    }

    lines.push(Line::from(""));
    lines.push(Line::from("AriaWatch remains responsive while this runs."));

    let dialog = Paragraph::new(lines).alignment(Alignment::Center).block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(theme.border))
            .title(title)
            .title_style(
                Style::default()
                    .fg(theme.accent)
                    .add_modifier(Modifier::BOLD),
            )
            .title_alignment(Alignment::Center),
    );

    frame.render_widget(dialog, area);
}

// now this one is an interesting one though,,, like you see, a torrent has multiple files, but
// showing them all directly inside the downloads list is tedious and would make it confusing when
// there are other entries in the list too,,, so the torrent shows up as just one entry with a
// little arrow to its left, and pressing [f] on it would open a dialog that shows all the files.
pub(super) fn draw_download_files_dialog(
    frame: &mut Frame<'_>,
    download: &Download,
    selected_index: usize,
    theme: &Theme,
) {
    let area = centered_rect(88, 80, frame.area());
    frame.render_widget(Clear, area);

    let title = format!(
        " Download Files: {} ({}) ",
        download.name,
        download.files.len()
    );

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme.border))
        .title(title)
        .title_style(
            Style::default()
                .fg(theme.accent)
                .add_modifier(Modifier::BOLD),
        )
        .title_alignment(Alignment::Center);

    let inner = block.inner(area);
    frame.render_widget(block, area);

    let sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(0), Constraint::Length(1)])
        .split(inner);

    if download.files.is_empty() {
        frame.render_widget(
            Paragraph::new("No file entries were reported by aria2")
                .style(Style::default().fg(theme.muted)),
            sections[0],
        );
        frame.render_widget(
            Paragraph::new("f / Esc: clone")
                .alignment(Alignment::Center)
                .style(Style::default().fg(theme.muted)),
            sections[1],
        );
        return;
    }

    let selected_index = selected_index.min(download.files.len() - 1);
    let visible_rows = sections[0].height.saturating_sub(1).max(1) as usize;
    let first_visible_index = selected_index
        .saturating_add(1)
        .saturating_sub(visible_rows);

    let rows = download
        .files
        .iter()
        .enumerate()
        .skip(first_visible_index)
        .take(visible_rows)
        .map(|(index, file)| {
            let path = Path::new(&file.path);
            let displayed_path = download
                .directory
                .as_deref()
                .and_then(|directory| path.strip_prefix(directory).ok())
                .unwrap_or(path);

            let row = Row::new(vec![
                Cell::from(displayed_path.display().to_string()),
                Cell::from(format_bytes(file.size)),
                Cell::from(format_bytes(file.downloaded)),
            ]);

            if index == selected_index {
                row.style(theme.selected_style())
            } else {
                row
            }
        });

    let table = Table::new(
        rows,
        [
            Constraint::Percentage(66),
            Constraint::Percentage(17),
            Constraint::Percentage(17),
        ],
    )
    .header(
        Row::new(["    File", "Size", "Downloaded"]).style(
            Style::default()
                .fg(theme.accent)
                .add_modifier(Modifier::BOLD),
        ),
    )
    .column_spacing(1);

    frame.render_widget(table, sections[0]);

    frame.render_widget(
        Paragraph::new("↑/↓ or j/k: navigate  ·  f/Esc: close")
            .alignment(Alignment::Center)
            .style(Style::default().fg(theme.muted)),
        sections[1],
    );
}

#[cfg(test)]
mod tests {
    use super::visible_input;
    use unicode_width::UnicodeWidthStr;

    #[test]
    fn keeps_input_that_fits() {
        assert_eq!(visible_input("ariawatch", 9), "ariawatch");
    }

    #[test]
    fn keeps_the_end_of_long_input_visible() {
        assert_eq!(visible_input("abcdefgh", 4), "…fgh");
    }

    #[test]
    fn respects_unicode_display_width() {
        let result = visible_input("ab界de", 4);

        assert!(UnicodeWidthStr::width(result.as_str()) <= 4);
        assert_eq!(result, "…de");
    }

    #[test]
    fn handles_zero_width() {
        assert_eq!(visible_input("ariawatch", 0), "");
    }
}
