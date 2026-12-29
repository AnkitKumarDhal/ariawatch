use crate::ui::Theme;
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph},
};

fn application_shortcut_hint(width: u16, managed_mode: bool) -> &'static str {
    match (width, managed_mode) {
        (43.., true) => "Tab:pane  a:add  h:history  f:files  q:exit",
        (43.., false) => "Tab:pane  a:add  h:history  f:files  q:quit",
        (31.., true) => "Tab:pane  a:add  h:hist  q:exit",
        (31.., false) => "Tab:pane  a:add  h:hist  q:quit",
        (_, true) => "a:add  q:exit",
        (_, false) => "a:add  q:quit",
    }
}

fn session_log_label(entry_count: usize, width: u16) -> String {
    match width {
        20.. => format!("Log: {entry_count}  L:open"),
        12.. => format!("Log:{entry_count} L"),
        _ => format!("L:{entry_count}"),
    }
}

pub(super) fn draw(
    frame: &mut Frame<'_>,
    area: Rect,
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

    let sections = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(30),
            Constraint::Percentage(40),
            Constraint::Percentage(30),
        ])
        .split(inner);

    // Left: latest status message.
    let status = Paragraph::new(status_message).style(Style::default().fg(theme.muted));

    // Center: application-wide shortcuts.
    let help_width = sections[1].width.saturating_sub(6);
    let help_line = Line::from(vec![
        Span::styled(
            " HELP ",
            Style::default()
                .fg(theme.accent)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            application_shortcut_hint(help_width, managed_mode),
            Style::default().fg(theme.muted),
        ),
    ]);

    let help = Paragraph::new(help_line).alignment(Alignment::Center);

    // Right: session log information.
    let log = Paragraph::new(Span::styled(
        format!(
            " {} ",
            session_log_label(session_log_count, sections[2].width)
        ),
        Style::default().fg(theme.accent),
    ))
    .alignment(Alignment::Right);

    frame.render_widget(status, sections[0]);
    frame.render_widget(help, sections[1]);
    frame.render_widget(log, sections[2]);
}

#[cfg(test)]
mod tests {
    use super::{application_shortcut_hint, session_log_label};

    #[test]
    fn wide_terminal_shows_application_shortcuts() {
        let hint = application_shortcut_hint(60, true);

        assert!(hint.contains("Tab:pane"));
        assert!(hint.contains("a:add"));
        assert!(hint.contains("h:history"));
        assert!(hint.contains("f:files"));
        assert!(hint.contains("q:exit"));
    }

    #[test]
    fn unmanaged_mode_shows_quit_instead_of_exit() {
        let hint = application_shortcut_hint(60, false);

        assert!(hint.contains("q:quit"));
        assert!(!hint.contains("q:exit"));
    }

    #[test]
    fn narrow_terminal_uses_compact_application_shortcuts() {
        assert_eq!(
            application_shortcut_hint(35, true),
            "Tab:pane  a:add  h:hist  q:exit"
        );

        assert_eq!(application_shortcut_hint(20, true), "a:add  q:exit");
    }

    #[test]
    fn session_log_indicator_adapts_to_width() {
        assert_eq!(session_log_label(24, 30), "Log: 24  L:open");
        assert_eq!(session_log_label(24, 16), "Log:24 L");
        assert_eq!(session_log_label(24, 8), "L:24");
    }
}
