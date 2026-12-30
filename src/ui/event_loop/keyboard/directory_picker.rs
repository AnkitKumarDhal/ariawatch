use std::path::PathBuf;

use crate::ui::{
    PickerMode,
    dialogs::directory_picker_visible_rows,
    event_loop::keyboard::{half_page_step, terminal_area},
};

use super::super::state::LoopState;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

fn apply_selected_path(ui: &mut LoopState, path: PathBuf, mode: PickerMode) {
    let Some(path) = path.to_str() else {
        ui.status_message = String::from("Selected path is not valid UTF-8");
        return;
    };

    if let Some(form) = ui.add_input.as_mut() {
        match mode {
            PickerMode::Source => {
                form.set_source(path);
                ui.source_preview_dirty = true;
                ui.status_message = String::from("Source file selected")
            }
            PickerMode::Destination => {
                form.set_destination(path);
                ui.status_message = String::from("Destination directory selected")
            }
        }
    }

    ui.directory_picker = None;
}

pub(super) fn handle(key: KeyEvent, ui: &mut LoopState) {
    let mode = ui.directory_picker.as_ref().map(|picker| picker.mode());

    match key.code {
        KeyCode::Char('d') if key.modifiers.contains(KeyModifiers::CONTROL) => {
            if let Some(picker) = ui.directory_picker.as_mut() {
                picker.move_by(
                    half_page_step(directory_picker_visible_rows(terminal_area())),
                    true,
                );
            }
        }

        KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
            if let Some(picker) = ui.directory_picker.as_mut() {
                picker.move_by(
                    half_page_step(directory_picker_visible_rows(terminal_area())),
                    false,
                );
            }
        }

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

        KeyCode::Char('l') => {
            if let Some(picker) = ui.directory_picker.as_mut()
                && let Err(error) = picker.enter_selected_directory()
            {
                ui.status_message = error;
            }
        }

        KeyCode::Enter => {
            let result = ui
                .directory_picker
                .as_mut()
                .map(|picker| picker.open_selected());

            match result {
                Some(Ok(Some(path))) => {
                    if let Some(mode) = mode {
                        apply_selected_path(ui, path, mode);
                    }
                }
                Some(Ok(None)) | None => {}
                Some(Err(error)) => {
                    ui.status_message = error;
                }
            }
        }

        KeyCode::Tab if mode == Some(PickerMode::Destination) => {
            let selected_path = ui
                .directory_picker
                .as_ref()
                .and_then(|picker| picker.select_current_directory());

            match selected_path {
                Some(path) => {
                    apply_selected_path(ui, path, PickerMode::Destination);
                }
                None => ui.status_message = String::from("Choose a drive and press Enter first"),
            }
        }

        KeyCode::Char('h') | KeyCode::Backspace => {
            let result = ui
                .directory_picker
                .as_mut()
                .map(|picker| picker.go_parent());

            if let Some(Err(error)) = result {
                ui.status_message = error;
            }
        }

        KeyCode::Char('.') => {
            if let Some(picker) = ui.directory_picker.as_mut() {
                match picker.toggle_hidden() {
                    Ok(true) => {
                        ui.status_message = String::from("Hidden entries shown");
                    }
                    Ok(false) => {
                        ui.status_message = String::from("Hidden entries hidden");
                    }
                    Err(error) => {
                        ui.status_message = error;
                    }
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
