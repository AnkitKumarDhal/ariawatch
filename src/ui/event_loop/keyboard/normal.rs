use super::{super::state::LoopState, operation_feedback};
use crate::{
    app_state::{AppState, QueueGroup},
    backend::DownloadBackend,
    domain::status::Status,
    history::HistoryStore,
    logging,
    ui::{
        AddDownloadForm, ExitChoice, PendingRemoval, PendingRemovalItem, SourcePreview,
        event_loop::DashboardPane,
    },
};
use crossterm::event::{KeyCode, KeyEvent};
use ratatui::style::Style;
use ratatui_textarea::TextArea;

fn operation_targets(state: &AppState) -> Vec<(String, Status)> {
    if state.marked_count() > 0 {
        return state
            .marked_downloads()
            .map(|download| (download.gid.clone(), download.status))
            .collect();
    }

    let Some(selected) = state.selected_download() else {
        return Vec::new();
    };

    vec![(selected.gid.clone(), selected.status)]
}

fn pause_resume_targets(state: &AppState, backend: &dyn DownloadBackend, pause: bool) -> String {
    let targets = operation_targets(state);

    if targets.is_empty() {
        return if state.selected_batch_group().is_some() {
            String::from("Select a batch child for individual pause/resume")
        } else {
            String::from("No download selected")
        };
    }

    let total = targets.len();
    let mut succeeded = 0;
    let mut skipped = 0;
    let mut failed = 0;

    for (gid, status) in targets {
        let result = if pause {
            if status.is_active() || status == Status::Waiting {
                backend.pause_download(&gid)
            } else {
                skipped += 1;
                continue;
            }
        } else if status == Status::Paused {
            backend.resume_download(&gid)
        } else {
            skipped += 1;
            continue;
        };

        match result {
            Ok(()) => succeeded += 1,
            Err(error) => {
                failed += 1;
                logging::error(&format!(
                    "Could not {} download {gid}: {error}",
                    if pause { "pause" } else { "resume" }
                ));
            }
        }
    }

    let action = if pause { "Paused" } else { "Resumed" };
    let noun = if total == 1 { "download" } else { "downloads" };

    let mut message = format!("{action} {succeeded}/{total} {noun}");

    if skipped > 0 {
        message.push_str(&format!("; {skipped} skipped"));
    }

    if failed > 0 {
        message.push_str(&format!("; {failed} failed (see logs)"));
    }

    message
}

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

        KeyCode::Enter if ui.focused_pane == DashboardPane::Queue => {
            let selected_batch = state
                .selected_batch_group()
                .map(|group| (group.id, group.name.clone()));

            if let Some((group_id, group_name)) = selected_batch {
                let collapsed = state.toggle_batch_group(group_id);
                let action = if collapsed { "Collapsed" } else { "Expanded" };
                ui.status_message = format!("{action} batch '{group_name}'");
                ui.redraw_needed = true;
            }
        }

        KeyCode::Down | KeyCode::Char('j') if ui.focused_pane == DashboardPane::Filters => {
            state.select_next_filter();
            ui.redraw_needed = true;
        }

        KeyCode::Up | KeyCode::Char('k') if ui.focused_pane == DashboardPane::Filters => {
            state.select_previous_filter();
            ui.redraw_needed = true;
        }

        KeyCode::Left if ui.focused_pane == DashboardPane::Inspector => {
            ui.cycle_inspector_tab(true);
            ui.redraw_needed = true;
        }

        KeyCode::Right if ui.focused_pane == DashboardPane::Inspector => {
            ui.cycle_inspector_tab(false);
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

        KeyCode::Char(' ') if ui.focused_pane == DashboardPane::Queue => {
            let selected_gid = state
                .selected_download()
                .map(|download| download.gid.clone());

            if let Some(gid) = selected_gid {
                let marked = state.toggle_mark(&gid).unwrap_or(false);
                ui.status_message = if marked {
                    String::from("Marked download")
                } else {
                    String::from("Unmarked download")
                };
            } else if state.selected_batch_group().is_some() {
                ui.status_message = String::from("Select a batch child to mark it individually");
            } else {
                ui.status_message = String::from("No download selected");
            }

            ui.redraw_needed = true
        }

        KeyCode::Char('u') if ui.focused_pane == DashboardPane::Queue => {
            let count = state.marked_count();
            state.clear_marks();

            ui.status_message = if count == 0 {
                String::from("No marked downloads")
            } else {
                format!("Cleared marks from {count} download(s)")
            };

            ui.redraw_needed = true;
        }

        KeyCode::Char('s') if ui.focused_pane == DashboardPane::Queue => {
            state.cycle_sort_mode(false);
            ui.status_message = format!("Sort: {}", state.sort_mode().label());
            ui.redraw_needed = true;
        }

        KeyCode::Char('S') if ui.focused_pane == DashboardPane::Queue => {
            state.cycle_sort_mode(true);
            ui.status_message = format!("Sort: {}", state.sort_mode().label());
            ui.redraw_needed = true;
        }

        KeyCode::Char('/') if ui.focused_pane == DashboardPane::Queue => {
            let mut input = TextArea::new(vec![state.search_query().to_owned()]);
            input.set_cursor_line_style(Style::default());

            ui.search_input = Some(input);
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
            ui.add_input = Some(AddDownloadForm::new(ui.download_defaults.clone()));
            ui.source_preview = SourcePreview::empty();
            ui.source_preview_dirty = false;
            ui.redraw_needed = true;
        }

        KeyCode::Char('g') if ui.focused_pane == DashboardPane::Queue => {
            let selected_group = state
                .selected_batch_group()
                .or_else(|| {
                    state
                        .selected_download()
                        .and_then(|download| state.batch_group_for_gid(&download.gid))
                })
                .cloned();

            match selected_group {
                Some(group) => match history.mark_batch_group_removed(group.id) {
                    Ok(()) => match history.list_batch_groups() {
                        Ok(groups) => {
                            state.replace_batch_groups(groups);
                            ui.status_message = format!(
                                "Ungrouped '{}'; downloads remain in the queue",
                                group.name
                            );
                        }
                        Err(error) => {
                            logging::error(&format!(
                                "Batch group was archived but could not be reloaded: {error}"
                            ));
                            ui.status_message =
                                String::from("Group archived; queue refresh failed (see logs)");
                        }
                    },
                    Err(error) => {
                        logging::error(&format!("Could not ungroup batch: {error}"));
                        ui.status_message = String::from("Could not ungroup batch; see logs");
                    }
                },
                None => {
                    ui.status_message =
                        String::from("Select a download belonging to a batch group first");
                }
            }

            ui.redraw_needed = true;
        }

        KeyCode::Char('p') => {
            ui.status_message = pause_resume_targets(state, backend, true);
            ui.redraw_needed = true;
        }

        KeyCode::Char('r') => {
            ui.status_message = pause_resume_targets(state, backend, false);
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
            } else {
                let mut downloads = operation_targets(state)
                    .into_iter()
                    .filter_map(|(gid, status)| {
                        state
                            .downloads()
                            .iter()
                            .find(|download| download.gid == gid)
                            .map(|download| PendingRemovalItem {
                                gid,
                                name: download.name.clone(),
                                status,
                            })
                    })
                    .collect::<Vec<_>>();

                if downloads.is_empty()
                    && let Some(download) = state.selected_download()
                {
                    downloads.push(PendingRemovalItem {
                        gid: download.gid.clone(),
                        name: download.name.clone(),
                        status: download.status,
                    });
                }

                if downloads.is_empty() && state.selected_batch_group().is_some() {
                    ui.status_message = String::from("Select a batch child for individual removal")
                } else if downloads.is_empty() {
                    ui.status_message = String::from("No download selected")
                } else {
                    ui.pending_removal = Some(PendingRemoval {
                        downloads,
                        delete_files,
                    });
                }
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

                None => {
                    ui.status_message = if state.selected_batch_group().is_some() {
                        String::from("Select a batch child to inspect its files")
                    } else {
                        String::from("No download selected")
                    }
                }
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

#[cfg(test)]
mod tests {
    use super::operation_targets;
    use crate::{
        app_state::AppState,
        domain::{batch::BatchGroup, download::Download, status::Status},
    };

    fn make_download(gid: &str, status: Status) -> Download {
        Download {
            gid: gid.to_owned(),
            name: format!("{gid}.zip"),
            size: 1024,
            downloaded: 0,
            speed: 0,
            status,
            files: Vec::new(),
            torrent: None,
            directory: None,
            source_url: None,
            error_message: None,
        }
    }

    #[test]
    fn batch_child_operations_target_only_selected_child() {
        let mut state = AppState::new();

        state.replace_batch_groups(vec![BatchGroup {
            id: 1,
            name: String::from("test-batch"),
            created_at: String::from("2026-12-25 12:00:00"),
            removed_at: None,
            child_gids: vec![String::from("active"), String::from("paused")],
        }]);

        state
            .add_download(make_download("active", Status::Active))
            .unwrap();

        state
            .add_download(make_download("paused", Status::Paused))
            .unwrap();

        // The batch parent is not an individual download.
        assert!(operation_targets(&state).is_empty());

        // Selecting the first child targets only that child.
        state.select_next();

        assert_eq!(
            operation_targets(&state),
            vec![(String::from("active"), Status::Active)]
        );

        // Selecting the second child also targets only that child.
        state.select_next();

        assert_eq!(
            operation_targets(&state),
            vec![(String::from("paused"), Status::Paused)]
        );
    }
}
