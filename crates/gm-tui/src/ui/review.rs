//! Review comments on the companion's screens (terminal-companion.md, "Review"): write one on the
//! lines at the cursor or selected, reply, resolve, reopen with a reason, move from thread to
//! thread, and walk the threads that wait for the person one at a time on the Comment screen. The
//! reads and writes are the engine's review commands; the sections are `crate::review`'s.

use std::time::Instant;

use gm_schema::{CommandKind, PlacedThread, ReviewStatus};

use super::{App, Overlay, Pending, Screen, View};
use crate::composer::{Composer, Purpose};
use crate::nav::prompt::Guard;
use crate::review as model;
use crate::status::Item;

/// Why a comment cannot be written on the lines at the cursor: they are a diff's lines that are not
/// the working tree's.
const NOT_IN_WORKTREE: &str =
    "These lines are not the working tree's: open the file with g f to comment on it.";

/// A review write in flight, as the hint line names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Write {
    Comment,
    Reply,
    Resolve,
    Reopen,
}

impl Write {
    fn done(self) -> &'static str {
        match self {
            Write::Comment => "Commented",
            Write::Reply => "Replied",
            Write::Resolve => "Resolved",
            Write::Reopen => "Reopened",
        }
    }

    fn failed(self) -> &'static str {
        match self {
            Write::Comment => "The comment failed",
            Write::Reply => "The reply failed",
            Write::Resolve => "Resolve failed",
            Write::Reopen => "Reopen failed",
        }
    }
}

/// The pending write of a review command, and the thread it is on.
pub(super) fn pending(kind: &CommandKind) -> Pending {
    let (write, thread) = match kind {
        CommandKind::ReplyReviewComment { thread, .. } => (Write::Reply, Some(*thread)),
        CommandKind::ResolveReviewComment { thread } => (Write::Resolve, Some(*thread)),
        CommandKind::ReopenReviewComment { thread, .. } => (Write::Reopen, Some(*thread)),
        _ => (Write::Comment, None),
    };
    Pending::Review { write, thread }
}

impl App {
    /// Takes the threads as the engine read them, and says on the hint line what agents did since
    /// the last read.
    pub(super) fn review_listed(&mut self, threads: &[PlacedThread]) {
        if self.review_view.read
            && let Some(news) = model::news(&self.repo.review, threads)
        {
            self.notice = Some(news);
        }
        self.repo.review = threads.to_vec();
        self.review_view.read = true;
    }

    /// A review write ended: the box closes, or keeps the reason it was refused. On the Comment
    /// screen, a comment resolved or reopened makes way for the next that waits.
    pub(super) fn review_written(
        &mut self,
        write: Write,
        thread: Option<u64>,
        failure: Option<String>,
    ) {
        let in_box = matches!(self.overlays.last(), Some(Overlay::Text { .. }));
        match failure {
            Some(reason) if in_box => {
                if let Some(Overlay::Text { composer, .. }) = self.overlays.last_mut() {
                    composer.pending = None;
                    composer.error = Some(reason);
                }
            }
            Some(reason) => self.notice = Some(format!("{}: {reason}", write.failed())),
            None => {
                if in_box {
                    self.overlays.pop();
                }
                self.tree_mut().clear_selection();
                self.notice = Some(match thread {
                    Some(id) => format!("{} #{id}.", write.done()),
                    None => format!("{}.", write.done()),
                });
                if matches!(write, Write::Resolve | Write::Reopen)
                    && let Some(id) = thread
                    && matches!(self.stack.top(), Screen::Comment { thread, .. } if *thread == id)
                {
                    self.next_waiting(id);
                }
            }
        }
    }

    /// Puts the Comment screen on the next thread that waits after `id`, or goes back when none
    /// does.
    fn next_waiting(&mut self, id: u64) {
        let waiting = model::waiting(&self.repo);
        self.stack.back();
        if let Some(next) = waiting.iter().find(|w| **w != id) {
            self.open_comment(*next);
        } else {
            self.notice = Some("Nothing else waits for you.".to_owned());
        }
    }

    /// Opens the Comment screen on thread `id`, in place of the one open.
    fn open_comment(&mut self, id: u64) {
        self.close_screens("comment/");
        self.stack.open(Screen::Comment {
            view: View::default(),
            thread: id,
        });
        self.rebuild();
        self.tree_mut().move_to_id(&format!("thread/{id}"));
    }

    /// The thread at the cursor: its header or a row of it, or the line it is on.
    pub(super) fn current_thread(&self) -> Option<&PlacedThread> {
        // The Comment screen is about one thread, wherever its cursor is.
        if let Screen::Comment { thread, .. } = self.stack.top() {
            return model::find(&self.repo, *thread);
        }
        let item = &self.tree().current()?.item;
        match item {
            Item::Thread { thread, .. } | Item::Quote { thread } | Item::Message { thread, .. } => {
                model::find(&self.repo, *thread)
            }
            _ => {
                let (path, line, _) = model::worktree_line(&self.repo, item)?;
                model::on_line(&self.repo, path, line, self.review_view.resolved)
                    .min_by_key(|placed| (model::turn(placed), placed.thread.id))
            }
        }
    }

    /// The working tree's lines a comment would be on: those selected, or the line at the
    /// cursor; with their text, in order. `None` when a row is not a working tree line or the
    /// rows are in more than one file.
    fn comment_target(&self) -> Option<Purpose> {
        let rows = self.tree().rows();
        let (first, last) = self
            .tree()
            .selection()
            .or_else(|| self.tree().cursor_index().map(|at| (at, at)))?;
        let mut path: Option<&str> = None;
        let mut lines: Vec<(u32, &str)> = Vec::new();
        for row in rows.get(first..=last)? {
            let item = &row.section.item;
            match model::worktree_line(&self.repo, item) {
                Some((of, number, text)) => {
                    if path.is_some_and(|p| p != of) {
                        return None;
                    }
                    path = Some(of);
                    lines.push((number, text));
                }
                // A removed line of a diff is not in the working tree: it is skipped.
                None if item.diff_row().is_some() => {}
                // A thread's rows, under a line, belong to no line.
                None if matches!(
                    item,
                    Item::Thread { .. } | Item::Quote { .. } | Item::Message { .. }
                ) => {}
                None => return None,
            }
        }
        lines.sort_unstable_by_key(|(number, _)| *number);
        lines.dedup_by_key(|(number, _)| *number);
        let (start, end) = (lines.first()?.0, lines.last()?.0);
        Some(Purpose::Comment {
            path: path?.to_owned(),
            start,
            end,
            quote: lines.iter().map(|(_, text)| (*text).to_owned()).collect(),
        })
    }

    /// Whether review action `name` applies where the cursor is.
    pub(super) fn review_applies(&self, name: &str) -> bool {
        let thread = self.current_thread();
        let status = thread.map(|placed| placed.thread.status);
        match name {
            "review.comment" => self.comment_target().is_some(),
            "review.reply" | "review.resolve" => {
                status.is_some_and(|s| s != ReviewStatus::Resolved)
            }
            "review.reopen" => status.is_some_and(|s| s != ReviewStatus::Open),
            "review.open" => !matches!(self.stack.top(), Screen::Review(_)),
            "review.walk" => !model::waiting(&self.repo).is_empty(),
            _ => true,
        }
    }

    /// Why review action `name` does not apply here, said better than "does not apply".
    pub(super) fn review_refusal(&self, name: &str) -> Option<String> {
        let item = &self.tree().current()?.item;
        match name {
            "review.comment" if item.diff_row().is_some() => Some(NOT_IN_WORKTREE.to_owned()),
            "review.walk" => Some("Nothing waits for you.".to_owned()),
            _ => None,
        }
    }

    /// Runs review action `name`.
    pub(super) fn review_action(&mut self, name: &str, now: Instant) {
        let thread = self.current_thread().map(|placed| placed.thread.id);
        let text_box = |purpose| Overlay::Text {
            composer: Composer::new(purpose),
            guard: Guard::new(now, true),
        };
        match name {
            "review.comment" => {
                if let Some(purpose) = self.comment_target() {
                    self.overlays.push(text_box(purpose));
                }
            }
            "review.reply" => {
                if let Some(thread) = thread {
                    self.overlays.push(text_box(Purpose::Reply { thread }));
                }
            }
            "review.reopen" => {
                if let Some(thread) = thread {
                    self.overlays.push(text_box(Purpose::Reopen { thread }));
                }
            }
            "review.resolve" => {
                if let Some(thread) = thread {
                    self.commands
                        .push(CommandKind::ResolveReviewComment { thread });
                }
            }
            "review.next" | "review.previous" => {
                let forward = name == "review.next";
                self.tree_mut()
                    .jump(forward, |item| matches!(item, Item::Thread { .. }));
            }
            "review.open" => {
                self.close_screens("review");
                self.stack.open(Screen::Review(View::default()));
                self.rebuild();
            }
            "review.walk" => {
                if let Some(first) = model::waiting(&self.repo).first() {
                    self.open_comment(*first);
                }
            }
            "review.resolved" => {
                self.review_view.resolved = !self.review_view.resolved;
                self.notice = Some(
                    if self.review_view.resolved {
                        "Resolved comments show, folded."
                    } else {
                        "Resolved comments are hidden."
                    }
                    .to_owned(),
                );
                self.rebuild();
            }
            _ => {}
        }
    }

    /// `Enter` on a review row: Status's summary opens the Review screen, a thread listed there
    /// opens its file at its line; true when it did.
    pub(super) fn review_open(&mut self) -> bool {
        let Some(item) = self.tree().current().map(|s| s.item.clone()) else {
            return false;
        };
        match item {
            Item::ReviewSummary => {
                self.review_action("review.open", Instant::now());
                true
            }
            Item::Thread { thread, .. } | Item::Quote { thread } | Item::Message { thread, .. }
                if matches!(self.stack.top(), Screen::Review(_) | Screen::Comment { .. }) =>
            {
                let Some(placed) = model::find(&self.repo, thread) else {
                    return false;
                };
                let path = placed.thread.anchor.path.clone();
                let line = placed.placement.lines().map(|(start, _)| start);
                if line.is_none() {
                    self.notice = Some(format!(
                        "#{thread} is outdated: its lines are no longer in {path}."
                    ));
                }
                self.open_file(path, line);
                true
            }
            _ => false,
        }
    }

    /// What the menu's title names for a review row.
    pub(super) fn review_title(&self, item: &Item) -> Option<String> {
        match item {
            Item::Thread { thread, .. } | Item::Quote { thread } | Item::Message { thread, .. } => {
                let placed = model::find(&self.repo, *thread)?;
                Some(format!("Comment #{thread} · {}", model::place(placed)))
            }
            Item::ReviewGroup { title, count } => Some(format!("{title} ({count})")),
            Item::ReviewSummary => Some("Review".to_owned()),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use gm_schema::{
        BranchInfo, Change, CommandKind, DiffLine, Event, FileDiff, Hunk, HunkId, LineKind,
        OperationId, OperationState, PlacedThread, RepoStatus, ReviewAnchor, ReviewPlacement,
        ReviewReply, ReviewStatus, ReviewThread, StatusEntry,
    };

    use super::super::tests::key;
    use crate::composer::Purpose;
    use crate::status::Item;
    use crate::ui::{App, Overlay, Screen};

    fn entry(path: &str, staged: Option<Change>, unstaged: Option<Change>) -> StatusEntry {
        StatusEntry {
            path: path.to_owned(),
            orig_path: None,
            staged,
            unstaged,
            untracked: false,
            conflicted: false,
            submodule: None,
        }
    }

    fn app() -> App {
        let mut app = App::new(RepoStatus {
            root: "/repo".to_owned(),
            branch: BranchInfo {
                head: Some("feature".to_owned()),
                oid: Some("a41f9c2aaaa".to_owned()),
                ..BranchInfo::default()
            },
            entries: vec![entry("src/lib.rs", None, Some(Change::Modified))],
        });
        app.take_commands();
        app
    }

    /// `src/lib.rs` changed at line 4: `old()` became `new()`, under `let a = 1;`.
    fn diff() -> FileDiff {
        let line = |kind, text: &str, new_no| DiffLine {
            kind,
            old_no: None,
            new_no,
            text: text.to_owned(),
            no_newline: false,
        };
        FileDiff {
            path: "src/lib.rs".to_owned(),
            old_path: None,
            binary: false,
            hunks: vec![Hunk {
                id: HunkId("h1".to_owned()),
                old_start: 3,
                old_lines: 2,
                new_start: 3,
                new_lines: 2,
                header: "fn main() {".to_owned(),
                commit: None,
                lines: vec![
                    line(LineKind::Context, "    let a = 1;", Some(3)),
                    line(LineKind::Removed, "    old();", None),
                    line(LineKind::Added, "    new();", Some(4)),
                ],
            }],
        }
    }

    /// Unfolds `src/lib.rs` in Unstaged changes, its diff read.
    fn unfolded(app: &mut App, now: Instant) {
        app.tree_mut().move_to_id("file/Unstaged/src/lib.rs");
        key(app, "<tab>", now);
        let asked = app.take_commands();
        app.sent(OperationId(7), &asked[0]);
        app.apply(&Event::DiffLoaded {
            id: OperationId(7),
            side: gm_schema::DiffSide::Unstaged,
            diff: diff(),
        });
        app.take_color_jobs();
    }

    fn thread(id: u64, status: ReviewStatus, replies: &[(&str, &str)]) -> PlacedThread {
        PlacedThread {
            thread: ReviewThread {
                id,
                anchor: ReviewAnchor {
                    path: "src/lib.rs".into(),
                    start_line: 3,
                    end_line: 4,
                    lines: vec!["    let a = 1;".into(), "    new();".into()],
                    before: Vec::new(),
                    after: Vec::new(),
                    commit: None,
                    branch: None,
                },
                status,
                author: "human".into(),
                body: "Why new?".into(),
                created_at: 0,
                replies: replies
                    .iter()
                    .map(|(author, body)| ReviewReply {
                        author: (*author).into(),
                        body: (*body).into(),
                        created_at: 0,
                    })
                    .collect(),
                severity: None,
            },
            placement: ReviewPlacement::At { start: 3, end: 4 },
            now: vec!["    let a = 1;".into(), "    new();".into()],
        }
    }

    fn listed(app: &mut App, id: u64, threads: Vec<PlacedThread>) {
        app.apply(&Event::ReviewCommentsListed {
            id: OperationId(id),
            threads,
            messages: std::collections::BTreeMap::new(),
            reviewers: Vec::new(),
            verdicts: Vec::new(),
            snapshot: None,
        });
    }

    fn items(app: &App) -> Vec<Item> {
        app.tree()
            .rows()
            .iter()
            .map(|row| row.section.item.clone())
            .collect()
    }

    #[test]
    fn selected_lines_of_the_working_tree_take_a_comment_written_in_the_box() {
        let now = Instant::now();
        let later = now + Duration::from_secs(2);
        let mut app = app();
        unfolded(&mut app, now);
        // `let a = 1;`, the removed `old();` and the added `new();`.
        app.tree_mut()
            .jump(true, |item| matches!(item, Item::Line { .. }));
        key(&mut app, "V <down> <down>", now);
        key(&mut app, "<space> r c", now);
        let Some(Overlay::Text { composer, .. }) = app.overlays.last() else {
            panic!("the box opens")
        };
        assert_eq!(
            composer.purpose,
            Purpose::Comment {
                path: "src/lib.rs".into(),
                start: 3,
                end: 4,
                quote: vec!["    let a = 1;".into(), "    new();".into()],
            }
        );
        app.on_paste("Why new?");
        key(&mut app, "<c-s>", later);
        let sent = app.take_commands();
        assert_eq!(
            sent,
            [CommandKind::AddReviewComment {
                path: "src/lib.rs".into(),
                start_line: 3,
                end_line: 4,
                text: "Why new?".into(),
            }]
        );
        app.sent(OperationId(20), &sent[0]);
        listed(&mut app, 20, vec![thread(1, ReviewStatus::Open, &[])]);
        app.apply(&Event::OperationChanged {
            id: OperationId(20),
            state: OperationState::Done,
            detail: None,
        });
        assert!(app.overlays.is_empty());
        assert_eq!(app.notice.as_deref(), Some("Commented."));
        // The thread sits under its last line, unfolded, with its comment.
        let shown = items(&app);
        let at = shown
            .iter()
            .position(|item| {
                *item
                    == Item::Thread {
                        thread: 1,
                        listed: false,
                    }
            })
            .expect("the thread shows");
        assert!(matches!(shown[at - 1], Item::Line { .. }));
        assert_eq!(
            shown[at + 1],
            Item::Message {
                thread: 1,
                index: 0
            }
        );
        // Drawn: its header, then the comment on the rail.
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::TestBackend::new(100, 30)).unwrap();
        terminal
            .draw(|frame| crate::draw::draw(frame, &mut app))
            .unwrap();
        let screen: Vec<String> = {
            let buffer = terminal.backend().buffer();
            (0..buffer.area.height)
                .map(|y| {
                    (0..buffer.area.width)
                        .map(|x| buffer[(x, y)].symbol())
                        .collect()
                })
                .collect()
        };
        let header = screen
            .iter()
            .position(|line| line.contains("╭─") && line.contains("#1 open · you"))
            .expect("the header is drawn");
        assert!(screen[header + 2].contains("│ Why new?"), "{screen:#?}");
        // Its own writes are not news.
        listed(
            &mut app,
            21,
            vec![thread(1, ReviewStatus::Open, &[("human", "And?")])],
        );
        assert_eq!(app.notice.as_deref(), Some("Commented."));
    }

    #[test]
    fn a_line_that_is_not_the_working_trees_takes_no_comment_and_says_why() {
        let now = Instant::now();
        let mut app = App::new(RepoStatus {
            root: "/repo".to_owned(),
            branch: BranchInfo::default(),
            // Staged, and changed again since: the staged lines are not the working tree's.
            entries: vec![entry(
                "src/lib.rs",
                Some(Change::Modified),
                Some(Change::Modified),
            )],
        });
        app.take_commands();
        app.tree_mut().move_to_id("file/Staged/src/lib.rs");
        key(&mut app, "<tab>", now);
        let asked = app.take_commands();
        app.sent(OperationId(7), &asked[0]);
        app.apply(&Event::DiffLoaded {
            id: OperationId(7),
            side: gm_schema::DiffSide::Staged,
            diff: diff(),
        });
        app.tree_mut()
            .jump(true, |item| matches!(item, Item::Line { .. }));
        assert!(!app.applies("review.comment"));
        key(&mut app, "<space> r c", now);
        assert!(app.overlays.is_empty());
        assert_eq!(app.notice.as_deref(), Some(super::NOT_IN_WORKTREE));
    }

    #[test]
    fn what_an_agent_did_shows_and_the_comments_that_wait_are_walked_one_at_a_time() {
        let now = Instant::now();
        let mut app = app();
        listed(
            &mut app,
            1,
            vec![
                thread(1, ReviewStatus::Open, &[]),
                thread(2, ReviewStatus::Open, &[]),
            ],
        );
        assert!(items(&app).contains(&Item::ReviewSummary));
        // The agent handles one and asks about the other, from its shell.
        listed(
            &mut app,
            2,
            vec![
                thread(1, ReviewStatus::Handled, &[("agent:claude", "Renamed it.")]),
                thread(2, ReviewStatus::Open, &[("agent:claude", "Which one?")]),
            ],
        );
        assert_eq!(
            app.notice.as_deref(),
            Some("claude replied on #2 · src/lib.rs:3–4 and 1 more.")
        );
        // The Review screen lists both as waiting.
        key(&mut app, "g r", now);
        assert!(matches!(app.stack.top(), Screen::Review(_)));
        assert_eq!(
            items(&app),
            [
                Item::ReviewGroup {
                    title: "Waiting for you",
                    count: 2
                },
                Item::Thread {
                    thread: 1,
                    listed: true
                },
                Item::Thread {
                    thread: 2,
                    listed: true
                },
            ]
        );
        // One at a time: resolving the first goes on to the second.
        key(&mut app, "g c", now);
        assert!(matches!(app.stack.top(), Screen::Comment { thread: 1, .. }));
        key(&mut app, "<space> r R", now);
        let sent = app.take_commands();
        assert_eq!(sent, [CommandKind::ResolveReviewComment { thread: 1 }]);
        app.sent(OperationId(30), &sent[0]);
        listed(
            &mut app,
            30,
            vec![
                thread(
                    1,
                    ReviewStatus::Resolved,
                    &[("agent:claude", "Renamed it.")],
                ),
                thread(2, ReviewStatus::Open, &[("agent:claude", "Which one?")]),
            ],
        );
        app.apply(&Event::OperationChanged {
            id: OperationId(30),
            state: OperationState::Done,
            detail: None,
        });
        assert!(matches!(app.stack.top(), Screen::Comment { thread: 2, .. }));
        assert_eq!(app.stack.trail(), ["status", "review", "comment/2"]);
        // An open comment is not reopened; it is answered.
        assert!(!app.applies("review.reopen"));
        assert!(app.applies("review.reply"));
        // The Review menu stayed open after resolve, for the next; Esc closes it.
        key(&mut app, "<esc>", now);
        key(&mut app, "<space> r r", now);
        assert!(matches!(
            app.overlays.last(),
            Some(Overlay::Text { composer, .. }) if composer.purpose == Purpose::Reply { thread: 2 }
        ));
    }
}
