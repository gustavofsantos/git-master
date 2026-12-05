//! Local review: comments on lines of code, each the root of a thread of replies, kept by
//! repository and placed again in whichever checkout reads them.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Where a review thread stands. Anyone opens a thread and marks it handled; only the person
/// resolves it or reopens it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum ReviewStatus {
    /// Waiting for someone to work on it.
    Open,
    /// Worked on, with a summary as the latest reply; waiting for the person to confirm.
    Handled,
    /// Confirmed by the person. Nobody replies until it is reopened.
    Resolved,
}

impl ReviewStatus {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            ReviewStatus::Open => "open",
            ReviewStatus::Handled => "handled",
            ReviewStatus::Resolved => "resolved",
        }
    }
}

/// The code a comment is about, as it was when the comment was written: the text of its lines and
/// a few lines around them, so any checkout can find it again even after the lines moved.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ReviewAnchor {
    /// The file, relative to the root of its repository's working tree.
    pub path: String,
    /// The first and last line the comment was written on, 1-based and inclusive.
    pub start_line: u32,
    pub end_line: u32,
    /// The text of those lines.
    pub lines: Vec<String>,
    /// Up to three lines right before them, and right after them.
    pub before: Vec<String>,
    pub after: Vec<String>,
    /// The commit `HEAD` named in the checkout the comment was written in; `None` on an unborn
    /// branch.
    pub commit: Option<String>,
    /// The branch checked out there; `None` on a detached `HEAD`.
    pub branch: Option<String>,
}

/// A reply in a thread: an answer, a question, or the summary that marked the thread handled.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ReviewReply {
    /// `human`, or `agent:<name>` for an agent.
    pub author: String,
    pub body: String,
    /// Unix seconds.
    pub created_at: i64,
}

/// A review comment and its replies, oldest first. The status and the anchor belong to the
/// comment; a reply has neither.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ReviewThread {
    /// Unique in its repository, never reused.
    pub id: u64,
    pub anchor: ReviewAnchor,
    pub status: ReviewStatus,
    /// `human`, or `agent:<name>` for an agent.
    pub author: String,
    pub body: String,
    /// Unix seconds.
    pub created_at: i64,
    pub replies: Vec<ReviewReply>,
}

/// Every review thread of a repository.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ReviewStore {
    /// The format of the file, for a later change to it.
    pub version: u32,
    /// The id the next thread takes.
    pub next_id: u64,
    pub threads: Vec<ReviewThread>,
    /// The Review message of each branch, by branch name: what the person says about the
    /// review as a whole, to direct an agent's attention. A branch with none is left out.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub messages: BTreeMap<String, String>,
}

/// Where a comment is in a checkout's copy of its file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum ReviewPlacement {
    /// Its lines are there, unchanged: 1-based and inclusive.
    At { start: u32, end: u32 },
    /// Its lines changed, but the lines around them are still there, once: the comment sits on
    /// what is between them now. When nothing is left between them, `start` and `end` are the
    /// line above (the first line at the top of a file).
    Changed { start: u32, end: u32 },
    /// Its text is not in the file and neither are the lines around it, or it is there more
    /// than once with nothing to tell the copies apart: it is not placed, rather than placed on
    /// a guess.
    Outdated,
}

impl ReviewPlacement {
    /// The lines it sits on, `None` when outdated.
    #[must_use]
    pub fn lines(self) -> Option<(u32, u32)> {
        match self {
            Self::At { start, end } | Self::Changed { start, end } => Some((start, end)),
            Self::Outdated => None,
        }
    }
}

/// A thread as one checkout reads it: where it is placed in that checkout's copy of its file,
/// and the text of the lines it sits on there now.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PlacedThread {
    pub thread: ReviewThread,
    pub placement: ReviewPlacement,
    /// The lines between the comment's surrounding lines now: the same as the anchor's lines
    /// when placed `At`, what replaced them when `Changed`, empty when outdated.
    pub now: Vec<String>,
}
