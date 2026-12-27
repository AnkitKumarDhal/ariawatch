use super::super::state::LoopState;
use crate::{
    aria2::DownloadOptions,
    backend::DownloadBackend,
    logging,
    ui::{
        DirectoryPicker, PickerMode, TorrentPreparation, TorrentPreparationSource,
        event_loop::{LinkFileWorker, TorrentWorker, torrent_worker::TorrentSource},
        input::{SourceKind, parse_source_input},
    },
};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::path::{Path, PathBuf};

// queues torrent prep without making the keyboard handler wait for it
fn queue_torrent_preparation(
    ui: &mut LoopState,
    worker: &TorrentWorker,
    source: TorrentSource,
    options: DownloadOptions,
    preparation_source: TorrentPreparationSource,
    queued_message: &str,
) -> String {
    match worker.prepare(source, options) {
        Ok(()) => {
            ui.pending_torrent_preparation = Some(TorrentPreparation::new(preparation_source));
            queued_message.to_owned()
        }

        Err(error) => {
            logging::warn(&format!("Could not queue torrent preparartion: {error}"));
            error
        }
    }
}

pub(super) fn handle(
    key: KeyEvent,
    ui: &mut LoopState,
    backend: &dyn DownloadBackend,
    torrent_worker: &TorrentWorker,
    link_file_worker: &LinkFileWorker,
    managed_mode: bool,
) {
    match key.code {
        KeyCode::Tab => {
            if let Some(form) = ui.add_input.as_mut() {
                form.cycle_focus(false);
            }

            ui.redraw_needed = true;
        }

        KeyCode::BackTab => {
            if let Some(form) = ui.add_input.as_mut() {
                form.cycle_focus(true);
            }

            ui.redraw_needed = true;
        }
        KeyCode::Char('b') if key.modifiers.contains(KeyModifiers::CONTROL) => {
            if !managed_mode {
                ui.status_message = String::from(
                    "Directory browsing is unavailable for external aria2; enter a server-side path",
                );
            } else {
                let mode = ui
                    .add_input
                    .as_ref()
                    .and_then(|form| match form.focused_field() {
                        0 => Some(PickerMode::Source),
                        1 => Some(PickerMode::Destination),
                        _ => None,
                    });

                match mode {
                    Some(mode) => match DirectoryPicker::open_default(mode) {
                        Ok(picker) => {
                            ui.directory_picker = Some(picker);
                        }

                        Err(error) => {
                            ui.status_message = error;
                        }
                    },

                    None => {
                        ui.status_message = String::from("Focus Source or Destination to browse");
                    }
                }
            }

            ui.redraw_needed = true;
        }

        KeyCode::Enter => {
            let Some(form) = ui.add_input.as_ref() else {
                return;
            };

            let parsed_source = match parse_source_input(form.source()) {
                Ok(parsed) => parsed,
                Err(error) => {
                    ui.status_message = error;
                    ui.redraw_needed = true;
                    return;
                }
            };

            let value = parsed_source.value;
            let source_kind = parsed_source.kind;

            let directory = form.effective_directory(&ui.source_preview);
            let speed_limit = form.max_download_limit().to_owned();
            let max_connections = form.max_connections_per_server().to_owned();
            let split = form.split().to_owned();
            let output_filename = form.output_filename().to_owned();

            let directory = match directory {
                Ok(directory) => directory,
                Err(error) => {
                    ui.status_message = error;
                    ui.redraw_needed = true;
                    return;
                }
            };

            if source_kind == SourceKind::Empty {
                ui.status_message =
                    String::from("Enter a URL, magnet URI, .torrent path, or link-file path");
                ui.redraw_needed = true;
                return;
            }

            let is_uri = matches!(source_kind, SourceKind::Uri | SourceKind::Magnet);
            let is_magnet = source_kind == SourceKind::Magnet;
            let is_local_torrent = source_kind == SourceKind::TorrentFile;
            let is_link_file = source_kind == SourceKind::LinkFile;

            // Supported local files must exist and be regular files.
            if !is_uri && !Path::new(&value).is_file() {
                ui.status_message =
                    String::from("Source file does not exist or is not a regular file");
                ui.redraw_needed = true;
                return;
            }

            // Direct URLs and link files must finish inspection before submission.
            let validated_links = if is_link_file {
                match ui.source_preview.validate_for_submission(&value) {
                    Ok(Some(links)) => Some(links),
                    Ok(None) => {
                        ui.status_message = String::from("Link-file inspection returned no links");
                        ui.redraw_needed = true;
                        return;
                    }
                    Err(error) => {
                        ui.status_message = error;
                        ui.redraw_needed = true;
                        return;
                    }
                }
            } else {
                None
            };

            if !output_filename.trim().is_empty() {
                if is_magnet || is_local_torrent {
                    ui.status_message = String::from(
                        "Custom filenames are not supported for torrent or magnet downloads",
                    );
                    ui.redraw_needed = true;
                    return;
                }

                if is_link_file
                    && validated_links
                        .as_ref()
                        .is_none_or(|links| links.len() != 1)
                {
                    ui.status_message = String::from(
                        "A custom filename can only be used with a link file containing exactly one link",
                    );
                    ui.redraw_needed = true;
                    return;
                }
            }

            if is_uri
                && !is_magnet
                && let Err(error) = ui.source_preview.validate_for_submission(&value)
            {
                ui.status_message = error;
                ui.redraw_needed = true;
                return;
            }

            let options = match DownloadOptions::from_inputs(
                &directory,
                &speed_limit,
                &max_connections,
                &split,
                &output_filename,
            ) {
                Ok(options) => options,
                Err(error) => {
                    ui.status_message = error;
                    ui.redraw_needed = true;
                    return;
                }
            };

            let batch_name = if is_link_file
                && validated_links
                    .as_ref()
                    .is_some_and(|links| links.len() > 1)
            {
                Some(form.batch_name())
            } else {
                None
            };

            ui.add_input = None;

            if is_magnet {
                ui.status_message = queue_torrent_preparation(
                    ui,
                    torrent_worker,
                    TorrentSource::Magnet(value),
                    options,
                    TorrentPreparationSource::Magnet,
                    "Retrieving magnet metadata...",
                );
            } else if is_local_torrent {
                ui.status_message = queue_torrent_preparation(
                    ui,
                    torrent_worker,
                    TorrentSource::LocalFile(PathBuf::from(value)),
                    options,
                    TorrentPreparationSource::LocalFile,
                    "Preparing local torrent...",
                );
            } else if is_link_file {
                let links = validated_links.unwrap_or_default();

                match link_file_worker.import_links(links, options, batch_name) {
                    Ok(()) => {
                        ui.status_message = String::from("Importing verified links...");
                    }
                    Err(error) => {
                        logging::warn(&format!("Could not queue link-file import: {error}"));
                        ui.status_message = error;
                    }
                }
            } else if is_uri {
                let result = backend.add_uri_with_options(&value, &options);

                ui.status_message = match result {
                    Ok(gid) => format!("Added download: {gid}"),
                    Err(error) => {
                        logging::error(&format!("Add download failed: {error}"));
                        String::from("Add download failed; see logs")
                    }
                };
            }

            ui.redraw_needed = true;
        }

        KeyCode::Esc => {
            ui.add_input = None;
            ui.redraw_needed = true;
        }

        KeyCode::Char('m') if key.modifiers.contains(KeyModifiers::CONTROL) => {}

        _ => {
            let previous_source = ui.add_input.as_ref().map(|form| form.source().to_owned());

            if let Some(form) = ui.add_input.as_mut() {
                if form.focused_field() == 5 {
                    form.mark_output_filename_edited();
                }

                form.active_input_mut().input(key);
            }

            let current_source = ui.add_input.as_ref().map(|form| form.source().to_owned());

            if previous_source != current_source {
                if let Some(form) = ui.add_input.as_mut() {
                    form.set_suggested_filename(None);
                }

                ui.source_preview_dirty = true;
            }

            ui.redraw_needed = true;
        }
    }
}
