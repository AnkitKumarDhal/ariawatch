use super::super::state::LoopState;
use crate::{app_state::AppState, backend::DownloadBackend, history::HistoryStore, logging};
use crossterm::event::{KeyCode, KeyEvent};
use std::collections::HashSet;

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

            let pending_gids = pending
                .downloads
                .iter()
                .map(|download| download.gid.clone())
                .collect::<HashSet<_>>();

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

            let completed_batch_groups = state
                .active_batch_groups()
                .filter(|group| {
                    group
                        .child_gids
                        .iter()
                        .any(|gid| pending_gids.contains(gid))
                })
                .filter(|group| {
                    group.child_gids.iter().all(|gid| {
                        !state
                            .downloads()
                            .iter()
                            .any(|download| download.gid == *gid)
                    })
                })
                .map(|group| (group.id, group.name.clone()))
                .collect::<Vec<_>>();

            let mut archived_groups = 0;

            for (batch_id, batch_name) in completed_batch_groups {
                match history.mark_batch_group_removed(batch_id) {
                    Ok(()) => {
                        archived_groups += 1;
                        logging::info(&format!(
                            "Archived empty batch group {batch_id}: {batch_name}"
                        ));
                    }
                    Err(error) => {
                        history_failures += 1;
                        logging::error(&format!(
                            "Could not archive batch group {batch_name}: {error}"
                        ));
                    }
                }
            }

            if archived_groups > 0 {
                match history.list_batch_groups() {
                    Ok(groups) => state.replace_batch_groups(groups),
                    Err(error) => {
                        history_failures += 1;
                        logging::error(&format!(
                            "Could not reload batch groups after removal: {error}"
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

            if archived_groups > 0 {
                message.push_str(&format!("; {archived_groups} batch group(s) archived"));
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
