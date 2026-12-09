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
    /// How much harm what the comment points at can do, when its author said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub severity: Option<Severity>,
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
    /// The newest verdict of each reviewer on each branch, oldest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub verdicts: Vec<ReviewVerdict>,
}

/// How a review judged a change as a whole.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum VerdictStatus {
    /// Nothing to worry about from the reviewer's point of view.
    Pass,
    /// Something deserves a look, but nothing is known to break.
    Attention,
    /// The change can do harm from the reviewer's point of view.
    Risk,
}

impl VerdictStatus {
    /// Every status, from the best to the worst.
    pub const ALL: [VerdictStatus; 3] = [Self::Pass, Self::Attention, Self::Risk];

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pass => "pass",
            Self::Attention => "attention",
            Self::Risk => "risk",
        }
    }

    /// The status a word names: `pass`, `attention` or `risk`.
    #[must_use]
    pub fn parse(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|status| status.as_str() == word)
    }

    /// As a person reads it.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Pass => "Pass",
            Self::Attention => "Attention",
            Self::Risk => "Risk",
        }
    }
}

/// How much harm what a comment points at can do.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    High,
    Medium,
    Low,
}

impl Severity {
    pub const ALL: [Severity; 3] = [Self::High, Self::Medium, Self::Low];

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::High => "high",
            Self::Medium => "medium",
            Self::Low => "low",
        }
    }

    #[must_use]
    pub fn parse(word: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|severity| severity.as_str() == word)
    }
}

/// The change a review judged, exactly: the content of the working tree, uncommitted changes
/// included, against the commit it grew from on the base branch. Commits rewritten without a
/// change of content (an amend of the message, a new commit of what was uncommitted) keep it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ReviewSnapshot {
    /// The branch checked out; `None` on a detached `HEAD`.
    pub branch: Option<String>,
    /// The commit `HEAD` named; `None` on an unborn branch.
    pub head: Option<String>,
    /// The branch compared with, such as `origin/main`; `None` when there is none.
    pub base_ref: Option<String>,
    /// The commit where `HEAD` left `base_ref` (their merge base); `None` without a base.
    pub base: Option<String>,
    /// The tree of the working tree's content as `git add -A` would stage it.
    pub tree: String,
}

impl ReviewSnapshot {
    /// Whether `other` is the same change: the same content on the same base.
    #[must_use]
    pub fn same_change(&self, other: &ReviewSnapshot) -> bool {
        self.tree == other.tree && self.base == other.base
    }
}

/// What one reviewer, usually an agent, said of a branch's change as a whole. Its findings are
/// ordinary review comments on the lines.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ReviewVerdict {
    /// The reviewer whose point of view it is: a reviewer's name, or the author's label when the
    /// review followed no reviewer.
    pub reviewer: String,
    /// `agent:<name>` for an agent, `human` for the person.
    pub author: String,
    pub status: VerdictStatus,
    /// What was checked and what was found, in a few sentences.
    pub summary: String,
    /// The change judged.
    pub snapshot: ReviewSnapshot,
    /// Unix seconds.
    pub created_at: i64,
}

/// A reviewer as the repository defines it: a narrow point of view an agent reviews a change
/// from, with its instructions.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Reviewer {
    /// `a-z`, `0-9` and `-`, as its file is named.
    pub name: String,
    /// As a person reads it, such as "Duplicate processing".
    pub title: String,
    /// What it looks for, in one line.
    pub description: String,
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
