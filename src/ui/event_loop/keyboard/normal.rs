use super::{super::state::LoopState, operation_feedback};
use crate::{
    app_state::{AppState, QueueGroup},
    backend::DownloadBackend,
    domain::status::Status,
    history::HistoryStore,
    logging,
    ui::{ExitChoice, PendingRemoval, event_loop::DashboardPane},
};
use crossterm::event::{KeyCode, KeyEvent};
use ratatui::style::Style;
use ratatui_textarea::TextArea;

pub(super) fn handle(
    key: KeyEvent,
    ui: &mut LoopState,
    state: &mut AppState,
    managed_mode: bool,
    backend: &dyn DownloadBackend,
    history: &mut HistoryStore,
) -> Option<ExitChoice> {
    match key.code {
        KeyCode::Esc if ui.focused_pane != DashboardPane::Queue => {
            ui.focused_pane = DashboardPane::Queue;
            ui.redraw_needed = true;
        }

        KeyCode::Tab => {
            ui.focus_next_pane();
            ui.redraw_needed = true;
        }

        KeyCode::BackTab => {
            ui.focus_previous_pane();
            ui.redraw_needed = true;
        }

        KeyCode::Enter if ui.focused_pane != DashboardPane::Queue => {
            ui.focused_pane = DashboardPane::Queue;
            ui.redraw_needed = true;
        }

        KeyCode::Down | KeyCode::Char('j') if ui.focused_pane == DashboardPane::Filters => {
            state.select_next_filter();
            ui.redraw_needed = true;
        }

        KeyCode::Up | KeyCode::Char('k') if ui.focused_pane == DashboardPane::Filters => {
            state.select_previous_filter();
            ui.redraw_needed = true;
        }

        KeyCode::Down | KeyCode::Char('j') if ui.focused_pane == DashboardPane::Inspector => {
            ui.move_inspector_files(state, true);
            ui.redraw_needed = true;
        }

        KeyCode::Up | KeyCode::Char('k') if ui.focused_pane == DashboardPane::Inspector => {
            ui.move_inspector_files(state, false);
            ui.redraw_needed = true;
        }

        KeyCode::Char(']') => {
            state.select_next_filter();
            ui.redraw_needed = true;
        }

        KeyCode::Char('[') => {
            state.select_previous_filter();
            ui.redraw_needed = true;
        }

        KeyCode::Char('c') if ui.focused_pane == DashboardPane::Queue => {
            let selected_group = state
                .selected_download()
                .map(|download| QueueGroup::from_status(download.status))
                .or_else(|| state.filter().group());

            if let Some(group) = selected_group {
                let collapsed = state.toggle_group(group);

                let action = if collapsed { "collapsed" } else { "expanded" };

                ui.status_message = format!("{} group {action}", group.label());
            } else {
                ui.status_message = String::from("No group selected; Use C to expand all groups");
            }

            ui.redraw_needed = true;
        }

        KeyCode::Char('C') if ui.focused_pane == DashboardPane::Queue => {
            state.expand_all_groups();
            ui.status_message = String::from("Expanded all status groups");
            ui.redraw_needed = true;
        }

        KeyCode::Char('q') | KeyCode::Char('Q') | KeyCode::Esc => {
            if managed_mode {
                ui.show_exit_dialog = true;
                ui.redraw_needed = true;
            } else {
                return Some(ExitChoice::LeaveRunning);
            }
        }

        KeyCode::Char('a') => {
            let mut input = TextArea::default();
            input.set_cursor_line_style(Style::default());
            ui.add_input = Some(input);
            ui.redraw_needed = true;
        }

        KeyCode::Char('p') => {
            let result = match state.selected_download() {
                Some(download)
                    if download.status.is_active()
                        || matches!(&download.status, Status::Waiting) =>
                {
                    backend.pause_download(&download.gid)
                }

                Some(_) => Err(String::from("Selected download is not active or waiting")),

                None => Err(String::from("No download selected")),
            };

            ui.status_message = operation_feedback(
                result,
                "Paused selected download",
                "Pause selected download",
            );

            ui.redraw_needed = true;
        }

        KeyCode::Char('r') => {
            let result = match state.selected_download() {
                Some(download) if matches!(&download.status, Status::Paused) => {
                    backend.resume_download(&download.gid)
                }

                Some(_) => Err(String::from("Selected download is not paused")),

                None => Err(String::from("No download selected")),
            };

            ui.status_message = operation_feedback(
                result,
                "Resumed selected download",
                "Resume selected download",
            );

            ui.redraw_needed = true;
        }

        KeyCode::Char('P') => {
            ui.status_message = operation_feedback(
                backend.pause_all(),
                "Paused all downloads",
                "Pause all downloads",
            );

            ui.redraw_needed = true;
        }

        KeyCode::Char('R') => {
            ui.status_message = operation_feedback(
                backend.resume_all(),
                "Resumed all downloads",
                "Resume all downloads",
            );

            ui.redraw_needed = true;
        }

        KeyCode::Char('x') | KeyCode::Char('X') => {
            let delete_files = key.code == KeyCode::Char('X');

            if delete_files && !managed_mode {
                ui.status_message =
                    String::from("Deleting files is only available in managed mode");
            } else if let Some(download) = state.selected_download() {
                ui.pending_removal = Some(PendingRemoval {
                    gid: download.gid.clone(),
                    name: download.name.clone(),
                    status: download.status,
                    delete_files,
                });
            } else {
                ui.status_message = String::from("No download selected");
            }

            ui.redraw_needed = true;
        }

        KeyCode::Char('f') => {
            match state.selected_download() {
                Some(download) if !download.files.is_empty() => {
                    ui.show_file_list = true;
                    ui.file_list_selection =
                        ui.inspector_file_selection.min(download.files.len() - 1);
                }

                Some(_) => {
                    ui.status_message = String::from("No file entries available for this download");
                }

                None => ui.status_message = String::from("No download selected"),
            }

            ui.redraw_needed = true;
        }

        KeyCode::Char('h') => {
            match history.list_recent(100) {
                Ok(entries) => {
                    ui.history_view = Some(entries);
                    ui.history_selection = 0;
                }
                Err(error) => {
                    logging::error(&format!("Could not load history: {error}"));
                    ui.status_message = String::from("Could not load history; see logs");
                }
            }

            ui.redraw_needed = true;
        }

        KeyCode::Down | KeyCode::Char('j') => {
            state.select_next();
            ui.redraw_needed = true;
        }

        KeyCode::Up | KeyCode::Char('k') => {
            state.select_previous();
            ui.redraw_needed = true;
        }

        _ => {}
    }

    None
}
