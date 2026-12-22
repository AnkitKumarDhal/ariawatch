use crossterm::event::{KeyCode, KeyEvent};

use crate::{app_state::AppState, ui::event_loop::LoopState};

pub(super) fn handle(key: KeyEvent, ui: &mut LoopState, state: &mut AppState) {
    match key.code {
        KeyCode::Enter => {
            let query = ui
                .search_input
                .as_ref()
                .and_then(|input| input.lines().first())
                .cloned()
                .unwrap_or_default();

            state.set_search_query(query.clone());
            ui.search_input = None;

            ui.status_message = if query.is_empty() {
                String::from("Queue search cleared")
            } else {
                format!(
                    "Search matched {} download(s)",
                    state.filtered_downloads().count()
                )
            };

            ui.redraw_needed = true;
        }

        KeyCode::Esc => {
            ui.search_input = None;
            ui.status_message = String::from("Search cancelled");
            ui.redraw_needed = true;
        }

        _ => {
            if let Some(input) = ui.search_input.as_mut() {
                input.input(key);
                ui.redraw_needed = true;
            }
        }
    }
}
