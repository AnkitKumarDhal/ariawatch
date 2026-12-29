use crate::{app_state::AppState, ui::Theme};
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph},
};
use unicode_width::UnicodeWidthStr;

// the footer right now takes too much space
fn shortcut_hint(width: u16, managed_mode: bool) -> &'static str {
    match (width, managed_mode) {
        (120.., true) => {
            "Sp:mark u:clr /:find s:sort ^D/U:half PgUp/Dn h:hist f:files p/r P/R:all x:rm X:del g:ungroup q:exit"
        }
        (120.., false) => {
            "Sp:mark u:clr /:find s:sort ^D/U:half PgUp/Dn h:hist f:files p/r P/R:all x:rm g:ungroup q:quit"
        }
        (110.., true) => {
            "Sp:mark u:clr /:find s:sort ^D/U:half PgUp/Dn a:add h:hist p/r P/R:all x:rm X:del q:exit"
        }
        (110.., false) => {
            "Sp:mark u:clr /:find s:sort ^D/U:half PgUp/Dn a:add h:hist p/r P/R:all x:rm q:quit"
        }
        (80.., true) => "Sp:mark u:clr /:find s:sort ^D/U:half Pg p/r [ ]:flt q:exit",
        (80.., false) => "Sp:mark u:clr /:find s:sort ^D/U:half Pg p/r [ ]:flt q:quit",
        (60.., true) => "Sp:mark /:find s:sort p/r x:rm q:exit",
        (60.., false) => "Sp:mark /:find s:sort p/r x:rm q:quit",
        (40.., true) => "Sp /:find s:sort x:rm q:exit",
        (40.., false) => "Sp /:find s:sort x:rm q:quit",
        (_, true) => "Sp / q:exit",
        (_, false) => "Sp / q:quit",
    }
}

fn active_label(active_count: usize, width: u16) -> String {
    if width >= 36 {
        format!("{active_count} active")
    } else {
        format!("{active_count} act")
    }
}

fn session_log_label(entry_count: usize, width: u16) -> String {
    match width {
        56.. => format!("Log: {entry_count}  L:open"),
        32.. => {
            let noun = if entry_count == 1 { "entry" } else { "entries" };

            format!("{entry_count} {noun}  L")
        }
        _ => format!("L:{entry_count}"),
    }
}

pub(super) fn draw(
    frame: &mut Frame<'_>,
    area: Rect,
    state: &AppState,
    status_message: &str,
    session_log_count: usize,
    managed_mode: bool,
    theme: &Theme,
) {
    let block = Block::default()
        .borders(Borders::TOP)
        .border_style(Style::default().fg(theme.border));

    let inner = block.inner(area);
    frame.render_widget(block, area);

    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Length(1)])
        .split(inner);

    // Activity row.
    let active_text = format!(
        " {} ",
        active_label(state.active_download_count(), area.width)
    );

    let log_text = format!(" {} ", session_log_label(session_log_count, area.width));

    let active_width = u16::try_from(UnicodeWidthStr::width(active_text.as_str()))
        .unwrap_or(rows[0].width)
        .min(rows[0].width);

    let log_width = u16::try_from(UnicodeWidthStr::width(log_text.as_str()))
        .unwrap_or(rows[0].width)
        .min(rows[0].width.saturating_sub(active_width));

    let activity_columns = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Length(active_width),
            Constraint::Min(0),
            Constraint::Length(log_width),
        ])
        .split(rows[0]);

    frame.render_widget(
        Paragraph::new(Span::styled(
            active_text,
            Style::default()
                .fg(theme.accent)
                .add_modifier(Modifier::BOLD),
        )),
        activity_columns[0],
    );

    frame.render_widget(
        Paragraph::new(status_message).style(Style::default().fg(theme.muted)),
        activity_columns[1],
    );

    frame.render_widget(
        Paragraph::new(Span::styled(log_text, Style::default().fg(theme.accent)))
            .alignment(Alignment::Right),
        activity_columns[2],
    );

    // Help row.
    let help_line = Line::from(vec![
        Span::styled(
            " HELP ",
            Style::default()
                .fg(theme.accent)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            shortcut_hint(area.width, managed_mode),
            Style::default().fg(theme.muted),
        ),
    ]);

    frame.render_widget(Paragraph::new(help_line), rows[1]);
}

#[cfg(test)]
mod tests {
    use super::{active_label, session_log_label, shortcut_hint};

    #[test]
    fn wide_terminal_shows_full_shortcuts() {
        let hint = shortcut_hint(120, true);

        assert!(hint.contains("Sp:mark"));
        assert!(hint.contains("/:find"));
        assert!(hint.contains("s:sort"));
        assert!(hint.contains("g:ungroup"));
        assert!(!hint.contains("c:grp"));
        assert!(!hint.contains("C:all"));
        assert!(hint.contains("^D/U:half"));
        assert!(hint.contains("PgUp/Dn"));
        assert!(hint.contains("g:ungroup"));
    }

    #[test]
    fn narrow_terminal_shows_filter_shortcuts() {
        assert_eq!(
            shortcut_hint(60, true),
            "Sp:mark /:find s:sort p/r x:rm q:exit"
        );

        assert_eq!(
            shortcut_hint(60, false),
            "Sp:mark /:find s:sort p/r x:rm q:quit"
        );
    }

    #[test]
    fn activity_row_shows_active_and_log_counts() {
        assert_eq!(active_label(3, 80), "3 active");
        assert_eq!(session_log_label(24, 80), "Log: 24  L:open");
    }

    #[test]
    fn activity_row_compacts_on_narrow_terminals() {
        assert_eq!(active_label(2, 30), "2 act");
        assert_eq!(session_log_label(24, 40), "24 entries  L");
        assert_eq!(session_log_label(24, 20), "L:24");
    }

    #[test]
    fn very_narrow_terminal_keeps_core_shortcuts() {
        assert_eq!(shortcut_hint(30, true), "Sp / q:exit");
        assert_eq!(shortcut_hint(30, false), "Sp / q:quit");
    }
}
