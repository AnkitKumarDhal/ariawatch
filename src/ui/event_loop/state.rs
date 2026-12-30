use crate::{
    app_state::AppState,
    aria2::DownloadDefaults,
    history::HistoryEntry,
    logging,
    ui::{
        AddDownloadForm, DirectoryPicker, InspectorTab, PendingRemoval, SourcePreview,
        TorrentPreparation, TorrentSelection,
    },
};
use ratatui::widgets::TableState;
use ratatui_textarea::TextArea;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DashboardPane {
    Queue,
    Filters,
    Inspector,
}

pub(super) struct LoopState {
    pub(super) status_message: String,
    pub(super) redraw_needed: bool,
    pub(super) show_exit_dialog: bool,
    pub(super) selected_exit_option: usize,
    pub(super) add_input: Option<AddDownloadForm>,
    pub(super) source_preview: SourcePreview,
    pub(super) source_preview_dirty: bool,
    pub(super) source_preview_generation: u64,
    pub(super) pending_torrent_selection: Option<TorrentSelection>,
    pub(super) pending_torrent_preparation: Option<TorrentPreparation>,
    pub(super) pending_removal: Option<PendingRemoval>,
    pub(super) history_view: Option<Vec<HistoryEntry>>,
    pub(super) queue_table_state: TableState,
    pub(super) history_table_state: TableState,
    pub(super) search_input: Option<TextArea<'static>>,
    pub(super) show_file_list: bool,
    pub(super) file_list_selection: usize,
    pub(super) focused_pane: DashboardPane,
    pub(super) filter_sidebar_visible: bool,
    pub(super) inspector_file_selection: usize,
    pub(super) directory_picker: Option<DirectoryPicker>,
    pub(super) download_defaults: DownloadDefaults,
    pub(super) show_help_dialog: bool,
    pub(super) inspector_tab: InspectorTab,
    pub(super) session_log_scroll: usize,
    last_logged_status_message: Option<String>,
    inspector_file_gid: Option<String>,
}

impl LoopState {
    pub(super) fn new() -> Self {
        Self {
            status_message: String::from("Starting live monitor"),
            redraw_needed: true,
            show_exit_dialog: false,
            selected_exit_option: 0,
            add_input: None,
            source_preview: SourcePreview::empty(),
            source_preview_dirty: false,
            source_preview_generation: 0,
            pending_torrent_selection: None,
            pending_torrent_preparation: None,
            pending_removal: None,
            history_view: None,
            queue_table_state: TableState::default(),
            history_table_state: TableState::default(),
            search_input: None,
            show_file_list: false,
            file_list_selection: 0,
            focused_pane: DashboardPane::Queue,
            filter_sidebar_visible: false,
            inspector_file_selection: 0,
            inspector_file_gid: None,
            directory_picker: None,
            download_defaults: DownloadDefaults::default(),
            show_help_dialog: false,
            inspector_tab: InspectorTab::Overview,
            session_log_scroll: 0,
            last_logged_status_message: None,
        }
    }

    pub(super) fn focus_next_pane(&mut self) {
        self.focused_pane = match self.focused_pane {
            DashboardPane::Queue if self.filter_sidebar_visible => DashboardPane::Filters,
            DashboardPane::Queue => DashboardPane::Inspector,
            DashboardPane::Filters => DashboardPane::Inspector,
            DashboardPane::Inspector => DashboardPane::Queue,
        };
    }

    pub(super) fn focus_previous_pane(&mut self) {
        self.focused_pane = match self.focused_pane {
            DashboardPane::Queue => DashboardPane::Inspector,
            DashboardPane::Filters => DashboardPane::Queue,
            DashboardPane::Inspector if self.filter_sidebar_visible => DashboardPane::Filters,
            DashboardPane::Inspector => DashboardPane::Queue,
        };
    }

    pub(super) fn sync_inspector_section(&mut self, state: &AppState) {
        let selected_gid = state
            .selected_download()
            .map(|download| download.gid.clone());

        if self.inspector_file_gid != selected_gid {
            self.inspector_file_gid = selected_gid;
            self.inspector_file_selection = 0;
        }

        let file_count = state
            .selected_download()
            .map(|download| download.files.len())
            .unwrap_or(0);

        self.inspector_file_selection = self
            .inspector_file_selection
            .min(file_count.saturating_sub(1));
    }

    pub(super) fn move_inspector_files(&mut self, state: &AppState, forward: bool) {
        self.sync_inspector_section(state);

        let file_count = state
            .selected_download()
            .map(|download| download.files.len())
            .unwrap_or(0);

        if file_count < 2 {
            return;
        }

        self.inspector_file_selection = if forward {
            (self.inspector_file_selection + 1) % file_count
        } else if self.inspector_file_selection == 0 {
            file_count - 1
        } else {
            self.inspector_file_selection - 1
        };
    }

    pub(super) fn move_inspector_files_by(
        &mut self,
        state: &AppState,
        steps: usize,
        forward: bool,
    ) {
        self.sync_inspector_section(state);

        let file_count = state
            .selected_download()
            .map(|download| download.files.len())
            .unwrap_or(0);

        self.inspector_file_selection =
            crate::ui::page_selection(self.inspector_file_selection, file_count, steps, forward);
    }

    pub(super) fn set_filter_sidebar_visible(&mut self, visible: bool) {
        self.filter_sidebar_visible = visible;

        if !visible && self.focused_pane == DashboardPane::Filters {
            self.focused_pane = DashboardPane::Queue;
        }
    }

    pub(super) fn cycle_inspector_tab(&mut self, reverse: bool) {
        let current = InspectorTab::ALL
            .iter()
            .position(|tab| *tab == self.inspector_tab)
            .unwrap_or(0);

        let next = if reverse {
            (current + InspectorTab::ALL.len() - 1) % InspectorTab::ALL.len()
        } else {
            (current + 1) % InspectorTab::ALL.len()
        };

        self.inspector_tab = InspectorTab::ALL[next];
    }

    pub(super) fn capture_status_message(&mut self) {
        if self.last_logged_status_message.as_deref() == Some(self.status_message.as_str()) {
            return;
        }

        logging::session_message(&self.status_message);
        self.last_logged_status_message = Some(self.status_message.clone());
    }

    pub(super) fn scroll_session_log_up(&mut self, rows: usize, max_scroll: usize) {
        self.session_log_scroll = self.session_log_scroll.saturating_add(rows).min(max_scroll);
    }

    pub(super) fn scroll_session_log_down(&mut self, rows: usize) {
        self.session_log_scroll = self.session_log_scroll.saturating_sub(rows);
    }

    pub(super) fn scroll_session_log_to_top(&mut self, max_scroll: usize) {
        self.session_log_scroll = max_scroll;
    }

    pub(super) fn scroll_session_log_to_bottom(&mut self) {
        self.session_log_scroll = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::{DashboardPane, LoopState};
    use crate::{
        app_state::AppState,
        domain::{
            download::{Download, DownloadFile},
            status::Status,
        },
        ui::InspectorTab,
    };

    fn state_with_multiple_files() -> AppState {
        let mut state = AppState::new();

        state
            .add_download(Download {
                gid: String::from("0123456789abcdef"),
                name: String::from("Example Torrent"),
                size: 3072,
                downloaded: 1024,
                speed: 128,
                status: Status::Active,
                files: vec![
                    DownloadFile {
                        path: String::from("/downloads/one.mkv"),
                        size: 1024,
                        downloaded: 512,
                    },
                    DownloadFile {
                        path: String::from("/downloads/two.mkv"),
                        size: 2048,
                        downloaded: 512,
                    },
                    DownloadFile {
                        path: String::from("/downloads/three.mkv"),
                        size: 4096,
                        downloaded: 0,
                    },
                ],
                torrent: None,
                directory: Some(String::from("/downloads")),
                source_url: None,
                error_message: None,
            })
            .unwrap();

        state
    }

    #[test]
    fn pane_focus_cycles_when_filter_sidebar_is_visible() {
        let mut state = LoopState::new();
        state.filter_sidebar_visible = true;

        state.focus_next_pane();
        assert_eq!(state.focused_pane, DashboardPane::Filters);

        state.focus_next_pane();
        assert_eq!(state.focused_pane, DashboardPane::Inspector);

        state.focus_next_pane();
        assert_eq!(state.focused_pane, DashboardPane::Queue);
    }

    #[test]
    fn pane_focus_skips_hidden_filter_sidebar() {
        let mut state = LoopState::new();

        state.focus_next_pane();
        assert_eq!(state.focused_pane, DashboardPane::Inspector);

        state.focus_next_pane();
        assert_eq!(state.focused_pane, DashboardPane::Queue);
    }

    #[test]
    fn reverse_pane_navigation_works() {
        let mut state = LoopState::new();
        state.filter_sidebar_visible = true;

        state.focus_previous_pane();
        assert_eq!(state.focused_pane, DashboardPane::Inspector);

        state.focus_previous_pane();
        assert_eq!(state.focused_pane, DashboardPane::Filters);

        state.focus_previous_pane();
        assert_eq!(state.focused_pane, DashboardPane::Queue);
    }

    #[test]
    fn inspector_file_selection_moves_and_wraps() {
        let app = state_with_multiple_files();
        let mut ui = LoopState::new();

        ui.sync_inspector_section(&app);

        assert_eq!(ui.inspector_file_selection, 0);

        ui.move_inspector_files(&app, true);
        assert_eq!(ui.inspector_file_selection, 1);

        ui.move_inspector_files(&app, true);
        assert_eq!(ui.inspector_file_selection, 2);

        ui.move_inspector_files(&app, true);
        assert_eq!(ui.inspector_file_selection, 0);

        ui.move_inspector_files(&app, false);
        assert_eq!(ui.inspector_file_selection, 2);
    }

    #[test]
    fn inspector_file_selection_resets_when_download_changes() {
        let mut app = state_with_multiple_files();
        let mut ui = LoopState::new();

        ui.move_inspector_files(&app, true);
        ui.move_inspector_files(&app, true);

        assert_eq!(ui.inspector_file_selection, 2);

        app.select_next();
        app.add_download(Download {
            gid: String::from("fedcba9876543210"),
            name: String::from("Another Torrent"),
            size: 1024,
            downloaded: 0,
            speed: 0,
            status: Status::Waiting,
            files: vec![DownloadFile {
                path: String::from("/downloads/another.mkv"),
                size: 1024,
                downloaded: 0,
            }],
            torrent: None,
            directory: Some(String::from("/downloads")),
            source_url: None,
            error_message: None,
        })
        .unwrap();

        app.select_next();
        ui.sync_inspector_section(&app);

        assert_eq!(ui.inspector_file_selection, 0);
    }

    #[test]
    fn hiding_filter_sidebar_returns_focus_to_queue() {
        let mut state = LoopState::new();

        state.set_filter_sidebar_visible(true);
        state.focus_next_pane();

        assert_eq!(state.focused_pane, DashboardPane::Filters);

        state.set_filter_sidebar_visible(false);

        assert_eq!(state.focused_pane, DashboardPane::Queue);
    }

    #[test]
    fn inspector_tab_navigation_cycles_and_wraps() {
        let mut ui = LoopState::new();

        assert_eq!(ui.inspector_tab, InspectorTab::Overview);

        ui.cycle_inspector_tab(false);
        assert_eq!(ui.inspector_tab, InspectorTab::Files);

        ui.cycle_inspector_tab(false);
        assert_eq!(ui.inspector_tab, InspectorTab::SessionLog);

        ui.cycle_inspector_tab(false);
        assert_eq!(ui.inspector_tab, InspectorTab::Overview);
    }

    #[test]
    fn inspector_tab_navigation_works_in_reverse() {
        let mut ui = LoopState::new();

        ui.cycle_inspector_tab(true);
        assert_eq!(ui.inspector_tab, InspectorTab::SessionLog);

        ui.cycle_inspector_tab(true);
        assert_eq!(ui.inspector_tab, InspectorTab::Files);

        ui.cycle_inspector_tab(true);
        assert_eq!(ui.inspector_tab, InspectorTab::Overview);
    }

    #[test]
    fn session_log_scroll_moves_and_clamps() {
        let mut ui = LoopState::new();

        ui.scroll_session_log_up(4, 6);
        assert_eq!(ui.session_log_scroll, 4);

        ui.scroll_session_log_up(4, 6);
        assert_eq!(ui.session_log_scroll, 6);

        ui.scroll_session_log_down(2);
        assert_eq!(ui.session_log_scroll, 4);

        ui.scroll_session_log_to_top(6);
        assert_eq!(ui.session_log_scroll, 6);

        ui.scroll_session_log_to_bottom();
        assert_eq!(ui.session_log_scroll, 0);
    }

    #[test]
    fn inspector_file_page_navigation_clamps() {
        let app = state_with_multiple_files();
        let mut ui = LoopState::new();

        ui.move_inspector_files_by(&app, 2, true);
        assert_eq!(ui.inspector_file_selection, 2);

        ui.move_inspector_files_by(&app, 2, true);
        assert_eq!(ui.inspector_file_selection, 2);

        ui.move_inspector_files_by(&app, 2, false);
        assert_eq!(ui.inspector_file_selection, 0);
    }
}
