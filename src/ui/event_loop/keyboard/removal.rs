use super::super::state::LoopState;
use crate::{app_state::AppState, backend::DownloadBackend, history::HistoryStore, logging};
use crossterm::event::{KeyCode, KeyEvent};

pub(super) fn handle(
    key: KeyEvent,
    ui: &mut LoopState,
    state: &mut AppState,
    backend: &dyn DownloadBackend,
    history: &mut HistoryStore,
) {
    match key.code {
        KeyCode::Enter | KeyCode::Char('y') | KeyCode::Char('Y') => {
            let Some(pending) = ui.pending_removal.clone() else {
                return;
            };

            let total = pending.downloads.len();

            let mut removed = 0;
            let mut failed = 0;
            let mut deleted_files = 0;
            let mut failed_file_deletions = 0;
            let mut history_failures = 0;

            for download in pending.downloads {
                let current_status = state
                    .downloads()
                    .iter()
                    .find(|current| current.gid == download.gid)
                    .map(|current| current.status)
                    .unwrap_or(download.status);

                let result = if pending.delete_files {
                    backend
                        .remove_download_and_delete_files(&download.gid, &current_status)
                        .map(|report| (report.deleted_files, report.failed_files))
                } else {
                    backend
                        .remove_download(&download.gid, &current_status)
                        .map(|()| (0, 0))
                };

                match result {
                    Ok((deleted, deletion_failures)) => {
                        removed += 1;
                        deleted_files += deleted;
                        failed_file_deletions += deletion_failures;

                        if let Err(error) = state.remove_download(&download.gid) {
                            logging::error(&format!(
                                "aria2 removal succeeded but local state update failed for {}: {error}",
                                download.gid
                            ));
                        }

                        if let Err(error) =
                            history.mark_removed(&download.gid, deleted, deletion_failures)
                        {
                            history_failures += 1;
                            logging::error(&format!(
                                "Download {} was removed but its history update failed: {error}",
                                download.gid
                            ));
                        }
                    }

                    Err(error) => {
                        failed += 1;
                        logging::error(&format!(
                            "Download removal failed for {}: {error}",
                            download.gid
                        ));
                    }
                }
            }

            let noun = if total == 1 { "download" } else { "downloads" };

            let mut message = format!("Removed {removed}/{total} {noun}");

            if pending.delete_files {
                message.push_str(&format!("; {deleted_files} file(s) deleted"));
            } else {
                message.push_str("; files kept");
            }

            if failed > 0 {
                message.push_str(&format!("; {failed} removal(s) failed"));
            }

            if failed_file_deletions > 0 {
                message.push_str(&format!(
                    "; {} file deletion(s) failed",
                    failed_file_deletions
                ));
            }

            if history_failures > 0 {
                message.push_str(&format!("; {} history update(s) failed", history_failures));
            }

            ui.status_message = message;
            ui.pending_removal = None;
            ui.redraw_needed = true;
        }

        KeyCode::Esc | KeyCode::Char('n') | KeyCode::Char('N') => {
            ui.pending_removal = None;
            ui.status_message = String::from("Removal cancelled");
            ui.redraw_needed = true;
        }

        _ => {}
    }
}
