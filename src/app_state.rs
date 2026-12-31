// Manages download state for the application
use crate::domain::{
    batch::{BatchAggregate, BatchGroup, BatchStatusSummary},
    download::Download,
    status::Status,
};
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

fn compare_added(left: Option<&str>, right: Option<&str>, newest_first: bool) -> Ordering {
    match (left, right) {
        (Some(left), Some(right)) if newest_first => right.cmp(left),
        (Some(left), Some(right)) => left.cmp(right),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}

// for the filtering sidebar
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum QueueFilter {
    #[default]
    All,
    Active,
    Waiting,
    Paused,
    Completed,
    Error,
    Removed,
}

impl QueueFilter {
    pub const ALL: [Self; 7] = [
        Self::All,
        Self::Active,
        Self::Waiting,
        Self::Paused,
        Self::Completed,
        Self::Error,
        Self::Removed,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Active => "Active",
            Self::Waiting => "Waiting",
            Self::Paused => "Paused",
            Self::Completed => "Completed",
            Self::Error => "Error",
            Self::Removed => "Removed",
        }
    }

    fn matches(self, status: Status) -> bool {
        match self {
            Self::All => true,
            Self::Active => matches!(status, Status::Active | Status::Seeding),
            Self::Waiting => status == Status::Waiting,
            Self::Paused => status == Status::Paused,
            Self::Completed => status == Status::Complete,
            Self::Error => status == Status::Error,
            Self::Removed => status == Status::Removed,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum QueueSortMode {
    #[default]
    AddedNewest,
    AddedOldest,
    NameAscending,
    SizeDescending,
}

impl QueueSortMode {
    pub const ALL: [Self; 4] = [
        Self::AddedNewest,
        Self::AddedOldest,
        Self::NameAscending,
        Self::SizeDescending,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::AddedNewest => "Added newest",
            Self::AddedOldest => "Added oldest",
            Self::NameAscending => "Name A-Z",
            Self::SizeDescending => "Size largest",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) enum QueueEntryId {
    Download(String),
    Batch(i64),
}

#[derive(Debug)]
pub(crate) enum QueueEntryKind<'a> {
    Standalone(&'a Download),
    Batch {
        group: &'a BatchGroup,
        children: Vec<&'a Download>,
        aggregate: BatchAggregate,
        status_summary: BatchStatusSummary,
    },
}

#[derive(Debug)]
pub(crate) struct QueueEntry<'a> {
    pub(crate) id: QueueEntryId,
    pub(crate) status: Option<Status>,
    pub(crate) name: &'a str,
    pub(crate) added_at: Option<&'a str>,
    pub(crate) size: u64,
    pub(crate) kind: QueueEntryKind<'a>,
}

fn compare_download_order(
    left: &Download,
    right: &Download,
    timestamps: &HashMap<String, String>,
    sort_mode: QueueSortMode,
) -> Ordering {
    let status_order = queue_status_rank(left.status).cmp(&queue_status_rank(right.status));

    let sort_order = match sort_mode {
        QueueSortMode::AddedNewest => compare_added(
            timestamps.get(&left.gid).map(String::as_str),
            timestamps.get(&right.gid).map(String::as_str),
            true,
        ),
        QueueSortMode::AddedOldest => compare_added(
            timestamps.get(&left.gid).map(String::as_str),
            timestamps.get(&right.gid).map(String::as_str),
            false,
        ),
        QueueSortMode::NameAscending => left.name.to_lowercase().cmp(&right.name.to_lowercase()),
        QueueSortMode::SizeDescending => right.size.cmp(&left.size),
    };

    status_order
        .then(sort_order)
        .then_with(|| left.gid.cmp(&right.gid))
}

fn compare_queue_entry_order(
    left: &QueueEntry<'_>,
    right: &QueueEntry<'_>,
    sort_mode: QueueSortMode,
) -> Ordering {
    let left_status = left.status.map(queue_status_rank).unwrap_or(u8::MAX);
    let right_status = right.status.map(queue_status_rank).unwrap_or(u8::MAX);

    let status_order = left_status.cmp(&right_status);

    let sort_order = match sort_mode {
        QueueSortMode::AddedNewest => compare_added(left.added_at, right.added_at, true),
        QueueSortMode::AddedOldest => compare_added(left.added_at, right.added_at, false),
        QueueSortMode::NameAscending => left.name.to_lowercase().cmp(&right.name.to_lowercase()),
        QueueSortMode::SizeDescending => right.size.cmp(&left.size),
    };

    status_order
        .then(sort_order)
        .then_with(|| left.id.cmp(&right.id))
}

// In-memory collection of downloads, tracked by AriaWatch
pub struct AppState {
    downloads: Vec<Download>,
    batch_groups: Vec<BatchGroup>,
    selected_entry: Option<QueueEntryId>,
    removed_gids: HashSet<String>,
    first_seen_at: HashMap<String, String>,
    filter: QueueFilter,
    collapsed_batch_groups: HashSet<i64>,
    collapsed_torrents: HashSet<String>,
    marked_gids: HashSet<String>,
    search_query: String,
    sort_mode: QueueSortMode,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            downloads: Vec::new(),
            batch_groups: Vec::new(),
            selected_entry: None,
            removed_gids: HashSet::new(),
            first_seen_at: HashMap::new(),
            filter: QueueFilter::All,
            collapsed_batch_groups: HashSet::new(),
            collapsed_torrents: HashSet::new(),
            marked_gids: HashSet::new(),
            search_query: String::new(),
            sort_mode: QueueSortMode::default(),
        }
    }

    pub fn replace_batch_groups(&mut self, batch_groups: Vec<BatchGroup>) {
        let active_group_ids = batch_groups
            .iter()
            .filter(|group| !group.is_removed())
            .map(|group| group.id)
            .collect::<HashSet<_>>();

        self.collapsed_batch_groups
            .retain(|id| active_group_ids.contains(id));

        self.batch_groups = batch_groups;
        self.ensure_selection_visible();
    }

    pub fn batch_groups(&self) -> &[BatchGroup] {
        &self.batch_groups
    }

    pub fn active_batch_groups(&self) -> impl Iterator<Item = &BatchGroup> {
        self.batch_groups.iter().filter(|group| !group.is_removed())
    }

    pub fn batch_group_for_gid(&self, gid: &str) -> Option<&BatchGroup> {
        self.active_batch_groups()
            .find(|group| group.child_gids.iter().any(|child_gid| child_gid == gid))
    }

    fn selected_gid(&self) -> Option<&str> {
        match self.selected_entry.as_ref() {
            Some(QueueEntryId::Download(gid)) => Some(gid),
            _ => None,
        }
    }

    pub(crate) fn selected_entry_id(&self) -> Option<&QueueEntryId> {
        self.selected_entry.as_ref()
    }

    pub fn selected_download(&self) -> Option<&Download> {
        let gid = self.selected_gid()?;
        self.downloads.iter().find(|download| download.gid == gid)
    }

    pub fn selected_batch_group(&self) -> Option<&BatchGroup> {
        let Some(QueueEntryId::Batch(id)) = self.selected_entry.as_ref() else {
            return None;
        };

        self.active_batch_groups().find(|group| group.id == *id)
    }

    pub fn is_marked(&self, gid: &str) -> bool {
        self.marked_gids.contains(gid)
    }

    pub fn marked_count(&self) -> usize {
        self.marked_gids.len()
    }

    pub fn marked_downloads(&self) -> impl Iterator<Item = &Download> + '_ {
        self.downloads
            .iter()
            .filter(|download| self.marked_gids.contains(&download.gid))
    }

    pub fn toggle_mark(&mut self, gid: &str) -> Option<bool> {
        if !self.downloads.iter().any(|download| download.gid == gid) {
            return None;
        }

        if self.marked_gids.remove(gid) {
            Some(false)
        } else {
            self.marked_gids.insert(gid.to_owned());
            Some(true)
        }
    }

    pub fn clear_marks(&mut self) {
        self.marked_gids.clear();
    }

    pub fn filter(&self) -> QueueFilter {
        self.filter
    }

    pub fn filtered_downloads(&self) -> impl Iterator<Item = &Download> + '_ {
        let filter = self.filter;
        let query = self.search_query.to_lowercase();

        self.downloads.iter().filter(move |download| {
            filter.matches(download.status) && Self::matches_search(download, &query)
        })
    }

    pub(crate) fn queue_entries(&self) -> Vec<QueueEntry<'_>> {
        let matching_gids = self
            .filtered_downloads()
            .map(|download| download.gid.as_str())
            .collect::<HashSet<_>>();

        let active_groups = self.active_batch_groups().collect::<Vec<_>>();

        let grouped_gids = active_groups
            .iter()
            .flat_map(|group| group.child_gids.iter().map(String::as_str))
            .collect::<HashSet<_>>();

        let mut entries = Vec::new();

        // build batch-parent entries and their independently tracked children
        for group in active_groups {
            let group_gids = group
                .child_gids
                .iter()
                .map(String::as_str)
                .collect::<HashSet<_>>();

            let mut matching_children = Vec::new();
            let mut remaining_children = Vec::new();

            for download in &self.downloads {
                if !group_gids.contains(download.gid.as_str()) {
                    continue;
                }

                if matching_gids.contains(download.gid.as_str()) {
                    matching_children.push(download);
                } else {
                    remaining_children.push(download);
                }
            }

            // a batch is visible only when at least one child matches
            if matching_children.is_empty() {
                continue;
            }

            let timestamps = &self.first_seen_at;
            let sort_mode = self.sort_mode;

            // matching children remain first, but both sections use normal queue ordering internally
            matching_children
                .sort_by(|left, right| compare_download_order(left, right, timestamps, sort_mode));

            remaining_children
                .sort_by(|left, right| compare_download_order(left, right, timestamps, sort_mode));

            matching_children.append(&mut remaining_children);

            let status_summary = group.status_summary(&self.downloads);
            let aggregate = group.aggregate(&self.downloads);

            entries.push(QueueEntry {
                id: QueueEntryId::Batch(group.id),
                status: status_summary.representative_status,
                name: &group.name,
                added_at: (!group.created_at.is_empty()).then_some(group.created_at.as_str()),
                size: aggregate.size,
                kind: QueueEntryKind::Batch {
                    group,
                    children: matching_children,
                    aggregate,
                    status_summary,
                },
            });
        }

        // Standalone downloads participate in the same top-level queue.
        for download in &self.downloads {
            if grouped_gids.contains(download.gid.as_str())
                || !matching_gids.contains(download.gid.as_str())
            {
                continue;
            }

            entries.push(QueueEntry {
                id: QueueEntryId::Download(download.gid.clone()),
                status: Some(download.status),
                name: &download.name,
                added_at: self.first_seen_at.get(&download.gid).map(String::as_str),
                size: download.size,
                kind: QueueEntryKind::Standalone(download),
            });
        }

        entries.sort_by(|left, right| compare_queue_entry_order(left, right, self.sort_mode));

        entries
    }

    pub(crate) fn visible_queue_items(&self) -> Vec<QueueEntryId> {
        let mut items = Vec::new();

        for entry in self.queue_entries() {
            match entry.kind {
                QueueEntryKind::Standalone(download) => {
                    items.push(QueueEntryId::Download(download.gid.clone()));
                }

                QueueEntryKind::Batch {
                    group, children, ..
                } => {
                    items.push(QueueEntryId::Batch(group.id));

                    if !self.collapsed_batch_groups.contains(&group.id) {
                        items.extend(
                            children
                                .into_iter()
                                .map(|download| QueueEntryId::Download(download.gid.clone())),
                        );
                    }
                }
            }
        }

        items
    }

    pub fn filter_count(&self, filter: QueueFilter) -> usize {
        let query = self.search_query.to_lowercase();

        self.downloads
            .iter()
            .filter(|download| {
                filter.matches(download.status) && Self::matches_search(download, &query)
            })
            .count()
    }

    pub fn set_filter(&mut self, filter: QueueFilter) {
        self.filter = filter;
        self.ensure_selection_visible();
    }

    pub fn search_query(&self) -> &str {
        &self.search_query
    }

    pub fn set_search_query(&mut self, query: String) {
        self.search_query = query.trim().to_owned();
        self.ensure_selection_visible();
    }

    fn matches_search(download: &Download, query: &str) -> bool {
        query.is_empty()
            || download.name.to_lowercase().contains(query)
            || download.gid.to_ascii_lowercase().contains(query)
            || (download.is_multi_file_torrent()
                && download
                    .files
                    .iter()
                    .any(|file| file.path.to_lowercase().contains(query)))
    }

    pub fn select_next_filter(&mut self) {
        let current = QueueFilter::ALL
            .iter()
            .position(|filter| *filter == self.filter)
            .unwrap_or(0);
        self.set_filter(QueueFilter::ALL[(current + 1) % QueueFilter::ALL.len()]);
    }

    pub fn select_previous_filter(&mut self) {
        let current = QueueFilter::ALL
            .iter()
            .position(|filter| *filter == self.filter)
            .unwrap_or(0);
        let previous = (current + QueueFilter::ALL.len() - 1) % QueueFilter::ALL.len();

        self.set_filter(QueueFilter::ALL[previous]);
    }

    fn ensure_selection_visible(&mut self) {
        let visible = self.visible_queue_items();
        let current_is_visible = self
            .selected_entry
            .as_ref()
            .is_some_and(|selected| visible.contains(selected));

        if current_is_visible {
            return;
        }

        self.selected_entry = visible.into_iter().next();
    }

    pub fn move_selection_by(&mut self, steps: usize, forward: bool) {
        if steps == 0 {
            return;
        }

        let visible = self.visible_queue_items();

        if visible.is_empty() {
            self.selected_entry = None;
            return;
        }

        let current_index = self
            .selected_entry
            .as_ref()
            .and_then(|selected| visible.iter().position(|entry| entry == selected));

        let start_index =
            current_index.unwrap_or_else(|| if forward { visible.len() - 1 } else { 0 });

        let offset = steps % visible.len();

        let target_index = if forward {
            (start_index + offset) % visible.len()
        } else {
            (start_index + visible.len() - offset) % visible.len()
        };

        self.selected_entry = Some(visible[target_index].clone());
    }

    pub fn select_next(&mut self) {
        self.move_selection_by(1, true);
    }

    pub fn select_previous(&mut self) {
        self.move_selection_by(1, false);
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

        self.downloads.push(download);
        self.ensure_selection_visible();

        Ok(())
    }

    pub fn remove_download(&mut self, gid: &str) -> Result<(), String> {
        self.removed_gids.insert(gid.to_owned());

        let index = self
            .downloads
            .iter()
            .position(|download| download.gid.as_str() == gid)
            .ok_or_else(|| format!("Download {gid} is not tracked"))?;

        let was_selected = matches!(self.selected_entry.as_ref(), Some(QueueEntryId::Download(selected_gid)) if selected_gid == gid);

        self.downloads.remove(index);
        self.first_seen_at.remove(gid);
        self.marked_gids.remove(gid);
        self.collapsed_torrents.remove(gid);

        if was_selected {
            self.selected_entry = None;
        }

        self.ensure_selection_visible();

        Ok(())
    }

    // Updates existing download or tracks a new one
    pub fn upsert_download(&mut self, download: Download) {
        if self.is_removed_gid(&download.gid) {
            return;
        }

        let download_gid = download.gid.clone();

        if let Some(existing) = self
            .downloads
            .iter_mut()
            .find(|existing| existing.gid == download.gid)
        {
            *existing = download;
        } else {
            self.downloads.push(download);
        }

        let remains_multi_file_torrents = self
            .downloads
            .iter()
            .any(|tracked| tracked.gid == download_gid && tracked.is_multi_file_torrent());

        if !remains_multi_file_torrents {
            self.collapsed_torrents.remove(&download_gid);
        }

        self.ensure_selection_visible();
    }

    // Replace the tracked list with a fresh validated snapshot
    pub fn replace_downloads(&mut self, downloads: Vec<Download>) -> Result<(), String> {
        let selected_entry = self.selected_entry.clone();
        let mut replacement = Self::new();
        replacement.batch_groups = self.batch_groups.clone();
        replacement.filter = self.filter();
        replacement.search_query = self.search_query.clone();
        replacement.sort_mode = self.sort_mode;
        replacement.removed_gids = self.removed_gids.clone();
        replacement.collapsed_batch_groups = self.collapsed_batch_groups.clone();
        replacement.collapsed_torrents = self.collapsed_torrents.clone();

        let mut seen = HashSet::with_capacity(downloads.len());
        for download in downloads {
            if !replacement.is_removed_gid(&download.gid) {
                continue;
            }
            if !seen.insert(download.gid.clone()) {
                return Err(format!("Download with GID {} already exists", download.gid));
            }
            replacement.downloads.push(download);
        }

        let available_torrents = replacement
            .downloads
            .iter()
            .filter(|download| download.is_multi_file_torrent())
            .map(|download| download.gid.clone())
            .collect::<HashSet<_>>();

        replacement
            .collapsed_torrents
            .retain(|gid| available_torrents.contains(gid));

        for download in &replacement.downloads {
            if let Some(timestamp) = self.first_seen_at.get(&download.gid) {
                replacement
                    .first_seen_at
                    .insert(download.gid.clone(), timestamp.clone());
            }

            if self.marked_gids.contains(&download.gid) {
                replacement.marked_gids.insert(download.gid.clone());
            }
        }

        if let Some(entry) = selected_entry
            && replacement.visible_queue_items().contains(&entry)
        {
            replacement.selected_entry = Some(entry)
        }

        replacement.ensure_selection_visible();

        self.downloads = replacement.downloads;
        self.selected_entry = replacement.selected_entry;
        self.first_seen_at = replacement.first_seen_at;
        self.marked_gids = replacement.marked_gids;
        self.collapsed_torrents = replacement.collapsed_torrents;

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
        let sort_mode = self.sort_mode;

        self.downloads
            .sort_by(|left, right| compare_download_order(left, right, timestamps, sort_mode));
    }

    pub fn is_batch_collapsed(&self, group_id: i64) -> bool {
        self.collapsed_batch_groups.contains(&group_id)
    }

    pub fn toggle_batch_group(&mut self, group_id: i64) -> bool {
        let collapsed = if self.collapsed_batch_groups.remove(&group_id) {
            false
        } else {
            self.collapsed_batch_groups.insert(group_id);
            true
        };

        self.ensure_selection_visible();
        collapsed
    }

    pub fn is_torrent_collapsed(&self, gid: &str) -> bool {
        self.collapsed_torrents.contains(gid)
    }

    pub fn toggle_torrent(&mut self, gid: &str) -> Option<bool> {
        let is_multi_file_torrent = self
            .downloads
            .iter()
            .any(|download| download.gid == gid && download.is_multi_file_torrent());

        if !is_multi_file_torrent {
            return None;
        }

        Some(if self.collapsed_torrents.remove(gid) {
            false
        } else {
            self.collapsed_torrents.insert(gid.to_owned());
            true
        })
    }

    pub fn sort_mode(&self) -> QueueSortMode {
        self.sort_mode
    }

    pub fn cycle_sort_mode(&mut self, reverse: bool) {
        let current = QueueSortMode::ALL
            .iter()
            .position(|mode| *mode == self.sort_mode)
            .unwrap_or(0);

        let next = if reverse {
            (current + QueueSortMode::ALL.len() - 1) % QueueSortMode::ALL.len()
        } else {
            (current + 1) % QueueSortMode::ALL.len()
        };

        self.sort_mode = QueueSortMode::ALL[next];
        self.sort_queue();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{
        download::{DownloadFile, TorrentStats},
        status::Status,
    };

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

    fn make_multi_file_torrent(gid: &str, name: &str, status: Status) -> Download {
        let mut download = make_download_with_status(gid, name, status);

        download.size = 200;
        download.downloaded = 75;

        download.torrent = Some(TorrentStats {
            seeders: Some(2),
            peers: Some(4),
            upload_speed: Some(0),
            uploaded: Some(0),
        });

        download.files = vec![
            DownloadFile {
                path: format!("{name}/part-1.bin"),
                size: 100,
                downloaded: 75,
            },
            DownloadFile {
                path: format!("{name}/part-2.bin"),
                size: 100,
                downloaded: 0,
            },
        ];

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
    fn selection_moves_by_multiple_entries_and_wraps() {
        let mut state = AppState::new();

        for (gid, name) in [
            ("a", "first.zip"),
            ("b", "second.zip"),
            ("c", "third.zip"),
            ("d", "fourth.zip"),
        ] {
            state.add_download(make_download(gid, name)).unwrap();
        }

        // Move forward by two entries.
        state.move_selection_by(2, true);
        assert_eq!(state.selected_gid(), Some("c"));

        // Move backward by two entries.
        state.move_selection_by(2, false);
        assert_eq!(state.selected_gid(), Some("a"));

        // Moving backward wraps around.
        state.move_selection_by(1, false);
        assert_eq!(state.selected_gid(), Some("d"));

        // Multi-entry forward movement also wraps.
        state.move_selection_by(2, true);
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
    fn status_precedence_takes_priority_over_date() {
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

        assert_eq!(gids, vec!["old", "new"]);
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

    #[test]
    fn active_filter_includes_active_and_seeding_downloads() {
        let mut state = AppState::new();

        for (gid, status) in [
            ("active", Status::Active),
            ("seeding", Status::Seeding),
            ("waiting", Status::Waiting),
            ("paused", Status::Paused),
            ("complete", Status::Complete),
            ("error", Status::Error),
            ("removed", Status::Removed),
        ] {
            state
                .add_download(make_download_with_status(gid, gid, status))
                .unwrap();
        }

        assert_eq!(state.filter_count(QueueFilter::All), 7);
        assert_eq!(state.filter_count(QueueFilter::Active), 2);
        assert_eq!(state.filter_count(QueueFilter::Waiting), 1);
        assert_eq!(state.filter_count(QueueFilter::Paused), 1);
        assert_eq!(state.filter_count(QueueFilter::Completed), 1);
        assert_eq!(state.filter_count(QueueFilter::Error), 1);
        assert_eq!(state.filter_count(QueueFilter::Removed), 1);
    }

    #[test]
    fn changing_filter_selects_first_matching_download() {
        let mut state = AppState::new();

        state
            .add_download(make_download_with_status(
                "active",
                "active.zip",
                Status::Active,
            ))
            .unwrap();

        state
            .add_download(make_download_with_status(
                "paused",
                "paused.zip",
                Status::Paused,
            ))
            .unwrap();

        state.set_filter(QueueFilter::Paused);

        assert_eq!(state.selected_gid(), Some("paused"));
        assert_eq!(
            state.visible_queue_items(),
            vec![QueueEntryId::Download(String::from("paused"))]
        );
    }

    #[test]
    fn changing_filter_preserves_selection_when_still_visible() {
        let mut state = AppState::new();

        state
            .add_download(make_download_with_status(
                "active",
                "active.zip",
                Status::Active,
            ))
            .unwrap();

        state
            .add_download(make_download_with_status(
                "paused",
                "paused.zip",
                Status::Paused,
            ))
            .unwrap();

        state.select_next();
        state.set_filter(QueueFilter::All);

        assert_eq!(state.selected_gid(), Some("paused"));
    }

    #[test]
    fn navigation_only_visits_downloads_matching_current_filter() {
        let mut state = AppState::new();

        for (gid, status) in [
            ("active-1", Status::Active),
            ("paused", Status::Paused),
            ("active-2", Status::Active),
        ] {
            state
                .add_download(make_download_with_status(gid, gid, status))
                .unwrap();
        }

        state.set_filter(QueueFilter::Active);

        assert_eq!(state.selected_gid(), Some("active-1"));

        state.select_next();
        assert_eq!(state.selected_gid(), Some("active-2"));

        state.select_next();
        assert_eq!(state.selected_gid(), Some("active-1"));
    }

    #[test]
    fn filter_navigation_wraps_around() {
        let mut state = AppState::new();

        assert_eq!(state.filter(), QueueFilter::All);

        state.select_next_filter();
        assert_eq!(state.filter(), QueueFilter::Active);

        state.select_previous_filter();
        assert_eq!(state.filter(), QueueFilter::All);

        state.select_previous_filter();
        assert_eq!(state.filter(), QueueFilter::Removed);
    }

    #[test]
    fn standalone_downloads_of_all_statuses_remain_visible_and_navigable() {
        let mut state = AppState::new();

        let downloads = [
            ("active", Status::Active),
            ("seeding", Status::Seeding),
            ("waiting", Status::Waiting),
            ("paused", Status::Paused),
            ("complete", Status::Complete),
            ("error", Status::Error),
            ("removed", Status::Removed),
        ];

        for (gid, status) in downloads {
            state
                .add_download(make_download_with_status(gid, gid, status))
                .unwrap();
        }

        let expected = vec![
            QueueEntryId::Download(String::from("active")),
            QueueEntryId::Download(String::from("seeding")),
            QueueEntryId::Download(String::from("waiting")),
            QueueEntryId::Download(String::from("paused")),
            QueueEntryId::Download(String::from("complete")),
            QueueEntryId::Download(String::from("error")),
            QueueEntryId::Download(String::from("removed")),
        ];

        assert_eq!(state.visible_queue_items(), expected);

        for expected_gid in [
            "seeding", "waiting", "paused", "complete", "error", "removed", "active",
        ] {
            state.select_next();
            assert_eq!(state.selected_gid(), Some(expected_gid));
        }
    }

    #[test]
    fn snapshot_preserves_filter_and_selects_matching_download() {
        let mut state = AppState::new();

        state
            .add_download(make_download_with_status(
                "selected",
                "selected.zip",
                Status::Active,
            ))
            .unwrap();

        state.set_filter(QueueFilter::Active);

        state
            .replace_downloads(vec![
                make_download_with_status("selected", "selected.zip", Status::Paused),
                make_download_with_status("active", "active.zip", Status::Active),
            ])
            .unwrap();

        assert_eq!(state.filter(), QueueFilter::Active);
        assert_eq!(state.selected_gid(), Some("active"));

        assert_eq!(
            state.visible_queue_items(),
            vec![QueueEntryId::Download(String::from("active"))]
        );
    }

    #[test]
    fn snapshot_does_not_reintroduce_removed_downloads() {
        let mut state = AppState::new();

        state
            .add_download(make_download("removed", "removed.zip"))
            .unwrap();

        state.remove_download("removed").unwrap();

        state
            .replace_downloads(vec![make_download("removed", "removed.zip")])
            .unwrap();

        assert_eq!(state.download_count(), 0);
        assert!(state.is_removed_gid("removed"));
    }

    #[test]
    fn marking_a_download_does_not_change_cursor_selection() {
        let mut state = AppState::new();

        state.add_download(make_download("a", "first.zip")).unwrap();
        state
            .add_download(make_download("b", "second.zip"))
            .unwrap();

        assert_eq!(state.selected_gid(), Some("a"));

        assert_eq!(state.toggle_mark("b"), Some(true));

        assert_eq!(state.selected_gid(), Some("a"));
        assert!(state.is_marked("b"));
        assert_eq!(state.marked_count(), 1);

        assert_eq!(state.toggle_mark("b"), Some(false));
        assert!(!state.is_marked("b"));
        assert_eq!(state.marked_count(), 0);
    }

    #[test]
    fn removing_download_clears_its_mark() {
        let mut state = AppState::new();

        state.add_download(make_download("a", "first.zip")).unwrap();
        state.toggle_mark("a");

        state.remove_download("a").unwrap();

        assert!(!state.is_marked("a"));
        assert_eq!(state.marked_count(), 0);
    }

    #[test]
    fn snapshot_preserves_marks_for_retained_downloads_only() {
        let mut state = AppState::new();

        state.add_download(make_download("a", "first.zip")).unwrap();
        state
            .add_download(make_download("b", "second.zip"))
            .unwrap();

        state.toggle_mark("a");
        state.toggle_mark("b");

        state
            .replace_downloads(vec![make_download("a", "first-updated.zip")])
            .unwrap();

        assert_eq!(state.marked_count(), 1);
        assert!(state.is_marked("a"));
        assert!(!state.is_marked("b"));
    }

    #[test]
    fn clearing_marks_does_not_clear_cursor_selection() {
        let mut state = AppState::new();

        state.add_download(make_download("a", "first.zip")).unwrap();
        state.toggle_mark("a");

        state.clear_marks();

        assert_eq!(state.selected_gid(), Some("a"));
        assert_eq!(state.marked_count(), 0);
    }

    #[test]
    fn search_matches_download_names_case_insensitively() {
        let mut state = AppState::new();

        state
            .add_download(make_download("a", "Example.zip"))
            .unwrap();
        state
            .add_download(make_download("b", "Another.zip"))
            .unwrap();

        state.set_search_query(String::from("EXAMPLE"));

        assert_eq!(
            state
                .filtered_downloads()
                .map(|download| download.gid.as_str())
                .collect::<Vec<_>>(),
            vec!["a"]
        );
    }

    #[test]
    fn search_matches_download_gid() {
        let mut state = AppState::new();

        state
            .add_download(make_download("0123456789abcdef", "example.zip"))
            .unwrap();

        state.set_search_query(String::from("ABCDEF"));

        assert_eq!(state.filtered_downloads().count(), 1);
    }

    #[test]
    fn search_and_status_filter_are_combined() {
        let mut state = AppState::new();

        state
            .add_download(make_download_with_status(
                "a",
                "example-active.zip",
                Status::Active,
            ))
            .unwrap();

        state
            .add_download(make_download_with_status(
                "b",
                "example-paused.zip",
                Status::Paused,
            ))
            .unwrap();

        state.set_search_query(String::from("example"));
        state.set_filter(QueueFilter::Active);

        assert_eq!(state.filtered_downloads().count(), 1);
        assert_eq!(state.filter_count(QueueFilter::Active), 1);
        assert_eq!(state.filter_count(QueueFilter::Paused), 1);
        assert_eq!(state.filter_count(QueueFilter::All), 2);
    }

    #[test]
    fn changing_search_moves_selection_to_a_matching_download() {
        let mut state = AppState::new();

        state.add_download(make_download("a", "alpha.zip")).unwrap();
        state.add_download(make_download("b", "beta.zip")).unwrap();

        assert_eq!(state.selected_gid(), Some("a"));

        state.set_search_query(String::from("beta"));

        assert_eq!(state.selected_gid(), Some("b"));
        assert_eq!(
            state.visible_queue_items(),
            vec![QueueEntryId::Download(String::from("b"))]
        );
    }

    #[test]
    fn clearing_search_restores_all_matching_downloads() {
        let mut state = AppState::new();

        state.add_download(make_download("a", "alpha.zip")).unwrap();
        state.add_download(make_download("b", "beta.zip")).unwrap();

        state.set_search_query(String::from("alpha"));
        assert_eq!(state.filtered_downloads().count(), 1);

        state.set_search_query(String::new());

        assert_eq!(state.filtered_downloads().count(), 2);
    }

    #[test]
    fn sort_modes_cycle_forward_and_wrap() {
        let mut state = AppState::new();

        assert_eq!(state.sort_mode(), QueueSortMode::AddedNewest);

        state.cycle_sort_mode(false);
        assert_eq!(state.sort_mode(), QueueSortMode::AddedOldest);

        state.cycle_sort_mode(false);
        assert_eq!(state.sort_mode(), QueueSortMode::NameAscending);

        state.cycle_sort_mode(false);
        assert_eq!(state.sort_mode(), QueueSortMode::SizeDescending);

        state.cycle_sort_mode(false);
        assert_eq!(state.sort_mode(), QueueSortMode::AddedNewest);
    }

    #[test]
    fn sort_modes_cycle_backward() {
        let mut state = AppState::new();

        state.cycle_sort_mode(true);

        assert_eq!(state.sort_mode(), QueueSortMode::SizeDescending);
    }

    #[test]
    fn name_sort_is_case_insensitive_and_preserves_status_precedence() {
        let mut state = AppState::new();

        state
            .add_download(make_download_with_status("z", "Zulu.zip", Status::Active))
            .unwrap();

        state
            .add_download(make_download_with_status("a", "alpha.zip", Status::Active))
            .unwrap();

        state
            .add_download(make_download_with_status(
                "paused",
                "AAA.zip",
                Status::Paused,
            ))
            .unwrap();

        state.cycle_sort_mode(false);
        state.cycle_sort_mode(false);

        let gids = state
            .downloads()
            .iter()
            .map(|download| download.gid.as_str())
            .collect::<Vec<_>>();

        assert_eq!(gids, vec!["a", "z", "paused"]);
    }

    #[test]
    fn size_sort_orders_largest_downloads_first() {
        let mut state = AppState::new();

        let mut small = make_download_with_status("small", "small.zip", Status::Active);
        small.size = 100;

        let mut large = make_download_with_status("large", "large.zip", Status::Active);
        large.size = 900;

        let mut medium = make_download_with_status("medium", "medium.zip", Status::Active);
        medium.size = 500;

        state.add_download(small).unwrap();
        state.add_download(large).unwrap();
        state.add_download(medium).unwrap();

        for _ in 0..3 {
            state.cycle_sort_mode(false);
        }

        assert_eq!(
            state
                .downloads()
                .iter()
                .map(|download| download.gid.as_str())
                .collect::<Vec<_>>(),
            vec!["large", "medium", "small"]
        );
    }

    #[test]
    fn oldest_added_sort_keeps_missing_timestamps_last() {
        let mut state = AppState::new();

        state
            .add_download(make_download("unknown", "unknown.zip"))
            .unwrap();
        state
            .add_download(make_download("older", "older.zip"))
            .unwrap();
        state
            .add_download(make_download("newer", "newer.zip"))
            .unwrap();

        state.set_first_seen_at("older", String::from("2026-12-19 10:00:00"));
        state.set_first_seen_at("newer", String::from("2026-12-20 10:00:00"));

        state.cycle_sort_mode(false);

        assert_eq!(
            state
                .downloads()
                .iter()
                .map(|download| download.gid.as_str())
                .collect::<Vec<_>>(),
            vec!["older", "newer", "unknown"]
        );
    }

    #[test]
    fn snapshot_preserves_search_and_sort_settings() {
        let mut state = AppState::new();

        state.add_download(make_download("a", "alpha.zip")).unwrap();
        state.add_download(make_download("b", "beta.zip")).unwrap();

        state.set_search_query(String::from("alpha"));
        state.cycle_sort_mode(false);

        state
            .replace_downloads(vec![
                make_download("a", "alpha-updated.zip"),
                make_download("b", "beta.zip"),
            ])
            .unwrap();

        assert_eq!(state.search_query(), "alpha");
        assert_eq!(state.sort_mode(), QueueSortMode::AddedOldest);
        assert_eq!(state.filtered_downloads().count(), 1);
    }

    #[test]
    fn batch_membership_survives_download_snapshot_replacement() {
        let mut state = AppState::new();

        state.replace_batch_groups(vec![BatchGroup {
            id: 1,
            name: String::from("video-parts"),
            created_at: String::from("2026-12-25 12:00:00"),
            removed_at: None,
            child_gids: vec![String::from("first-gid"), String::from("second-gid")],
        }]);

        state
            .replace_downloads(vec![make_download("first-gid", "part-1.mkv")])
            .unwrap();

        assert_eq!(state.batch_groups().len(), 1);
        assert_eq!(
            state.batch_groups()[0].child_gids,
            vec![String::from("first-gid"), String::from("second-gid"),]
        );
    }

    #[test]
    fn removed_batch_groups_remain_available_but_are_not_active() {
        let mut state = AppState::new();

        state.replace_batch_groups(vec![
            BatchGroup {
                id: 1,
                name: String::from("active-batch"),
                created_at: String::from("2026-12-25 12:00:00"),
                removed_at: None,
                child_gids: vec![String::from("active-gid")],
            },
            BatchGroup {
                id: 2,
                name: String::from("removed-batch"),
                created_at: String::from("2026-12-25 11:00:00"),
                removed_at: Some(String::from("2026-12-25 13:00:00")),
                child_gids: vec![String::from("removed-gid")],
            },
        ]);

        assert_eq!(state.batch_groups().len(), 2);
        assert_eq!(
            state
                .active_batch_groups()
                .map(|group| group.id)
                .collect::<Vec<_>>(),
            vec![1]
        );
    }

    #[test]
    fn finds_active_batch_group_from_child_gid() {
        let mut state = AppState::new();

        state.replace_batch_groups(vec![BatchGroup {
            id: 1,
            name: String::from("video-parts"),
            created_at: String::from("2026-12-25 12:00:00"),
            removed_at: None,
            child_gids: vec![String::from("child-one"), String::from("child-two")],
        }]);

        assert_eq!(
            state.batch_group_for_gid("child-two").map(|group| group.id),
            Some(1)
        );

        assert!(state.batch_group_for_gid("unknown-gid").is_none());
    }

    #[test]
    fn batch_navigation_follows_rendered_child_order() {
        let mut state = AppState::new();

        state.replace_batch_groups(vec![BatchGroup {
            id: 1,
            name: String::from("test-batch"),
            created_at: String::from("2026-12-25 12:00:00"),
            removed_at: None,
            child_gids: vec![
                String::from("third"),
                String::from("first"),
                String::from("second"),
            ],
        }]);

        state
            .add_download(make_download_with_status(
                "first",
                "first.zip",
                Status::Active,
            ))
            .unwrap();

        state
            .add_download(make_download_with_status(
                "second",
                "second.zip",
                Status::Paused,
            ))
            .unwrap();

        state
            .add_download(make_download_with_status(
                "third",
                "third.zip",
                Status::Waiting,
            ))
            .unwrap();

        state.sort_queue();

        assert_eq!(state.selected_entry_id(), Some(&QueueEntryId::Batch(1)));
        assert!(state.selected_download().is_none());

        state.select_next();
        assert_eq!(state.selected_gid(), Some("first"));

        state.select_next();
        assert_eq!(state.selected_gid(), Some("third"));

        // Batch children remain visible alongside standalone downloads.
        assert_eq!(
            state.visible_queue_items(),
            vec![
                QueueEntryId::Batch(1),
                QueueEntryId::Download(String::from("first")),
                QueueEntryId::Download(String::from("third")),
                QueueEntryId::Download(String::from("second")),
            ]
        );
    }

    #[test]
    fn batch_filter_promotes_matches_but_keeps_siblings_navigable() {
        let mut state = AppState::new();

        state.replace_batch_groups(vec![BatchGroup {
            id: 1,
            name: String::from("test-batch"),
            created_at: String::from("2026-12-25 12:00:00"),
            removed_at: None,
            child_gids: vec![
                String::from("paused"),
                String::from("active"),
                String::from("waiting"),
            ],
        }]);

        state
            .add_download(make_download_with_status(
                "paused",
                "paused.zip",
                Status::Paused,
            ))
            .unwrap();

        state
            .add_download(make_download_with_status(
                "active",
                "active.zip",
                Status::Active,
            ))
            .unwrap();

        state
            .add_download(make_download_with_status(
                "waiting",
                "waiting.zip",
                Status::Waiting,
            ))
            .unwrap();

        state.set_filter(QueueFilter::Active);

        assert_eq!(
            state.visible_queue_items(),
            vec![
                QueueEntryId::Batch(1),
                QueueEntryId::Download(String::from("active")),
                QueueEntryId::Download(String::from("waiting")),
                QueueEntryId::Download(String::from("paused")),
            ]
        );

        // The paused child remains visible as a sibling of the matching active child.
        assert_eq!(state.selected_entry_id(), Some(&QueueEntryId::Batch(1)));

        state.select_next();

        assert_eq!(state.selected_gid(), Some("active"));
    }

    #[test]
    fn snapshot_preserves_selection_of_batch_sibling_outside_active_filter() {
        let mut state = AppState::new();

        state.replace_batch_groups(vec![BatchGroup {
            id: 1,
            name: String::from("test-batch"),
            created_at: String::from("2026-12-25 12:00:00"),
            removed_at: None,
            child_gids: vec![
                String::from("paused"),
                String::from("active"),
                String::from("waiting"),
            ],
        }]);

        for (gid, status) in [
            ("paused", Status::Paused),
            ("active", Status::Active),
            ("waiting", Status::Waiting),
        ] {
            state
                .add_download(make_download_with_status(gid, gid, status))
                .unwrap();
        }

        state.set_filter(QueueFilter::Active);
        state.select_next();
        state.select_next();
        state.select_next();

        assert_eq!(state.selected_gid(), Some("paused"));

        state
            .replace_downloads(vec![
                make_download_with_status("paused", "paused", Status::Paused),
                make_download_with_status("active", "active", Status::Active),
                make_download_with_status("waiting", "waiting", Status::Waiting),
            ])
            .unwrap();

        assert_eq!(state.selected_gid(), Some("paused"));

        assert_eq!(
            state.visible_queue_items(),
            vec![
                QueueEntryId::Batch(1),
                QueueEntryId::Download(String::from("active")),
                QueueEntryId::Download(String::from("waiting")),
                QueueEntryId::Download(String::from("paused")),
            ]
        );
    }

    #[test]
    fn ungrouping_moves_selection_to_a_visible_download() {
        let mut state = AppState::new();

        state.replace_batch_groups(vec![BatchGroup {
            id: 1,
            name: String::from("test-batch"),
            created_at: String::from("2026-12-25 12:00:00"),
            removed_at: None,
            child_gids: vec![
                String::from("paused"),
                String::from("active"),
                String::from("waiting"),
            ],
        }]);

        for (gid, status) in [
            ("paused", Status::Paused),
            ("active", Status::Active),
            ("waiting", Status::Waiting),
        ] {
            state
                .add_download(make_download_with_status(gid, gid, status))
                .unwrap();
        }

        state.set_filter(QueueFilter::Active);

        // Move from the parent to the first matching child, then to a sibling.
        state.select_next();
        state.select_next();

        assert_eq!(state.selected_gid(), Some("waiting"));

        state.replace_batch_groups(Vec::new());

        assert_eq!(state.selected_gid(), Some("active"));
    }

    #[test]
    fn queue_entries_order_batch_parents_with_standalone_downloads() {
        let mut state = AppState::new();

        state.replace_batch_groups(vec![BatchGroup {
            id: 1,
            name: String::from("video-parts"),
            created_at: String::from("2026-12-25 12:00:00"),
            removed_at: None,
            child_gids: vec![String::from("batch-waiting"), String::from("batch-paused")],
        }]);

        for (gid, status) in [
            ("active", Status::Active),
            ("batch-waiting", Status::Waiting),
            ("batch-paused", Status::Paused),
            ("waiting", Status::Waiting),
            ("paused", Status::Paused),
        ] {
            state
                .add_download(make_download_with_status(gid, gid, status))
                .unwrap();
        }

        state.set_first_seen_at("active", String::from("2026-12-25 09:00:00"));
        state.set_first_seen_at("batch-waiting", String::from("2026-12-25 11:00:00"));
        state.set_first_seen_at("batch-paused", String::from("2026-12-25 10:00:00"));
        state.set_first_seen_at("waiting", String::from("2026-12-25 10:30:00"));
        state.set_first_seen_at("paused", String::from("2026-12-25 08:00:00"));

        state.sort_queue();

        let ids = state
            .queue_entries()
            .into_iter()
            .map(|entry| entry.id)
            .collect::<Vec<_>>();

        assert_eq!(
            ids,
            vec![
                QueueEntryId::Download(String::from("active")),
                QueueEntryId::Batch(1),
                QueueEntryId::Download(String::from("waiting")),
                QueueEntryId::Download(String::from("paused")),
            ]
        );
    }

    #[test]
    fn batch_parents_respect_name_and_size_sort_modes() {
        let mut state = AppState::new();

        state.replace_batch_groups(vec![BatchGroup {
            id: 1,
            name: String::from("Zulu batch"),
            created_at: String::from("2026-12-25 12:00:00"),
            removed_at: None,
            child_gids: vec![String::from("batch-child")],
        }]);

        let mut batch_child = make_download_with_status("batch-child", "part.zip", Status::Active);
        batch_child.size = 900;

        let mut standalone =
            make_download_with_status("standalone", "Alpha file.zip", Status::Active);
        standalone.size = 500;

        state.add_download(batch_child).unwrap();
        state.add_download(standalone).unwrap();

        // AddedNewest -> AddedOldest -> NameAscending.
        state.cycle_sort_mode(false);
        state.cycle_sort_mode(false);

        let name_order = state
            .queue_entries()
            .into_iter()
            .map(|entry| entry.id)
            .collect::<Vec<_>>();

        assert_eq!(
            name_order,
            vec![
                QueueEntryId::Download(String::from("standalone")),
                QueueEntryId::Batch(1),
            ]
        );

        // SizeDescending: the batch aggregate is larger.
        state.cycle_sort_mode(false);

        let size_order = state
            .queue_entries()
            .into_iter()
            .map(|entry| entry.id)
            .collect::<Vec<_>>();

        assert_eq!(
            size_order,
            vec![
                QueueEntryId::Batch(1),
                QueueEntryId::Download(String::from("standalone")),
            ]
        );
    }

    #[test]
    fn queue_entries_hide_batch_when_no_child_matches() {
        let mut state = AppState::new();

        state.replace_batch_groups(vec![BatchGroup {
            id: 1,
            name: String::from("video-parts"),
            created_at: String::from("2026-12-25 12:00:00"),
            removed_at: None,
            child_gids: vec![String::from("active"), String::from("paused")],
        }]);

        state
            .add_download(make_download_with_status(
                "active",
                "active.zip",
                Status::Active,
            ))
            .unwrap();

        state
            .add_download(make_download_with_status(
                "paused",
                "paused.zip",
                Status::Paused,
            ))
            .unwrap();

        state.set_filter(QueueFilter::Completed);

        assert!(state.queue_entries().is_empty());
        assert!(state.visible_queue_items().is_empty());
    }

    #[test]
    fn batch_parent_and_children_are_distinct_selectable_entries() {
        let mut state = AppState::new();

        state.replace_batch_groups(vec![BatchGroup {
            id: 1,
            name: String::from("test-batch"),
            created_at: String::from("2026-12-25 12:00:00"),
            removed_at: None,
            child_gids: vec![String::from("active"), String::from("paused")],
        }]);

        state
            .add_download(make_download_with_status(
                "active",
                "active.zip",
                Status::Active,
            ))
            .unwrap();

        state
            .add_download(make_download_with_status(
                "paused",
                "paused.zip",
                Status::Paused,
            ))
            .unwrap();

        // The batch parent is the first selectable queue entry.
        assert_eq!(state.selected_entry_id(), Some(&QueueEntryId::Batch(1)));

        assert!(state.selected_download().is_none());
        assert_eq!(state.selected_batch_group().map(|group| group.id), Some(1));

        // Enter the first child.
        state.select_next();

        assert_eq!(state.selected_gid(), Some("active"));
        assert!(state.selected_batch_group().is_none());

        // Move to the second child.
        state.select_next();

        assert_eq!(state.selected_gid(), Some("paused"));

        // Move back to the first child.
        state.select_previous();

        assert_eq!(state.selected_gid(), Some("active"));

        // Move back to the batch parent.
        state.select_previous();

        assert_eq!(state.selected_entry_id(), Some(&QueueEntryId::Batch(1)));
    }

    #[test]
    fn collapsing_batch_hides_children_but_keeps_parent_navigable() {
        let mut state = AppState::new();

        state.replace_batch_groups(vec![BatchGroup {
            id: 1,
            name: String::from("test-batch"),
            created_at: String::from("2026-12-25 12:00:00"),
            removed_at: None,
            child_gids: vec![String::from("active"), String::from("paused")],
        }]);

        state
            .add_download(make_download_with_status(
                "active",
                "active.zip",
                Status::Active,
            ))
            .unwrap();

        state
            .add_download(make_download_with_status(
                "paused",
                "paused.zip",
                Status::Paused,
            ))
            .unwrap();

        assert_eq!(
            state.visible_queue_items(),
            vec![
                QueueEntryId::Batch(1),
                QueueEntryId::Download(String::from("active")),
                QueueEntryId::Download(String::from("paused")),
            ]
        );

        // Collapse the batch.
        assert!(state.toggle_batch_group(1));
        assert!(state.is_batch_collapsed(1));

        assert_eq!(state.visible_queue_items(), vec![QueueEntryId::Batch(1)]);

        // The parent must remain selected and navigable.
        assert_eq!(state.selected_entry_id(), Some(&QueueEntryId::Batch(1)));

        state.select_next();

        assert_eq!(state.selected_entry_id(), Some(&QueueEntryId::Batch(1)));

        // Expand the batch again.
        assert!(!state.toggle_batch_group(1));
        assert!(!state.is_batch_collapsed(1));

        assert_eq!(
            state.visible_queue_items(),
            vec![
                QueueEntryId::Batch(1),
                QueueEntryId::Download(String::from("active")),
                QueueEntryId::Download(String::from("paused")),
            ]
        );
    }

    #[test]
    fn collapsed_batch_state_survives_snapshot_replacement() {
        let mut state = AppState::new();

        state.replace_batch_groups(vec![BatchGroup {
            id: 1,
            name: String::from("test-batch"),
            created_at: String::from("2026-12-25 12:00:00"),
            removed_at: None,
            child_gids: vec![String::from("active"), String::from("paused")],
        }]);

        state
            .add_download(make_download_with_status(
                "active",
                "active.zip",
                Status::Active,
            ))
            .unwrap();

        state
            .add_download(make_download_with_status(
                "paused",
                "paused.zip",
                Status::Paused,
            ))
            .unwrap();

        state.toggle_batch_group(1);

        state
            .replace_downloads(vec![
                make_download_with_status("active", "active-updated.zip", Status::Active),
                make_download_with_status("paused", "paused-updated.zip", Status::Paused),
            ])
            .unwrap();

        assert!(state.is_batch_collapsed(1));

        assert_eq!(state.visible_queue_items(), vec![QueueEntryId::Batch(1)]);

        assert_eq!(state.selected_entry_id(), Some(&QueueEntryId::Batch(1)));

        // Removing the group should also remove its collapse state.
        state.replace_batch_groups(Vec::new());

        assert!(!state.is_batch_collapsed(1));

        assert_eq!(
            state.visible_queue_items(),
            vec![
                QueueEntryId::Download(String::from("active")),
                QueueEntryId::Download(String::from("paused")),
            ]
        );
    }

    #[test]
    fn multi_file_torrent_remains_one_selectable_queue_entry() {
        let mut state = AppState::new();

        state
            .add_download(make_multi_file_torrent(
                "torrent",
                "Example Torrent",
                Status::Active,
            ))
            .unwrap();

        let entries = state.queue_entries();

        assert_eq!(entries.len(), 1);

        assert!(matches!(
            &entries[0].kind,
            QueueEntryKind::Standalone(download)
                if download.is_multi_file_torrent()
        ));

        assert_eq!(
            state.visible_queue_items(),
            vec![QueueEntryId::Download(String::from("torrent"))]
        );
    }

    #[test]
    fn torrent_collapse_state_toggles_and_survives_snapshots() {
        let mut state = AppState::new();

        state
            .add_download(make_multi_file_torrent(
                "torrent",
                "Example Torrent",
                Status::Active,
            ))
            .unwrap();

        assert!(!state.is_torrent_collapsed("torrent"));

        assert_eq!(state.toggle_torrent("torrent"), Some(true));
        assert!(state.is_torrent_collapsed("torrent"));

        state
            .replace_downloads(vec![make_multi_file_torrent(
                "torrent",
                "Example Torrent",
                Status::Active,
            )])
            .unwrap();

        assert!(state.is_torrent_collapsed("torrent"));

        assert_eq!(state.toggle_torrent("torrent"), Some(false));
        assert!(!state.is_torrent_collapsed("torrent"));
    }

    #[test]
    fn removing_torrent_clears_collapse_state() {
        let mut state = AppState::new();

        state
            .add_download(make_multi_file_torrent(
                "torrent",
                "Example Torrent",
                Status::Active,
            ))
            .unwrap();

        state.toggle_torrent("torrent");

        state.remove_download("torrent").unwrap();

        assert!(!state.is_torrent_collapsed("torrent"));
    }

    #[test]
    fn torrent_collapse_state_is_removed_when_metadata_becomes_single_file() {
        let mut state = AppState::new();

        state
            .add_download(make_multi_file_torrent(
                "torrent",
                "Example Torrent",
                Status::Active,
            ))
            .unwrap();

        state.toggle_torrent("torrent");

        let mut updated = make_multi_file_torrent("torrent", "Example Torrent", Status::Active);

        updated.files.pop();

        state.replace_downloads(vec![updated]).unwrap();

        assert!(!state.is_torrent_collapsed("torrent"));
    }

    #[test]
    fn non_torrent_multi_file_download_cannot_be_collapsed() {
        let mut state = AppState::new();

        let mut download = make_download("ordinary", "multi-file download");

        download.files = vec![
            DownloadFile {
                path: String::from("first.bin"),
                size: 100,
                downloaded: 0,
            },
            DownloadFile {
                path: String::from("second.bin"),
                size: 100,
                downloaded: 0,
            },
        ];

        state.add_download(download).unwrap();

        assert_eq!(state.toggle_torrent("ordinary"), None);
    }

    #[test]
    fn torrent_can_be_collapsed_inside_a_batch_without_becoming_file_selectable() {
        let mut state = AppState::new();

        state.replace_batch_groups(vec![BatchGroup {
            id: 1,
            name: String::from("torrent-batch"),
            created_at: String::from("2026-12-25 12:00:00"),
            removed_at: None,
            child_gids: vec![String::from("torrent")],
        }]);

        state
            .add_download(make_multi_file_torrent(
                "torrent",
                "Example Torrent",
                Status::Active,
            ))
            .unwrap();

        let expected = vec![
            QueueEntryId::Batch(1),
            QueueEntryId::Download(String::from("torrent")),
        ];

        assert_eq!(state.visible_queue_items(), expected);

        assert_eq!(state.toggle_torrent("torrent"), Some(true));

        // The torrent's constituent files are display rows, not
        // additional selectable or independently controllable downloads.
        assert_eq!(state.visible_queue_items(), expected);
    }

    #[test]
    fn searching_a_torrent_file_reveals_its_parent() {
        let mut state = AppState::new();

        state
            .add_download(make_multi_file_torrent(
                "torrent",
                "Example Torrent",
                Status::Active,
            ))
            .unwrap();

        state.set_search_query(String::from("part-2.bin"));

        assert_eq!(state.queue_entries().len(), 1);

        assert_eq!(
            state.selected_entry_id(),
            Some(&QueueEntryId::Download(String::from("torrent")))
        );
    }
}
