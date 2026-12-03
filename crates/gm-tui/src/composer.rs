//! The text box: a commit message of what is staged, or a review comment, a reply or the reason
//! a comment is reopened.

use gm_schema::{CommandKind, OperationId};

/// What the box writes, and where it goes once sent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Purpose {
    /// A commit of what is staged.
    Commit,
    /// A review comment on lines `start..=end` of the working tree's `path`; `quote` holds those
    /// lines, shown over the text.
    Comment {
        path: String,
        start: u32,
        end: u32,
        quote: Vec<String>,
    },
    /// A reply on review thread `thread`.
    Reply { thread: u64 },
    /// Why review thread `thread` is reopened.
    Reopen { thread: u64 },
}

/// The text box.
#[derive(Debug)]
pub struct Composer {
    pub purpose: Purpose,
    pub text: String,
    /// The write in flight, once sent.
    pub pending: Option<OperationId>,
    /// Why the last write was refused.
    pub error: Option<String>,
    /// `Esc` was pressed once on a box that holds text: a second press discards it.
    pub discarding: bool,
}

impl Composer {
    /// The box for `purpose`, empty.
    pub fn new(purpose: Purpose) -> Self {
        Self {
            purpose,
            text: String::new(),
            pending: None,
            error: None,
            discarding: false,
        }
    }

    /// The box for a commit message.
    pub fn commit() -> Self {
        Self::new(Purpose::Commit)
    }

    /// The title of the box.
    pub fn title(&self) -> String {
        match &self.purpose {
            Purpose::Commit => "Commit the staged changes".to_owned(),
            Purpose::Comment {
                path, start, end, ..
            } if start == end => format!("Comment on {path} {start}"),
            Purpose::Comment {
                path, start, end, ..
            } => format!("Comment on {path} {start}–{end}"),
            Purpose::Reply { thread } => format!("Reply on #{thread}"),
            Purpose::Reopen { thread } => format!("Reopen #{thread}: say what is left"),
        }
    }

    /// What `Ctrl+S` does, in lower case.
    pub fn save_label(&self) -> &'static str {
        match self.purpose {
            Purpose::Commit => "commit",
            Purpose::Comment { .. } => "comment",
            Purpose::Reply { .. } => "reply",
            Purpose::Reopen { .. } => "reopen",
        }
    }

    pub fn type_text(&mut self, text: &str) {
        self.text.push_str(text);
        self.discarding = false;
    }

    pub fn backspace(&mut self) {
        self.text.pop();
        self.discarding = false;
    }

    /// Whether the save button works now: nothing in flight, and a message that is not blank.
    pub fn may_save(&self) -> bool {
        self.pending.is_none() && !self.text.trim().is_empty()
    }

    /// The command to send, once; `None` while one is in flight or with a blank message.
    pub fn save(&self) -> Option<CommandKind> {
        if !self.may_save() {
            return None;
        }
        // Git strips the trailing blank lines; the leading ones would make an empty subject.
        let text = self.text.trim().to_owned();
        Some(match &self.purpose {
            Purpose::Commit => CommandKind::Commit {
                message: text,
                member: None,
            },
            Purpose::Comment {
                path, start, end, ..
            } => CommandKind::AddReviewComment {
                path: path.clone(),
                start_line: *start,
                end_line: *end,
                text,
            },
            Purpose::Reply { thread } => CommandKind::ReplyReviewComment {
                thread: *thread,
                text,
            },
            Purpose::Reopen { thread } => CommandKind::ReopenReviewComment {
                thread: *thread,
                text: Some(text),
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_commit_message_is_sent_trimmed_once() {
        let mut composer = Composer::commit();
        assert_eq!(composer.save(), None);
        composer.type_text("\nfix: keep the cursor\n\nBody.\n\n");
        assert_eq!(
            composer.save(),
            Some(CommandKind::Commit {
                message: "fix: keep the cursor\n\nBody.".to_owned(),
                member: None,
            })
        );
        assert_eq!(composer.save_label(), "commit");
        composer.pending = Some(OperationId(3));
        assert_eq!(composer.save(), None);
    }

    #[test]
    fn a_comment_goes_to_its_lines_and_a_reopen_carries_its_reason() {
        let mut composer = Composer::new(Purpose::Comment {
            path: "src/a.rs".into(),
            start: 4,
            end: 6,
            quote: Vec::new(),
        });
        assert_eq!(composer.title(), "Comment on src/a.rs 4–6");
        composer.type_text("Why unwrap?\n");
        assert_eq!(
            composer.save(),
            Some(CommandKind::AddReviewComment {
                path: "src/a.rs".into(),
                start_line: 4,
                end_line: 6,
                text: "Why unwrap?".into(),
            })
        );
        let mut reopen = Composer::new(Purpose::Reopen { thread: 7 });
        reopen.type_text("The caller still panics.");
        assert_eq!(
            reopen.save(),
            Some(CommandKind::ReopenReviewComment {
                thread: 7,
                text: Some("The caller still panics.".into()),
            })
        );
    }
}
