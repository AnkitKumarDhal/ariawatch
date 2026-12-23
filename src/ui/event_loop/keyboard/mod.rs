use crate::{
    app_state::AppState,
    backend::DownloadBackend,
    history::HistoryStore,
    logging,
    ui::{
        ExitChoice,
        event_loop::{EventWorkers, LoopState},
    },
};
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind};
mod add_input;
mod directory_picker;
mod exit_dialog;
mod file_list;
mod history;
mod normal;
mod removal;
mod search;
mod torrent_selection;

pub(super) fn handle_key(
    key: KeyEvent,
    ui: &mut LoopState,
    state: &mut AppState,
    managed_mode: bool,
    backend: &dyn DownloadBackend,
    history: &mut HistoryStore,
    workers: &EventWorkers<'_>,
) -> Option<ExitChoice> {
    if key.kind != KeyEventKind::Press {
        return None;
    }

    if ui.directory_picker.is_some() {
        directory_picker::handle(key, ui);
    } else if ui.pending_torrent_selection.is_some() {
        torrent_selection::handle(key, ui, workers.torrent);
    } else if ui.pending_torrent_preparation.is_some() {
        if key.code == KeyCode::Esc {
            let can_cancel = ui
                .pending_torrent_preparation
                .as_ref()
                .is_some_and(|preparation| preparation.can_cancel());

            if can_cancel {
                match workers.torrent.cancel_preparation() {
                    Ok(()) => {
                        ui.status_message =
                            String::from("Cancellation requested; stopping metadata retrieval...");
                    }
                    Err(error) => {
                        ui.status_message = error;
                    }
                }
            }
        }
    } else if ui.pending_removal.is_some() {
        removal::handle(key, ui, state, backend, history);
    } else if ui.search_input.is_some() {
        search::handle(key, ui, state);
    } else if ui.history_view.is_some() {
        history::handle(key, ui, history);
    } else if ui.add_input.is_some() {
        add_input::handle(
            key,
            ui,
            backend,
            workers.torrent,
            workers.link_file,
            managed_mode,
        );
    } else if ui.show_exit_dialog {
        return exit_dialog::handle(key, ui);
    } else if ui.show_file_list {
        file_list::handle(key, ui, state);
    } else {
        return normal::handle(key, ui, state, managed_mode, backend, history);
    }

    None
}

// just a kind of messenger that takes the result of something, and has two states - one is the
// success statement and another is the action statement,,, basically like this happened - this is
// supposed to happen
pub(super) fn operation_feedback(
    result: Result<(), String>,
    success_message: &str,
    action_name: &str,
) -> String {
    match result {
        Ok(()) => success_message.to_owned(),
        Err(error) => {
            logging::error(&format!("{action_name} failed: {error}"));
            format!("{action_name} failed; see logs")
        }
    }
}
