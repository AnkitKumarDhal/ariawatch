use ratatui_textarea::TextArea;

use crate::{
    history::HistoryEntry,
    ui::{PendingRemoval, TorrentPreparation, TorrentSelection},
};

pub(super) struct LoopState {
    pub(super) status_message: String,
    pub(super) redraw_needed: bool,
    pub(super) show_exit_dialog: bool,
    pub(super) selected_exit_option: usize,
    pub(super) add_input: Option<TextArea<'static>>,
    pub(super) pending_torrent_selection: Option<TorrentSelection>,
    pub(super) pending_torrent_preparation: Option<TorrentPreparation>,
    pub(super) pending_removal: Option<PendingRemoval>,
    pub(super) history_view: Option<Vec<HistoryEntry>>,
    pub(super) history_selection: usize,
    pub(super) show_file_list: bool,
    pub(super) file_list_selection: usize,
    pub(super) queue_filter_focused: bool,
}

impl LoopState {
    pub(super) fn new() -> Self {
        Self {
            status_message: String::from("Starting live monitor"),
            redraw_needed: true,
            show_exit_dialog: false,
            selected_exit_option: 0,
            add_input: None,
            pending_torrent_selection: None,
            pending_torrent_preparation: None,
            pending_removal: None,
            history_view: None,
            history_selection: 0,
            show_file_list: false,
            file_list_selection: 0,
            queue_filter_focused: false,
        }
    }
}
