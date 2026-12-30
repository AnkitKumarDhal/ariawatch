mod download_table;
mod footer;
mod header;
mod more_info;
use super::{
    PendingRemoval,
    dialogs::{
        draw_add_dialog, draw_exit_dialog, draw_history_dialog, draw_remove_dialog,
        draw_torrent_prep_dialog, draw_torrent_selection_dialog,
    },
};
use crate::{
    app_state::AppState,
    history::HistoryEntry,
    logging::SessionLogEntry,
    ui::{
        AddDownloadForm, DirectoryPicker, InspectorTab, SourcePreview, Theme, TorrentPreparation,
        TorrentSelection,
        dialogs::{
            dim_background, draw_directory_picker_dialog, draw_download_files_dialog,
            draw_help_dialog, draw_search_dialog,
        },
    },
};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout},
    widgets::TableState,
};
use ratatui_textarea::TextArea;

pub(super) struct DrawContext<'a> {
    pub(super) state: &'a AppState,
    pub(super) status_message: &'a str,
    pub(super) managed_mode: bool,
    pub(super) show_exit_dialog: bool,
    pub(super) show_help_dialog: bool,
    pub(super) selected_exit_option: usize,
    pub(super) add_input: Option<&'a AddDownloadForm>,
    pub(super) source_preview: &'a SourcePreview,
    pub(super) pending_removal: Option<&'a PendingRemoval>,
    pub(super) history_entries: Option<&'a [HistoryEntry]>,
    pub(super) queue_table_state: &'a mut TableState,
    pub(super) history_table_state: &'a mut TableState,
    pub(super) torrent_selection: Option<&'a TorrentSelection>,
    pub(super) torrent_preparation: Option<&'a TorrentPreparation>,
    pub(super) show_file_list: bool,
    pub(super) file_list_selection: usize,
    pub(super) search_input: Option<&'a TextArea<'static>>,
    pub(super) queue_filter_focused: bool,
    pub(super) queue_focused: bool,
    pub(super) inspector_focused: bool,
    pub(super) inspector_file_selection: usize,
    pub(super) inspector_tab: InspectorTab,
    pub(super) directory_picker: Option<&'a mut DirectoryPicker>,
    pub(super) theme: &'a Theme,
    pub(super) session_log: &'a [SessionLogEntry],
    pub(super) session_log_scroll: usize,
}

// public function to draw the TUI
pub(super) fn draw(frame: &mut Frame<'_>, context: DrawContext<'_>) {
    let DrawContext {
        state,
        status_message,
        managed_mode,
        show_exit_dialog,
        show_help_dialog,
        selected_exit_option,
        add_input,
        source_preview,
        pending_removal,
        history_entries,
        queue_table_state,
        history_table_state,
        torrent_selection,
        torrent_preparation,
        show_file_list,
        search_input,
        file_list_selection,
        queue_filter_focused,
        queue_focused,
        inspector_focused,
        inspector_file_selection,
        inspector_tab,
        directory_picker,
        theme,
        session_log,
        session_log_scroll,
    } = context;

    // different heights for torrent and normal DDLs
    let info_height = match state.selected_download() {
        Some(download) if download.files.len() > 1 => 13,
        Some(download) if download.torrent.is_some() => 12,
        _ => 10,
    };

    // 4 sections for the TUI
    let sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(0),
            Constraint::Length(info_height),
            Constraint::Length(1),
        ])
        .split(frame.area());

    header::draw(frame, sections[0], state, theme); // Header content
    download_table::draw(
        frame,
        sections[1],
        state,
        queue_filter_focused,
        queue_focused,
        queue_table_state,
        theme,
    ); // Download table content

    // now comes the "more info" box on the download
    // the reason i call it the "more info" box is because i have no clue what its actually called :3
    more_info::draw(
        frame,
        sections[2],
        more_info::InspectorDrawContext {
            state,
            focused: inspector_focused,
            inspector_tab,
            selected_file_index: inspector_file_selection,
            session_log,
            session_log_scroll,
            theme,
        },
    );
    footer::draw(
        frame,
        sections[3],
        status_message,
        session_log.len(),
        managed_mode,
        theme,
    ); // Footer content

    let modal_open = show_exit_dialog
        || show_help_dialog
        || add_input.is_some()
        || directory_picker.is_some()
        || pending_removal.is_some()
        || history_entries.is_some()
        || torrent_selection.is_some()
        || torrent_preparation.is_some()
        || search_input.is_some()
        || show_file_list;

    if modal_open {
        dim_background(frame);
    }

    if show_exit_dialog {
        draw_exit_dialog(frame, selected_exit_option, theme);
    }

    if let Some(input) = add_input {
        draw_add_dialog(frame, input, source_preview, theme);
    }

    if let Some(picker) = directory_picker {
        draw_directory_picker_dialog(frame, picker, theme);
    }

    if let Some(input) = search_input {
        draw_search_dialog(frame, input, theme);
    }

    if let Some(pending) = pending_removal {
        let download_names = pending
            .downloads
            .iter()
            .take(3)
            .map(|download| download.name.clone())
            .collect::<Vec<_>>();

        draw_remove_dialog(
            frame,
            pending.downloads.len(),
            &download_names,
            pending.delete_files,
            theme,
        );
    }

    if let Some(entries) = history_entries {
        draw_history_dialog(frame, entries, history_table_state, theme);
    }

    if let Some(selection) = torrent_selection {
        draw_torrent_selection_dialog(frame, selection, theme);
    }

    if let Some(preparation) = torrent_preparation {
        draw_torrent_prep_dialog(frame, preparation, theme);
    }

    if show_file_list && let Some(download) = state.selected_download() {
        draw_download_files_dialog(frame, download, file_list_selection, theme);
    }

    if show_help_dialog {
        draw_help_dialog(frame, managed_mode, theme);
    }
}
