use super::super::state::LoopState;
use crate::{history::HistoryStore, logging, ui::dialogs::history_visible_rows};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{layout::Rect, widgets::TableState};

fn move_history_selection(state: &mut TableState, entry_count: usize, steps: usize, forward: bool) {
    if entry_count == 0 {
        state.select(None);
        return;
    }

    let current = state.selected().unwrap_or(0).min(entry_count - 1);

    let next = if forward {
        current.saturating_add(steps).min(entry_count - 1)
    } else {
        current.saturating_sub(steps)
    };

    state.select(Some(next));
}

fn history_page_step() -> usize {
    let area = crossterm::terminal::size()
        .map(|(width, height)| Rect::new(0, 0, width, height))
        .unwrap_or_else(|_| Rect::new(0, 0, 80, 24));

    (history_visible_rows(area) / 2).max(1)
}

pub(super) fn handle(key: KeyEvent, ui: &mut LoopState, history: &mut HistoryStore) {
    let entry_count = ui.history_view.as_ref().map(Vec::len).unwrap_or(0);

    match key.code {
        KeyCode::Esc | KeyCode::Char('h') => {
            ui.history_view = None;
            ui.redraw_needed = true;
        }

        KeyCode::Up | KeyCode::Char('k') => {
            move_history_selection(&mut ui.history_table_state, entry_count, 1, false);
            ui.redraw_needed = true;
        }

        KeyCode::Down | KeyCode::Char('j') => {
            move_history_selection(&mut ui.history_table_state, entry_count, 1, true);
            ui.redraw_needed = true;
        }

        KeyCode::Char('d') if key.modifiers.contains(KeyModifiers::CONTROL) => {
            move_history_selection(
                &mut ui.history_table_state,
                entry_count,
                history_page_step(),
                true,
            );
            ui.redraw_needed = true;
        }

        KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
            move_history_selection(
                &mut ui.history_table_state,
                entry_count,
                history_page_step(),
                false,
            );
            ui.redraw_needed = true;
        }

        KeyCode::Char('r') => {
            match history.list_recent(100) {
                Ok(entries) => {
                    let selected = ui.history_table_state.selected().unwrap_or(0);

                    ui.history_table_state
                        .select((!entries.is_empty()).then_some(selected.min(entries.len() - 1)));

                    ui.history_view = Some(entries);
                    ui.status_message = String::from("History refreshed");
                }
                Err(error) => {
                    logging::error(&format!("Could not refresh history: {error}"));
                    ui.status_message = String::from("Could not refresh history; see logs");
                }
            }

            ui.redraw_needed = true;
        }

        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::move_history_selection;
    use ratatui::widgets::TableState;

    #[test]
    fn moves_selection_forward_by_multiple_rows() {
        let mut state = TableState::default();
        state.select(Some(2));

        move_history_selection(&mut state, 20, 5, true);

        assert_eq!(state.selected(), Some(7));
    }

    #[test]
    fn moves_selection_backward_by_multiple_rows() {
        let mut state = TableState::default();
        state.select(Some(12));

        move_history_selection(&mut state, 20, 5, false);

        assert_eq!(state.selected(), Some(7));
    }

    #[test]
    fn clamps_forward_navigation_to_last_entry() {
        let mut state = TableState::default();
        state.select(Some(7));

        move_history_selection(&mut state, 10, 50, true);

        assert_eq!(state.selected(), Some(9));
    }

    #[test]
    fn clamps_backward_navigation_to_first_entry() {
        let mut state = TableState::default();
        state.select(Some(3));

        move_history_selection(&mut state, 10, 50, false);

        assert_eq!(state.selected(), Some(0));
    }

    #[test]
    fn empty_history_clears_selection() {
        let mut state = TableState::default();
        state.select(Some(2));

        move_history_selection(&mut state, 0, 5, true);

        assert_eq!(state.selected(), None);
    }
}
