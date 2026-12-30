use std::{
    fs,
    path::{Path, PathBuf},
};

use crate::ui::theme::Symbols;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PickerMode {
    Source,
    Destination,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EntryKind {
    Directory,
    File,
}

#[derive(Debug, Clone)]
pub(super) struct PickerEntry {
    path: PathBuf,
    kind: EntryKind,
}

impl PickerEntry {
    fn directory(path: PathBuf) -> Self {
        Self {
            path,
            kind: EntryKind::Directory,
        }
    }

    fn file(path: PathBuf) -> Self {
        Self {
            path,
            kind: EntryKind::File,
        }
    }

    pub(super) fn is_directory(&self) -> bool {
        self.kind == EntryKind::Directory
    }

    pub(super) fn display_name(&self, drive_list: bool) -> String {
        if drive_list {
            return self.path.display().to_string();
        }

        self.path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| self.path.display().to_string())
    }

    pub(super) fn icon(&self, symbols: &Symbols) -> &'static str {
        if self.is_directory() {
            symbols.folder
        } else if self
            .path
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| extension.eq_ignore_ascii_case("torrent"))
        {
            symbols.torrent
        } else {
            symbols.file
        }
    }
}

pub(super) struct DirectoryPicker {
    mode: PickerMode,
    current_directory: Option<PathBuf>,
    entries: Vec<PickerEntry>,
    selected: usize,
    parent_selections: Vec<PathBuf>,
    show_hidden: bool,
    scroll_offset: usize,
}

impl DirectoryPicker {
    pub(super) fn open_default(mode: PickerMode) -> Result<Self, String> {
        // windows starts with a list of available drive roots
        #[cfg(windows)]
        {
            let entries = available_drive_roots();
            if !entries.is_empty() {
                return Ok(Self {
                    mode,
                    current_directory: None,
                    entries,
                    selected: 0,
                    parent_selections: Vec::new(),
                    show_hidden: false,
                    scroll_offset: 0,
                });
            }
        }

        // linux starts at the current user's home dir
        let start = dirs::home_dir()
            .filter(|path| path.is_dir())
            .or_else(|| std::env::current_dir().ok())
            .ok_or_else(|| String::from("Could not determine a starting directory"))?;

        Self::from_directory(start, mode)
    }

    fn from_directory(path: PathBuf, mode: PickerMode) -> Result<Self, String> {
        let entries = read_entries(&path, mode, false)?;

        Ok(Self {
            mode,
            current_directory: Some(path),
            entries,
            selected: 0,
            parent_selections: Vec::new(),
            show_hidden: false,
            scroll_offset: 0,
        })
    }

    pub(super) fn mode(&self) -> PickerMode {
        self.mode
    }

    pub(super) fn current_directory(&self) -> Option<&Path> {
        self.current_directory.as_deref()
    }

    pub(super) fn entries(&self) -> &[PickerEntry] {
        &self.entries
    }

    pub(super) fn selected_index(&self) -> usize {
        self.selected
    }

    pub(super) fn scroll_offset(&self) -> usize {
        self.scroll_offset
    }

    pub(super) fn set_scroll_offset(&mut self, offset: usize) {
        self.scroll_offset = offset;
    }

    pub(super) fn is_drive_list(&self) -> bool {
        self.current_directory.is_none()
    }

    pub(super) fn showing_hidden(&self) -> bool {
        self.show_hidden
    }

    pub(super) fn move_previous(&mut self) {
        if self.entries.is_empty() {
            return;
        }

        self.selected = if self.selected == 0 {
            self.entries.len() - 1
        } else {
            self.selected - 1
        };
    }

    pub(super) fn move_next(&mut self) {
        if !self.entries.is_empty() {
            self.selected = (self.selected + 1) % self.entries.len();
        }
    }

    pub(super) fn move_by(&mut self, steps: usize, forward: bool) {
        self.selected = super::page_selection(self.selected, self.entries.len(), steps, forward);
    }

    pub(super) fn toggle_hidden(&mut self) -> Result<bool, String> {
        let show_hidden = !self.show_hidden;

        let selected_path = self
            .entries
            .get(self.selected)
            .map(|entry| entry.path.clone());

        let entries = match &self.current_directory {
            Some(directory) => read_entries(directory, self.mode, show_hidden)?,
            None => self.entries.clone(),
        };

        self.entries = entries;
        self.show_hidden = show_hidden;
        self.scroll_offset = 0;

        if let Some(selected_path) = selected_path
            && let Some(index) = self
                .entries
                .iter()
                .position(|entry| entry.path == selected_path)
        {
            self.selected = index;
        } else {
            self.selected = self.selected.min(self.entries.len().saturating_sub(1));
        }

        Ok(self.show_hidden)
    }

    // Opens a directory, or returns a selected file in Source mode.
    pub(super) fn open_selected(&mut self) -> Result<Option<PathBuf>, String> {
        let Some(entry) = self.entries.get(self.selected).cloned() else {
            return Ok(None);
        };

        if entry.is_directory() {
            let selected_path = entry.path.clone();
            self.load_directory(entry.path)?;

            // remember which directory we entered
            self.parent_selections.push(selected_path);
            Ok(None)
        } else {
            Ok(Some(entry.path))
        }
    }

    pub(super) fn enter_selected_directory(&mut self) -> Result<(), String> {
        let selected_is_directory = self
            .entries
            .get(self.selected)
            .is_some_and(|entry| entry.is_directory());

        if selected_is_directory {
            self.open_selected()?;
        }

        Ok(())
    }

    // Destination mode chooses the directory currently being displayed.
    pub(super) fn select_current_directory(&self) -> Option<PathBuf> {
        if self.mode == PickerMode::Destination {
            self.current_directory.clone()
        } else {
            None
        }
    }

    pub(super) fn go_parent(&mut self) -> Result<(), String> {
        let Some(current) = self.current_directory.as_ref() else {
            return Ok(());
        };

        if let Some(parent) = current.parent() {
            let parent = if parent.as_os_str().is_empty() {
                PathBuf::from(std::path::MAIN_SEPARATOR.to_string())
            } else {
                parent.to_path_buf()
            };

            self.load_directory(parent)?;
            self.restore_parent_selection();

            return Ok(());
        }

        #[cfg(windows)]
        {
            self.current_directory = None;
            self.entries = available_drive_roots();
            self.selected = 0;
            self.scroll_offset = 0;
            self.restore_parent_selection();
        }

        Ok(())
    }

    fn restore_parent_selection(&mut self) {
        let Some(previous_path) = self.parent_selections.pop() else {
            return;
        };

        if let Some(index) = self
            .entries
            .iter()
            .position(|entry| entry.path == previous_path)
        {
            self.selected = index;
        }
    }

    fn load_directory(&mut self, path: PathBuf) -> Result<(), String> {
        let entries = read_entries(&path, self.mode, self.show_hidden)?;

        self.current_directory = Some(path);
        self.entries = entries;
        self.selected = 0;
        self.scroll_offset = 0;

        Ok(())
    }
}

fn read_entries(
    path: &Path,
    mode: PickerMode,
    show_hidden: bool,
) -> Result<Vec<PickerEntry>, String> {
    let entries = fs::read_dir(path)
        .map_err(|error| format!("Could not read directory {}: {error}", path.display()))?;

    let mut result = Vec::new();

    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(metadata) = fs::metadata(&path) else {
            continue;
        };

        if !show_hidden && is_hidden_entry(&entry, &metadata) {
            continue;
        }

        if metadata.is_dir() {
            result.push(PickerEntry::directory(path));
        } else if mode == PickerMode::Source
            && metadata.is_file()
            && is_supported_source_file(&path)
        {
            result.push(PickerEntry::file(path));
        }
    }

    result.sort_by(|left, right| {
        let left_kind = if left.is_directory() { 0 } else { 1 };
        let right_kind = if right.is_directory() { 0 } else { 1 };

        left_kind.cmp(&right_kind).then_with(|| {
            left.display_name(false)
                .to_lowercase()
                .cmp(&right.display_name(false).to_lowercase())
        })
    });

    Ok(result)
}

fn is_hidden_entry(entry: &fs::DirEntry, metadata: &fs::Metadata) -> bool {
    let dot_prefixed = entry.file_name().to_string_lossy().starts_with('.');

    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;

        const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;

        dot_prefixed || metadata.file_attributes() & FILE_ATTRIBUTE_HIDDEN != 0
    }

    #[cfg(not(windows))]
    {
        let _ = metadata;
        dot_prefixed
    }
}

fn is_supported_source_file(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            ["torrent", "txt", "links", "list"]
                .iter()
                .any(|supported| extension.eq_ignore_ascii_case(supported))
        })
}

#[cfg(windows)]
fn available_drive_roots() -> Vec<PickerEntry> {
    (b'A'..=b'Z')
        .map(|letter| PathBuf::from(format!("{}:\\", char::from(letter))))
        .filter(|path| path.is_dir())
        .map(PickerEntry::directory)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{DirectoryPicker, PickerMode};
    use std::{
        fs,
        path::PathBuf,
        time::{SystemTime, UNIX_EPOCH},
    };

    fn test_root() -> PathBuf {
        let unique_id = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();

        std::env::temp_dir().join(format!(
            "ariawatch-picker-test-{}-{unique_id}",
            std::process::id()
        ))
    }

    #[test]
    fn destination_mode_lists_only_directories() {
        let root = test_root();

        fs::create_dir_all(root.join("Beta")).unwrap();
        fs::create_dir_all(root.join("alpha")).unwrap();
        fs::write(root.join("file.torrent"), "not a directory").unwrap();

        let picker =
            DirectoryPicker::from_directory(root.clone(), PickerMode::Destination).unwrap();

        assert_eq!(picker.entries().len(), 2);
        assert_eq!(picker.entries()[0].display_name(false), "alpha");
        assert_eq!(picker.entries()[1].display_name(false), "Beta");

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn source_mode_lists_directories_and_supported_files() {
        let root = test_root();

        fs::create_dir_all(root.join("folder")).unwrap();
        fs::write(root.join("movie.torrent"), "torrent").unwrap();
        fs::write(root.join("downloads.TXT"), "links").unwrap();
        fs::write(root.join("notes.md"), "unsupported").unwrap();
        fs::write(root.join("archive.zip"), "unsupported").unwrap();

        let picker = DirectoryPicker::from_directory(root.clone(), PickerMode::Source).unwrap();

        assert_eq!(picker.entries().len(), 3);
        assert!(picker.entries()[0].is_directory());

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn opens_directories_and_returns_selected_source_files() {
        let root = test_root();
        let child = root.join("child");
        let source = root.join("example.torrent");

        fs::create_dir_all(&child).unwrap();
        fs::write(&source, "torrent").unwrap();

        let mut picker = DirectoryPicker::from_directory(root.clone(), PickerMode::Source).unwrap();

        picker.open_selected().unwrap();
        assert_eq!(picker.current_directory(), Some(child.as_path()));

        picker.go_parent().unwrap();
        picker.move_next();

        assert_eq!(picker.open_selected().unwrap(), Some(source));

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn destination_mode_can_select_the_current_directory() {
        let root = test_root();
        fs::create_dir_all(&root).unwrap();

        let picker =
            DirectoryPicker::from_directory(root.clone(), PickerMode::Destination).unwrap();

        assert_eq!(picker.select_current_directory(), Some(root.clone()));

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn selection_wraps_around() {
        let root = test_root();

        fs::create_dir_all(root.join("one")).unwrap();
        fs::create_dir_all(root.join("two")).unwrap();

        let mut picker =
            DirectoryPicker::from_directory(root.clone(), PickerMode::Destination).unwrap();

        picker.move_previous();
        assert_eq!(picker.selected_index(), 1);

        picker.move_next();
        assert_eq!(picker.selected_index(), 0);

        fs::remove_dir_all(root).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn starts_at_current_users_home_directory() {
        let picker = DirectoryPicker::open_default(PickerMode::Source).unwrap();

        if let Some(home) = dirs::home_dir().filter(|path| path.is_dir()) {
            assert_eq!(picker.current_directory(), Some(home.as_path()));
        }
    }

    #[cfg(windows)]
    #[test]
    fn starts_at_drive_list_on_windows() {
        let picker = DirectoryPicker::open_default(PickerMode::Source).unwrap();

        assert!(picker.is_drive_list());
        assert!(!picker.entries().is_empty());

        assert!(picker.entries().iter().all(|entry| entry.is_directory()));
    }

    #[cfg(unix)]
    #[test]
    fn follows_symlinks_for_directories_and_supported_source_files() {
        use std::os::unix::fs::symlink;

        let root = test_root();

        let real_directory = root.join("real-folder");
        let real_source = root.join("real-source.torrent");

        let linked_directory = root.join("linked-folder");
        let linked_source = root.join("linked.torrent");

        fs::create_dir_all(&real_directory).unwrap();
        fs::write(&real_source, "torrent contents").unwrap();

        symlink(&real_directory, &linked_directory).unwrap();
        symlink(&real_source, &linked_source).unwrap();

        // Broken symlinks should not crash or appear as valid entries.
        symlink(root.join("missing-target"), root.join("broken.torrent")).unwrap();

        let source_picker =
            DirectoryPicker::from_directory(root.clone(), PickerMode::Source).unwrap();

        assert_eq!(source_picker.entries().len(), 4);

        assert!(
            source_picker.entries().iter().any(|entry| {
                entry.is_directory() && entry.display_name(false) == "linked-folder"
            })
        );

        assert!(source_picker.entries().iter().any(|entry| {
            !entry.is_directory() && entry.display_name(false) == "linked.torrent"
        }));

        // The destination picker should include symlinked directories
        // while still hiding files.
        let destination_picker =
            DirectoryPicker::from_directory(root.clone(), PickerMode::Destination).unwrap();

        assert_eq!(destination_picker.entries().len(), 2);

        assert!(
            destination_picker
                .entries()
                .iter()
                .all(|entry| entry.is_directory())
        );

        // Confirm that entering a symlinked directory actually works.
        let mut navigable_picker = source_picker;

        let linked_index = navigable_picker
            .entries()
            .iter()
            .position(|entry| entry.display_name(false) == "linked-folder")
            .unwrap();

        for _ in 0..linked_index {
            navigable_picker.move_next();
        }

        navigable_picker.open_selected().unwrap();

        assert_eq!(
            navigable_picker.current_directory(),
            Some(linked_directory.as_path())
        );

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn restores_selection_when_navigating_back_through_nested_directories() {
        let root = test_root();

        let alpha = root.join("Alpha");
        let beta = root.join("Beta");

        let child_a = alpha.join("Child A");
        let child_b = alpha.join("Child B");

        fs::create_dir_all(&child_a).unwrap();
        fs::create_dir_all(&child_b).unwrap();
        fs::create_dir_all(&beta).unwrap();

        let mut picker = DirectoryPicker::from_directory(root.clone(), PickerMode::Source).unwrap();

        // Alpha is initially selected.
        assert_eq!(
            picker.entries()[picker.selected_index()].display_name(false),
            "Alpha"
        );

        // Enter Alpha.
        picker.open_selected().unwrap();

        assert_eq!(picker.current_directory(), Some(alpha.as_path()));

        // Move to Child B.
        picker.move_next();

        assert_eq!(
            picker.entries()[picker.selected_index()].display_name(false),
            "Child B"
        );

        // Enter Child B.
        picker.open_selected().unwrap();

        assert_eq!(picker.current_directory(), Some(child_b.as_path()));

        // Return to Alpha. Child B should remain selected.
        picker.go_parent().unwrap();

        assert_eq!(picker.current_directory(), Some(alpha.as_path()));

        assert_eq!(
            picker.entries()[picker.selected_index()].display_name(false),
            "Child B"
        );

        // Return to the original root. Alpha should remain selected.
        picker.go_parent().unwrap();

        assert_eq!(picker.current_directory(), Some(root.as_path()));

        assert_eq!(
            picker.entries()[picker.selected_index()].display_name(false),
            "Alpha"
        );

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn hides_dot_prefixed_entries_by_default() {
        let root = test_root();

        fs::create_dir_all(root.join(".hidden-folder")).unwrap();
        fs::create_dir_all(root.join("visible-folder")).unwrap();

        fs::write(root.join(".secret.torrent"), "hidden").unwrap();
        fs::write(root.join("visible.torrent"), "visible").unwrap();

        let source = DirectoryPicker::from_directory(root.clone(), PickerMode::Source).unwrap();

        assert_eq!(source.entries().len(), 2);
        assert!(
            source
                .entries()
                .iter()
                .all(|entry| { !entry.display_name(false).starts_with('.') })
        );

        let destination =
            DirectoryPicker::from_directory(root.clone(), PickerMode::Destination).unwrap();

        assert_eq!(destination.entries().len(), 1);
        assert_eq!(
            destination.entries()[0].display_name(false),
            "visible-folder"
        );

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn toggles_hidden_entries_without_losing_selection() {
        let root = test_root();

        fs::create_dir_all(root.join(".hidden-folder")).unwrap();
        fs::create_dir_all(root.join("Alpha")).unwrap();
        fs::create_dir_all(root.join("Beta")).unwrap();

        let mut picker = DirectoryPicker::from_directory(root.clone(), PickerMode::Source).unwrap();

        assert_eq!(picker.entries().len(), 2);
        assert!(!picker.showing_hidden());

        // Select Beta.
        picker.move_next();

        assert_eq!(
            picker.entries()[picker.selected_index()].display_name(false),
            "Beta"
        );

        // Reveal hidden entries. Beta should remain selected despite its index changing.
        assert!(picker.toggle_hidden().unwrap());
        assert_eq!(picker.entries().len(), 3);

        assert_eq!(
            picker.entries()[picker.selected_index()].display_name(false),
            "Beta"
        );

        // Hide them again. The selection should still be Beta.
        assert!(!picker.toggle_hidden().unwrap());
        assert_eq!(picker.entries().len(), 2);

        assert_eq!(
            picker.entries()[picker.selected_index()].display_name(false),
            "Beta"
        );

        fs::remove_dir_all(root).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn selected_symlinked_torrent_source_can_be_parsed_and_previewed() {
        use std::os::unix::fs::symlink;

        use crate::ui::{
            input::{SourceKind, parse_source_input},
            source_preview::{SourcePreview, SourcePreviewState},
        };

        let root = test_root();

        fs::create_dir_all(&root).unwrap();

        // The real file does not have a .torrent extension.
        let actual_file = root.join("actual-payload.data");
        let linked_file = root.join("selected-source.torrent");

        fs::write(&actual_file, b"torrent test contents").unwrap();
        symlink(&actual_file, &linked_file).unwrap();

        let mut picker = DirectoryPicker::from_directory(root.clone(), PickerMode::Source).unwrap();

        // Find and select the symlink.
        let linked_index = picker
            .entries()
            .iter()
            .position(|entry| entry.display_name(false) == "selected-source.torrent")
            .unwrap();

        for _ in 0..linked_index {
            picker.move_next();
        }

        let selected_path = picker.open_selected().unwrap().unwrap();

        assert_eq!(selected_path, linked_file);

        // Feed the path returned by the picker into the shared parser.
        let source = selected_path.to_str().unwrap();
        let parsed = parse_source_input(source).unwrap();

        assert_eq!(parsed.kind, SourceKind::TorrentFile);

        // The preview inspector must follow the symlink and inspect its target.
        let preview = SourcePreview::inspect(&parsed.value);

        assert!(matches!(
            preview.state,
            SourcePreviewState::TorrentFile { .. }
        ));

        assert_eq!(preview.source, parsed.value);

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn enter_selected_directory_only_opens_directories() {
        let root = test_root();
        let child = root.join("child");
        let source = root.join("example.torrent");

        fs::create_dir_all(&child).unwrap();
        fs::write(&source, "torrent").unwrap();

        let mut picker = DirectoryPicker::from_directory(root.clone(), PickerMode::Source).unwrap();

        // First entry is the child directory.
        picker.enter_selected_directory().unwrap();
        assert_eq!(picker.current_directory(), Some(child.as_path()));

        // Return to the parent. Its previous directory selection is restored.
        picker.go_parent().unwrap();
        picker.move_next();

        // The next entry is the source file.
        assert!(!picker.entries()[picker.selected_index()].is_directory());

        // l must not select or open the source file.
        picker.enter_selected_directory().unwrap();
        assert_eq!(picker.current_directory(), Some(root.as_path()));

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn page_navigation_moves_and_clamps() {
        let root = test_root();

        for index in 0..5 {
            fs::create_dir_all(root.join(format!("dir-{index}"))).unwrap();
        }

        let mut picker =
            DirectoryPicker::from_directory(root.clone(), PickerMode::Destination).unwrap();

        picker.move_by(3, true);
        assert_eq!(picker.selected_index(), 3);

        picker.move_by(10, true);
        assert_eq!(picker.selected_index(), 4);

        picker.move_by(10, false);
        assert_eq!(picker.selected_index(), 0);

        fs::remove_dir_all(root).unwrap();
    }
}
