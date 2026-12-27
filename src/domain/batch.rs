use crate::domain::{download::Download, status::Status};

// represents ariawatch-level group of independent downloads;
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchGroup {
    pub id: i64,                    // sqlite ID
    pub name: String,               // name from imported batch file
    pub created_at: String,         // timestamp at which the group was created
    pub removed_at: Option<String>, // see when the group is removed form the active queue
    pub child_gids: Vec<String>,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct BatchAggregate {
    pub size: u64,
    pub downloaded: u64,
    pub download_speed: u64,
    pub upload_speed: u64,
}

impl BatchGroup {
    pub fn is_removed(&self) -> bool {
        self.removed_at.is_some()
    }

    // its to exclude the uploading data from the torrents
    pub fn aggregate(&self, downloads: &[Download]) -> BatchAggregate {
        let mut aggregate = BatchAggregate::default();

        for gid in &self.child_gids {
            let Some(download) = downloads.iter().find(|download| download.gid == *gid) else {
                continue;
            };

            aggregate.size = aggregate.size.saturating_add(download.size);
            aggregate.downloaded = aggregate.downloaded.saturating_add(download.downloaded);

            if download.status == Status::Seeding {
                let upload_speed = download
                    .torrent
                    .as_ref()
                    .and_then(|torrent| torrent.upload_speed)
                    .unwrap_or_default();

                aggregate.upload_speed = aggregate.upload_speed.saturating_add(upload_speed);
            } else {
                aggregate.download_speed = aggregate.download_speed.saturating_add(download.speed);
            }
        }

        aggregate
    }
}

impl BatchAggregate {
    pub fn percentage_downloaded(&self) -> Option<f64> {
        if self.size == 0 {
            return None;
        }

        let percentage = (self.downloaded as f64 / self.size as f64) * 100.0;

        Some(percentage.min(100.0))
    }
}

#[cfg(test)]
mod tests {
    use super::{BatchAggregate, BatchGroup};
    use crate::domain::{
        download::{Download, TorrentStats},
        status::Status,
    };

    fn make_group(child_gids: &[&str]) -> BatchGroup {
        BatchGroup {
            id: 1,
            name: String::from("test-batch"),
            created_at: String::from("2026-12-25 12:00:00"),
            removed_at: None,
            child_gids: child_gids.iter().map(|gid| (*gid).to_owned()).collect(),
        }
    }

    fn make_download(
        gid: &str,
        size: u64,
        downloaded: u64,
        speed: u64,
        status: Status,
    ) -> Download {
        Download {
            gid: gid.to_owned(),
            name: format!("{gid}.zip"),
            size,
            downloaded,
            speed,
            status,
            files: Vec::new(),
            torrent: None,
            directory: None,
            source_url: None,
            error_message: None,
        }
    }

    #[test]
    fn aggregates_only_registered_batch_children() {
        let group = make_group(&["active", "seeding", "missing"]);

        let active = make_download("active", 1000, 250, 25, Status::Active);

        let mut seeding = make_download("seeding", 3000, 3000, 0, Status::Seeding);
        seeding.torrent = Some(TorrentStats {
            seeders: Some(1),
            peers: Some(2),
            upload_speed: Some(60),
            uploaded: Some(1000),
        });

        let unrelated = make_download("unrelated", 5000, 5000, 100, Status::Active);

        let downloads = vec![active, seeding, unrelated];

        let aggregate = group.aggregate(&downloads);

        assert_eq!(
            aggregate,
            BatchAggregate {
                size: 4000,
                downloaded: 3250,
                download_speed: 25,
                upload_speed: 60,
            }
        );

        assert_eq!(aggregate.percentage_downloaded(), Some(81.25));
    }

    #[test]
    fn progress_is_weighted_by_total_bytes() {
        let group = make_group(&["small", "large"]);

        let downloads = vec![
            make_download("small", 100, 100, 0, Status::Complete),
            make_download("large", 900, 0, 0, Status::Active),
        ];

        assert_eq!(
            group.aggregate(&downloads).percentage_downloaded(),
            Some(10.0)
        );
    }

    #[test]
    fn progress_is_unknown_when_total_size_is_zero() {
        let group = make_group(&["unknown"]);
        let downloads = vec![make_download("unknown", 0, 0, 0, Status::Active)];

        assert_eq!(group.aggregate(&downloads).percentage_downloaded(), None);
    }
}
