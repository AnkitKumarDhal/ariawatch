// Renders the actual UI and terminal input
mod dialogs;
mod directory_picker;
mod event_loop;
mod formatting;
mod render;
mod source_preview;
mod theme;
use crate::{
    app_state::AppState,
    aria2::{DownloadOptions, TorrentFile},
    backend::DownloadBackend,
    config::ThemeConfig,
    domain::status::Status,
    history::HistoryStore,
    monitor::MonitorUpdate,
};
use crossterm::{
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use directory_picker::{DirectoryPicker, PickerMode};
use ratatui::{
    Terminal,
    backend::CrosstermBackend,
    style::{Modifier, Style},
};
use ratatui_textarea::TextArea;
use source_preview::{LinkCheckResult, SourcePreview, SourcePreviewState};
use std::{
    io,
    sync::{Arc, mpsc::Receiver},
    time::{Duration, Instant},
};
use theme::Theme;

// this is for the choice of how to exit the applciation
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExitChoice {
    LeaveRunning,
    StopController,
}

// this is the struct that stores the details of the download that was requested to be removed
#[derive(Debug, Clone)]
struct PendingRemovalItem {
    gid: String,
    name: String,
    status: Status,
}

#[derive(Debug, Clone)]
struct PendingRemoval {
    downloads: Vec<PendingRemovalItem>,
    delete_files: bool,
}

pub(super) struct AddDownloadForm {
    source: TextArea<'static>,
    destination: TextArea<'static>,
    max_download_limit: TextArea<'static>,
    max_connections_per_server: TextArea<'static>,
    output_filename: TextArea<'static>,
    active_field: usize,
}

impl Default for AddDownloadForm {
    fn default() -> Self {
        let mut source = TextArea::default();
        let mut destination = TextArea::default();
        let mut max_download_limit = TextArea::default();
        let mut max_connections_per_server = TextArea::default();
        let mut output_filename = TextArea::default();

        source.set_cursor_line_style(ratatui::style::Style::default());
        destination.set_cursor_line_style(ratatui::style::Style::default());
        max_download_limit.set_cursor_line_style(ratatui::style::Style::default());
        max_connections_per_server.set_cursor_line_style(ratatui::style::Style::default());
        output_filename.set_cursor_line_style(ratatui::style::Style::default());

        let mut form = Self {
            source,
            destination,
            max_download_limit,
            max_connections_per_server,
            output_filename,
            active_field: 0,
        };

        form.update_cursor_styles();
        form
    }
}

impl AddDownloadForm {
    pub(super) fn source(&self) -> &str {
        self.source
            .lines()
            .first()
            .map(String::as_str)
            .unwrap_or("")
    }

    pub(super) fn destination(&self) -> &str {
        self.destination
            .lines()
            .first()
            .map(String::as_str)
            .unwrap_or("")
    }

    pub(super) fn max_download_limit(&self) -> &str {
        self.max_download_limit
            .lines()
            .first()
            .map(String::as_str)
            .unwrap_or("")
    }

    pub(super) fn source_input(&self) -> &TextArea<'static> {
        &self.source
    }

    pub(super) fn destination_input(&self) -> &TextArea<'static> {
        &self.destination
    }

    pub(super) fn speed_input(&self) -> &TextArea<'static> {
        &self.max_download_limit
    }

    pub(super) fn active_input_mut(&mut self) -> &mut TextArea<'static> {
        match self.active_field {
            0 => &mut self.source,
            1 => &mut self.destination,
            2 => &mut self.max_download_limit,
            3 => &mut self.max_connections_per_server,
            _ => &mut self.output_filename,
        }
    }

    pub(super) fn focused_field(&self) -> usize {
        self.active_field
    }

    pub(super) fn cycle_focus(&mut self, reverse: bool) {
        self.active_field = if reverse {
            (self.active_field + 4) % 5
        } else {
            (self.active_field + 1) % 5
        };

        self.update_cursor_styles();
    }

    pub(super) fn set_destination(&mut self, directory: &str) {
        let mut input = TextArea::default();
        input.set_cursor_line_style(ratatui::style::Style::default());
        input.insert_str(directory);

        self.destination = input;
        self.update_cursor_styles();
    }

    pub(super) fn max_connections_per_server(&self) -> &str {
        self.max_connections_per_server
            .lines()
            .first()
            .map(String::as_str)
            .unwrap_or("")
    }

    pub(super) fn connection_input(&self) -> &TextArea<'static> {
        &self.max_connections_per_server
    }

    pub(super) fn set_source(&mut self, source: &str) {
        let mut input = TextArea::default();
        input.set_cursor_line_style(ratatui::style::Style::default());
        input.insert_str(source);
        self.source = input;
        self.update_cursor_styles();
    }

    pub(super) fn output_filename(&self) -> &str {
        self.output_filename
            .lines()
            .first()
            .map(String::as_str)
            .unwrap_or("")
    }

    pub(super) fn filename_input(&self) -> &TextArea<'static> {
        &self.output_filename
    }

    fn update_cursor_styles(&mut self) {
        let hidden = Style::default();
        let visible = Style::default().add_modifier(Modifier::REVERSED);

        self.source.set_cursor_style(if self.active_field == 0 {
            visible
        } else {
            hidden
        });

        self.destination
            .set_cursor_style(if self.active_field == 1 {
                visible
            } else {
                hidden
            });

        self.max_download_limit
            .set_cursor_style(if self.active_field == 2 {
                visible
            } else {
                hidden
            });

        self.max_connections_per_server
            .set_cursor_style(if self.active_field == 3 {
                visible
            } else {
                hidden
            });

        self.output_filename
            .set_cursor_style(if self.active_field == 4 {
                visible
            } else {
                hidden
            });
    }
}

// identifies the kind of torrent is currently being prepped
#[derive(Debug, Clone, Copy)]
pub(super) enum TorrentPreparationSource {
    Magnet,
    LocalFile,
}

// holds the info needed to display the ongoing torrent prep
pub(super) struct TorrentPreparation {
    source: TorrentPreparationSource,
    started_at: Instant,
    metadata_gid: Option<String>,
}

// this one describes waht the worker is currently doing with the selected torrent
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TorrentSelectionAction {
    Applying,
    Cancelling,
}

// stores the torrent file list and the user's current selection
pub(super) struct TorrentSelection {
    gid: String,
    files: Vec<TorrentFile>,
    cursor: usize,
    action: Option<TorrentSelectionAction>,
    options: DownloadOptions,
}

// Restores terminal state even if the UI exits unexpectedly
struct TerminalGuard {
    active: bool,
}

impl TorrentPreparation {
    pub(super) fn new(source: TorrentPreparationSource) -> Self {
        Self {
            source,
            started_at: Instant::now(),
            metadata_gid: None,
        }
    }

    pub(super) fn source(&self) -> TorrentPreparationSource {
        self.source
    }

    pub(super) fn elapsed(&self) -> Duration {
        self.started_at.elapsed()
    }

    pub(super) fn metadata_gid(&self) -> Option<&str> {
        self.metadata_gid.as_deref()
    }

    pub(super) fn set_metadata_gid(&mut self, gid: String) {
        self.metadata_gid = Some(gid);
    }

    pub(super) fn can_cancel(&self) -> bool {
        matches!(self.source, TorrentPreparationSource::Magnet)
    }
}

impl TorrentSelection {
    pub(super) fn new(gid: String, files: Vec<TorrentFile>, options: DownloadOptions) -> Self {
        Self {
            gid,
            files,
            cursor: 0,
            action: None,
            options,
        }
    }

    pub(super) fn gid(&self) -> &str {
        &self.gid
    }

    pub(super) fn files(&self) -> &[TorrentFile] {
        &self.files
    }

    pub(super) fn cursor(&self) -> usize {
        self.cursor
    }

    pub(super) fn action(&self) -> Option<TorrentSelectionAction> {
        self.action
    }

    pub(super) fn set_action(&mut self, action: Option<TorrentSelectionAction>) {
        self.action = action;
    }

    pub(super) fn selected_count(&self) -> usize {
        self.files.iter().filter(|file| file.selected).count()
    }

    pub(super) fn options(&self) -> &DownloadOptions {
        &self.options
    }

    // returns aria2's file indices, not rust's 0-based vector positions
    pub(super) fn selected_indices(&self) -> Vec<u32> {
        self.files
            .iter()
            .filter(|file| file.selected)
            .map(|file| file.index)
            .collect()
    }

    // moves the cursor up, wrapping at the first file
    pub(super) fn move_previous(&mut self) {
        if self.files.is_empty() {
            return;
        }

        self.cursor = if self.cursor == 0 {
            self.files.len() - 1
        } else {
            self.cursor - 1
        };
    }

    // moves the cursor down, wrapping at the last file
    pub(super) fn move_next(&mut self) {
        if !self.files.is_empty() {
            self.cursor = (self.cursor + 1) % self.files.len()
        }
    }

    // toggles the seelction of the file under the cursor
    pub(super) fn toggle_current(&mut self) {
        if let Some(file) = self.files.get_mut(self.cursor) {
            file.selected = !file.selected;
        }
    }

    // selects or deselects every file
    pub(super) fn set_all(&mut self, selected: bool) {
        for file in &mut self.files {
            file.selected = selected;
        }
    }
}

impl TerminalGuard {
    fn new() -> Self {
        Self { active: true }
    }

    // this one reports cleanup errors
    fn restore(&mut self) -> Result<(), String> {
        let mut errors = Vec::new();

        if let Err(error) = execute!(io::stdout(), crossterm::cursor::Show) {
            errors.push(format!("Coult not restore cursor: {error}"));
        }

        if let Err(error) = execute!(io::stdout(), LeaveAlternateScreen) {
            errors.push(format!("Couldd not leave alternate screen: {error}"));
        }

        if let Err(error) = disable_raw_mode() {
            errors.push(format!("Could not disable raw mode: {error}"));
        }

        if errors.is_empty() {
            self.active = false;
            Ok(())
        } else {
            Err(errors.join("; "))
        }
    }
}

impl Drop for TerminalGuard {
    // this one makes the best-effort attmept if the normal cleanup path didn't finish successfully
    fn drop(&mut self) {
        if !self.active {
            return;
        }

        let _ = execute!(io::stdout(), crossterm::cursor::Show);
        let _ = execute!(io::stdout(), LeaveAlternateScreen);
        let _ = disable_raw_mode();
    }
}

// Function to ope nthe terminal dashboard nad handle keyboard input
pub fn run(
    mut state: AppState,
    updates: Receiver<MonitorUpdate>,
    managed_mode: bool,
    back: &Arc<dyn DownloadBackend>,
    history: &mut HistoryStore,
    theme_config: ThemeConfig,
) -> Result<ExitChoice, String> {
    let theme = Theme::from_config(&theme_config);

    enable_raw_mode().map_err(|error| format!("Could not enable raw mode: {error}"))?;

    let mut stdout = io::stdout();

    if let Err(error) = execute!(stdout, EnterAlternateScreen) {
        let _ = disable_raw_mode();
        return Err(format!("Could not enter Alternate Screen: {error}"));
    }

    let mut terminal_guard = TerminalGuard::new();

    let backend = CrosstermBackend::new(stdout);

    let mut terminal = match Terminal::new(backend) {
        Ok(terminal) => terminal,
        Err(error) => {
            return Err(format!("Could not initialize terminal: {error}"));
        }
    };

    let app_result = event_loop::run(
        &mut terminal,
        &mut state,
        &updates,
        managed_mode,
        back,
        history,
        &theme,
    );

    let cursor_result = terminal
        .show_cursor()
        .map_err(|error| format!("Could not restore cursor: {error}"));

    let cleanup_result = terminal_guard.restore();

    let exit_choice = app_result?;
    cursor_result?;
    cleanup_result?;

    Ok(exit_choice)
}

#[cfg(test)]
mod torrent_selection_tests {
    use crate::aria2::DownloadOptions;

    use super::{TorrentFile, TorrentSelection};

    fn sample_files() -> Vec<TorrentFile> {
        vec![
            TorrentFile {
                index: 1,
                path: String::from("folder/one.txt"),
                length: 1024,
                completed_length: 0,
                selected: true,
            },
            TorrentFile {
                index: 2,
                path: String::from("folder/two.txt"),
                length: 2048,
                completed_length: 0,
                selected: true,
            },
            TorrentFile {
                index: 3,
                path: String::from("folder/three.txt"),
                length: 4096,
                completed_length: 0,
                selected: false,
            },
        ]
    }

    #[test]
    fn cursor_moves_and_wraps() {
        let mut selection = TorrentSelection::new(
            String::from("0123456789abcdef"),
            sample_files(),
            DownloadOptions::default(),
        );

        assert_eq!(selection.cursor(), 0);

        selection.move_previous();
        assert_eq!(selection.cursor(), 2);

        selection.move_next();
        assert_eq!(selection.cursor(), 0);
    }

    #[test]
    fn toggles_current_file() {
        let mut selection = TorrentSelection::new(
            String::from("0123456789abcdef"),
            sample_files(),
            DownloadOptions::default(),
        );

        selection.toggle_current();

        assert_eq!(selection.selected_count(), 1);
        assert_eq!(selection.selected_indices(), vec![2]);
    }

    #[test]
    fn selects_and_deselects_all_files() {
        let mut selection = TorrentSelection::new(
            String::from("0123456789abcdef"),
            sample_files(),
            DownloadOptions::default(),
        );

        selection.set_all(false);
        assert_eq!(selection.selected_count(), 0);

        selection.set_all(true);
        assert_eq!(selection.selected_count(), 3);
    }

    #[test]
    fn returns_actual_aria2_file_indices() {
        let selection = TorrentSelection::new(
            String::from("0123456789abcdef"),
            sample_files(),
            DownloadOptions::default(),
        );

        assert_eq!(selection.selected_indices(), vec![1, 2]);
    }
}
