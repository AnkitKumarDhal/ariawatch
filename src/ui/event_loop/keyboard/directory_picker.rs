use super::super::state::LoopState;
use crossterm::event::{KeyCode, KeyEvent};

pub(super) fn handle(key: KeyEvent, ui: &mut LoopState) {
    match key.code {
        KeyCode::Up | KeyCode::Char('k') => {
            if let Some(picker) = ui.directory_picker.as_mut() {
                picker.move_previous();
            }
        }

        KeyCode::Down | KeyCode::Char('j') => {
            if let Some(picker) = ui.directory_picker.as_mut() {
                picker.move_next();
            }
        }

        KeyCode::Enter => {
            let result = ui
                .directory_picker
                .as_mut()
                .map(|picker| picker.open_selected());

            if let Some(Err(error)) = result {
                ui.status_message = error;
            }
        }

        KeyCode::Backspace => {
            let result = ui
                .directory_picker
                .as_mut()
                .map(|picker| picker.go_parent());

            if let Some(Err(error)) = result {
                ui.status_message = error;
            }
        }

        KeyCode::Char('s') | KeyCode::Char('S') => {
            let selected_path = ui
                .directory_picker
                .as_ref()
                .and_then(|picker| picker.current_directory())
                .map(|path| path.to_path_buf());

            match selected_path {
                Some(path) => match path.to_str() {
                    Some(directory) => {
                        if let Some(form) = ui.add_input.as_mut() {
                            form.set_destination(directory);
                        }

                        ui.directory_picker = None;
                        ui.status_message = String::from("Destination directory selected");
                    }
                    None => {
                        ui.status_message =
                            String::from("Selected directory path is not valid UTF-8");
                    }
                },

                None => {
                    ui.status_message = String::from("Choose a drive and press Enter first");
                }
            }
        }

        KeyCode::Esc => {
            ui.directory_picker = None;
        }

        _ => {}
    }

    ui.redraw_needed = true;
}
