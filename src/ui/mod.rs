// Renders the actual UI and terminal input
mod dialogs;
mod directory_picker;
mod event_loop;
mod formatting;
mod input;
mod render;
mod source_preview;
mod theme;
use crate::{
    app_state::AppState,
    aria2::{DownloadDefaults, DownloadOptions, TorrentFile},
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
use ratatui_textarea::{CursorMove, TextArea};
use source_preview::{LinkCheckResult, SourcePreview, SourcePreviewState};
use std::{
    io,
    path::Path,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum InspectorTab {
    Overview,
    Files,
    SessionLog,
}

impl InspectorTab {
    pub(super) const ALL: [Self; 3] = [Self::Overview, Self::Files, Self::SessionLog];

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Overview => "Overview",
            Self::Files => "Files",
            Self::SessionLog => "Log",
        }
    }
}

pub(super) fn page_selection(
    current: usize,
    item_count: usize,
    steps: usize,
    forward: bool,
) -> usize {
    if item_count == 0 {
        return 0;
    }

    let current = current.min(item_count - 1);

    if forward {
        current.saturating_add(steps).min(item_count - 1)
    } else {
        current.saturating_sub(steps)
    }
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
    split: TextArea<'static>,
    output_filename: TextArea<'static>,
    active_field: usize,
    defaults: DownloadDefaults,
    output_filename_manually_edited: bool,
}

impl Default for AddDownloadForm {
    fn default() -> Self {
        Self::new(DownloadDefaults::default())
    }
}

impl AddDownloadForm {
    pub(super) fn new(defaults: DownloadDefaults) -> Self {
        let mut source = TextArea::default();
        let mut destination = TextArea::new(vec![defaults.directory.clone()]);
        let mut max_download_limit = TextArea::new(vec![defaults.max_download_limit.clone()]);
        let mut max_connections_per_server =
            TextArea::new(vec![defaults.max_connections_per_server.clone()]);
        let mut split = TextArea::new(vec![defaults.split.clone()]);
        let mut output_filename = TextArea::default();

        source.set_cursor_line_style(Style::default());
        destination.set_cursor_line_style(Style::default());
        max_download_limit.set_cursor_line_style(Style::default());
        max_connections_per_server.set_cursor_line_style(Style::default());
        split.set_cursor_line_style(Style::default());
        output_filename.set_cursor_line_style(Style::default());

        let mut form = Self {
            source,
            destination,
            max_download_limit,
            max_connections_per_server,
            split,
            output_filename,
            active_field: 0,
            defaults,
            output_filename_manually_edited: false,
        };

        form.update_cursor_styles();
        form
    }

    fn save_location(&self, preview: &SourcePreview) -> String {
        let directory = match self.effective_directory(preview) {
            Ok(directory) => directory,
            Err(error) => return format!("Invalid destination: {error}"),
        };

        if !self.preview_matches_source(preview) {
            return with_trailing_separator(directory);
        }

        match &preview.state {
            // Torrent contents and filenames are determined later.
            SourcePreviewState::Magnet | SourcePreviewState::TorrentFile { .. } => {
                with_trailing_separator(directory)
            }

            // A batch has several filenames, so show its dedicated folder.
            SourcePreviewState::LinkFile { entries } if entries.len() > 1 => {
                with_trailing_separator(directory)
            }

            _ => {
                let custom_filename = self.output_filename().trim();

                let filename = if custom_filename.is_empty() {
                    preview.suggested_filename()
                } else {
                    Some(custom_filename.to_owned())
                };

                match filename {
                    Some(filename) => append_remote_path(&directory, &filename),
                    None => with_trailing_separator(directory),
                }
            }
        }
    }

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
            4 => &mut self.split,
            _ => &mut self.output_filename,
        }
    }

    pub(super) fn focused_field(&self) -> usize {
        self.active_field
    }

    fn clear_numeric_selection(&mut self) {
        match self.active_field {
            2 => self.max_download_limit.cancel_selection(),
            3 => self.max_connections_per_server.cancel_selection(),
            4 => self.split.cancel_selection(),
            _ => {}
        }
    }

    pub(super) fn cycle_focus(&mut self, reverse: bool) {
        self.clear_numeric_selection();

        self.active_field = if reverse {
            (self.active_field + 5) % 6
        } else {
            (self.active_field + 1) % 6
        };

        self.prepare_focus_field();
        self.update_cursor_styles();
    }

    fn prepare_focus_field(&mut self) {
        match self.active_field {
            // keep the cursor at the end of the existing desitination value
            1 => self.destination.move_cursor(CursorMove::End),

            // replace the values in the max download limit, max connections and split boxes
            2 => self.max_download_limit.select_all(),
            3 => self.max_connections_per_server.select_all(),
            4 => self.split.select_all(),

            // keep the cursor after the suggestd/custom file name value
            5 => self.output_filename.move_cursor(CursorMove::End),

            _ => {}
        }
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

    pub(super) fn split(&self) -> &str {
        self.split.lines().first().map(String::as_str).unwrap_or("")
    }

    pub(super) fn split_input(&self) -> &TextArea<'static> {
        &self.split
    }

    pub(super) fn connection_input(&self) -> &TextArea<'static> {
        &self.max_connections_per_server
    }

    pub(super) fn set_source(&mut self, source: &str) {
        let mut input = TextArea::default();
        input.set_cursor_line_style(ratatui::style::Style::default());
        input.insert_str(source);
        self.set_suggested_filename(None);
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

        self.split.set_cursor_style(if self.active_field == 4 {
            visible
        } else {
            hidden
        });

        self.output_filename
            .set_cursor_style(if self.active_field == 5 {
                visible
            } else {
                hidden
            });
    }

    pub(super) fn set_suggested_filename(&mut self, filename: Option<&str>) {
        if self.output_filename_manually_edited {
            return;
        }

        let mut input = TextArea::default();
        input.set_cursor_line_style(Style::default());

        if let Some(filename) = filename {
            input.insert_str(filename);
        }

        self.output_filename = input;
        self.update_cursor_styles();
    }

    pub(super) fn mark_output_filename_edited(&mut self) {
        self.output_filename_manually_edited = true;
    }

    fn normalized_source(&self) -> Option<String> {
        input::normalize_text_input(self.source())
            .ok()
            .filter(|source| !source.is_empty())
    }

    fn normalized_destination(&self) -> Result<String, String> {
        let destination = input::normalize_text_input(self.destination())?;

        if destination.contains('\0') {
            return Err(String::from("Destination contains invalid null character"));
        }

        if destination.is_empty() {
            Ok(self.defaults.directory.clone())
        } else {
            Ok(destination)
        }
    }

    fn preview_matches_source(&self, preview: &SourcePreview) -> bool {
        self.normalized_source()
            .is_some_and(|source| preview.source == source)
    }

    fn effective_directory(&self, preview: &SourcePreview) -> Result<String, String> {
        let base_directory = self.normalized_destination()?;

        let is_multi_link_file = self.preview_matches_source(preview)
            && matches!(
                &preview.state,
                SourcePreviewState::LinkFile { entries } if entries.len() > 1
            );

        if !is_multi_link_file {
            return Ok(base_directory);
        }

        let normalized_source = self.normalized_source().unwrap_or_default();
        let source_path = Path::new(&normalized_source);
        let folder_name = source_path
            .file_stem()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| String::from("link-file-import"));

        let folder_name = safe_batch_directory_name(&folder_name);

        Ok(append_remote_path(&base_directory, &folder_name))
    }

    pub(super) fn batch_name(&self) -> String {
        let normalized_source = self.normalized_source().unwrap_or_default();
        let source_path = Path::new(&normalized_source);

        let name = source_path
            .file_stem()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| String::from("link-file-import"));

        safe_batch_directory_name(&name)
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

    pub(super) fn move_by(&mut self, steps: usize, forward: bool) {
        self.cursor = page_selection(self.cursor, self.files.len(), steps, forward);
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

fn append_remote_path(directory: &str, component: &str) -> String {
    let separator = if directory.contains('\\') && !directory.contains('/') {
        '\\'
    } else {
        '/'
    };

    let directory = directory.trim_end_matches(['/', '\\']);

    if directory.is_empty() {
        format!("{separator}{component}")
    } else {
        format!("{directory}{separator}{component}")
    }
}

fn safe_batch_directory_name(name: &str) -> String {
    let name: String = name
        .chars()
        .map(|character| {
            if character.is_control()
                || matches!(
                    character,
                    '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*'
                )
            {
                '_'
            } else {
                character
            }
        })
        .collect();

    let name = name.trim_matches([' ', '.']);

    if name.is_empty() {
        String::from("link-file-import")
    } else {
        name.to_owned()
    }
}

fn with_trailing_separator(path: String) -> String {
    if path.ends_with('/') || path.ends_with('\\') {
        path
    } else {
        let separator = if path.contains('\\') && !path.contains('/') {
            '\\'
        } else {
            '/'
        };

        format!("{path}{separator}")
    }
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

#[cfg(test)]
mod add_download_form_tests {
    use super::source_preview::{DirectFileInfo, LinkPreviewEntry};
    use super::{
        AddDownloadForm, DownloadDefaults, LinkCheckResult, SourcePreview, SourcePreviewState,
    };

    #[test]
    fn initializes_fields_from_aria2_defaults() {
        let defaults = DownloadDefaults {
            directory: String::from("/home/user/Downloads"),
            max_download_limit: String::from("0"),
            max_connections_per_server: String::from("1"),
            split: String::from("5"),
        };

        let form = AddDownloadForm::new(defaults);

        assert_eq!(form.destination(), "/home/user/Downloads");
        assert_eq!(form.max_download_limit(), "0");
        assert_eq!(form.max_connections_per_server(), "1");
        assert!(form.output_filename().is_empty());
    }

    #[test]
    fn suggests_the_detected_filename_for_a_direct_download() {
        let defaults = DownloadDefaults {
            directory: String::from("/home/user/Downloads"),
            max_download_limit: String::from("0"),
            max_connections_per_server: String::from("1"),
            split: String::from("5"),
        };

        let mut form = AddDownloadForm::new(defaults);
        form.set_source("https://example.com/archive.zip");

        let preview = SourcePreview {
            source: String::from("https://example.com/archive.zip"),
            state: SourcePreviewState::Direct(LinkCheckResult::DirectFile(DirectFileInfo {
                status: 200,
                final_url: String::from("https://example.com/archive.zip"),
                filename: String::from("archive.zip"),
                content_type: String::from("application/zip"),
                size: Some(1024),
            })),
        };

        let suggested = preview.suggested_filename();
        form.set_suggested_filename(suggested.as_deref());

        assert_eq!(form.output_filename(), "archive.zip");
        assert_eq!(
            form.save_location(&preview),
            "/home/user/Downloads/archive.zip"
        );
    }

    #[test]
    fn uses_a_source_named_folder_for_multi_link_imports() {
        let defaults = DownloadDefaults {
            directory: String::from("/home/user/Downloads"),
            max_download_limit: String::from("0"),
            max_connections_per_server: String::from("1"),
            split: String::from("5"),
        };

        let mut form = AddDownloadForm::new(defaults);
        form.set_source("/home/user/Downloads/download_link_file_1.txt");

        let preview = SourcePreview {
            source: String::from("/home/user/Downloads/download_link_file_1.txt"),
            state: SourcePreviewState::LinkFile {
                entries: vec![
                    LinkPreviewEntry {
                        url: String::from("https://example.com/one.zip"),
                        result: LinkCheckResult::Unverified(String::from("test")),
                    },
                    LinkPreviewEntry {
                        url: String::from("https://example.com/two.zip"),
                        result: LinkCheckResult::Unverified(String::from("test")),
                    },
                ],
            },
        };

        assert_eq!(
            form.effective_directory(&preview).unwrap(),
            "/home/user/Downloads/download_link_file_1"
        );

        assert_eq!(
            form.save_location(&preview),
            "/home/user/Downloads/download_link_file_1/"
        );
    }

    #[test]
    fn manual_filename_is_not_overwritten_by_a_later_suggestion() {
        let defaults = DownloadDefaults::default();
        let mut form = AddDownloadForm::new(defaults);

        form.output_filename.insert_str("custom.zip");
        form.mark_output_filename_edited();

        form.set_suggested_filename(Some("detected.zip"));

        assert_eq!(form.output_filename(), "custom.zip");
    }

    #[test]
    fn appends_batch_folder_using_windows_path_separator() {
        assert_eq!(
            super::append_remote_path("C:\\Users\\user\\Downloads", "my-links"),
            "C:\\Users\\user\\Downloads\\my-links"
        );
    }

    #[test]
    fn appends_batch_folder_using_unix_path_separator() {
        assert_eq!(
            super::append_remote_path("/home/user/Downloads", "my-links"),
            "/home/user/Downloads/my-links"
        );
    }

    #[test]
    fn sanitizes_batch_folder_names() {
        assert_eq!(
            super::safe_batch_directory_name("my:download?list"),
            "my_download_list"
        );
    }

    #[test]
    fn quoted_link_file_path_matches_preview_and_uses_normalized_batch_name() {
        let defaults = DownloadDefaults {
            directory: String::from("/home/user/Downloads"),
            max_download_limit: String::from("0"),
            max_connections_per_server: String::from("1"),
            split: String::from("5"),
        };

        let mut form = AddDownloadForm::new(defaults);

        form.set_source("\"/home/user/Downloads/download_link_file_1.txt\"");

        let preview = SourcePreview {
            source: String::from("/home/user/Downloads/download_link_file_1.txt"),
            state: SourcePreviewState::LinkFile {
                entries: vec![
                    LinkPreviewEntry {
                        url: String::from("https://example.com/one.zip"),
                        result: LinkCheckResult::Unverified(String::from("test")),
                    },
                    LinkPreviewEntry {
                        url: String::from("https://example.com/two.zip"),
                        result: LinkCheckResult::Unverified(String::from("test")),
                    },
                ],
            },
        };

        assert!(form.preview_matches_source(&preview));

        assert_eq!(
            form.effective_directory(&preview).unwrap(),
            "/home/user/Downloads/download_link_file_1"
        );
    }

    #[test]
    fn normalizes_quoted_destination_for_multi_link_imports() {
        let defaults = DownloadDefaults {
            directory: String::from("/home/user/Downloads"),
            max_download_limit: String::from("0"),
            max_connections_per_server: String::from("1"),
            split: String::from("5"),
        };

        let mut form = AddDownloadForm::new(defaults);

        form.set_source("/home/user/Downloads/download_link_file_1.txt");
        form.set_destination("\"/mnt/Media Library\"");

        let preview = SourcePreview {
            source: String::from("/home/user/Downloads/download_link_file_1.txt"),
            state: SourcePreviewState::LinkFile {
                entries: vec![
                    LinkPreviewEntry {
                        url: String::from("https://example.com/one.zip"),
                        result: LinkCheckResult::Unverified(String::from("test")),
                    },
                    LinkPreviewEntry {
                        url: String::from("https://example.com/two.zip"),
                        result: LinkCheckResult::Unverified(String::from("test")),
                    },
                ],
            },
        };

        assert_eq!(
            form.effective_directory(&preview).unwrap(),
            "/mnt/Media Library/download_link_file_1"
        );

        assert_eq!(
            form.save_location(&preview),
            "/mnt/Media Library/download_link_file_1/"
        );
    }

    #[test]
    fn normalizes_escaped_destination_spaces() {
        let mut form = AddDownloadForm::new(DownloadDefaults::default());

        form.set_destination(r"/mnt/My\ Media");

        assert_eq!(form.normalized_destination().unwrap(), "/mnt/My Media");
    }

    #[test]
    fn preserves_windows_unc_destination_paths() {
        let mut form = AddDownloadForm::new(DownloadDefaults::default());

        form.set_destination(r#""\\server\share\My Files""#);

        assert_eq!(
            form.normalized_destination().unwrap(),
            r"\\server\share\My Files"
        );
    }

    #[test]
    fn rejects_malformed_destination_quotes() {
        let mut form = AddDownloadForm::new(DownloadDefaults::default());

        form.set_destination("\"/mnt/Media Library");

        let error = form.normalized_destination().unwrap_err();

        assert!(error.contains("missing its closing quote"));
        assert!(form.effective_directory(&SourcePreview::empty()).is_err());
    }

    #[test]
    fn rejects_null_characters_in_destination() {
        let mut form = AddDownloadForm::new(DownloadDefaults::default());

        form.set_destination("/mnt/Downloads\0");

        assert!(
            form.normalized_destination()
                .unwrap_err()
                .contains("null character")
        );
    }

    #[test]
    fn selects_numeric_values_when_the_fields_receive_focus() {
        let mut form = AddDownloadForm::new(DownloadDefaults::default());

        // Source -> Destination -> Max download speed.
        form.cycle_focus(false);
        form.cycle_focus(false);
        assert!(form.max_download_limit.is_selecting());
        form.active_input_mut().insert_str("2M");
        assert_eq!(form.max_download_limit(), "2M");

        // Connections/server.
        form.cycle_focus(false);
        assert!(form.max_connections_per_server.is_selecting());
        form.active_input_mut().insert_str("8");
        assert_eq!(form.max_connections_per_server(), "8");

        // Split.
        form.cycle_focus(false);
        assert!(form.split.is_selecting());
        form.active_input_mut().insert_str("16");
        assert_eq!(form.split(), "16");
    }

    #[test]
    fn destination_and_filename_cursors_start_at_the_end() {
        let mut form = AddDownloadForm::new(DownloadDefaults::default());
        let destination = form.destination().to_owned();

        // Focus Destination.
        form.cycle_focus(false);
        assert_eq!(form.destination.cursor(), (0, destination.chars().count()));
        form.active_input_mut().insert_str("/Extra");
        assert_eq!(form.destination(), format!("{destination}/Extra"));

        // Prepare a suggested filename.
        form.set_suggested_filename(Some("archive.zip"));

        // Move from Destination to Custom filename.
        for _ in 0..4 {
            form.cycle_focus(false);
        }

        assert_eq!(form.focused_field(), 5);
        assert_eq!(
            form.output_filename.cursor(),
            (0, "archive.zip".chars().count())
        );
        form.active_input_mut().insert_str("-edited");
        assert_eq!(form.output_filename(), "archive.zip-edited");
    }

    #[test]
    fn numeric_selection_is_cleared_on_blur_and_restored_on_focus() {
        let mut form = AddDownloadForm::new(DownloadDefaults::default());

        // Focus max download speed.
        form.cycle_focus(false);
        form.cycle_focus(false);

        assert!(form.max_download_limit.is_selecting());

        // Moving to connections clears the previous selection.
        form.cycle_focus(false);

        assert!(!form.max_download_limit.is_selecting());
        assert!(form.max_connections_per_server.is_selecting());

        // Moving to split clears the connections selection.
        form.cycle_focus(false);

        assert!(!form.max_connections_per_server.is_selecting());
        assert!(form.split.is_selecting());

        // Moving to filename clears the split selection.
        form.cycle_focus(false);

        assert!(!form.split.is_selecting());

        // Returning to max download speed selects its value again.
        for _ in 0..3 {
            form.cycle_focus(false);
        }

        assert_eq!(form.focused_field(), 2);
        assert!(form.max_download_limit.is_selecting());
    }
}

#[cfg(test)]
mod page_selection_tests {
    use super::page_selection;

    #[test]
    fn moves_forward_by_requested_number_of_rows() {
        assert_eq!(page_selection(2, 20, 5, true), 7);
    }

    #[test]
    fn moves_backward_by_requested_number_of_rows() {
        assert_eq!(page_selection(12, 20, 5, false), 7);
    }

    #[test]
    fn clamps_at_first_and_last_entries() {
        assert_eq!(page_selection(2, 20, 50, false), 0);
        assert_eq!(page_selection(18, 20, 50, true), 19);
    }

    #[test]
    fn handles_empty_lists() {
        assert_eq!(page_selection(0, 0, 5, true), 0);
    }

    #[test]
    fn clamps_an_out_of_range_current_selection() {
        assert_eq!(page_selection(50, 10, 1, false), 8);
    }
}
