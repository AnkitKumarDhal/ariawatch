use crate::{
    aria2::DownloadOptions,
    backend::{DownloadBackend, DownloadSnapshot},
    logging,
};
use std::{
    sync::{
        Arc,
        mpsc::{self, Receiver, Sender, TryRecvError},
    },
    thread,
};

enum LinkFileWorkerCommand {
    ImportLinks {
        links: Vec<String>,
        options: DownloadOptions,
        batch_name: Option<String>,
    },
}

pub(super) enum LinkFileWorkerEvent {
    Imported {
        total: usize,
        added: usize,
        failed: usize,
        batch_name: Option<String>,
        child_gids: Vec<String>,
        snapshot: Result<DownloadSnapshot, String>,
    },
}

#[derive(Debug, PartialEq, Eq)]
struct BatchImportReport {
    total: usize,
    added: usize,
    failed: usize,
    child_gids: Vec<String>,
}

pub(super) struct LinkFileWorker {
    commands: Sender<LinkFileWorkerCommand>,
    events: Receiver<LinkFileWorkerEvent>,
}

impl LinkFileWorker {
    pub(super) fn start(backend: Arc<dyn DownloadBackend>) -> Result<Self, String> {
        let (command_sender, command_receiver) = mpsc::channel();
        let (event_sender, event_receiver) = mpsc::channel();

        thread::Builder::new()
            .name(String::from("ariawatch-link-file-watcher"))
            .spawn(move || {
                while let Ok(command) = command_receiver.recv() {
                    let event = match command {
                        LinkFileWorkerCommand::ImportLinks {
                            links,
                            options,
                            batch_name,
                        } => {
                            let report = submit_links(&links, |uri| {
                                backend.add_uri_with_options(uri, &options)
                            });

                            let snapshot = backend.fetch_snapshot();

                            LinkFileWorkerEvent::Imported {
                                total: report.total,
                                added: report.added,
                                failed: report.failed,
                                batch_name,
                                child_gids: report.child_gids,
                                snapshot,
                            }
                        }
                    };

                    if event_sender.send(event).is_err() {
                        break;
                    }
                }
            })
            .map_err(|error| format!("Could not start link-file worker: {error}"))?;

        Ok(Self {
            commands: command_sender,
            events: event_receiver,
        })
    }

    pub(super) fn import_links(
        &self,
        links: Vec<String>,
        options: DownloadOptions,
        batch_name: Option<String>,
    ) -> Result<(), String> {
        self.commands
            .send(LinkFileWorkerCommand::ImportLinks {
                links,
                options,
                batch_name,
            })
            .map_err(|_| String::from("Link-file worker is unavailable"))
    }

    pub(super) fn try_recv(&self) -> Result<LinkFileWorkerEvent, TryRecvError> {
        self.events.try_recv()
    }
}

// submits links independently, continuing when an individual submission fails
fn submit_links(
    links: &[String],
    mut add_uri: impl FnMut(&str) -> Result<String, String>,
) -> BatchImportReport {
    let mut report = BatchImportReport {
        total: links.len(),
        added: 0,
        failed: 0,
        child_gids: Vec::new(),
    };

    for (index, link) in links.iter().enumerate() {
        match add_uri(link) {
            Ok(gid) => {
                report.added += 1;
                report.child_gids.push(gid);
            }
            Err(error) => {
                report.failed += 1;
                logging::error(&format!(
                    "Batch link {} failed to submit: {error}",
                    index + 1
                ));
            }
        }
    }

    report
}

#[cfg(test)]
mod tests {
    use super::{BatchImportReport, submit_links};

    #[test]
    fn continues_importing_after_an_individual_link_fails() {
        let links = vec![
            String::from("https://example.com/first.zip"),
            String::from("https://example.com/fails.zip"),
            String::from("https://example.com/last.zip"),
        ];

        let mut attempted = Vec::new();

        let report = submit_links(&links, |uri| {
            attempted.push(uri.to_owned());

            if uri.contains("fails") {
                Err(String::from("simulated failure"))
            } else if uri.contains("first") {
                Ok(String::from("first-gid"))
            } else {
                Ok(String::from("last-gid"))
            }
        });

        assert_eq!(
            report,
            BatchImportReport {
                total: 3,
                added: 2,
                failed: 1,
                child_gids: vec![String::from("first-gid"), String::from("last-gid"),],
            }
        );

        // A failed entry must not prevent later entries from being submitted.
        assert_eq!(attempted, links);
    }

    #[test]
    fn reports_success_when_all_links_are_submitted() {
        let links = vec![
            String::from("https://example.com/first.zip"),
            String::from("https://example.com/second.zip"),
        ];

        let mut next_gid = 0;

        let report = submit_links(&links, |_| {
            next_gid += 1;
            Ok(format!("gid-{next_gid}"))
        });

        assert_eq!(
            report,
            BatchImportReport {
                total: 2,
                added: 2,
                failed: 0,
                child_gids: vec![String::from("gid-1"), String::from("gid-2"),],
            }
        );
    }
}
