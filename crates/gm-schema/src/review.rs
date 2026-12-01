//! Local review: comments on lines of code, each the root of a thread of replies, kept by
//! repository and placed again in whichever checkout reads them.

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
}
