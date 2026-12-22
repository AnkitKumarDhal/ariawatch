use std::{
    fs,
    path::{Path, PathBuf},
};

pub(super) struct DirectoryPicker {
    current_directory: Option<PathBuf>,
    directories: Vec<PathBuf>,
    selected: usize,
}

impl DirectoryPicker {
    pub(super) fn open_default() -> Result<Self, String> {
        let home = home_directory();

        let start = home
            .as_ref()
            .map(|path| path.join("Downloads"))
            .filter(|path| path.is_dir())
            .or_else(|| {
                #[cfg(unix)]
                {
                    Path::new("/home").is_dir().then(|| PathBuf::from("/home"))
                }

                #[cfg(windows)]
                {
                    home.clone().filter(|path| path.is_dir())
                }
            })
            .or(home)
            .or_else(|| std::env::current_dir().ok())
            .ok_or_else(|| String::from("Could not determine a starting directory"))?;

        Self::from_directory(start)
    }

    fn from_directory(path: PathBuf) -> Result<Self, String> {
        let directories = read_directories(&path)?;

        Ok(Self {
            current_directory: Some(path),
            directories,
            selected: 0,
        })
    }

    pub(super) fn current_directory(&self) -> Option<&Path> {
        self.current_directory.as_deref()
    }

    pub(super) fn directories(&self) -> &[PathBuf] {
        &self.directories
    }

    pub(super) fn selected_index(&self) -> usize {
        self.selected
    }

    pub(super) fn is_drive_list(&self) -> bool {
        self.current_directory.is_none()
    }

    pub(super) fn move_previous(&mut self) {
        if self.directories.is_empty() {
            return;
        }

        self.selected = if self.selected == 0 {
            self.directories.len() - 1
        } else {
            self.selected - 1
        };
    }

    pub(super) fn move_next(&mut self) {
        if !self.directories.is_empty() {
            self.selected = (self.selected + 1) % self.directories.len();
        }
    }

    pub(super) fn open_selected(&mut self) -> Result<(), String> {
        let Some(path) = self.directories.get(self.selected).cloned() else {
            return Ok(());
        };

        self.load_directory(path)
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

            return self.load_directory(parent);
        }

        #[cfg(windows)]
        {
            self.current_directory = None;
            self.directories = available_drive_roots();
            self.selected = 0;
        }

        Ok(())
    }

    fn load_directory(&mut self, path: PathBuf) -> Result<(), String> {
        let directories = read_directories(&path)?;

        self.current_directory = Some(path);
        self.directories = directories;
        self.selected = 0;

        Ok(())
    }
}

fn read_directories(path: &Path) -> Result<Vec<PathBuf>, String> {
    let entries = fs::read_dir(path)
        .map_err(|error| format!("Could not read directory {}: {error}", path.display()))?;

    let mut directories = Vec::new();

    for entry in entries.flatten() {
        let path = entry.path();

        if path.is_dir() {
            directories.push(path);
        }
    }

    directories.sort_by_key(|path| {
        path.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_lowercase()
    });

    Ok(directories)
}

#[cfg(unix)]
fn home_directory() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

#[cfg(windows)]
fn home_directory() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE").map(PathBuf::from)
}

#[cfg(windows)]
fn available_drive_roots() -> Vec<PathBuf> {
    (b'A'..=b'Z')
        .map(|letter| PathBuf::from(format!("{}:\\", char::from(letter))))
        .filter(|path| path.is_dir())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::DirectoryPicker;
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
    fn lists_only_directories_in_alphabetical_order() {
        let root = test_root();

        fs::create_dir_all(root.join("Beta")).unwrap();
        fs::create_dir_all(root.join("alpha")).unwrap();
        fs::write(root.join("file.txt"), "not a directory").unwrap();

        let picker = DirectoryPicker::from_directory(root.clone()).unwrap();

        assert_eq!(picker.directories().len(), 2);
        assert_eq!(picker.directories()[0].file_name().unwrap(), "alpha");
        assert_eq!(picker.directories()[1].file_name().unwrap(), "Beta");

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn navigates_into_a_directory_and_back() {
        let root = test_root();
        let child = root.join("child");

        fs::create_dir_all(&child).unwrap();

        let mut picker = DirectoryPicker::from_directory(root.clone()).unwrap();

        picker.open_selected().unwrap();
        assert_eq!(picker.current_directory(), Some(child.as_path()));

        picker.go_parent().unwrap();
        assert_eq!(picker.current_directory(), Some(root.as_path()));

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn selection_wraps_around() {
        let root = test_root();

        fs::create_dir_all(root.join("one")).unwrap();
        fs::create_dir_all(root.join("two")).unwrap();

        let mut picker = DirectoryPicker::from_directory(root.clone()).unwrap();

        picker.move_previous();
        assert_eq!(picker.selected_index(), 1);

        picker.move_next();
        assert_eq!(picker.selected_index(), 0);

        fs::remove_dir_all(root).unwrap();
    }
}
