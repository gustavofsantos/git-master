//! The engine: commands in, events out, no UI and no real repository needed.
//! Git is reached through `GitPort`; `git::SubprocessGit` is the first adapter.

pub mod blame;
pub mod branch;
pub mod combination;
pub mod command_log;
pub mod commit_detail;
pub mod commit_diff;
pub mod conflict;
mod conflict_sides;
pub mod diff;
mod engine;
pub mod external_editor;
pub mod fake;
pub mod file_index;
mod files;
pub mod git;
pub mod grep;
mod history;
mod history_scope;
mod members;
pub mod move_changes;
mod move_exec;
mod move_preview;
pub mod path_match;
pub mod paths;
mod port;
mod reflog;
pub mod remote;
pub mod review;
pub mod review_cli;
mod review_ops;
mod review_verdict_cli;
pub mod reviewers;
mod revision_range;
mod runner;
pub mod settings;
pub mod skill_cli;
pub mod stage_math;
mod stash;
mod submodule;
mod submodule_files;
pub mod syntax;
pub mod watch;
pub mod workspace;
pub mod workspace_cli;
pub mod workspace_defs;
mod workspace_pointer;
pub mod worktree;
pub mod worktree_cli;
pub mod worktree_include;

pub use engine::{Engine, LogEntry};
pub use files::{
    HighlightJob, HighlightReport, IndexJob, IndexReport, ReadJob, ReadReport, SearchJob,
    SearchReport, TextJob, TextReport,
};
pub use history::{HistoryJob, HistoryOutcome, HistoryPage, HistoryReport, HistoryStream};
pub use port::{
    BlameRead, DetailRead, DiscardOutcome, FileListRead, FileMerge, GitError, GitPort, GrepRead,
    HistoryRevs, RemoteRun, TreeMerge,
};
pub use runner::{EngineHandle, spawn, spawn_configured};
