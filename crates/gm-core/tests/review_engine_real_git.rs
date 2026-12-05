//! The engine's review commands (docs/reference/cli.md, "Review") against real repositories in
//! temporary directories: a comment written as the person on lines of the working tree, placed
//! again as the file changes, answered, resolved and reopened, and read by the CLI from the same
//! store. Only the writes are in the command log.

use std::path::Path;
use std::process::Command as Process;

use gm_core::Engine;
use gm_core::git::SubprocessGit;
use gm_core::review_cli::{self, Env};
use gm_schema::{
    Command, CommandKind, Event, OperationId, OperationState, PlacedThread, ReviewPlacement,
    ReviewStatus,
};

fn git(dir: &Path, args: &[&str]) {
    let output = Process::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

const LEDGER: &str = "fn total() {\n    let sum = items.unwrap();\n    sum\n}\n";

/// A repository on `main` with `src/ledger.rs` committed.
fn repo() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("src")).unwrap();
    git(dir.path(), &["init", "-q", "-b", "main"]);
    std::fs::write(dir.path().join("src/ledger.rs"), LEDGER).unwrap();
    git(dir.path(), &["add", "."]);
    git(dir.path(), &["commit", "-q", "-m", "init"]);
    dir
}

struct Session {
    engine: Engine,
    next: u64,
}

impl Session {
    fn open(dir: &Path) -> Self {
        let mut session = Self {
            engine: Engine::new(Box::new(SubprocessGit::default())),
            next: 1,
        };
        let events = session.run(CommandKind::OpenRepo {
            path: dir.to_string_lossy().into_owned(),
        });
        assert_eq!(state_of(&events), Some(OperationState::Done));
        session
    }

    fn run(&mut self, kind: CommandKind) -> Vec<Event> {
        let id = OperationId(self.next);
        self.next += 1;
        self.engine.handle(id, &Command { kind })
    }

    /// Runs `kind`, which must succeed, and returns the threads it answers with.
    fn threads(&mut self, kind: CommandKind) -> Vec<PlacedThread> {
        let events = self.run(kind);
        assert_eq!(state_of(&events), Some(OperationState::Done), "{events:?}");
        events
            .into_iter()
            .find_map(|event| match event {
                Event::ReviewCommentsListed { threads, .. } => Some(threads),
                _ => None,
            })
            .expect("the threads follow")
    }

    fn failure(&mut self, kind: CommandKind) -> String {
        let events = self.run(kind);
        events
            .iter()
            .rev()
            .find_map(|event| match event {
                Event::OperationChanged {
                    state: OperationState::Failed,
                    detail,
                    ..
                } => detail.clone(),
                _ => None,
            })
            .unwrap_or_else(|| panic!("it should fail: {events:?}"))
    }
}

fn state_of(events: &[Event]) -> Option<OperationState> {
    events.iter().rev().find_map(|event| match event {
        Event::OperationChanged { state, .. } => Some(*state),
        _ => None,
    })
}

fn add(start_line: u32, end_line: u32, text: &str) -> CommandKind {
    CommandKind::AddReviewComment {
        path: "src/ledger.rs".into(),
        start_line,
        end_line,
        text: text.into(),
    }
}

#[test]
fn the_person_comments_on_lines_and_the_thread_follows_the_file() {
    let dir = repo();
    let mut s = Session::open(dir.path());
    assert!(s.threads(CommandKind::ListReviewComments).is_empty());
    let events = s.run(add(2, 3, "Unwrap panics on an empty ledger."));
    assert!(events.contains(&Event::ReviewCommentAdded {
        id: OperationId(3),
        thread: 1
    }));
    let threads = s.threads(CommandKind::ListReviewComments);
    let [placed] = threads.as_slice() else {
        panic!("one thread: {threads:?}")
    };
    assert_eq!(placed.thread.author, "human");
    assert_eq!(placed.thread.status, ReviewStatus::Open);
    assert_eq!(placed.thread.anchor.branch.as_deref(), Some("main"));
    assert_eq!(placed.placement, ReviewPlacement::At { start: 2, end: 3 });
    assert_eq!(placed.now, ["    let sum = items.unwrap();", "    sum"]);

    // The lines change as asked: the thread sits on what replaced them.
    std::fs::write(
        dir.path().join("src/ledger.rs"),
        "// totals\nfn total() {\n    items.iter().sum()\n}\n",
    )
    .unwrap();
    let threads = s.threads(CommandKind::ListReviewComments);
    assert_eq!(
        threads[0].placement,
        ReviewPlacement::Changed { start: 3, end: 3 }
    );
    assert_eq!(threads[0].now, ["    items.iter().sum()"]);

    // The file is gone: the thread is kept, outdated.
    std::fs::remove_file(dir.path().join("src/ledger.rs")).unwrap();
    let threads = s.threads(CommandKind::ListReviewComments);
    assert_eq!(threads[0].placement, ReviewPlacement::Outdated);
}

#[test]
fn the_person_replies_resolves_and_reopens_with_a_reason() {
    let dir = repo();
    let mut s = Session::open(dir.path());
    s.run(add(2, 2, "Why unwrap?"));
    // An agent handles it from its shell.
    let env = Env {
        cwd: dir.path().to_path_buf(),
        agent: Some("claude-code".into()),
        now: 5,
    };
    let words: Vec<String> = ["handle", "1", "Returned an error."]
        .iter()
        .map(|w| (*w).to_owned())
        .collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let status = review_cli::run(&words, &env, &mut std::io::empty(), &mut out, &mut err);
    assert_eq!(status, 0, "{}", String::from_utf8_lossy(&err));
    let threads = s.threads(CommandKind::ListReviewComments);
    assert_eq!(threads[0].thread.status, ReviewStatus::Handled);

    let threads = s.threads(CommandKind::ResolveReviewComment { thread: 1 });
    assert_eq!(threads[0].thread.status, ReviewStatus::Resolved);
    assert!(
        s.failure(CommandKind::ReplyReviewComment {
            thread: 1,
            text: "More.".into()
        })
        .contains("reopen it to reply")
    );
    let threads = s.threads(CommandKind::ReopenReviewComment {
        thread: 1,
        text: Some("The caller still panics.".into()),
    });
    let thread = &threads[0].thread;
    assert_eq!(thread.status, ReviewStatus::Open);
    let last = thread.replies.last().unwrap();
    assert_eq!(
        (last.author.as_str(), last.body.as_str()),
        ("human", "The caller still panics.")
    );
    let threads = s.threads(CommandKind::ReplyReviewComment {
        thread: 1,
        text: "See import.rs.".into(),
    });
    assert_eq!(threads[0].thread.replies.len(), 3);
}

#[test]
fn a_comment_on_lines_that_are_not_there_or_with_no_text_is_refused() {
    let dir = repo();
    let mut s = Session::open(dir.path());
    assert!(s.failure(add(9, 9, "x")).contains("there is no line 9"));
    assert!(s.failure(add(2, 2, "  \n")).contains("empty"));
    assert!(
        s.failure(CommandKind::AddReviewComment {
            path: "../outside.rs".into(),
            start_line: 1,
            end_line: 1,
            text: "x".into(),
        })
        .contains("not a path in the working tree")
    );
    assert!(
        s.failure(CommandKind::ResolveReviewComment { thread: 7 })
            .contains("no review comment 7")
    );
}

#[test]
fn the_threads_are_kept_in_the_git_directory_and_only_writes_are_logged() {
    let dir = repo();
    let mut s = Session::open(dir.path());
    s.run(add(2, 2, "Why unwrap?"));
    s.run(CommandKind::ListReviewComments);
    assert!(
        dir.path()
            .join(".git/gitmaster/review/comments.json")
            .is_file()
    );
    let logged: Vec<&CommandKind> = s
        .engine
        .log()
        .iter()
        .filter(|entry| entry.state == OperationState::Done)
        .map(|entry| &entry.kind)
        .collect();
    assert!(
        logged
            .iter()
            .any(|kind| matches!(kind, CommandKind::AddReviewComment { .. }))
    );
    assert!(!logged.contains(&&CommandKind::ListReviewComments));
    // Nothing is written into the working tree.
    let status = Process::new("git")
        .args(["status", "--porcelain"])
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert!(status.stdout.is_empty());
}

#[test]
fn the_review_message_of_a_branch_is_set_listed_and_removed() {
    let dir = repo();
    let mut s = Session::open(dir.path());
    let messages = |events: Vec<Event>| {
        assert_eq!(state_of(&events), Some(OperationState::Done), "{events:?}");
        events
            .into_iter()
            .find_map(|event| match event {
                Event::ReviewCommentsListed { messages, .. } => Some(messages),
                _ => None,
            })
            .expect("the listing follows")
    };
    let set = |text: &str| CommandKind::SetReviewMessage {
        branch: "topic".into(),
        text: text.into(),
    };
    let listed = messages(s.run(set(" Start with the rounding. ")));
    assert_eq!(listed["topic"], "Start with the rounding.");
    let listed = messages(s.run(CommandKind::ListReviewComments));
    assert_eq!(listed["topic"], "Start with the rounding.");
    assert!(messages(s.run(set(""))).is_empty());
}
