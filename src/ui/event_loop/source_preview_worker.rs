use crate::ui::source_preview::SourcePreview;
use std::{
    sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError},
    thread,
    time::Duration,
};

enum SourcePreviewCommand {
    Inspect { source: String, generation: u64 },
}

pub(super) enum SourcePreviewWorkerEvent {
    Completed {
        generation: u64,
        preview: SourcePreview,
    },
}

pub(super) struct SourcePreviewWorker {
    commands: Sender<SourcePreviewCommand>,
    events: Receiver<SourcePreviewWorkerEvent>,
}

impl SourcePreviewWorker {
    pub(super) fn start() -> Result<Self, String> {
        let (command_sender, command_receiver) = mpsc::channel();
        let (event_sender, event_receiver) = mpsc::channel();

        thread::Builder::new()
            .name(String::from("ariawatch-source-inspector"))
            .spawn(move || {
                while let Ok(mut command) = command_receiver.recv() {
                    // Coalesce fast keystrokes. Only inspect after the source
                    // has stopped changing for a short period.
                    loop {
                        match command_receiver.recv_timeout(Duration::from_millis(300)) {
                            Ok(next) => command = next,
                            Err(RecvTimeoutError::Timeout) => break,
                            Err(RecvTimeoutError::Disconnected) => return,
                        }
                    }

                    let SourcePreviewCommand::Inspect { source, generation } = command;

                    let preview = SourcePreview::inspect(&source);

                    if event_sender
                        .send(SourcePreviewWorkerEvent::Completed {
                            generation,
                            preview,
                        })
                        .is_err()
                    {
                        break;
                    }
                }
            })
            .map_err(|error| format!("Could not start source inspector: {error}"))?;

        Ok(Self {
            commands: command_sender,
            events: event_receiver,
        })
    }

    pub(super) fn inspect(&self, source: String, generation: u64) -> Result<(), String> {
        self.commands
            .send(SourcePreviewCommand::Inspect { source, generation })
            .map_err(|_| String::from("Source inspector is unavailable"))
    }

    pub(super) fn try_recv(&self) -> Result<SourcePreviewWorkerEvent, TryRecvError> {
        self.events.try_recv()
    }
}
