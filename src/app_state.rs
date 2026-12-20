// Manages download state for the application
use crate::domain::{download::Download, status::Status};
use std::{
    cmp::Ordering,
    collections::{HashMap, HashSet},
};

fn queue_status_rank(status: Status) -> u8 {
    match status {
        Status::Active | Status::Seeding => 0,
        Status::Waiting => 1,
        Status::Paused => 2,
        Status::Complete => 3,
        Status::Error => 4,
        Status::Removed => 5,
    }
}

// In-memory collection of downloads, tracked by AriaWatch
pub struct AppState {
    downloads: Vec<Download>,
    selected_gid: Option<String>,
    removed_gids: HashSet<String>,
    first_seen_at: HashMap<String, String>,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            downloads: Vec::new(),
            selected_gid: None,
            removed_gids: HashSet::new(),
            first_seen_at: HashMap::new(),
        }
    }

    fn selected_gid(&self) -> Option<&str> {
        self.selected_gid.as_deref()
    }

    pub fn selected_download(&self) -> Option<&Download> {
        self.downloads
            .iter()
            .find(|download| Some(download.gid.as_str()) == self.selected_gid())
    }

    pub fn select_next(&mut self) {
        if self.downloads.is_empty() {
            self.selected_gid = None;
            return;
        }

        let current_index = self
            .downloads
            .iter()
            .position(|download| Some(download.gid.as_str()) == self.selected_gid());

        let next_index = current_index
            .map(|index| (index + 1) % self.downloads.len())
            .unwrap_or(0);

        self.selected_gid = Some(self.downloads[next_index].gid.clone())
    }

    pub fn select_previous(&mut self) {
        if self.downloads.is_empty() {
            self.selected_gid = None;
            return;
        }

        let current_index = self
            .downloads
            .iter()
            .position(|download| Some(download.gid.as_str()) == self.selected_gid());

        let previous_index = current_index
            .map(|index| {
                if index == 0 {
                    self.downloads.len() - 1
                } else {
                    index - 1
                }
            })
            .unwrap_or(0);

        self.selected_gid = Some(self.downloads[previous_index].gid.clone())
    }

    // Reject a download if its GID is already tracked
    fn ensure_unique_gid(&self, gid: &str) -> Result<(), String> {
        for existing in &self.downloads {
            if existing.gid == gid {
                return Err(format!("Download with GID {} already exists", gid));
            }
        }
        Ok(())
    }

    pub fn add_download(&mut self, download: Download) -> Result<(), String> {
        self.ensure_unique_gid(&download.gid)?;

        if self.selected_gid.is_none() {
            self.selected_gid = Some(download.gid.clone());
        }

        self.downloads.push(download);
        Ok(())
    }

    pub fn remove_download(&mut self, gid: &str) -> Result<(), String> {
        self.removed_gids.insert(gid.to_owned());

        let index = self
            .downloads
            .iter()
            .position(|download| download.gid.as_str() == gid)
            .ok_or_else(|| format!("Download {gid} is not tracked"))?;

        let was_selected = self.selected_gid.as_deref() == Some(gid);

        self.downloads.remove(index);
        self.first_seen_at.remove(gid);

        if self.downloads.is_empty() {
            self.selected_gid = None;
        } else if was_selected {
            let next_index = index.min(self.downloads.len() - 1);
            self.selected_gid = Some(self.downloads[next_index].gid.clone());
        } else if self.selected_gid.is_none() {
            self.selected_gid = Some(self.downloads[0].gid.clone());
        }

        Ok(())
    }

    // Updates existing download or tracks a new one
    pub fn upsert_download(&mut self, download: Download) {
        if self.is_removed_gid(&download.gid) {
            return;
        }

        let gid = download.gid.clone();

        if let Some(existing) = self
            .downloads
            .iter_mut()
            .find(|existing| existing.gid == download.gid)
        {
            *existing = download;
        } else {
            self.downloads.push(download);
        }

        if self.selected_gid.is_none() {
            self.selected_gid = Some(gid)
        }
    }

    // Replace the tracked list with a fresh validated snapshot
    pub fn replace_downloads(&mut self, downloads: Vec<Download>) -> Result<(), String> {
        let selected_gid = self.selected_gid.clone();
        let mut replacement = Self::new();
        replacement.removed_gids = self.removed_gids.clone();

        for download in downloads {
            if !replacement.is_removed_gid(&download.gid) {
                replacement.add_download(download)?;
            }
        }

        for download in &replacement.downloads {
            if let Some(timestamp) = self.first_seen_at.get(&download.gid) {
                replacement
                    .first_seen_at
                    .insert(download.gid.clone(), timestamp.clone());
            }
        }

        if let Some(gid) = selected_gid
            && replacement
                .downloads
                .iter()
                .any(|download| download.gid == gid)
        {
            replacement.selected_gid = Some(gid)
        }

        self.downloads = replacement.downloads;
        self.selected_gid = replacement.selected_gid;
        self.first_seen_at = replacement.first_seen_at;

        Ok(())
    }

    pub fn download_count(&self) -> usize {
        self.downloads.len()
    }

    pub fn active_download_count(&self) -> usize {
        self.downloads
            .iter()
            .filter(|download| download.status.is_active())
            .count()
    }

    pub fn active_gids(&self) -> Vec<String> {
        self.downloads
            .iter()
            .filter(|download| download.status.is_active())
            .map(|download| download.gid.clone())
            .collect()
    }

    // Provides read-only access to the tracked downloads
    pub fn downloads(&self) -> &[Download] {
        &self.downloads
    }

    // tracks if the gid of a record is in the removed-gids hashset
    pub fn is_removed_gid(&self, gid: &str) -> bool {
        self.removed_gids.contains(gid)
    }

    pub fn first_seen_at(&self, gid: &str) -> Option<&str> {
        self.first_seen_at.get(gid).map(String::as_str)
    }

    pub fn set_first_seen_at(&mut self, gid: &str, timestamp: String) {
        if self.downloads.iter().any(|download| download.gid == gid) {
            self.first_seen_at.insert(gid.to_owned(), timestamp);
        }
    }

    pub fn sort_queue(&mut self) {
        let timestamps = &self.first_seen_at;

        self.downloads.sort_by(|left, right| {
            let left_timestamp = timestamps.get(&left.gid).map(String::as_str);
            let right_timestamp = timestamps.get(&right.gid).map(String::as_str);

            let left_date = left_timestamp.and_then(|timestamp| timestamp.get(..10));
            let right_date = right_timestamp.and_then(|timestamp| timestamp.get(..10));

            let date_order = match (left_date, right_date) {
                (Some(left), Some(right)) => right.cmp(left),
                (Some(_), None) => Ordering::Less,
                (None, Some(_)) => Ordering::Greater,
                (None, None) => Ordering::Equal,
            };

            date_order
                .then_with(|| queue_status_rank(left.status).cmp(&queue_status_rank(right.status)))
                .then_with(|| right_timestamp.cmp(&left_timestamp))
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::status::Status;

    fn make_download(gid: &str, name: &str) -> Download {
        Download {
            gid: gid.to_owned(),
            name: name.to_owned(),
            size: 1000,
            downloaded: 0,
            speed: 0,
            status: Status::Waiting,
            files: Vec::new(),
            torrent: None,
            directory: None,
            source_url: None,
            error_message: None,
        }
    }

    fn make_download_with_status(gid: &str, name: &str, status: Status) -> Download {
        let mut download = make_download(gid, name);
        download.status = status;
        download
    }

    #[test]
    fn first_download_becomes_selected() {
        let mut state = AppState::new();

        state.add_download(make_download("a", "first.zip")).unwrap();

        assert_eq!(state.selected_gid(), Some("a"));
    }

    #[test]
    fn late_update_does_not_reintroduce_removed_download() {
        let mut state = AppState::new();

        state.add_download(make_download("a", "first.zip")).unwrap();
        state.remove_download("a").unwrap();

        state.upsert_download(make_download("a", "first-updated.zip"));

        assert_eq!(state.download_count(), 0);
        assert_eq!(state.selected_gid(), None);
    }

    #[test]
    fn selection_moves_and_wraps() {
        let mut state = AppState::new();

        state.add_download(make_download("a", "first.zip")).unwrap();
        state
            .add_download(make_download("b", "second.zip"))
            .unwrap();

        state.select_next();
        assert_eq!(state.selected_gid(), Some("b"));

        state.select_next();
        assert_eq!(state.selected_gid(), Some("a"));

        state.select_previous();
        assert_eq!(state.selected_gid(), Some("b"));
    }

    #[test]
    fn snapshot_preserves_selected_gid() {
        let mut state = AppState::new();

        state.add_download(make_download("a", "first.zip")).unwrap();
        state
            .add_download(make_download("b", "second.zip"))
            .unwrap();
        state.select_next();

        state
            .replace_downloads(vec![
                make_download("a", "first.zip"),
                make_download("b", "second-updated.zip"),
            ])
            .unwrap();

        assert_eq!(state.selected_gid(), Some("b"));
        assert_eq!(
            state.selected_download().unwrap().name,
            "second-updated.zip"
        );
    }

    #[test]
    fn empty_snapshot_clears_selection() {
        let mut state = AppState::new();

        state.add_download(make_download("a", "first.zip")).unwrap();
        state.replace_downloads(vec![]).unwrap();

        assert_eq!(state.selected_gid(), None);
        assert!(state.selected_download().is_none());
    }

    #[test]
    fn removing_selected_download_selects_another_download() {
        let mut state = AppState::new();

        state.add_download(make_download("a", "first.zip")).unwrap();
        state
            .add_download(make_download("b", "second.zip"))
            .unwrap();

        state.remove_download("a").unwrap();

        assert_eq!(state.selected_gid(), Some("b"));
        assert_eq!(state.download_count(), 1);
    }

    #[test]
    fn removing_last_download_clears_selection() {
        let mut state = AppState::new();
        state.add_download(make_download("a", "first.zip")).unwrap();

        state.remove_download("a").unwrap();

        assert_eq!(state.selected_gid(), None);
        assert_eq!(state.download_count(), 0);
    }

    #[test]
    fn first_seen_timestamp_survives_download_updates() {
        let mut state = AppState::new();

        state.add_download(make_download("a", "first.zip")).unwrap();
        state.set_first_seen_at("a", String::from("2026-12-20 10:00:00"));

        state.upsert_download(make_download("a", "renamed.zip"));

        assert_eq!(state.first_seen_at("a"), Some("2026-12-20 10:00:00"));
    }

    #[test]
    fn removing_download_removes_first_seen_timestamp() {
        let mut state = AppState::new();

        state.add_download(make_download("a", "first.zip")).unwrap();
        state.set_first_seen_at("a", String::from("2026-12-20 10:00:00"));

        state.remove_download("a").unwrap();

        assert_eq!(state.first_seen_at("a"), None);
    }

    #[test]
    fn snapshot_preserves_dates_for_retained_downloads() {
        let mut state = AppState::new();

        state.add_download(make_download("a", "first.zip")).unwrap();
        state
            .add_download(make_download("b", "second.zip"))
            .unwrap();

        state.set_first_seen_at("a", String::from("2026-12-19 10:00:00"));
        state.set_first_seen_at("b", String::from("2026-12-20 10:00:00"));

        state
            .replace_downloads(vec![make_download("b", "second.zip")])
            .unwrap();

        assert_eq!(state.first_seen_at("b"), Some("2026-12-20 10:00:00"));
        assert_eq!(state.first_seen_at("a"), None);
    }

    #[test]
    fn sorts_newer_dates_before_older_dates() {
        let mut state = AppState::new();

        state
            .add_download(make_download_with_status("old", "old.zip", Status::Active))
            .unwrap();

        state
            .add_download(make_download_with_status("new", "new.zip", Status::Paused))
            .unwrap();

        state.set_first_seen_at("old", String::from("2026-12-19 10:00:00"));
        state.set_first_seen_at("new", String::from("2026-12-20 10:00:00"));

        state.sort_queue();

        let gids = state
            .downloads()
            .iter()
            .map(|download| download.gid.as_str())
            .collect::<Vec<_>>();

        assert_eq!(gids, vec!["new", "old"]);
    }

    #[test]
    fn sorts_statuses_by_queue_precedence() {
        let mut state = AppState::new();

        for (gid, name, status, timestamp) in [
            (
                "paused",
                "paused.zip",
                Status::Paused,
                "2026-12-20 12:00:00",
            ),
            (
                "waiting",
                "waiting.zip",
                Status::Waiting,
                "2026-12-20 11:00:00",
            ),
            (
                "active",
                "active.zip",
                Status::Active,
                "2026-12-20 09:00:00",
            ),
        ] {
            state
                .add_download(make_download_with_status(gid, name, status))
                .unwrap();

            state.set_first_seen_at(gid, String::from(timestamp));
        }

        state.sort_queue();

        let gids = state
            .downloads()
            .iter()
            .map(|download| download.gid.as_str())
            .collect::<Vec<_>>();

        assert_eq!(gids, vec!["active", "waiting", "paused"]);
    }

    #[test]
    fn sorts_newest_downloads_first_within_same_status() {
        let mut state = AppState::new();

        state
            .add_download(make_download_with_status(
                "older",
                "older.zip",
                Status::Active,
            ))
            .unwrap();

        state
            .add_download(make_download_with_status(
                "newer",
                "newer.zip",
                Status::Active,
            ))
            .unwrap();

        state.set_first_seen_at("older", String::from("2026-12-20 08:00:00"));
        state.set_first_seen_at("newer", String::from("2026-12-20 12:00:00"));

        state.sort_queue();

        let gids = state
            .downloads()
            .iter()
            .map(|download| download.gid.as_str())
            .collect::<Vec<_>>();

        assert_eq!(gids, vec!["newer", "older"]);
    }

    #[test]
    fn puts_downloads_without_timestamps_last() {
        let mut state = AppState::new();

        state
            .add_download(make_download("unknown", "unknown.zip"))
            .unwrap();
        state
            .add_download(make_download("known", "known.zip"))
            .unwrap();

        state.set_first_seen_at("known", String::from("2026-12-20 10:00:00"));

        state.sort_queue();

        let gids = state
            .downloads()
            .iter()
            .map(|download| download.gid.as_str())
            .collect::<Vec<_>>();

        assert_eq!(gids, vec!["known", "unknown"]);
    }

    #[test]
    fn queue_sort_preserves_selection_and_navigation_order() {
        let mut state = AppState::new();

        state
            .add_download(make_download("older", "older.zip"))
            .unwrap();

        state
            .add_download(make_download("newer", "newer.zip"))
            .unwrap();

        state.set_first_seen_at("older", String::from("2026-12-19 10:00:00"));
        state.set_first_seen_at("newer", String::from("2026-12-20 10:00:00"));

        state.sort_queue();

        assert_eq!(
            state
                .selected_download()
                .map(|download| download.gid.as_str()),
            Some("older")
        );

        state.select_next();

        assert_eq!(
            state
                .selected_download()
                .map(|download| download.gid.as_str()),
            Some("newer")
        );
    }
}
