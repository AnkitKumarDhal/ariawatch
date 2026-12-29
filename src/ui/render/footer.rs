use crate::ui::Theme;
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
};

fn application_shortcut_hint(width: u16, managed_mode: bool) -> &'static str {
    match (width, managed_mode) {
        (34.., true) => "?:help  a:add  h:history  q:exit",
        (34.., false) => "?:help  a:add  h:history  q:quit",
        (29.., true) => "?:help  a:add  h:hist  q:exit",
        (29.., false) => "?:help  a:add  h:hist  q:quit",
        (_, true) => "?  a  h  q:exit",
        (_, false) => "?  a  h  q:quit",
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
    let sections = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(30),
            Constraint::Percentage(40),
            Constraint::Percentage(30),
        ])
        .split(area);

    // Left: latest status message.
    let status = Paragraph::new(status_message).style(Style::default().fg(theme.muted));

    // Center: application-wide shortcuts.
    let hint = application_shortcut_hint(sections[1].width, managed_mode);

    let help_line = Line::from(vec![
        Span::styled(
            "?",
            Style::default()
                .fg(theme.accent)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(&hint[1..], Style::default().fg(theme.muted)),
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
    fn footer_shows_application_shortcuts() {
        assert_eq!(
            application_shortcut_hint(50, true),
            "?:help  a:add  h:history  q:exit"
        );

        assert_eq!(
            application_shortcut_hint(50, false),
            "?:help  a:add  h:history  q:quit"
        );
    }

    #[test]
    fn footer_compacts_shortcuts_on_narrow_terminals() {
        assert_eq!(
            application_shortcut_hint(32, true),
            "?:help  a:add  h:hist  q:exit"
        );

        assert_eq!(application_shortcut_hint(20, true), "?  a  h  q:exit");
    }

    #[test]
    fn session_log_indicator_adapts_to_width() {
        assert_eq!(session_log_label(24, 30), "Log: 24  L:open");
        assert_eq!(session_log_label(24, 16), "Log:24 L");
        assert_eq!(session_log_label(24, 8), "L:24");
    }
}
