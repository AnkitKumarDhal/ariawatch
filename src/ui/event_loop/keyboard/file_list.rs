use crate::{
    app_state::AppState,
    ui::{
        dialogs::download_files_visible_rows,
        event_loop::{
            LoopState,
            keyboard::{half_page_step, terminal_area},
        },
        page_selection,
    },
};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

pub(super) fn handle(key: KeyEvent, ui: &mut LoopState, state: &AppState) {
    let file_count = state
        .selected_download()
        .map(|download| download.files.len())
        .unwrap_or(0);

    match key.code {
        KeyCode::Esc | KeyCode::Char('f') => {
            ui.show_file_list = false;
            ui.redraw_needed = true;
        }

        KeyCode::Char('d') if key.modifiers.contains(KeyModifiers::CONTROL) => {
            ui.file_list_selection = page_selection(
                ui.file_list_selection,
                file_count,
                half_page_step(download_files_visible_rows(terminal_area())),
                true,
            );
            ui.redraw_needed = true;
        }

        KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
            ui.file_list_selection = page_selection(
                ui.file_list_selection,
                file_count,
                half_page_step(download_files_visible_rows(terminal_area())),
                false,
            );
            ui.redraw_needed = true;
        }

        KeyCode::Up | KeyCode::Char('k') => {
            ui.file_list_selection = ui.file_list_selection.saturating_sub(1);
            ui.redraw_needed = true;
        }

        KeyCode::Down | KeyCode::Char('j') => {
            let file_count = state
                .selected_download()
                .map(|download| download.files.len())
                .unwrap_or(0);

            if file_count > 0 {
                ui.file_list_selection = (ui.file_list_selection + 1).min(file_count - 1);
            }

            ui.redraw_needed = true;
        }

        _ => {}
    }

    ui.inspector_file_selection = ui.file_list_selection;
}
