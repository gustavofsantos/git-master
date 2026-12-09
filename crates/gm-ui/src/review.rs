//! Review comments in the window (diff-and-staging.md, "Review comments"): the threads of the
//! open repository as the engine last placed them in the working tree, the writes in flight, and
//! what the comment box is writing. The rules of a thread (whose turn, its state word) are
//! `gm_view::review`'s, shared with the terminal companion.

use std::collections::BTreeMap;

use gm_schema::{CommandKind, OperationId, PlacedThread, ReviewSnapshot, ReviewVerdict, Reviewer};

/// What the agent reviewers said, as the review listing carries it (docs/guide/review.md,
/// "Agent reviewers").
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AgentReviews {
    pub reviewers: Vec<Reviewer>,
    pub verdicts: Vec<ReviewVerdict>,
    /// The change the working tree held when the listing was read.
    pub snapshot: Option<ReviewSnapshot>,
}

/// The review threads the window shows, and the reads and writes it waits for.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ReviewState {
    threads: Vec<PlacedThread>,
    /// The Review message of each branch that has one.
    messages: BTreeMap<String, String>,
    agents: AgentReviews,
    /// The operation whose listing is shown; an older one is dropped.
    shown: Option<OperationId>,
    /// The writes in flight, to say why one failed.
    writes: Vec<OperationId>,
}

impl ReviewState {
    /// Every thread, oldest first, as the engine placed them.
    #[must_use]
    pub fn threads(&self) -> &[PlacedThread] {
        &self.threads
    }

    /// The Review message of `branch`; empty when it has none.
    #[must_use]
    pub fn message(&self, branch: &str) -> &str {
        self.messages.get(branch).map_or("", String::as_str)
    }

    /// The agent reviewers and their verdicts.
    #[must_use]
    pub fn agents(&self) -> &AgentReviews {
        &self.agents
    }

    /// A write was sent: its failure is the person's to read.
    pub fn wrote(&mut self, id: OperationId) {
        self.writes.push(id);
    }

    /// Whether `id` is a review write the window sent.
    #[must_use]
    pub fn is_write(&self, id: OperationId) -> bool {
        self.writes.contains(&id)
    }

    /// The write `id` ended, however it ended.
    pub fn ended(&mut self, id: OperationId) {
        self.writes.retain(|write| *write != id);
    }

    /// Takes a listing: the answer of a read, or the threads that follow a write. A listing
    /// older than the one shown is dropped, so a slow read never undoes a write. Returns whether
    /// the threads changed.
    pub fn listed(
        &mut self,
        id: OperationId,
        threads: Vec<PlacedThread>,
        messages: BTreeMap<String, String>,
        agents: AgentReviews,
    ) -> bool {
        if self.shown.is_some_and(|shown| id < shown) {
            return false;
        }
        self.shown = Some(id);
        if self.threads == threads && self.messages == messages && self.agents == agents {
            return false;
        }
        self.threads = threads;
        self.messages = messages;
        self.agents = agents;
        true
    }

    /// Another repository opened: its threads are read anew.
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

/// What the comment box writes, and on what.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Purpose {
    /// A new comment on lines `start..=end` of the working tree's `path`, which read `quote`.
    Comment {
        path: String,
        start: u32,
        end: u32,
        quote: Vec<String>,
    },
    /// A reply on thread `thread`.
    Reply { thread: u64 },
    /// Thread `thread` opened again, with an optional reason.
    Reopen { thread: u64 },
}

impl Purpose {
    /// The box's title: `New comment on line 12`, `Reply to comment #3`.
    #[must_use]
    pub fn title(&self) -> String {
        match self {
            Purpose::Comment {
                path, start, end, ..
            } => {
                let name = path.rsplit('/').next().unwrap_or(path);
                if start == end {
                    format!("New comment on {name}, line {start}")
                } else {
                    format!("New comment on {name}, lines {start}–{end}")
                }
            }
            Purpose::Reply { thread } => format!("Reply to comment #{thread}"),
            Purpose::Reopen { thread } => format!("Reopen comment #{thread}"),
        }
    }

    /// The label of the button that sends the text.
    #[must_use]
    pub fn button(&self) -> &'static str {
        match self {
            Purpose::Comment { .. } => "Add Comment",
            Purpose::Reply { .. } => "Reply",
            Purpose::Reopen { .. } => "Reopen",
        }
    }

    /// The hint inside the empty box.
    #[must_use]
    pub fn placeholder(&self) -> &'static str {
        match self {
            Purpose::Comment { .. } => "Write a review comment…",
            Purpose::Reply { .. } => "Write a reply…",
            Purpose::Reopen { .. } => "Why it opens again (optional)…",
        }
    }

    /// The command that writes `text`, or why it cannot be sent. A comment and a reply need
    /// text; a reopen may go without.
    pub fn command(&self, text: &str) -> Result<CommandKind, &'static str> {
        let text = text.trim();
        match self {
            Purpose::Reopen { thread } => Ok(CommandKind::ReopenReviewComment {
                thread: *thread,
                text: (!text.is_empty()).then(|| text.to_owned()),
            }),
            _ if text.is_empty() => Err("Write the comment first"),
            Purpose::Comment {
                path, start, end, ..
            } => Ok(CommandKind::AddReviewComment {
                path: path.clone(),
                start_line: *start,
                end_line: *end,
                text: text.to_owned(),
            }),
            Purpose::Reply { thread } => Ok(CommandKind::ReplyReviewComment {
                thread: *thread,
                text: text.to_owned(),
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gm_schema::{ReviewAnchor, ReviewPlacement, ReviewStatus, ReviewThread};

    fn thread(id: u64) -> PlacedThread {
        PlacedThread {
            thread: ReviewThread {
                id,
                anchor: ReviewAnchor {
                    path: "a.rs".into(),
                    start_line: 1,
                    end_line: 1,
                    lines: vec!["x".into()],
                    before: Vec::new(),
                    after: Vec::new(),
                    commit: None,
                    branch: None,
                },
                status: ReviewStatus::Open,
                author: "human".into(),
                body: "why?".into(),
                created_at: 0,
                replies: Vec::new(),
                severity: None,
            },
            placement: ReviewPlacement::At { start: 1, end: 1 },
            now: vec!["x".into()],
        }
    }

    #[test]
    fn an_older_listing_never_replaces_a_newer_one() {
        let mut state = ReviewState::default();
        assert!(state.listed(
            OperationId(5),
            vec![thread(1), thread(2)],
            BTreeMap::new(),
            AgentReviews::default()
        ));
        assert!(!state.listed(
            OperationId(4),
            vec![thread(1)],
            BTreeMap::new(),
            AgentReviews::default()
        ));
        assert_eq!(state.threads().len(), 2);
        assert!(state.listed(
            OperationId(6),
            vec![thread(1)],
            BTreeMap::new(),
            AgentReviews::default()
        ));
        assert_eq!(state.threads().len(), 1);
        assert!(!state.listed(
            OperationId(7),
            vec![thread(1)],
            BTreeMap::new(),
            AgentReviews::default()
        ));
    }

    #[test]
    fn a_comment_and_a_reply_need_text_and_a_reopen_does_not() {
        let comment = Purpose::Comment {
            path: "src/a.rs".into(),
            start: 3,
            end: 4,
            quote: Vec::new(),
        };
        assert!(comment.command("  ").is_err());
        assert_eq!(
            comment.command(" Why? \n"),
            Ok(CommandKind::AddReviewComment {
                path: "src/a.rs".into(),
                start_line: 3,
                end_line: 4,
                text: "Why?".into(),
            })
        );
        assert!(Purpose::Reply { thread: 2 }.command("").is_err());
        assert_eq!(
            Purpose::Reopen { thread: 2 }.command(""),
            Ok(CommandKind::ReopenReviewComment {
                thread: 2,
                text: None
            })
        );
    }

    #[test]
    fn the_title_names_the_file_and_the_lines() {
        let one = Purpose::Comment {
            path: "src/a.rs".into(),
            start: 3,
            end: 3,
            quote: Vec::new(),
        };
        assert_eq!(one.title(), "New comment on a.rs, line 3");
        let many = Purpose::Comment {
            path: "a.rs".into(),
            start: 3,
            end: 5,
            quote: Vec::new(),
        };
        assert_eq!(many.title(), "New comment on a.rs, lines 3–5");
        assert_eq!(Purpose::Reply { thread: 7 }.title(), "Reply to comment #7");
    }

    #[test]
    fn writes_are_tracked_until_they_end() {
        let mut state = ReviewState::default();
        state.wrote(OperationId(3));
        assert!(state.is_write(OperationId(3)));
        state.ended(OperationId(3));
        assert!(!state.is_write(OperationId(3)));
    }
}
