use super::super::state::LoopState;
use crate::{
    aria2::DownloadOptions,
    backend::DownloadBackend,
    logging,
    ui::{
        DirectoryPicker, PickerMode, TorrentPreparation, TorrentPreparationSource,
        event_loop::{LinkFileWorker, TorrentWorker, torrent_worker::TorrentSource},
    },
};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::path::{Path, PathBuf};

// checks if input is a URI or not
fn input_is_uri(input: &str) -> bool {
    let lower = input.to_ascii_lowercase();

    [
        "http://", "https://", "ftp://", "ftps://", "sftp://", "magnet:?",
    ]
    .iter()
    .any(|prefix| lower.starts_with(prefix))
}

// Magnets need the special metadata-retrieval workflow
fn input_is_magnet(input: &str) -> bool {
    input.to_ascii_lowercase().starts_with("magnet:?")
}

// removes invisible characters that can occasionaly appear when copying URLs from websites or formatted text
fn normalize_input(input: &str) -> &str {
    input.trim().trim_start_matches('\u{feff}').trim()
}

// identifies local .torrent files
fn input_is_local_torrent(input: &str) -> bool {
    !input_is_uri(input)
        && Path::new(input)
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| extension.eq_ignore_ascii_case("torrent"))
}

// identifies plain-text files containing donwload links
fn input_is_link_file(input: &str) -> bool {
    Path::new(input)
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            extension.eq_ignore_ascii_case("txt")
                || extension.eq_ignore_ascii_case("links")
                || extension.eq_ignore_ascii_case("list")
        })
}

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

            let value = normalize_input(form.source()).to_owned();
            let directory = form.effective_directory(&ui.source_preview);
            let speed_limit = form.max_download_limit().to_owned();
            let max_connections = form.max_connections_per_server().to_owned();
            let output_filename = form.output_filename().to_owned();

            if value.is_empty() {
                ui.status_message =
                    String::from("Enter a URL, magnet URI, .torrent path, or link-file path");
                ui.redraw_needed = true;
                return;
            }

            let is_uri = input_is_uri(&value);
            let is_magnet = input_is_magnet(&value);
            let is_local_torrent = input_is_local_torrent(&value);
            let is_link_file = input_is_link_file(&value);

            // Do not let arbitrary local files fall through to aria2.addTorrent.
            if !is_uri && !is_local_torrent && !is_link_file {
                ui.status_message = String::from(
                    "Unsupported source. Allowed files: .torrent, .txt, .links, .list",
                );
                ui.redraw_needed = true;
                return;
            }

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
                &output_filename,
            ) {
                Ok(options) => options,
                Err(error) => {
                    ui.status_message = error;
                    ui.redraw_needed = true;
                    return;
                }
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

                match link_file_worker.import_links(links, options) {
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
                if form.focused_field() == 4 {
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

#[cfg(test)]
mod tests {
    use crate::ui::event_loop::keyboard::add_input::input_is_link_file;

    use super::{input_is_magnet, input_is_uri, normalize_input};

    #[test]
    fn recognizes_standard_magnet_links() {
        let input = "magnet:?xt=urn:btih:0123456789abcdef";

        assert!(input_is_magnet(input));
        assert!(input_is_uri(input));
    }

    #[test]
    fn recognizes_magnet_links_case_insensitively() {
        let input = "MAGNET:?xt=urn:btih:0123456789abcdef";

        assert!(input_is_magnet(input));
        assert!(input_is_uri(input));
    }

    #[test]
    fn removes_leading_bom_from_pasted_magnet_links() {
        let input = "\u{feff}magnet:?xt=urn:btih:0123456789abcdef";
        let normalized = normalize_input(input);

        assert_eq!(normalized, "magnet:?xt=urn:btih:0123456789abcdef");
        assert!(input_is_magnet(normalized));
        assert!(input_is_uri(normalized));
    }

    #[test]
    fn recognizes_supported_link_file_extensions() {
        assert!(input_is_link_file("downloads.txt"));
        assert!(input_is_link_file("downloads.links"));
        assert!(input_is_link_file("downloads.list"));
        assert!(input_is_link_file("downloads.TXT"));
    }

    #[test]
    fn does_not_recognize_unrelated_file_extensions() {
        assert!(!input_is_link_file("archive.zip"));
        assert!(!input_is_link_file("torrent.torrent"));
        assert!(!input_is_link_file("downloads.md"));
    }
}
