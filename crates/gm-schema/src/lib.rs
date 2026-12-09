//! Types shared by the window and the terminal companion: commands going in,
//! events coming out, and the repository status they carry.

mod compare;
mod conflict;
mod diff;
mod files;
mod grep;
mod history;
mod move_changes;
mod operation;
mod reflog;
mod review;
mod stash;
mod status;
mod submodule;
mod syntax;
mod workspace;

pub use compare::{RangeMode, RevisionRange};
pub use conflict::{
    ConflictFileRead, ConflictOperation, ConflictSide, HunkOrigin, RecordedResolution,
};
pub use diff::{DiffLine, DiffSide, FileDiff, Hunk, HunkId, LineKind, StageTarget};
pub use files::{
    DirEntry, DirListing, FILE_HIT_LIMIT, FILE_VIEW_LIMIT, FileBody, FileHit, FileSearch, FileView,
    IMAGE_LIMIT, ImageAt, ImageBytes,
};
pub use grep::{
    GREP_FILE_LIMIT, GREP_LINE_LIMIT, GREP_TOTAL_LIMIT, GrepFile, GrepLine, GrepOptions,
    GrepResult, GrepScope,
};
pub use history::{
    BlameEntry, CommitDetail, CommitFile, CommitSummary, DETAIL_FILE_LIMIT, HISTORY_PAGE, History,
    HistoryScope, RefKind, RefLabel,
};
pub use move_changes::{MoveBlocker, MoveOutcome, MovePreview, MoveTarget};
pub use operation::{
    Command, CommandKind, Event, IllegalTransition, MERGED_LIST_CHANGED, OperationId,
    OperationState, STASH_LIST_CHANGED, WorktreeMode,
};
pub use reflog::{REFLOG_PAGE, ReflogEntry};
pub use review::{
    PlacedThread, ReviewAnchor, ReviewPlacement, ReviewReply, ReviewSnapshot, ReviewStatus,
    ReviewStore, ReviewThread, ReviewVerdict, Reviewer, Severity, VerdictStatus,
};
pub use stash::StashEntry;
pub use status::{
    Blocker, BranchEntry, BranchFailure, BranchInfo, Change, ChangeStats, LineCounts, MergedBranch,
    PruneCandidate, RecentCommit, RepoStatus, StatusEntry, SubmoduleChange, WorktreeEntry,
    WorktreeInspection,
};
pub use submodule::{SUBMODULE_COMMIT_LIMIT, SubmoduleCommit, SubmoduleDetail};
pub use syntax::{HighlightSpan, SyntaxRole};
pub use workspace::{
    BranchHow, MemberPlan, MemberRequest, MemberStatus, MemberUpdate, RemovalBlocker,
    RemovalBlockerKind, UpdateResult, WorkspaceProblem, WorkspaceRow,
};
