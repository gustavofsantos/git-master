//! The Review tab of the Changes page (docs/guide/review.md): the comments of one branch, the
//! filter of its list, and the review the person copies for an agent. Pure, so every rule is
//! tested without a window.

use std::fmt::Write as _;

use gm_schema::{PlacedThread, ReviewStatus};

use crate::review::{self, ordered, place, state_word};

/// Which comments the Review Notes list shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NotesFilter {
    /// Open, asked or handled: what is still to do.
    #[default]
    Unresolved,
    All,
    Resolved,
}

impl NotesFilter {
    /// The filters in the order the page draws them.
    pub const ALL: [NotesFilter; 3] = [
        NotesFilter::Unresolved,
        NotesFilter::All,
        NotesFilter::Resolved,
    ];

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            NotesFilter::Unresolved => "Unresolved",
            NotesFilter::All => "All",
            NotesFilter::Resolved => "Resolved",
        }
    }

    /// Whether the list shows `placed` under this filter.
    #[must_use]
    pub fn keeps(self, placed: &PlacedThread) -> bool {
        let resolved = placed.thread.status == ReviewStatus::Resolved;
        match self {
            NotesFilter::Unresolved => !resolved,
            NotesFilter::All => true,
            NotesFilter::Resolved => resolved,
        }
    }
}

/// The comments of the review of `branch`: those written while it was checked out, by file and
/// by line, as `review::ordered` sorts them.
#[must_use]
pub fn of_branch<'a>(threads: &'a [PlacedThread], branch: &str) -> Vec<&'a PlacedThread> {
    ordered(threads)
        .into_iter()
        .filter(|placed| placed.thread.anchor.branch.as_deref() == Some(branch))
        .collect()
}

/// How many of `threads` each filter keeps, in the order of `NotesFilter::ALL`.
#[must_use]
pub fn filter_counts(threads: &[&PlacedThread]) -> [usize; 3] {
    NotesFilter::ALL.map(|filter| threads.iter().filter(|p| filter.keeps(p)).count())
}

/// How many of `threads` are not resolved.
#[must_use]
pub fn unresolved(threads: &[&PlacedThread]) -> usize {
    threads
        .iter()
        .filter(|p| NotesFilter::Unresolved.keeps(p))
        .count()
}

/// The review of `branch` as Markdown, for the clipboard: the Review message, then every comment
/// that is not resolved with the code it is on and its messages, and how an agent answers. `None`
/// when there is neither a message nor such a comment.
#[must_use]
pub fn copy_text(
    branch: &str,
    base: Option<&str>,
    message: &str,
    threads: &[&PlacedThread],
) -> Option<String> {
    let message = message.trim();
    let open: Vec<&PlacedThread> = threads
        .iter()
        .copied()
        .filter(|placed| NotesFilter::Unresolved.keeps(placed))
        .collect();
    if message.is_empty() && open.is_empty() {
        return None;
    }
    let mut out = match base {
        Some(base) => format!("# Review of `{branch}` against `{base}`\n"),
        None => format!("# Review of `{branch}`\n"),
    };
    if !message.is_empty() {
        out.push('\n');
        out.push_str(message);
        out.push('\n');
    }
    for placed in &open {
        let thread = &placed.thread;
        let _ = write!(
            out,
            "\n## Comment {} · {} · {}\n\n",
            thread.id,
            place(placed),
            state_word(placed)
        );
        let lines = if placed.now.is_empty() {
            &thread.anchor.lines
        } else {
            &placed.now
        };
        out.push_str("```\n");
        for line in lines {
            out.push_str(line);
            out.push('\n');
        }
        out.push_str("```\n");
        let mut index = 0;
        while let Some((author, _, body)) = review::message(placed, index) {
            let _ = write!(out, "\n**{}:** {}\n", speaker(author), body.trim());
            index += 1;
        }
    }
    if !open.is_empty() {
        out.push_str(
            "\nWhen a comment is done, mark it handled: `gitmaster review handle <id> <summary>`.\n",
        );
    }
    Some(out)
}

/// `You`, or the agent's name followed by `(agent)`.
fn speaker(author: &str) -> String {
    if review::is_agent(author) {
        format!("{} (agent)", review::who(author))
    } else {
        "You".to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gm_schema::{ReviewAnchor, ReviewPlacement, ReviewReply, ReviewThread};

    fn placed(id: u64, path: &str, line: u32, status: ReviewStatus, branch: &str) -> PlacedThread {
        PlacedThread {
            thread: ReviewThread {
                id,
                anchor: ReviewAnchor {
                    path: path.into(),
                    start_line: line,
                    end_line: line,
                    lines: vec!["let a = 1;".into()],
                    before: Vec::new(),
                    after: Vec::new(),
                    commit: None,
                    branch: Some(branch.into()),
                },
                status,
                author: "human".into(),
                body: "Why one?".into(),
                created_at: 0,
                replies: vec![ReviewReply {
                    author: "agent:claude".into(),
                    body: "It was two.".into(),
                    created_at: 0,
                }],
                severity: None,
            },
            placement: ReviewPlacement::At {
                start: line,
                end: line,
            },
            now: vec!["let a = 1;".into()],
        }
    }

    #[test]
    fn the_review_holds_the_comments_written_on_its_branch_by_file_and_line() {
        let threads = vec![
            placed(1, "b.rs", 3, ReviewStatus::Open, "topic"),
            placed(2, "a.rs", 9, ReviewStatus::Open, "topic"),
            placed(3, "a.rs", 1, ReviewStatus::Open, "main"),
            placed(4, "a.rs", 2, ReviewStatus::Resolved, "topic"),
        ];
        let ids: Vec<u64> = of_branch(&threads, "topic")
            .iter()
            .map(|p| p.thread.id)
            .collect();
        assert_eq!(ids, [4, 2, 1]);
        assert_eq!(filter_counts(&of_branch(&threads, "topic")), [2, 3, 1]);
        assert_eq!(unresolved(&of_branch(&threads, "topic")), 2);
    }

    #[test]
    fn the_copied_review_has_the_message_and_the_comments_still_to_do() {
        let threads = vec![
            placed(2, "a.rs", 9, ReviewStatus::Open, "topic"),
            placed(4, "a.rs", 2, ReviewStatus::Resolved, "topic"),
        ];
        let review = of_branch(&threads, "topic");
        let text = copy_text("topic", Some("main"), " Rounding first. ", &review).unwrap();
        assert_eq!(
            text,
            "# Review of `topic` against `main`\n\nRounding first.\n\n\
             ## Comment 2 · a.rs:9 · asked\n\n```\nlet a = 1;\n```\n\n\
             **You:** Why one?\n\n**claude (agent):** It was two.\n\n\
             When a comment is done, mark it handled: `gitmaster review handle <id> <summary>`.\n"
        );
        let resolved = of_branch(&threads[1..], "topic");
        assert_eq!(copy_text("topic", None, "  ", &resolved), None);
        assert_eq!(
            copy_text("topic", None, "Look.", &resolved).as_deref(),
            Some("# Review of `topic`\n\nLook.\n")
        );
    }
}
