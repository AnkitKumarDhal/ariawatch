use std::path::Path;

use crate::{
    domain::download::Download,
    history::HistoryEntry,
    ui::{
        AddDownloadForm, DirectoryPicker, LinkCheckResult, PickerMode, SourcePreview,
        SourcePreviewState, Theme, TorrentPreparation, TorrentPreparationSource, TorrentSelection,
        formatting::{format_bytes, format_duration},
        theme::{ANSI_BRIGHT_BLUE, ANSI_BRIGHT_RED, ANSI_BRIGHT_YELLOW},
    },
};
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Flex, Layout, Offset, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{
        Block, Borders, Cell, CellEffect, Clear, List, ListItem, ListState, Padding, Paragraph,
        Row, Shadow, Table, TableState, Wrap, dimmed,
    },
};
use ratatui_textarea::TextArea;

// layout of the central box that shows the quit options
fn centered_rect(horizontal: Constraint, vertical: Constraint, area: Rect) -> Rect {
    let vertical_area = Layout::default()
        .direction(Direction::Vertical)
        .constraints([vertical])
        .flex(Flex::Center)
        .split(area)[0];

    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([horizontal])
        .flex(Flex::Center)
        .split(vertical_area)[0]
}

fn dialog_block(theme: &Theme) -> Block<'static> {
    Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme.border))
        .shadow(
            Shadow::medium_shade()
                .style(Style::default().fg(theme.border))
                .offset(Offset::new(2, 1)),
        )
}

pub(super) fn dim_background(frame: &mut Frame<'_>) {
    dimmed().apply(frame.area(), Rect::default(), frame.buffer_mut());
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

    let area = centered_rect(
        Constraint::Percentage(40),
        Constraint::Length(dialog_height),
        frame.area(),
    );
    frame.render_widget(Clear, area);

    let option_label_width = "[C / Esc] Cancel".len();

    let option = |label: &str, index: usize| {
        let marker = if selected == index {
            theme.symbols.list_cursor
        } else {
            " "
        };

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
            dialog_block(theme)
                .title(" Exit AriaWatch ")
                .title_alignment(Alignment::Center)
                .title_style(Style::default().fg(theme.accent)),
        );

    frame.render_widget(dialog, area);
}

// this draws the add download dialog
fn draw_add_field(
    frame: &mut Frame<'_>,
    area: Rect,
    label: &str,
    input: &TextArea<'_>,
    focused: bool,
    theme: &Theme,
) {
    let border_color = if focused { theme.accent } else { theme.border };

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(border_color))
        .title(format!(" {label} "));

    let inner = block.inner(area);

    frame.render_widget(block, area);
    frame.render_widget(input, inner);
}

pub(super) fn draw_add_dialog(
    frame: &mut Frame<'_>,
    form: &AddDownloadForm,
    preview: &SourcePreview,
    theme: &Theme,
) {
    // A fixed maximum width prevents the form from becoming enormous on ultrawide terminals.
    let area = centered_rect(
        Constraint::Length(112),
        Constraint::Length(21),
        frame.area(),
    );
    frame.render_widget(Clear, area);

    let block = dialog_block(theme)
        .title(" Add Download ")
        .title_alignment(Alignment::Center)
        .title_style(Style::default().fg(theme.accent));

    let inner = block.inner(area);
    frame.render_widget(block, area);

    let sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Length(3),
            Constraint::Length(1),
            Constraint::Min(11),
            Constraint::Length(2),
            Constraint::Length(1),
        ])
        .split(inner);

    frame.render_widget(
        Paragraph::new("URL, magnet URI, .torrent path, or link-file path")
            .style(Style::default().fg(theme.muted)),
        sections[0],
    );

    // Full-width source field.
    draw_add_field(
        frame,
        sections[1],
        &format!("Source {} Ctrl+B: browse", theme.symbols.separator),
        form.source_input(),
        form.focused_field() == 0,
        theme,
    );

    // Lower section: 70% configuration, 30% source preview.
    let columns = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(60),
            Constraint::Length(1),
            Constraint::Min(0),
        ])
        .split(sections[3]);

    // Left side: destination above, two compact settings below.
    let configuration = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Length(1),
            Constraint::Length(3),
            Constraint::Length(1),
            Constraint::Length(3),
        ])
        .split(columns[0]);

    draw_add_field(
        frame,
        configuration[0],
        &format!("Destination {} Ctrl+B: browse", theme.symbols.separator),
        form.destination_input(),
        form.focused_field() == 1,
        theme,
    );

    let option_fields = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(50),
            Constraint::Length(1),
            Constraint::Min(0),
        ])
        .split(configuration[2]);

    draw_add_field(
        frame,
        option_fields[0],
        "Max download speed",
        form.speed_input(),
        form.focused_field() == 2,
        theme,
    );

    draw_add_field(
        frame,
        option_fields[2],
        "Connections/server",
        form.connection_input(),
        form.focused_field() == 3,
        theme,
    );

    let final_fields = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(30),
            Constraint::Length(1),
            Constraint::Min(0),
        ])
        .split(configuration[4]);

    draw_add_field(
        frame,
        final_fields[0],
        "Split (-s)",
        form.split_input(),
        form.focused_field() == 4,
        theme,
    );

    draw_add_field(
        frame,
        final_fields[2],
        &format!("Custom filename {} optional", theme.symbols.separator),
        form.filename_input(),
        form.focused_field() == 5,
        theme,
    );

    draw_source_preview(frame, columns[2], preview, theme);

    let save_location = form.save_location(preview);

    frame.render_widget(
        Paragraph::new(vec![Line::from(vec![
            Span::styled(
                "The file(s) will be saved in: ",
                Style::default().fg(theme.muted),
            ),
            Span::styled(save_location, Style::default().fg(theme.accent)),
        ])])
        .wrap(Wrap { trim: true }),
        sections[4],
    );

    frame.render_widget(
        Paragraph::new("Tab / Shift+Tab: navigate    Enter: add    Esc: cancel")
            .alignment(Alignment::Center)
            .style(Style::default().fg(theme.muted)),
        sections[5],
    );
}

fn draw_source_preview(frame: &mut Frame<'_>, area: Rect, preview: &SourcePreview, theme: &Theme) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme.border))
        .title(" Link Preview ")
        .title_alignment(Alignment::Center);

    let inner = block.inner(area);
    frame.render_widget(block, area);

    let mut lines = Vec::new();

    match &preview.state {
        SourcePreviewState::Empty => {
            lines.extend([
                Line::from(""),
                Line::from("Enter a source"),
                Line::from("to inspect it."),
                Line::from(""),
                Line::from("Direct links and"),
                Line::from("link files are"),
                Line::from("checked here."),
            ]);
        }

        SourcePreviewState::Checking => {
            lines.extend([
                Line::from(""),
                Line::from(Span::styled(
                    "Inspecting source...",
                    Style::default().fg(theme.accent),
                )),
                Line::from(""),
                Line::from("Following redirects"),
                Line::from("and checking the"),
                Line::from("response."),
            ]);
        }

        SourcePreviewState::Magnet => {
            lines.extend([
                Line::from(Span::styled(
                    "Magnet link",
                    Style::default().fg(theme.accent),
                )),
                Line::from(""),
                Line::from("Metadata and the"),
                Line::from("file list are"),
                Line::from("retrieved by aria2"),
                Line::from("after adding."),
            ]);
        }

        SourcePreviewState::TorrentFile { filename, size } => {
            lines.extend([
                Line::from(Span::styled(
                    "Torrent file",
                    Style::default().fg(theme.accent),
                )),
                Line::from(""),
                Line::from(format!("Name: {filename}")),
                Line::from(format!("Size: {}", format_bytes(*size))),
                Line::from(""),
                Line::from("aria2 will read its"),
                Line::from("metadata after"),
                Line::from("adding it."),
            ]);
        }

        SourcePreviewState::Direct(result) => {
            append_link_result_lines(&mut lines, result, theme);
        }

        SourcePreviewState::LinkFile { entries } => {
            let usable = entries
                .iter()
                .filter(|entry| entry.result.is_usable())
                .count();

            lines.push(Line::from(Span::styled(
                format!("{} links found", entries.len()),
                Style::default().fg(theme.accent),
            )));
            lines.push(Line::from(format!("{usable} appear usable")));

            for entry in entries.iter().take(7) {
                let (symbol, style) = match &entry.result {
                    LinkCheckResult::DirectFile(_) => {
                        (theme.symbols.success, Style::default().fg(theme.accent))
                    }
                    LinkCheckResult::Unverified(_) => {
                        ("?", Style::default().fg(theme.ansi[ANSI_BRIGHT_YELLOW]))
                    }
                    LinkCheckResult::WebPage { .. } | LinkCheckResult::Unavailable(_) => (
                        theme.symbols.failure,
                        Style::default().fg(theme.ansi[ANSI_BRIGHT_RED]),
                    ),
                };

                let label = entry
                    .url
                    .rsplit('/')
                    .next()
                    .filter(|part| !part.is_empty())
                    .unwrap_or(&entry.url);

                lines.push(Line::from(vec![
                    Span::styled(format!("{symbol} "), style),
                    Span::raw(label.to_owned()),
                ]));
            }

            if entries.len() > 7 {
                lines.push(Line::from(format!(
                    "{} and {} more",
                    theme.symbols.ellipsis,
                    entries.len() - 7
                )));
            }
        }

        SourcePreviewState::Invalid(message) => {
            lines.extend([
                Line::from(Span::styled(
                    "Source problem",
                    Style::default().fg(theme.ansi[ANSI_BRIGHT_RED]),
                )),
                Line::from(""),
                Line::from(message.as_str()),
            ]);
        }
    }

    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }), inner);
}

fn append_link_result_lines<'a>(
    lines: &mut Vec<Line<'a>>,
    result: &LinkCheckResult,
    theme: &Theme,
) {
    match result {
        LinkCheckResult::DirectFile(info) => {
            lines.push(Line::from(Span::styled(
                "Direct file detected",
                Style::default().fg(theme.accent),
            )));
            lines.push(Line::from(format!("HTTP status: {}", info.status)));
            lines.push(Line::from(format!("Name: {}", info.filename)));
            lines.push(Line::from(format!("Type: {}", info.content_type)));

            if let Some(size) = info.size {
                lines.push(Line::from(format!("Size: {}", format_bytes(size))));
            } else {
                lines.push(Line::from("Size: unknown"));
            }

            lines.push(Line::from(""));
            lines.push(Line::from("Resolved URL:"));
            lines.push(Line::from(info.final_url.clone()));
        }

        LinkCheckResult::WebPage {
            status,
            final_url,
            content_type,
        } => {
            lines.push(Line::from(Span::styled(
                "Web page detected",
                Style::default().fg(theme.ansi[ANSI_BRIGHT_RED]),
            )));
            lines.push(Line::from(""));
            lines.push(Line::from(format!("HTTP status: {status}")));
            lines.push(Line::from(format!("Type: {content_type}")));
            lines.push(Line::from(""));
            lines.push(Line::from("This looks like a web page,"));
            lines.push(Line::from("not a direct file URL."));
            lines.push(Line::from(final_url.clone()));
        }

        LinkCheckResult::Unavailable(message) => {
            lines.push(Line::from(Span::styled(
                "Link unavailable",
                Style::default().fg(theme.ansi[ANSI_BRIGHT_RED]),
            )));
            lines.push(Line::from(""));
            lines.push(Line::from(message.clone()));
        }

        LinkCheckResult::Unverified(message) => {
            lines.push(Line::from(Span::styled(
                "Not verified",
                Style::default().fg(theme.ansi[ANSI_BRIGHT_YELLOW]),
            )));
            lines.push(Line::from(""));
            lines.push(Line::from(message.clone()));
        }
    }
}

const DIRECTORY_PICKER_SCROLL_PADDING: usize = 3;

fn directory_picker_list(
    items: Vec<ListItem<'static>>,
    selected_style: Style,
    selected_symbol: &str,
) -> List<'static> {
    List::new(items)
        .scroll_padding(DIRECTORY_PICKER_SCROLL_PADDING)
        .highlight_style(selected_style)
        .highlight_symbol(format!("{selected_symbol} "))
}

pub(super) fn draw_directory_picker_dialog(
    frame: &mut Frame<'_>,
    picker: &mut DirectoryPicker,
    theme: &Theme,
) {
    let area = centered_rect(
        Constraint::Percentage(72),
        Constraint::Percentage(75),
        frame.area(),
    );
    frame.render_widget(Clear, area);

    let title = match picker.mode() {
        PickerMode::Source => " Choose Source File ",
        PickerMode::Destination => " Choose Destination Directory ",
    };

    let block = dialog_block(theme)
        .title(title)
        .title_alignment(Alignment::Center)
        .title_style(
            Style::default()
                .fg(theme.accent)
                .add_modifier(Modifier::BOLD),
        );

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

    let location = picker
        .current_directory()
        .map(|path| format!("Current: {}", path.display()))
        .unwrap_or_else(|| String::from("Available drives"));

    frame.render_widget(
        Paragraph::new(location).style(Style::default().fg(theme.muted)),
        sections[0],
    );

    let items = picker
        .entries()
        .iter()
        .map(|entry| {
            let name = entry.display_name(picker.is_drive_list());
            let label = format!(
                "{}{}{}",
                entry.icon(&theme.symbols),
                theme.symbols.icon_gap,
                name
            );
            ListItem::new(label)
        })
        .collect::<Vec<_>>();

    if items.is_empty() {
        let message = match picker.mode() {
            PickerMode::Source => "No supported source files or subdirectories",
            PickerMode::Destination => "No subdirectories",
        };

        frame.render_widget(
            Paragraph::new(message)
                .alignment(Alignment::Center)
                .style(Style::default().fg(theme.muted)),
            sections[1],
        );
    } else {
        let mut list_state = ListState::default().with_offset(picker.scroll_offset());
        list_state.select(Some(picker.selected_index()));

        let list = directory_picker_list(items, theme.selected_style(), theme.symbols.list_cursor);
        frame.render_stateful_widget(list, sections[1], &mut list_state);
        picker.set_scroll_offset(list_state.offset());
    }

    let hidden_status = if picker.showing_hidden() {
        "shown"
    } else {
        "hidden"
    };

    let instructions = match picker.mode() {
        PickerMode::Source => {
            format!(
                "{}: select    Enter: open/choose    l: enter    h/Backspace: parent    Esc: cancel",
                theme.symbols.up_down
            )
        }
        PickerMode::Destination => {
            format!(
                "{}: select    Enter/l: open    Tab: choose    h/Backspace: parent    Esc: cancel",
                theme.symbols.up_down
            )
        }
    };

    let footer = format!("{instructions}\n.: toggle hidden ({hidden_status})  Ctrl+D/U: half-page");

    frame.render_widget(
        Paragraph::new(footer)
            .alignment(Alignment::Center)
            .style(Style::default().fg(theme.muted)),
        sections[2],
    );
}

// draws the search dialog
pub(super) fn draw_search_dialog(frame: &mut Frame<'_>, input: &TextArea<'_>, theme: &Theme) {
    let area = centered_rect(
        Constraint::Percentage(60),
        Constraint::Percentage(32),
        frame.area(),
    );
    frame.render_widget(Clear, area);

    let block = dialog_block(theme)
        .title(" Search Downloads ")
        .title_alignment(Alignment::Center)
        .title_style(
            Style::default()
                .fg(theme.accent)
                .add_modifier(Modifier::BOLD),
        );

    let inner = block.inner(area);
    frame.render_widget(block, area);

    let sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Length(3),
            Constraint::Length(1),
        ])
        .split(inner);

    frame.render_widget(Paragraph::new("Match download name or GID"), sections[0]);

    let input_block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme.accent));

    let input_inner = input_block.inner(sections[1]);
    frame.render_widget(input_block, sections[1]);
    frame.render_widget(input, input_inner);

    frame.render_widget(Paragraph::new("Enter: apply    Esc: cancel"), sections[2]);
}

// draws the remove download dialog
pub(super) fn draw_remove_dialog(
    frame: &mut Frame<'_>,
    download_count: usize,
    download_names: &[String],
    delete_files: bool,
    theme: &Theme,
) {
    let area = centered_rect(
        Constraint::Percentage(50),
        Constraint::Percentage(if download_count > 1 { 44 } else { 28 }),
        frame.area(),
    );
    frame.render_widget(Clear, area);

    let title = match (download_count > 1, delete_files) {
        (true, true) => " Remove Downloads and Delete Files ",
        (true, false) => " Remove Downloads ",
        (false, true) => " Remove Download and Delete File ",
        (false, false) => " Remove Download ",
    };

    let warning = if delete_files {
        "Downloaded files in the managed directory will be permanently deleted."
    } else {
        "The aria2 entries will be removed, but downloaded files will remain."
    };

    let mut lines = Vec::new();

    if download_count == 1 {
        lines.push(Line::from(format!(
            "Selected: {}",
            download_names
                .first()
                .map(String::as_str)
                .unwrap_or("No download selected")
        )));
    } else {
        lines.push(Line::from(format!("Selected: {download_count} downloads")));

        for name in download_names {
            lines.push(Line::from(format!("{} {name}", theme.symbols.bullet)));
        }

        if download_count > download_names.len() {
            lines.push(Line::from(format!(
                "{} and {} more",
                theme.symbols.ellipsis,
                download_count - download_names.len()
            )));
        }
    }

    lines.extend([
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
    ]);

    let dialog = Paragraph::new(lines)
        .alignment(Alignment::Center)
        .wrap(Wrap { trim: true })
        .block(
            dialog_block(theme)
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

pub(super) fn history_visible_rows(area: Rect) -> usize {
    let dialog_area = centered_rect(Constraint::Percentage(86), Constraint::Percentage(76), area);
    let inner = Block::default().borders(Borders::ALL).inner(dialog_area);
    let sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(0), Constraint::Length(1)])
        .split(inner);

    usize::from(sections[0].height.saturating_sub(1).max(1))
}

pub(super) fn directory_picker_visible_rows(frame_area: Rect) -> usize {
    let area = centered_rect(
        Constraint::Percentage(72),
        Constraint::Percentage(75),
        frame_area,
    );

    let inner = Block::default().borders(Borders::ALL).inner(area);

    let sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Min(0),
            Constraint::Length(2),
        ])
        .split(inner);

    usize::from(sections[1].height).max(1)
}

pub(super) fn torrent_selection_visible_rows(frame_area: Rect) -> usize {
    let area = centered_rect(
        Constraint::Percentage(88),
        Constraint::Percentage(80),
        frame_area,
    );

    let inner = Block::default().borders(Borders::ALL).inner(area);

    let sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Min(0),
            Constraint::Length(2),
        ])
        .split(inner);

    usize::from(sections[1].height.saturating_sub(1).max(1))
}

pub(super) fn download_files_visible_rows(frame_area: Rect) -> usize {
    let area = centered_rect(
        Constraint::Percentage(88),
        Constraint::Percentage(80),
        frame_area,
    );

    let inner = Block::default().borders(Borders::ALL).inner(area);

    let sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(0), Constraint::Length(1)])
        .split(inner);

    usize::from(sections[0].height.saturating_sub(1).max(1))
}

// draws the history dialogbox
pub(super) fn draw_history_dialog(
    frame: &mut Frame<'_>,
    entries: &[HistoryEntry],
    table_state: &mut TableState,
    theme: &Theme,
) {
    let area = centered_rect(
        Constraint::Percentage(86),
        Constraint::Percentage(76),
        frame.area(),
    );
    frame.render_widget(Clear, area);

    let block = dialog_block(theme)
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
        let rows = entries.iter().map(|entry| {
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

            Row::new(vec![
                Cell::from(entry.id.to_string()),
                Cell::from(entry.name.as_str()),
                Cell::from(entry.status.as_str()),
                Cell::from(entry.last_seen_at.as_str()),
                Cell::from(file_summary),
            ])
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
        )
        .row_highlight_style(theme.selected_style())
        .highlight_symbol("");

        frame.render_stateful_widget(table, sections[0], table_state);
    }

    let footer = format!(
        "{} or j/k: navigate  {}  Ctrl+D/U: half-page  {}  r: refresh  {}  h/Esc: close",
        theme.symbols.up_down,
        theme.symbols.separator,
        theme.symbols.separator,
        theme.symbols.separator
    );

    frame.render_widget(
        Paragraph::new(footer)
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
    let area = centered_rect(
        Constraint::Percentage(88),
        Constraint::Percentage(80),
        frame.area(),
    );
    frame.render_widget(Clear, area);

    let block = dialog_block(theme)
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
            String::from("Applying file selection and starting download...")
        }
        Some(super::TorrentSelectionAction::Cancelling) => String::from("Cancelling torrent..."),
        None => {
            format!(
                "{} or j/k: move  {}  Space: toggle  {}  a: select all  {}  n: deselect all  {}  Enter: start  {}  Esc: cancel\nCtrl+D/U: half-page",
                theme.symbols.up_down,
                theme.symbols.separator,
                theme.symbols.separator,
                theme.symbols.separator,
                theme.symbols.separator,
                theme.symbols.separator,
            )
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
    let area = centered_rect(
        Constraint::Percentage(62),
        Constraint::Percentage(36),
        frame.area(),
    );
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

    if preparation.can_cancel() {
        lines.push(Line::from("Esc: cancel metadata retrieval"));
    } else {
        lines.push(Line::from("Reading local torrent metadata..."));
    }

    lines.push(Line::from("AriaWatch remains responsive while this runs."));

    let dialog = Paragraph::new(lines).alignment(Alignment::Center).block(
        dialog_block(theme)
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
    let area = centered_rect(
        Constraint::Percentage(88),
        Constraint::Percentage(80),
        frame.area(),
    );
    frame.render_widget(Clear, area);

    let title = format!(
        " Download Files: {} ({}) ",
        download.name,
        download.files.len()
    );

    let block = dialog_block(theme)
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

    let footer = format!(
        "{} or j/k: navigate  {}  Ctrl+D/U: half-page  {}  f/Esc: close",
        theme.symbols.up_down, theme.symbols.separator, theme.symbols.separator
    );

    frame.render_widget(
        Paragraph::new(footer)
            .alignment(Alignment::Center)
            .style(Style::default().fg(theme.muted)),
        sections[1],
    );
}

fn help_shortcut_table(entries: &[(&str, &str)], theme: &Theme) -> Table<'static> {
    let rows = entries
        .iter()
        .map(|(key, description)| {
            Row::new(vec![
                Cell::from((*key).to_owned()).style(
                    Style::default()
                        .fg(theme.success)
                        .add_modifier(Modifier::BOLD),
                ),
                Cell::from((*description).to_owned()).style(Style::default().fg(theme.muted)),
            ])
        })
        .collect::<Vec<_>>();

    Table::new(rows, [Constraint::Length(14), Constraint::Min(0)]).column_spacing(1)
}

fn draw_help_section(
    frame: &mut Frame<'_>,
    area: Rect,
    heading: &str,
    entries: &[(&str, &str)],
    theme: &Theme,
) {
    let sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Min(0)])
        .split(area);

    let heading_style = Style::default()
        .fg(theme.accent)
        .add_modifier(Modifier::BOLD);

    frame.render_widget(Paragraph::new(heading).style(heading_style), sections[0]);

    frame.render_widget(help_shortcut_table(entries, theme), sections[1]);
}

pub(super) fn draw_help_dialog(frame: &mut Frame<'_>, managed_mode: bool, theme: &Theme) {
    let mut queue_shortcuts = vec![
        ("↑/↓  j/k", "Move selection"),
        ("Space", "Mark / unmark"),
        ("u", "Clear marks"),
        ("Enter", "Expand / collapse batch or torrent"),
        ("/", "Search downloads"),
        ("s / S", "Cycle sort mode"),
        ("p / r", "Pause / resume"),
        ("P / R", "Pause / resume all"),
        ("x", "Remove selected"),
    ];

    if managed_mode {
        queue_shortcuts.push(("X", "Remove + delete files"));
    }

    queue_shortcuts.extend([("g", "Ungroup batch"), ("PgUp/Dn", "Page navigation")]);

    let application_shortcuts = [
        ("?", "Close help"),
        ("Tab/Shift+Tab", "Switch panes"),
        ("a", "Add download"),
        ("h", "Download history"),
        ("f", "Open selected files"),
        ("L", "Open session log"),
        ("q", "Exit / close dialog"),
    ];

    let filter_shortcuts = [
        ("↑/↓  j/k", "Move filters"),
        ("[ / ]", "Previous / next filter"),
    ];

    let inspector_shortcuts = [
        ("← / →", "Switch tabs"),
        ("j / k", "Select file / scroll log"),
        ("PgUp/Dn", "Page through log"),
        ("Home / End", "Oldest / newest log"),
    ];

    // Calculate each row's required height from its actual content.
    let top_height = queue_shortcuts.len().max(application_shortcuts.len()) + 1;
    let bottom_height = filter_shortcuts.len().max(inspector_shortcuts.len()) + 1;
    let desired_height = top_height + bottom_height + 2 + 2;

    // Keep the dialog compact on wide terminals.
    let width = frame.area().width.saturating_sub(2).min(100);

    let height = u16::try_from(desired_height)
        .unwrap_or(u16::MAX)
        .min(frame.area().height);

    let area = centered_rect(
        Constraint::Length(width),
        Constraint::Length(height),
        frame.area(),
    );

    frame.render_widget(Clear, area);

    let block = dialog_block(theme)
        .padding(Padding::horizontal(2))
        .title(" Keyboard Shortcuts ")
        .title_alignment(Alignment::Center)
        .title_style(
            Style::default()
                .fg(theme.accent)
                .add_modifier(Modifier::BOLD),
        );

    let inner = block.inner(area);
    frame.render_widget(block, area);

    // Divide the dialog into two horizontal rows.
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(top_height as u16),
            Constraint::Length(1),
            Constraint::Length(bottom_height as u16),
            Constraint::Length(1),
        ])
        .split(inner);

    // Split the upper row into QUEUE and APPLICATION.
    let top_columns = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .spacing(4)
        .split(rows[0]);

    // Split the lower row into FILTERS and INSPECTOR.
    let bottom_columns = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .spacing(4)
        .split(rows[2]);

    draw_help_section(frame, top_columns[0], "QUEUE", &queue_shortcuts, theme);

    draw_help_section(
        frame,
        top_columns[1],
        "APPLICATION",
        &application_shortcuts,
        theme,
    );

    draw_help_section(
        frame,
        bottom_columns[0],
        "FILTERS",
        &filter_shortcuts,
        theme,
    );

    draw_help_section(
        frame,
        bottom_columns[1],
        "INSPECTOR",
        &inspector_shortcuts,
        theme,
    );

    frame.render_widget(
        Paragraph::new("Ctrl+D/U: half-page in lists (except log)  ·  Esc / ? / q: close help")
            .alignment(Alignment::Center)
            .style(Style::default().fg(theme.muted)),
        rows[3],
    );
}

#[cfg(test)]
mod directory_picker_scroll_tests {
    use super::directory_picker_list;
    use ratatui::{
        Terminal,
        backend::TestBackend,
        style::Style,
        widgets::{ListItem, ListState},
    };

    fn render_picker_list_with_offset(
        terminal: &mut Terminal<TestBackend>,
        scroll_offset: &mut usize,
        selected_index: usize,
    ) {
        let mut state = ListState::default().with_offset(*scroll_offset);
        state.select(Some(selected_index));

        terminal
            .draw(|frame| {
                let items = (0..30)
                    .map(|index| ListItem::new(format!("Entry {index}")))
                    .collect();

                let list = directory_picker_list(items, Style::default(), "›");

                frame.render_stateful_widget(list, frame.area(), &mut state);
            })
            .unwrap();

        *scroll_offset = state.offset();
    }

    #[test]
    fn maintains_scroll_padding_when_reversing_direction() {
        let backend = TestBackend::new(40, 10);
        let mut terminal = Terminal::new(backend).unwrap();
        let mut scroll_offset = 0;

        // Scroll all the way down.
        for selected in 0..30 {
            render_picker_list_with_offset(&mut terminal, &mut scroll_offset, selected);

            // While scrolling down, keep three entries below the cursor.
            if (7..=26).contains(&selected) {
                assert_eq!(
                    selected - scroll_offset,
                    6,
                    "incorrect cursor position while scrolling down at {selected}"
                );
            }
        }

        assert_eq!(scroll_offset, 20);

        // Now reverse direction and scroll all the way back up.
        for selected in (0..29).rev() {
            render_picker_list_with_offset(&mut terminal, &mut scroll_offset, selected);

            // While scrolling up, keep three entries above the cursor.
            if (3..=23).contains(&selected) {
                assert_eq!(
                    selected - scroll_offset,
                    3,
                    "incorrect cursor position while scrolling up at {selected}"
                );
            }
        }

        assert_eq!(scroll_offset, 0);
    }

    fn render_picker_list(item_count: usize, selected_index: usize) -> ListState {
        let backend = TestBackend::new(40, 10);
        let mut terminal = Terminal::new(backend).unwrap();

        let mut state = ListState::default();
        state.select(Some(selected_index));

        terminal
            .draw(|frame| {
                let items = (0..item_count)
                    .map(|index| ListItem::new(format!("Entry {index}")))
                    .collect();

                let list = directory_picker_list(items, Style::default(), "›");

                frame.render_stateful_widget(list, frame.area(), &mut state);
            })
            .unwrap();

        state
    }

    #[test]
    fn keeps_three_rows_below_selection_during_scrolling() {
        let item_count = 30;
        let state = render_picker_list(item_count, 15);

        let selected = state.selected().unwrap();
        let visible_end = (state.offset() + 10).min(item_count);

        assert_eq!(selected, 15);
        assert_eq!(selected - state.offset(), 6);
        assert_eq!(visible_end - selected - 1, 3);
    }

    #[test]
    fn allows_selection_to_reach_the_first_three_rows() {
        let first = render_picker_list(30, 0);
        let third = render_picker_list(30, 2);

        assert_eq!(first.offset(), 0);
        assert_eq!(first.selected(), Some(0));

        assert_eq!(third.offset(), 0);
        assert_eq!(third.selected(), Some(2));
    }

    #[test]
    fn allows_selection_to_reach_the_last_three_rows_at_end() {
        let third_from_last = render_picker_list(30, 27);
        let second_from_last = render_picker_list(30, 28);
        let last = render_picker_list(30, 29);

        assert_eq!(third_from_last.selected(), Some(27));
        assert_eq!(
            third_from_last.selected().unwrap() - third_from_last.offset(),
            7
        );

        assert_eq!(second_from_last.selected(), Some(28));
        assert_eq!(
            second_from_last.selected().unwrap() - second_from_last.offset(),
            8
        );

        assert_eq!(last.selected(), Some(29));
        assert_eq!(last.selected().unwrap() - last.offset(), 9);
    }
}

#[cfg(test)]
mod centered_dialog_layout_tests {
    use super::centered_rect;
    use ratatui::layout::{Constraint, Rect};

    #[test]
    fn centers_percentage_sized_dialog() {
        let area = Rect::new(0, 0, 100, 50);

        assert_eq!(
            centered_rect(Constraint::Percentage(60), Constraint::Percentage(32), area,),
            Rect::new(20, 17, 60, 16),
        );
    }

    #[test]
    fn centers_fixed_size_dialog() {
        let area = Rect::new(0, 0, 80, 40);

        assert_eq!(
            centered_rect(Constraint::Length(20), Constraint::Length(10), area,),
            Rect::new(30, 15, 20, 10),
        );
    }
}
