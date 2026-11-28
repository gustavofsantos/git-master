//! One thread owns the engine (one writer per repository, design/architecture.md rule 3) and
//! talks to the front-ends over channels, so the UI never waits for it. Slow
//! reads have their own threads; they report back over the same channel and
//! the engine thread records the result.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use async_channel::{Receiver, Sender};
use gm_schema::{Actor, Command, CommandKind, Event, OperationId};

use crate::blame::{BlameJob, BlameReport};
use crate::commit_detail::DetailReport;
use crate::commit_diff::StackReport;
use crate::files::{
    HighlightJob, HighlightReport, IndexJob, IndexReport, ReadJob, ReadReport, SearchJob,
    SearchReport, TextJob, TextReport,
};
use crate::history::HistoryReport;
use crate::remote::RemoteReport;
use crate::revision_range::{RangeReport, TagsReport};
use crate::{Engine, GitPort};

enum Message {
    /// The sender lets the engine start a thread that reports back. It is
    /// dropped with the message, so the engine thread stops once every handle
    /// is gone and no run is in progress.
    Dispatch(OperationId, Command, Sender<Message>),
    Subscribe(Sender<Event>),
    History(HistoryReport),
    Detail(DetailReport),
    Stack(StackReport),
    /// A revision range was read (D231). Its answer goes to the engine as the others do.
    Range(RangeReport),
    /// The diffs of a revision range were read (D231 (4)).
    RevisionStack(StackReport),
    /// The tag listing was read (D231 (4b)).
    Tags(TagsReport),
    Remote(RemoteReport),
    /// The file list was read. The sender is for the search that waited for it.
    Index(IndexReport, Sender<Message>),
    Search(SearchReport),
    /// A file was read. The sender is for the coloring that follows it.
    Read(ReadReport, Sender<Message>),
    Highlight(HighlightReport),
    Text(TextReport),
    /// A whole-file blame was read (D247).
    Blame(BlameReport),
}

/// Cloneable front door to the engine thread. The thread stops when every
/// handle is dropped.
#[derive(Clone)]
pub struct EngineHandle {
    tx: Sender<Message>,
    next_id: Arc<AtomicU64>,
    /// Set while the engine thread handles a command.
    busy: Arc<AtomicBool>,
}

impl EngineHandle {
    /// Queues a command and returns its id at once. The id is allocated here,
    /// in dispatch order, so it matches the order the engine runs them in.
    pub fn dispatch(&self, actor: Actor, kind: CommandKind) -> OperationId {
        let id = OperationId(self.next_id.fetch_add(1, Ordering::SeqCst));
        // Sends are serialized by the channel; a closed channel means the engine
        // thread is gone and there is nobody to tell.
        let _ = self.tx.send_blocking(Message::Dispatch(
            id,
            Command { actor, kind },
            self.tx.clone(),
        ));
        id
    }

    /// Whether the engine thread is handling a command right now. A status
    /// started meanwhile would queue behind it and see its writes twice.
    pub fn is_busy(&self) -> bool {
        self.busy.load(Ordering::SeqCst)
    }

    /// A new stream of every event from now on. Each subscriber gets its own.
    pub fn subscribe(&self) -> Receiver<Event> {
        let (tx, rx) = async_channel::unbounded();
        let _ = self.tx.send_blocking(Message::Subscribe(tx));
        rx
    }
}

/// Starts the engine.
///
/// # Panics
///
/// If the OS cannot start the engine thread.
pub fn spawn(git: Box<dyn GitPort>) -> EngineHandle {
    spawn_configured(git, Box::new(|_| {}))
}

/// Like `spawn`, with `setup` run on the engine before its first command: tests use it to point
/// the engine at folders of their own.
///
/// # Panics
///
/// If the OS cannot start the engine thread.
pub fn spawn_configured(
    git: Box<dyn GitPort>,
    setup: Box<dyn FnOnce(&mut Engine) + Send>,
) -> EngineHandle {
    let (tx, rx) = async_channel::unbounded::<Message>();
    let busy = Arc::new(AtomicBool::new(false));
    let thread_busy = Arc::clone(&busy);
    std::thread::Builder::new()
        .name("gm-engine".into())
        .spawn(move || {
            let mut engine = Engine::new(git);
            setup(&mut engine);
            run(engine, &rx, &thread_busy);
        })
        .expect("spawn the engine thread");
    EngineHandle {
        tx,
        next_id: Arc::new(AtomicU64::new(1)),
        busy,
    }
}

fn run(mut engine: Engine, rx: &Receiver<Message>, busy: &AtomicBool) {
    let mut subscribers: Vec<Sender<Event>> = Vec::new();
    let broadcast = |events: Vec<Event>, subscribers: &mut Vec<Sender<Event>>| {
        for event in events {
            subscribers.retain(|s| s.send_blocking(event.clone()).is_ok());
        }
    };
    while let Ok(message) = rx.recv_blocking() {
        match message {
            Message::Subscribe(tx) => subscribers.push(tx),
            Message::Dispatch(id, command, reports) => {
                busy.store(true, Ordering::SeqCst);
                let events = engine.handle(id, &command);
                broadcast(events, &mut subscribers);
                busy.store(false, Ordering::SeqCst);
                spawn_read_jobs(&mut engine, &reports);
                spawn_file_jobs(&mut engine, &reports);
            }
            Message::History(report) => {
                let events = engine.history_report(report);
                broadcast(events, &mut subscribers);
            }
            Message::Detail(report) => {
                let events = engine.detail_report(report);
                broadcast(events, &mut subscribers);
            }
            Message::Stack(report) => {
                let events = engine.stack_report(report);
                broadcast(events, &mut subscribers);
            }
            Message::Range(report) => {
                let events = engine.range_report(report);
                broadcast(events, &mut subscribers);
            }
            Message::RevisionStack(report) => {
                let events = engine.revision_stack_report(report);
                broadcast(events, &mut subscribers);
            }
            Message::Tags(report) => {
                let events = engine.tags_report(report);
                broadcast(events, &mut subscribers);
            }
            Message::Remote(report) => {
                let events = engine.remote_report(report);
                broadcast(events, &mut subscribers);
            }
            Message::Index(report, reports) => {
                let events = engine.index_report(report);
                broadcast(events, &mut subscribers);
                spawn_file_jobs(&mut engine, &reports);
            }
            Message::Search(report) => {
                let events = engine.search_report(report);
                broadcast(events, &mut subscribers);
            }
            Message::Read(report, reports) => {
                let events = engine.read_report(report);
                broadcast(events, &mut subscribers);
                spawn_file_jobs(&mut engine, &reports);
            }
            Message::Highlight(report) => {
                let events = engine.highlight_report(report);
                broadcast(events, &mut subscribers);
            }
            Message::Text(report) => {
                let events = engine.text_report(report);
                broadcast(events, &mut subscribers);
            }
            Message::Blame(report) => {
                let events = engine.blame_report(report);
                broadcast(events, &mut subscribers);
            }
        }
    }
}

/// Runs the reads the engine accepted that walk or inspect history, the remote
/// operations: each on a thread of its own, reporting back over `reports`.
fn spawn_read_jobs(engine: &mut Engine, reports: &Sender<Message>) {
    for job in engine.take_history_jobs() {
        let reports = reports.clone();
        std::thread::Builder::new()
            .name("gm-history".into())
            .spawn(move || {
                let report = job.run();
                let _ = reports.send_blocking(Message::History(report));
            })
            .expect("spawn a history thread");
    }
    for job in engine.take_detail_jobs() {
        let reports = reports.clone();
        std::thread::Builder::new()
            .name("gm-detail".into())
            .spawn(move || {
                let report = job.run();
                let _ = reports.send_blocking(Message::Detail(report));
            })
            .expect("spawn a detail thread");
    }
    for job in engine.take_stack_jobs() {
        let reports = reports.clone();
        std::thread::Builder::new()
            .name("gm-stack".into())
            .spawn(move || {
                let report = job.run();
                let _ = reports.send_blocking(Message::Stack(report));
            })
            .expect("spawn a stack thread");
    }
    for job in engine.take_range_jobs() {
        let reports = reports.clone();
        std::thread::Builder::new()
            .name("gm-range".into())
            .spawn(move || {
                let report = job.run();
                let _ = reports.send_blocking(Message::Range(report));
            })
            .expect("spawn a range thread");
    }
    for job in engine.take_tags_jobs() {
        let reports = reports.clone();
        std::thread::Builder::new()
            .name("gm-tags".into())
            .spawn(move || {
                let report = job.run();
                let _ = reports.send_blocking(Message::Tags(report));
            })
            .expect("spawn a tags thread");
    }
    for job in engine.take_revision_stack_jobs() {
        let reports = reports.clone();
        std::thread::Builder::new()
            .name("gm-revision-stack".into())
            .spawn(move || {
                let report = job.run();
                let _ = reports.send_blocking(Message::RevisionStack(report));
            })
            .expect("spawn a revision stack thread");
    }
    for job in engine.take_remote_jobs() {
        let reports = reports.clone();
        std::thread::Builder::new()
            .name("gm-remote".into())
            .spawn(move || {
                let report = job.run();
                let _ = reports.send_blocking(Message::Remote(report));
            })
            .expect("spawn a remote thread");
    }
}

/// Runs the file jobs the engine accepted, each on a thread of its own: the
/// read of the file list, the searches of it and the reads of one file.
fn spawn_file_jobs(engine: &mut Engine, reports: &Sender<Message>) {
    for job in engine.take_index_jobs() {
        spawn_index(job, reports.clone());
    }
    for job in engine.take_search_jobs() {
        spawn_search(job, reports.clone());
    }
    for job in engine.take_read_jobs() {
        spawn_read(job, reports.clone());
    }
    for job in engine.take_highlight_jobs() {
        spawn_highlight(job, reports.clone());
    }
    for job in engine.take_text_jobs() {
        spawn_text(job, reports.clone());
    }
    for job in engine.take_blame_jobs() {
        spawn_blame(job, reports.clone());
    }
}

fn spawn_highlight(job: HighlightJob, reports: Sender<Message>) {
    std::thread::Builder::new()
        .name("gm-highlight".into())
        .spawn(move || {
            let report = job.run();
            let _ = reports.send_blocking(Message::Highlight(report));
        })
        .expect("spawn a highlight thread");
}

fn spawn_text(job: TextJob, reports: Sender<Message>) {
    std::thread::Builder::new()
        .name("gm-grep".into())
        .spawn(move || {
            let report = job.run();
            let _ = reports.send_blocking(Message::Text(report));
        })
        .expect("spawn a text search thread");
}

fn spawn_blame(job: BlameJob, reports: Sender<Message>) {
    std::thread::Builder::new()
        .name("gm-blame".into())
        .spawn(move || {
            let report = job.run();
            let _ = reports.send_blocking(Message::Blame(report));
        })
        .expect("spawn a blame thread");
}

fn spawn_index(job: IndexJob, reports: Sender<Message>) {
    std::thread::Builder::new()
        .name("gm-files".into())
        .spawn(move || {
            let report = job.run();
            let next = reports.clone();
            let _ = reports.send_blocking(Message::Index(report, next));
        })
        .expect("spawn a file list thread");
}

fn spawn_search(job: SearchJob, reports: Sender<Message>) {
    std::thread::Builder::new()
        .name("gm-search".into())
        .spawn(move || {
            let report = job.run();
            let _ = reports.send_blocking(Message::Search(report));
        })
        .expect("spawn a file search thread");
}

fn spawn_read(job: ReadJob, reports: Sender<Message>) {
    std::thread::Builder::new()
        .name("gm-read".into())
        .spawn(move || {
            let report = job.run();
            let next = reports.clone();
            let _ = reports.send_blocking(Message::Read(report, next));
        })
        .expect("spawn a file read thread");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::FakeGit;
    use gm_schema::{OperationState, RepoStatus};

    #[test]
    fn subscriber_sees_the_operation_to_its_end() {
        let git = FakeGit::new(
            "/r",
            RepoStatus {
                root: "/r".into(),
                ..RepoStatus::default()
            },
        );
        let handle = spawn(Box::new(git));
        let events = handle.subscribe();
        let id = handle.dispatch(Actor::Human, CommandKind::OpenRepo { path: "/r".into() });
        loop {
            let event = events.recv_blocking().unwrap();
            if let Event::OperationChanged {
                id: got,
                state: OperationState::Done,
                ..
            } = event
            {
                assert_eq!(got, id);
                break;
            }
        }
    }
}
