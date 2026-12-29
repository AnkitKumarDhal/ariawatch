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
        (_, true) => "Sp /:find s:sort x:rm q:exit",
        (_, false) => "Sp /:find s:sort x:rm q:quit",
    }
}

fn build_footer_text(
    status_message: &str,
    active_count: usize,
    width: u16,
    managed_mode: bool,
    separator: &str,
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

    format!(" {status} {separator} {active_label} {separator} {hint}")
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
        theme.symbols.separator,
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
            "·",
        );

        assert!(text.contains("Sp:mark"));
        assert!(text.contains("/:find"));
        assert!(text.contains("s:sort"));
        assert!(text.ends_with("q:exit"));
        assert!(text.contains("p/r"));
        assert!(text.contains("^D/U:half"));
        assert!(text.contains("Pg"));
    }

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
}
