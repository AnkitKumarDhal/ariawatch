use crate::{app_state::AppState, ui::Theme};
use ratatui::{
    Frame,
    layout::Rect,
    style::Style,
    text::Span,
    widgets::{Block, Borders, Paragraph},
};

// the footer right now takes too much space
fn shortcut_hint(width: u16, managed_mode: bool) -> &'static str {
    match (width, managed_mode) {
        (120.., true) => {
            "a:add h:history f:files p:pause r:resume P/R:all x:rm X:delete+remove c:group C:all Tab:panes q:exit"
        }
        (120.., false) => {
            "a:add h:history f:files p:pause r:resume P/R:all x:remove c:group C:all Tab:panes q:quit"
        }
        (110.., true) => {
            "a:add h:hist f:files p:pause r:res P/R:all x:rm X:del c:group C:all Tab:panes q:exit"
        }
        (110.., false) => {
            "a:add h:hist f:files p:pause r:res P/R:all x:rm c:group C:all Tab:panes q:quit"
        }
        (80.., true) => "a:add h:hist f:files p:pause x:rm [ ]:flt c:group Tab q:exit",
        (80.., false) => "a:add h:hist f:files p:pause x:rm [ ]:flt c:group Tab q:quit",
        (_, true) => "a:add h:hist [ ]:filter Tab:pane q:exit",
        (_, false) => "a:add h:hist [ ]:filter Tab:pane q:quit",
    }
}

fn build_footer_text(
    status_message: &str,
    active_count: usize,
    width: u16,
    managed_mode: bool,
) -> String {
    let active_label = format!("{active_count} active");
    let hint = shortcut_hint(width, managed_mode);

    let content_width = width.saturating_sub(2) as usize;
    let fixed_width = 1 + 3 + active_label.len() + 3 + hint.len();
    let status_width = content_width.saturating_sub(fixed_width);

    let status = status_message
        .chars()
        .take(status_width)
        .collect::<String>();

    format!(" {status} · {active_label} · {hint}")
}

pub(super) fn draw(
    frame: &mut Frame<'_>,
    area: Rect,
    state: &AppState,
    status_message: &str,
    managed_mode: bool,
    theme: &Theme,
) {
    let footer_text = build_footer_text(
        status_message,
        state.active_download_count(),
        area.width,
        managed_mode,
    );

    let footer = Paragraph::new(Span::styled(footer_text, Style::default().fg(theme.muted))).block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(theme.border)),
    );

    frame.render_widget(footer, area);
}

#[cfg(test)]
mod tests {
    use super::{build_footer_text, shortcut_hint};

    #[test]
    fn footer_fits_eighty_column_terminal() {
        let text = build_footer_text(
            "This is a very long status message that needs truncation",
            3,
            80,
            true,
        );

        assert_eq!(text.chars().count(), 78);
        assert!(text.contains("3 active"));
        assert!(text.starts_with(" Th"));
        assert!(text.contains("c:group"));
        assert!(text.ends_with("q:exit"));
    }

    #[test]
    fn wide_terminal_shows_full_shortcuts() {
        let hint = shortcut_hint(120, true);

        assert!(hint.contains("h:history"));
        assert!(hint.contains("r:resume"));
        assert!(hint.contains("X:delete+remove"));
        assert!(hint.contains("c:group"));
        assert!(hint.contains("C:all"));
    }

    #[test]
    fn narrow_terminal_shows_filter_shortcuts() {
        assert_eq!(
            shortcut_hint(60, true),
            "a:add h:hist [ ]:filter Tab:pane q:exit"
        );
        assert_eq!(
            shortcut_hint(60, false),
            "a:add h:hist [ ]:filter Tab:pane q:quit"
        );
    }
}
