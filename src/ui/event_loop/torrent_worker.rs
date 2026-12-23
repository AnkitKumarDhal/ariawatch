use crate::{
    aria2::{DownloadOptions, TorrentFile},
    backend::DownloadBackend,
    domain::status::Status,
    logging,
};
use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender, TryRecvError},
    },
    thread,
    time::Duration,
};

// this enum describes the source of torrent metadata (magent or .torrent file)
pub(super) enum TorrentSource {
    Magnet(String),
    LocalFile(PathBuf),
}

// commands sent from the TUI to the background worker
enum TorrentWorkerCommand {
    Prepare {
        source: TorrentSource,
        options: DownloadOptions,
    },
    ApplySelection {
        gid: String,
        indices: Vec<u32>,
        options: DownloadOptions,
    },
    Cancel {
        gid: String,
    },
}

// this is the enum of the msgs sent from the worker back to the TUI event loop
pub(super) enum TorrentWorkerEvent {
    MetadataStarted {
        metadata_gid: String,
    },
    Prepared {
        gid: String,
        files: Vec<TorrentFile>,
        options: DownloadOptions,
    },
    SelectionApplied {
        gid: String,
    },
    SelectionFailed(String),
    Cancelled {
        gid: String,
    },
    CancelFailed(String),
    Failed(String),
    PreparationCancelled,
}

// this one owns the comms channel and background thread (yeah the processing and fetching of the
// metadata and everything is a separate thread from the UI)
pub(super) struct TorrentWorker {
    commands: Sender<TorrentWorkerCommand>,
    events: Receiver<TorrentWorkerEvent>,
    busy: Arc<AtomicBool>,
    shutdown: Arc<AtomicBool>,
    cancel_preparation: Arc<AtomicBool>,
}

impl TorrentWorker {
    // starts a dedicated separate thread and gives it shared access to the backend
    pub(super) fn start(backend: Arc<dyn DownloadBackend>) -> Result<Self, String> {
        let (command_sender, command_receiver) = mpsc::channel();
        let (event_sender, event_receiver) = mpsc::channel();

        let busy = Arc::new(AtomicBool::new(false));
        let shutdown = Arc::new(AtomicBool::new(false));
        let cancel_preparation = Arc::new(AtomicBool::new(false));

        let worker_busy = Arc::clone(&busy);
        let worker_shutdown = Arc::clone(&shutdown);
        let worker_cancel_preparation = Arc::clone(&cancel_preparation);

        let _thread = thread::Builder::new()
            .name(String::from("ariawatch-torrent-worker"))
            .spawn(move || {
                while let Ok(command) = command_receiver.recv() {
                    if worker_shutdown.load(Ordering::Acquire) {
                        break;
                    }

                    let event = match command {
                        TorrentWorkerCommand::Prepare { source, options } => {
                            worker_cancel_preparation.store(false, Ordering::Release);

                            match prepare_torrent(
                                backend.as_ref(),
                                source,
                                &event_sender,
                                &worker_shutdown,
                                &worker_cancel_preparation,
                            ) {
                                Some(Ok((gid, files))) => TorrentWorkerEvent::Prepared {
                                    gid,
                                    files,
                                    options,
                                },

                                Some(Err(_))
                                    if worker_cancel_preparation.load(Ordering::Acquire) =>
                                {
                                    TorrentWorkerEvent::PreparationCancelled
                                }

                                Some(Err(error)) => TorrentWorkerEvent::Failed(error),

                                None => break,
                            }
                        }

                        TorrentWorkerCommand::ApplySelection {
                            gid,
                            indices,
                            options,
                        } => {
                            let result = backend
                                .set_torrent_file_selection_with_options(&gid, &indices, &options)
                                .and_then(|()| backend.resume_download(&gid));

                            match result {
                                Ok(()) => TorrentWorkerEvent::SelectionApplied { gid },
                                Err(error) => TorrentWorkerEvent::SelectionFailed(error),
                            }
                        }

                        TorrentWorkerCommand::Cancel { gid } => {
                            match backend.remove_download(&gid, &Status::Paused) {
                                Ok(()) => TorrentWorkerEvent::Cancelled { gid },
                                Err(error) => TorrentWorkerEvent::CancelFailed(error),
                            }
                        }
                    };

                    if event_sender.send(event).is_err() {
                        break;
                    }

                    worker_busy.store(false, Ordering::Release);
                }
            })
            .map_err(|error| format!("Could not start torrent worker: {error}"))?;

        Ok(Self {
            commands: command_sender,
            events: event_receiver,
            busy,
            shutdown,
            cancel_preparation,
        })
    }

    // queues a command while ensuring only one operation runs at a time
    fn submit(&self, command: TorrentWorkerCommand) -> Result<(), String> {
        self.busy
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .map_err(|_| String::from("A torrent operation is already running"))?;

        if self.commands.send(command).is_err() {
            self.busy.store(false, Ordering::Release);
            return Err(String::from("Torrent worker is unavailable"));
        }

        Ok(())
    }

    pub(super) fn cancel_preparation(&self) -> Result<(), String> {
        if !self.busy.load(Ordering::Acquire) {
            return Err(String::from("No torrent preparation is running"));
        }

        self.cancel_preparation.store(true, Ordering::Release);
        Ok(())
    }

    // this lil guy here queues a torrent-prep request for the background thread
    pub(super) fn prepare(
        &self,
        source: TorrentSource,
        options: DownloadOptions,
    ) -> Result<(), String> {
        self.submit(TorrentWorkerCommand::Prepare { source, options })
    }

    // ququest he selected file indices for the application and download resumption
    pub(super) fn apply_selection(
        &self,
        gid: String,
        indices: Vec<u32>,
        options: DownloadOptions,
    ) -> Result<(), String> {
        self.submit(TorrentWorkerCommand::ApplySelection {
            gid,
            indices,
            options,
        })
    }

    // queues the removal of a prepared torrent when the user cancels
    pub(super) fn cancel_selection(&self, gid: String) -> Result<(), String> {
        self.submit(TorrentWorkerCommand::Cancel { gid })
    }

    // This one reads a completed worker message without blocking the TUI
    pub(super) fn try_recv(&self) -> Result<TorrentWorkerEvent, TryRecvError> {
        self.events.try_recv()
    }
}

impl Drop for TorrentWorker {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::Release);
    }
}

// removes a temp aria2 entry when torrent prep cannot continue,,, like ya see when there is suppose
// an error while fetching the metadata from the magnet or something liek that, the entry can be stuck
fn cleanup_failed_prep_entry(
    backend: &dyn DownloadBackend,
    gid: &str,
    status: &Status,
    description: &str,
) {
    if let Err(error) = backend.remove_download(gid, status) {
        logging::warn(&format!(
            "Could not remove {description} {gid} after torrent prep failed: {error}"
        ));
    }
}

// this right here is the tiny function that doe sthe work of attempting to remove an entry whos
// current aria2 state is unknown,,, first it tries to remove it as an active download, if that
// fails, then it tries removing it as a stopped download (error/complete/removed)
fn cleanup_unknown_prep_entry(backend: &dyn DownloadBackend, gid: &str, description: &str) {
    if let Err(active_error) = backend.remove_download(gid, &Status::Active)
        && let Err(stopped_error) = backend.remove_download(gid, &Status::Error)
    {
        logging::warn(&format!(
            "Could not remove {description} {gid}: \
                active cleanup failed: {active_error}; \
                stopped-entry cleanup failed: {stopped_error}"
        ));
    }
}

// this is one of the big dawgs. it performs the actual torrent prep in the background thread,,, and
// also does the metadata retrieval and obtains the actual torrent's file list
fn prepare_torrent(
    backend: &dyn DownloadBackend,
    source: TorrentSource,
    event_sender: &Sender<TorrentWorkerEvent>,
    shutdown: &AtomicBool,
    cancel_preparation: &AtomicBool,
) -> Option<Result<(String, Vec<TorrentFile>), String>> {
    let gid = match source {
        TorrentSource::Magnet(uri) => {
            let metadata_gid = match backend.add_magnet_for_selection(&uri) {
                Ok(gid) => gid,
                Err(error) => return Some(Err(error)),
            };

            if event_sender
                .send(TorrentWorkerEvent::MetadataStarted {
                    metadata_gid: metadata_gid.clone(),
                })
                .is_err()
            {
                return None;
            }

            loop {
                if shutdown.load(Ordering::Acquire) {
                    return None;
                }

                if cancel_preparation.load(Ordering::Acquire) {
                    cleanup_unknown_prep_entry(
                        backend,
                        &metadata_gid,
                        "cancelled magnet metadata entry",
                    );

                    return Some(Err(String::from("Magnet metadata retrieval cancelled")));
                }

                let metadata = match backend.get_torrent_metadata_status(&metadata_gid) {
                    Ok(metadata) => metadata,
                    Err(error) => {
                        cleanup_unknown_prep_entry(backend, &metadata_gid, "magnet metadata entry");
                        return Some(Err(error));
                    }
                };

                if cancel_preparation.load(Ordering::Acquire) {
                    if let Some(torrent_gid) = metadata.followed_by.first() {
                        cleanup_failed_prep_entry(
                            backend,
                            torrent_gid,
                            &Status::Paused,
                            "torrent created during metadata cancellation",
                        );
                    }

                    if metadata.status == "complete" {
                        cleanup_failed_prep_entry(
                            backend,
                            &metadata_gid,
                            &Status::Complete,
                            "cancelled magnet metadata entry",
                        );
                    } else {
                        cleanup_unknown_prep_entry(
                            backend,
                            &metadata_gid,
                            "cancelled magnet metadata entry",
                        );
                    }

                    return Some(Err(String::from("Magnet metadata retrieval cancelled")));
                }

                if metadata.status == "complete"
                    && let Some(torrent_gid) = metadata.followed_by.first().cloned()
                {
                    if let Err(error) = backend.remove_download(&metadata_gid, &Status::Complete) {
                        logging::warn(&format!(
                            "Could not remove temporary metadata entry {metadata_gid}: {error}"
                        ));
                    }

                    break torrent_gid;
                }

                if metadata.status == "error" || metadata.status == "complete" {
                    let detail = metadata.error_message.or_else(|| {
                        metadata
                            .error_code
                            .map(|code| format!("aria2 reported metadata error code {code}"))
                    });

                    let metadata_status = if metadata.status == "error" {
                        Status::Error
                    } else {
                        Status::Complete
                    };

                    cleanup_failed_prep_entry(
                        backend,
                        &metadata_gid,
                        &metadata_status,
                        "magnet metadata entry",
                    );

                    return Some(Err(detail.unwrap_or_else(|| {
                        String::from("Magnet metadata finished without creating a torrent download")
                    })));
                }

                thread::sleep(Duration::from_millis(500));
            }
        }

        TorrentSource::LocalFile(path) => match backend.add_paused_torrent_file(&path) {
            Ok(gid) => gid,
            Err(error) => return Some(Err(error)),
        },
    };

    let files = match backend.get_torrent_files(&gid) {
        Ok(files) => files,
        Err(error) => {
            cleanup_failed_prep_entry(backend, &gid, &Status::Paused, "prepared torrent entry");
            return Some(Err(error));
        }
    };

    if files.is_empty() {
        cleanup_failed_prep_entry(backend, &gid, &Status::Paused, "prepared torrent entry");
        return Some(Err(String::from(
            "aria2 returned an empty torrent file list",
        )));
    }

    Some(Ok((gid, files)))
}
