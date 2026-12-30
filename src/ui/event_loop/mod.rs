use super::{
    ExitChoice,
    render::{DrawContext, draw},
    theme::Theme,
};
use crate::{
    app_state::AppState,
    backend::DownloadBackend,
    history::HistoryStore,
    logging,
    monitor::MonitorUpdate,
    ui::{
        SourcePreview, TorrentSelection,
        event_loop::{
            link_file_worker::{LinkFileWorker, LinkFileWorkerEvent},
            state::DashboardPane,
            torrent_worker::{TorrentWorker, TorrentWorkerEvent},
        },
    },
};
use crossterm::event::{self, Event};
use ratatui::{Terminal, backend::CrosstermBackend};
use source_preview_worker::{SourcePreviewWorker, SourcePreviewWorkerEvent};
use state::LoopState;
use std::{
    io,
    sync::{Arc, mpsc::Receiver},
    time::Duration,
};
mod keyboard;
mod link_file_worker;
mod source_preview_worker;
mod state;
mod torrent_worker;

fn sync_first_seen_dates(state: &mut AppState, history: &HistoryStore) {
    let missing_gids = state
        .downloads()
        .iter()
        .filter(|download| state.first_seen_at(&download.gid).is_none())
        .map(|download| download.gid.clone())
        .collect::<Vec<_>>();

    for gid in missing_gids {
        match history.first_seen_at(&gid) {
            Ok(Some(timestamp)) => state.set_first_seen_at(&gid, timestamp),
            Ok(None) => {}
            Err(error) => {
                logging::warn(&format!(
                    "Could not load first-seen timestamp for download {gid}: {error}"
                ));
            }
        }
    }

    state.sort_queue();
}

fn normalize_pasted_text(text: &str) -> String {
    text.replace("\r\n", " ").replace(['\r', '\n'], " ")
}

// this is to just club the torrent and link file workers, to reduce the number of arguments in the
// handle_key function
pub(super) struct EventWorkers<'a> {
    torrent: &'a TorrentWorker,
    link_file: &'a LinkFileWorker,
}

// Handles keyboard input
pub(super) fn run(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    state: &mut AppState,
    updates: &Receiver<MonitorUpdate>,
    managed_mode: bool,
    backend: &Arc<dyn DownloadBackend>,
    history: &mut HistoryStore,
    theme: &Theme,
) -> Result<ExitChoice, String> {
    let mut ui = LoopState::new();
    ui.download_defaults = backend
        .get_download_defaults()
        .map_err(|error| format!("Could not retrieve aria2's default download options: {error}"))?;

    let (terminal_width, _) = crossterm::terminal::size()
        .map_err(|error| format!("Could not read terminal size: {error}"))?;
    ui.set_filter_sidebar_visible(terminal_width >= 100);

    let torrent_worker = TorrentWorker::start(Arc::clone(backend))?;
    let link_file_worker = LinkFileWorker::start(Arc::clone(backend))?;
    let source_preview_worker = SourcePreviewWorker::start()?;
    let workers = EventWorkers {
        torrent: &torrent_worker,
        link_file: &link_file_worker,
    };

    loop {
        if ui.source_preview_dirty {
            ui.source_preview_dirty = false;
            ui.source_preview_generation = ui.source_preview_generation.wrapping_add(1);

            let source = ui
                .add_input
                .as_ref()
                .map(|form| form.source().to_owned())
                .unwrap_or_default();

            if source.trim().is_empty() {
                ui.source_preview = SourcePreview::empty();
            } else {
                ui.source_preview = SourcePreview::checking(source.clone());

                if let Err(error) =
                    source_preview_worker.inspect(source.clone(), ui.source_preview_generation)
                {
                    ui.source_preview = SourcePreview::invalid(source, error);
                }
            }

            ui.redraw_needed = true;
        }

        while let Ok(event) = source_preview_worker.try_recv() {
            match event {
                SourcePreviewWorkerEvent::Completed {
                    generation,
                    preview,
                } if generation == ui.source_preview_generation => {
                    if let Some(form) = ui.add_input.as_mut() {
                        let filename = preview.suggested_filename();
                        form.set_suggested_filename(filename.as_deref());
                    }

                    ui.source_preview = preview;
                    ui.redraw_needed = true;
                }

                // Ignore results belonging to an older source value.
                SourcePreviewWorkerEvent::Completed { .. } => {}
            }
        }

        while let Ok(worker_event) = torrent_worker.try_recv() {
            match worker_event {
                TorrentWorkerEvent::MetadataStarted { metadata_gid } => {
                    let _ = state.remove_download(&metadata_gid);
                    if let Some(preparation) = ui.pending_torrent_preparation.as_mut() {
                        preparation.set_metadata_gid(metadata_gid);
                    }
                    ui.status_message = String::from("Retrieving magnet metadata...");
                }

                TorrentWorkerEvent::Prepared {
                    gid,
                    files,
                    options,
                } => {
                    ui.pending_torrent_preparation = None;
                    ui.pending_torrent_selection = Some(TorrentSelection::new(gid, files, options));

                    if let Some(selection) = ui.pending_torrent_selection.as_ref() {
                        ui.status_message = format!(
                            "Torrent ready: {} file(s), {} selected",
                            selection.files().len(),
                            selection.selected_count()
                        )
                    }
                }

                TorrentWorkerEvent::SelectionApplied { gid } => {
                    ui.pending_torrent_selection = None;
                    ui.status_message = format!("Torrent download started: {gid}");
                }

                TorrentWorkerEvent::SelectionFailed(error) => {
                    logging::error(&format!("Applying torrent file selection failed: {error}"));
                    if let Some(selection) = ui.pending_torrent_selection.as_mut() {
                        selection.set_action(None);
                    }

                    ui.status_message = String::from("Could not start torrent; see logs");
                }

                TorrentWorkerEvent::Cancelled { gid } => {
                    let _ = state.remove_download(&gid);
                    ui.pending_torrent_selection = None;
                    ui.status_message = String::from("Torrent selection cancelled");
                }

                TorrentWorkerEvent::CancelFailed(error) => {
                    logging::error(&format!("Could not cancel prepared torrent: {error}"));
                    if let Some(selection) = ui.pending_torrent_selection.as_mut() {
                        selection.set_action(None);
                    }

                    ui.status_message = String::from("Could not cancel torrent; see logs");
                }

                TorrentWorkerEvent::Failed(error) => {
                    ui.pending_torrent_preparation = None;
                    logging::error(&format!("Torrent preparation failed: {error}"));
                    ui.status_message = String::from("Torrent preparation failed; see logs");
                }

                TorrentWorkerEvent::PreparationCancelled => {
                    ui.pending_torrent_preparation = None;
                    ui.status_message = String::from("Magnet metadata retrieval cancelled");
                }
            }

            ui.redraw_needed = true;
        }

        while let Ok(worker_event) = link_file_worker.try_recv() {
            match worker_event {
                LinkFileWorkerEvent::Imported {
                    total,
                    added,
                    failed,
                    batch_name,
                    child_gids,
                    snapshot,
                } => {
                    let (queue_refreshed, snapshot_complete) = match snapshot {
                        Ok(snapshot) => {
                            let snapshot_complete = snapshot.is_complete;
                            let downloads = snapshot
                                .downloads
                                .into_iter()
                                .filter(|download| !state.is_removed_gid(&download.gid))
                                .collect::<Vec<_>>();

                            let history_update = if snapshot_complete {
                                history.reconcile_snapshot(&downloads)
                            } else {
                                history.record_downloads(&downloads).map(|()| 0)
                            };

                            if let Err(error) = &history_update {
                                logging::error(&format!(
                                    "Could not update history after link-file import: {error}"
                                ));
                            }

                            if !snapshot_complete {
                                logging::warn(
                                    "Aria2 returned an incomplete snapshot after link-file import",
                                );
                            }

                            match state.replace_downloads(downloads) {
                                Ok(()) => {
                                    sync_first_seen_dates(state, history);
                                    (true, snapshot_complete)
                                }

                                Err(error) => {
                                    logging::error(&format!(
                                        "Could not replace queue after link-file import: {error}"
                                    ));
                                    (false, snapshot_complete)
                                }
                            }
                        }

                        Err(error) => {
                            logging::error(&format!(
                                "Could not refresh queue after link-file import: {error}"
                            ));
                            (false, false)
                        }
                    };

                    let mut batch_saved = false;

                    if let Some(name) = batch_name.as_deref()
                        && !child_gids.is_empty()
                    {
                        match history.create_batch_group(name, &child_gids) {
                            Ok(batch_id) => {
                                logging::info(&format!(
                                    "Created batch group {batch_id}: {name} ({} downloads)",
                                    child_gids.len()
                                ));

                                match history.list_batch_groups() {
                                    Ok(groups) => {
                                        state.replace_batch_groups(groups);
                                        batch_saved = true;
                                    }
                                    Err(error) => {
                                        logging::error(&format!(
                                            "Batch group was saved but could not be reloaded: {error}"
                                        ));
                                    }
                                }
                            }
                            Err(error) => {
                                logging::error(&format!(
                                    "Downloads were submitted, but batch group creation failed: {error}"
                                ));
                            }
                        }
                    }

                    let mut message = if failed == 0 {
                        format!("Added {added} of {total} downloads from link file")
                    } else {
                        format!("Added {added} of {total}; {failed} failed (see logs)")
                    };

                    if batch_name.is_some() && !child_gids.is_empty() {
                        if batch_saved {
                            message.push_str("; batch group saved");
                        } else {
                            message.push_str("; batch grouping failed (see logs)");
                        }
                    }

                    if queue_refreshed {
                        if snapshot_complete {
                            message.push_str("; queue synchronized");
                        } else {
                            message.push_str("; queue refreshed (incomplete snapshot)");
                        }
                    } else {
                        message.push_str("; queue refresh failed (see logs)");
                    }

                    ui.status_message = message;
                }
            }

            ui.redraw_needed = true;
        }

        for update in updates.try_iter() {
            match update {
                MonitorUpdate::Snapshot(downloads) => {
                    let downloads: Vec<_> = downloads
                        .into_iter()
                        .filter(|download| !state.is_removed_gid(&download.gid))
                        .collect();

                    let history_reconcilation = history.reconcile_snapshot(&downloads);

                    if let Err(error) = &history_reconcilation {
                        logging::error(&format!(
                            "Could not reconcile history with snapshot: {error}"
                        ));
                    }

                    match state.replace_downloads(downloads) {
                        Ok(()) => {
                            sync_first_seen_dates(state, history);
                            ui.status_message = match history_reconcilation {
                                Ok(0) => String::from("Snapshot Synchronized"),
                                Ok(count) => format!(
                                    "Snapshot synched; {count} stale history item(s) marked unavailable"
                                ),
                                Err(_) => {
                                    String::from("Snapshot synched; history reconcilation failed")
                                }
                            }
                        }
                        Err(error) => {
                            logging::error(&format!("Snapshot rejected: {error}"));
                            ui.status_message = String::from("Snapshot rejected; see logs");
                        }
                    }
                }

                MonitorUpdate::Progress(downloads) => {
                    let downloads: Vec<_> = downloads
                        .into_iter()
                        .filter(|download| !state.is_removed_gid(&download.gid))
                        .collect();

                    if let Err(error) = history.record_downloads(&downloads) {
                        logging::error(&format!("Could nto save progress to history: {error}"));
                        ui.status_message = String::from("History update failed; see logs");
                    }

                    for download in downloads {
                        state.upsert_download(download);
                    }
                    sync_first_seen_dates(state, history);
                }

                MonitorUpdate::Status(message) => {
                    ui.status_message = message;
                }

                MonitorUpdate::Heartbeat => continue,
            }

            ui.redraw_needed = true;
        }

        if ui.pending_torrent_preparation.is_some() {
            ui.redraw_needed = true;
        }

        if ui.redraw_needed {
            ui.capture_status_message();
            let session_log = logging::session_entries();
            ui.sync_inspector_section(state);

            terminal
                .draw(|frame| {
                    draw(
                        frame,
                        DrawContext {
                            state,
                            status_message: &ui.status_message,
                            managed_mode,
                            show_exit_dialog: ui.show_exit_dialog,
                            show_help_dialog: ui.show_help_dialog,
                            selected_exit_option: ui.selected_exit_option,
                            add_input: ui.add_input.as_ref(),
                            source_preview: &ui.source_preview,
                            pending_removal: ui.pending_removal.as_ref(),
                            history_entries: ui.history_view.as_deref(),
                            queue_table_state: &mut ui.queue_table_state,
                            history_table_state: &mut ui.history_table_state,
                            torrent_selection: ui.pending_torrent_selection.as_ref(),
                            torrent_preparation: ui.pending_torrent_preparation.as_ref(),
                            show_file_list: ui.show_file_list,
                            search_input: ui.search_input.as_ref(),
                            file_list_selection: ui.file_list_selection,
                            queue_filter_focused: ui.focused_pane == DashboardPane::Filters,
                            queue_focused: ui.focused_pane == DashboardPane::Queue,
                            inspector_focused: ui.focused_pane == DashboardPane::Inspector,
                            inspector_file_selection: ui.inspector_file_selection,
                            inspector_tab: ui.inspector_tab,
                            directory_picker: ui.directory_picker.as_mut(),
                            theme,
                            session_log: &session_log,
                            session_log_scroll: ui.session_log_scroll,
                        },
                    )
                })
                .map_err(|error| format!("Could not draw dashboard: {error}"))?;

            ui.redraw_needed = false;
        }

        if event::poll(Duration::from_millis(100))
            .map_err(|error| format!("Could not poll terminal events: {error}"))?
        {
            let event =
                event::read().map_err(|error| format!("COuld not read terminal event: {error}"))?;

            match event {
                Event::Key(key) => {
                    if let Some(exit_choice) = keyboard::handle_key(
                        key,
                        &mut ui,
                        state,
                        managed_mode,
                        backend.as_ref(),
                        history,
                        &workers,
                    ) {
                        return Ok(exit_choice);
                    }
                }

                Event::Resize(width, _) => {
                    ui.set_filter_sidebar_visible(width >= 100);
                    ui.redraw_needed = true;
                }

                Event::Paste(text) => {
                    if ui.directory_picker.is_none()
                        && let Some(form) = ui.add_input.as_mut()
                    {
                        let focused_field = form.focused_field();
                        let source_focused = focused_field == 0;

                        if focused_field == 5 {
                            form.mark_output_filename_edited();
                        }

                        form.active_input_mut()
                            .insert_str(normalize_pasted_text(&text));

                        if source_focused {
                            form.set_suggested_filename(None);
                            ui.source_preview_dirty = true;
                        }

                        ui.redraw_needed = true;
                    }
                }

                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::normalize_pasted_text;

    #[test]
    fn preserves_single_line_input() {
        assert_eq!(
            normalize_pasted_text("https://example.com/file.zip"),
            "https://example.com/file.zip"
        );
    }

    #[test]
    fn converts_windows_line_endings_to_single_spaces() {
        assert_eq!(
            normalize_pasted_text("first\r\nsecond\r\nthird"),
            "first second third"
        );
    }

    #[test]
    fn converts_unix_line_endings_to_spaces() {
        assert_eq!(
            normalize_pasted_text("first\nsecond\nthird"),
            "first second third"
        );
    }

    #[test]
    fn handles_mixed_line_endings() {
        assert_eq!(
            normalize_pasted_text("first\r\nsecond\nthird\rfourth"),
            "first second third fourth"
        );
    }

    #[test]
    fn handles_empty_input() {
        assert_eq!(normalize_pasted_text(""), "");
    }
}
