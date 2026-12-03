//! Workspaces: what the engine's workspace commands ask for and answer with, and the
//! rows `gitmaster workspace` prints. docs/guide/workspaces.md, "Create a workspace" and "Remove a
//! workspace"; docs/reference/cli.md, "Workspaces".

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::status::RepoStatus;

/// One workspace under the root, as `gitmaster workspace list` prints it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct WorkspaceRow {
    /// The folder name, which is the name the commands take.
    pub name: String,
    /// The absolute path of the workspace folder.
    pub path: String,
    /// How many members the workspace's `.gitmodules` lists.
    pub members: usize,
}

/// A member asked for in a new workspace: a repository and the branch the member is checked out
/// on, or the remote branch it mirrors. `repo` is a folder of the repository, the main checkout or
/// any worktree of it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MemberRequest {
    pub repo: String,
    /// Not read when `mirror` is set.
    pub branch: String,
    /// The remote branch the member mirrors, `<remote>/<branch>`, in place of a branch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mirror: Option<String>,
}

/// What happens to a member's branch when the workspace is created.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum BranchHow {
    /// The local branch exists and is checked out in the new worktree.
    CheckOut,
    /// A new local branch is created to track the remote branch `remote`.
    TrackRemote { remote: String },
    /// A new local branch is created from `base`, a commit-ish.
    CreateFrom { base: String },
    /// No branch: the member mirrors the remote branch `remote`, on a detached HEAD.
    Mirror { remote: String },
}

/// One member of a planned workspace: the repository, the member's folder name (its path in the
/// workspace), the branch and what happens to the branch. Nothing is written for it yet.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MemberPlan {
    /// The main checkout of the repository the member is a worktree of.
    pub repo: String,
    /// The folder name of the member, relative to the workspace.
    pub member: String,
    pub branch: String,
    pub how: BranchHow,
}

/// A reason a workspace cannot be created as planned. `repo` is the main checkout the
/// problem is about, `None` for a problem between two members; `path` is the folder of the
/// worktree that holds the branch, when another worktree does.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct WorkspaceProblem {
    pub repo: Option<String>,
    pub message: String,
    pub path: Option<String>,
}

/// The kind of a thing that stops a workspace from being removed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RemovalBlockerKind {
    /// The workspace contains the directory the command runs in, or the window shows it.
    Current,
    /// A member's repository is gone, so Git cannot remove its worktree.
    MemberRepositoryMissing,
    /// The workspace's own repository has changes other than its members' commits.
    WorkspaceChanges,
    /// A member has staged, unstaged or untracked files.
    MemberDirty,
    /// A member is on a detached HEAD that no local or remote branch contains.
    MemberDetached,
}

/// One thing that blocks a workspace's removal. `overridable` blockers go when the removal is
/// forced; the others always refuse the removal.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct RemovalBlocker {
    pub kind: RemovalBlockerKind,
    /// The member's folder name, for a blocker about one member.
    pub member: Option<String>,
    /// The reason, in words for a person, without the member's name when `member` gives it.
    pub detail: String,
    pub overridable: bool,
}

/// How one member ended in Update Workspace.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum UpdateResult {
    /// The member moved to its target, a fast-forward.
    Updated,
    /// The member is at its target or contains it.
    UpToDate,
    /// The member could not move and was left as it was; `reason` says why.
    Skipped,
    /// Git failed; `reason` holds its message.
    Failed,
}

/// One member's line of Update Workspace: `from` and `to` are the commits before and
/// after (equal when it did not move), `reason` why it was skipped or failed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MemberUpdate {
    pub member: String,
    pub result: UpdateResult,
    pub from: Option<String>,
    pub to: Option<String>,
    pub reason: Option<String>,
}

/// One member of the open workspace with its own status, for the window's Members page and the
/// member groups of the Working Copy. The paths of `status` are relative to the member's folder.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MemberStatus {
    /// The member's folder, relative to the workspace.
    pub member: String,
    /// The main checkout of the repository the member is a worktree of.
    pub repo: String,
    /// The branch `.gitmodules` records for the member; `None` for a mirror member.
    pub branch: Option<String>,
    /// The remote branch a mirror member mirrors.
    pub mirror: Option<String>,
    /// The commit the workspace's `HEAD` records for the member, when it records one.
    pub recorded: Option<String>,
    /// The commits of the member's `HEAD` that the workspace does not record.
    pub new_commits: u32,
    /// The member's folder is gone.
    pub missing: bool,
    /// The member's status; `None` when the folder is gone or Git failed.
    pub status: Option<RepoStatus>,
    /// Git's message when reading the member failed.
    pub error: Option<String>,
}
