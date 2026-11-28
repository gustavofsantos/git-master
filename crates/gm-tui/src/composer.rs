//! The text box that writes a commit message of what is staged.

use gm_schema::{CommandKind, OperationId};

/// The box that writes a commit message.
#[derive(Debug)]
pub struct Composer {
    pub text: String,
    /// The write in flight, once sent.
    pub pending: Option<OperationId>,
    /// Why the last write was refused.
    pub error: Option<String>,
    /// `Esc` was pressed once on a box that holds text: a second press discards it.
    pub discarding: bool,
}

impl Composer {
    /// The box for a commit message.
    pub fn commit() -> Self {
        Self {
            text: String::new(),
            pending: None,
            error: None,
            discarding: false,
        }
    }

    /// The title of the box.
    pub const TITLE: &'static str = "Commit the staged changes";

    /// What `Ctrl+S` does, in lower case.
    pub const SAVE_LABEL: &'static str = "commit";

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
        // Git strips the trailing blank lines; the leading ones would make an empty subject.
        self.may_save().then(|| CommandKind::Commit {
            message: self.text.trim().to_owned(),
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
            })
        );
        assert_eq!(Composer::SAVE_LABEL, "commit");
        composer.pending = Some(OperationId(3));
        assert_eq!(composer.save(), None);
    }
}
