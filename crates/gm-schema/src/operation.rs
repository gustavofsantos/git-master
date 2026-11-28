use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::compare::{RangeMode, RevisionRange};
use crate::conflict::{ConflictFileRead, HunkOrigin};
use crate::diff::{DiffSide, FileDiff, HunkId, StageTarget};
use crate::files::{DirListing, FileSearch, FileView, ImageAt, ImageBytes};
use crate::grep::{GrepOptions, GrepResult};
use crate::history::{BlameEntry, CommitDetail, CommitFile, History, HistoryScope};
use crate::move_changes::{MoveOutcome, MovePreview, MoveTarget};
use crate::reflog::ReflogEntry;
use crate::stash::StashEntry;
use crate::status::{
    BranchEntry, BranchFailure, ChangeStats, MergedBranch, PruneCandidate, RepoStatus,
    WorktreeEntry, WorktreeInspection,
};
use crate::submodule::SubmoduleDetail;
use crate::syntax::HighlightSpan;
use crate::workspace::{
    MemberPlan, MemberRequest, MemberUpdate, RemovalBlocker, WorkspaceProblem, WorkspaceRow,
};

/// The refusal of `DeleteMergedBranches` when the merged list no longer matches
/// the one the human confirmed. The UI matches it to list the branches again.
pub const MERGED_LIST_CHANGED: &str =
    "the merged branches changed since they were listed; list them again";

/// The refusal of an apply, pop or drop whose `stash@{index}` no longer names the
/// stash the human picked. The UI matches it to list the stashes again.
pub const STASH_LIST_CHANGED: &str = "the stashes changed since they were listed; list them again";

/// Sequential, so the operation log is deterministic.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
pub struct OperationId(pub u64);

/// Who asked. A human skips approval; an agent does not (once there is
/// anything to approve).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Actor {
    Human,
    Agent { name: String },
}

/// What a new worktree checks out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WorktreeMode {
    /// An existing local branch. Git refuses one that another worktree has.
    Existing { branch: String },
    /// A new branch `branch`, created at `base` (any commit-ish).
    New { branch: String, base: String },
    /// A detached HEAD at `commit` (any commit-ish); no branch is created.
    Detached { commit: String },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum CommandKind {
    OpenRepo {
        path: String,
    },
    RefreshStatus,
    LoadDiff {
        path: String,
        side: DiffSide,
    },
    /// Reads the lines each file adds and removes on both sides of the working tree
    /// (`git diff --numstat`, D236 (8)). Answers `ChangeStatsLoaded`. A read: never recorded
    /// (D28).
    LoadChangeStats,
    Stage {
        target: StageTarget,
    },
    Unstage {
        target: StageTarget,
    },
    /// Reverts one unstaged hunk in the working tree. Destructive: the
    /// hunk's changes are lost, and the id must name a current unstaged hunk.
    DiscardHunk {
        path: String,
        hunk: HunkId,
    },
    /// Discards every change of `path` (B1, D93). Destructive: the loss is
    /// permanent, with no snapshot to undo it. Without `include_staged` a
    /// tracked file goes back to its index content and what is staged stays;
    /// with it, the file goes back to HEAD in the index and the worktree, and
    /// an added file is removed. An untracked file is deleted either way. Human
    /// only, and the command is logged (D28).
    DiscardFile {
        path: String,
        include_staged: bool,
    },
    /// Stages every change of the working tree (`git add -A`), as a workflow's
    /// `stage.all` does. Never commits.
    StageAll,
    Commit {
        message: String,
    },
    /// Records the combination of the workspace's members (D180(3)): stages the gitlink of
    /// each checked-out member whose commit the workspace does not record, and commits those
    /// gitlinks alone with a message that lists every member. Refused when no member has a
    /// new commit, when a member is detached, and when there is no member. Human only, and
    /// recorded in the command log (D28).
    RecordCombination,
    ListBranches,
    /// Lists the branches of the repository at `repo` without opening it as the window's
    /// repository (D195). Answers `RepoBranchesLoaded`. Never recorded in the command log (D28).
    ListRepoBranches {
        repo: String,
    },
    /// Reads the first `HISTORY_PAGE` commits of `scope`, newest first, and
    /// starts the walk the next pages continue. Never recorded in the command
    /// log (D28).
    LoadHistory {
        #[serde(default)]
        scope: HistoryScope,
    },
    /// Reads the next `HISTORY_PAGE` commits of the walk after `after`, the last
    /// commit the list holds. Never recorded in the command log (D28).
    LoadHistoryPage {
        after: String,
    },
    /// Reads who last changed each line of `path` in the working tree (`git blame
    /// --line-porcelain -M`), the lines not committed yet included (the terminal companion's
    /// Blame screen, D247). Answers `BlameLoaded`. Never recorded in the command log (D28).
    /// A request in flight is superseded by the next one.
    LoadBlame {
        path: String,
    },
    /// Reads what commit `oid` changed: its header and its files, against
    /// the first parent. Never recorded in the command log (D28). A request
    /// in flight is superseded by the next one.
    LoadCommitDetail {
        oid: String,
    },
    /// Reads the diffs of the files of commit `oid` (H4c), against its first
    /// parent: one patch for the whole commit, cut into the listed files in
    /// their order. Never recorded in the command log (D28). A request in flight
    /// is superseded by the next one.
    LoadCommitStack {
        oid: String,
        files: Vec<CommitFile>,
    },
    /// Reads the changes between revisions `from` and `to` (D231): each is any
    /// expression Git resolves, and `mode` picks whether the diff starts at `from`
    /// or at the merge base of the two. Never recorded in the command log (D28). A
    /// request in flight is superseded by the next one.
    LoadRevisionRange {
        from: String,
        to: String,
        mode: RangeMode,
    },
    /// Reads the diffs of the files between the full ids `base` and `tip` (D231
    /// (4)): one patch for the range, cut into the listed files in their order.
    /// Never recorded in the command log (D28). A request in flight is superseded
    /// by the next one.
    LoadRevisionStack {
        base: String,
        tip: String,
        files: Vec<CommitFile>,
    },
    /// Reads the Branch tab (D231 (4b)): HEAD against the merge base with `base`, or with
    /// the default branch when `base` is `None` (the rule of `ListMergedBranches`).
    /// Answers `RevisionRangeLoaded`. Never recorded in the command log (D28). Superseded
    /// by the next range read, like `LoadRevisionRange`.
    LoadBranchChange {
        base: Option<String>,
    },
    /// Lists the tags of the repository, newest first, at most 500 (D231 (4b)), for the
    /// pickers' suggestions. Never recorded in the command log (D28). A request in
    /// flight is superseded by the next one.
    ListTags,
    /// Reads `REFLOG_PAGE` entries of the reflog of HEAD (B3, D95), newest
    /// first, after the `skip` newest ones. Never recorded in the command log
    /// (D28). An unborn HEAD or a repository without a reflog is an empty list.
    LoadReflog {
        skip: u32,
    },
    /// Reads the state of the submodule at `path` (D175): its branch or
    /// detached HEAD, the commit the repository records, and the commits it
    /// gained since. `path` is relative to the root and must be a submodule
    /// the index records; an absolute path or one with `..` is refused. Never
    /// recorded in the command log (D28).
    LoadSubmodule {
        path: String,
    },
    /// Lists the submodules checked out in the worktree (D181): the workspace's
    /// members, by path, in index order. Empty when none is checked out, which
    /// is when the repository is not a workspace. Never recorded in the command
    /// log (D28).
    ListMembers,
    /// Lists the workspaces under the root (D183): the folders `<root>/<name>` whose repository
    /// marks them as workspaces. `root` is the flag's value, `None` for the configured or the
    /// default root (D174 (4)). Answers `WorkspacesListed`. Never recorded in the command log (D28).
    ListWorkspaces {
        root: Option<String>,
    },
    /// Checks the workspace `name` with `members` before anything is written (D178):
    /// the branch of each member and any problem. `base` is the `--base` rev of the members'
    /// new branches; `root` as for `ListWorkspaces`. Answers `WorkspacePlanned`. Writes nothing,
    /// so it is not recorded in the command log (D28).
    PlanWorkspace {
        name: String,
        members: Vec<MemberRequest>,
        base: Option<String>,
        root: Option<String>,
    },
    /// Creates the workspace that `PlanWorkspace` plans: the folder, its repository, a member
    /// per repository, and each member's commit. It plans again first and refuses with the
    /// problems when there are any, so nothing is created. Human only, and recorded in the
    /// command log (D28). Answers `WorkspaceCreated`.
    CreateWorkspace {
        name: String,
        members: Vec<MemberRequest>,
        base: Option<String>,
        root: Option<String>,
    },
    /// Reads what removing the workspace at `path` would refuse or lose (D183). The window's own
    /// workspace is a blocker, unless `closing` says the window is going away (D185). Answers
    /// `WorkspaceRemovalInspected`. Never recorded in the command log (D28).
    InspectWorkspaceRemoval {
        path: String,
        #[serde(default)]
        closing: bool,
    },
    /// Removes the workspace at `path`: each member's worktree from its repository, then the
    /// folder. It inspects again first and refuses a blocker that cannot be overridden, and the
    /// overridable ones unless `force`. The branches stay. With `closing` the window's own
    /// workspace is not a blocker, since the window closes with it (D185). Human only, and
    /// recorded in the command log (D28). Answers `WorkspaceRemoved`.
    RemoveWorkspace {
        path: String,
        force: bool,
        #[serde(default)]
        closing: bool,
    },
    /// Checks the members `members` for the workspace at `workspace`, which exists, before
    /// anything is written (D256 (3)): the plan of `PlanWorkspace`, checked against the members
    /// the workspace has. Answers `WorkspacePlanned`. Never recorded in the command log (D28).
    PlanWorkspaceMembers {
        workspace: String,
        members: Vec<MemberRequest>,
    },
    /// Adds the members `PlanWorkspaceMembers` plans to the workspace at `workspace`: a worktree
    /// and a commit of the workspace's repository per member. It plans again first and refuses
    /// with the problems when there are any, so nothing is added. Human only, and recorded in the
    /// command log (D28). Answers `WorkspaceMembersAdded`.
    AddWorkspaceMembers {
        workspace: String,
        members: Vec<MemberRequest>,
    },
    /// Suggests the folder a clone of `url` goes to (D256 (1)): `<root>/<name>`, the root from
    /// `gitmaster.clone.root` or `~/src`. Answers `ClonePlanned`. Writes nothing, so it is not
    /// recorded in the command log (D28).
    PlanClone {
        url: String,
    },
    /// Clones `url` into the folder `path`, which must not exist (D256 (1)). A remote operation:
    /// human only, one at a time, run off the engine thread, and Git never prompts. Recorded in the
    /// command log (D28). Answers `RepositoryCloned` when it succeeds.
    CloneRepository {
        url: String,
        path: String,
    },
    /// Update Workspace (D269 (4)): fetches each repository the members of the workspace at
    /// `workspace` belong to, off the engine thread as a remote operation, then fast-forwards every
    /// member to its target. A person only; recorded in the command log (D28). Answers
    /// `WorkspaceUpdated`.
    UpdateWorkspace {
        workspace: String,
    },
    /// Reads what removing the member `member` (its folder name) of the workspace at `workspace`
    /// would refuse or lose (D256 (5)). Answers `MemberRemovalInspected`. Never recorded in the
    /// command log (D28).
    InspectMemberRemoval {
        workspace: String,
        member: String,
    },
    /// Removes the member `member` of the workspace at `workspace`: its worktree from its
    /// repository, then the member from the workspace's repository, with a commit (D256 (5)). It
    /// inspects again first and refuses a blocker that cannot be overridden, and the overridable
    /// ones unless `force`. The branch stays. Human only, and recorded in the command log (D28).
    /// Answers `WorkspaceMemberRemoved`.
    RemoveWorkspaceMember {
        workspace: String,
        member: String,
        force: bool,
    },
    /// Checks out the branch the workspace's `.gitmodules` names for the member at `path`,
    /// relative to the open repository, which is the workspace (D183). Refused when the member
    /// has no branch or when another worktree holds it. Human only, and recorded in the command
    /// log (D28). Answers with the status, as a checkout does.
    CheckOutMemberBranch {
        path: String,
    },
    /// Reads the file list of the worktree again (N1): `git ls-files` with the
    /// untracked files `.gitignore` does not hide, minus what a sparse checkout
    /// leaves out. The list the last read made keeps answering until the new one
    /// is ready, then `FilesIndexed` follows. Never recorded in the command log
    /// (D28). Quick Open and the Code page ask for it when they open.
    IndexFiles,
    /// Finds the files whose path the `query` matches (N1), best first, over
    /// the file list in memory. A `:line` suffix is parsed, not matched. Never
    /// recorded in the command log (D28). A request in flight is superseded by
    /// the next one.
    SearchFiles {
        query: String,
    },
    /// Lists the entries of folder `dir` (`""` for the root) from the file list
    /// in memory, for the file tree (N2). Never recorded in the command log (D28).
    ListDirectory {
        dir: String,
    },
    /// Searches the text of the files of the worktree (N3) with `git grep`:
    /// tracked files and untracked ones `.gitignore` does not hide, never
    /// binaries. `paths` is a list of pathspecs separated by spaces; a word
    /// starting with `!` excludes. Stops at `GREP_TOTAL_LIMIT` lines. Never
    /// recorded in the command log (D28). A request in flight is superseded by
    /// the next one.
    SearchText {
        query: String,
        options: GrepOptions,
        paths: String,
    },
    /// Reads the file `path` of the worktree from disk for the viewer (N2). Never
    /// recorded in the command log (D28). A request in flight is superseded by
    /// the next one.
    ReadFile {
        path: String,
    },
    /// Reads the bytes of the image at `path`, in the working tree, the index or a commit, for
    /// a front end to draw (D268). A read: never recorded (D28). Answers `ImageRead`.
    ReadImage {
        path: String,
        at: ImageAt,
    },
    /// A local branch, or a remote branch such as `origin/feature` (a local
    /// tracking branch is created for it when none exists).
    Checkout {
        branch: String,
    },
    /// Creates the local branch `name` at `start_point` (HEAD when `None`), and
    /// checks it out when `checkout` is set (`git checkout -b`). Git refuses a
    /// name that exists; its message is the error. Human only.
    CreateBranch {
        name: String,
        start_point: Option<String>,
        checkout: bool,
    },
    /// Detaches HEAD at commit `oid` (`git checkout --detach`), as a reflog entry
    /// is checked out (B3, D95). The id is 7 to 64 hex characters; Git's text is
    /// the error, such as local changes that would be overwritten. Human only.
    CheckoutCommit {
        oid: String,
    },
    /// Deletes the local branch `name`: `git branch -d`, or `-D` when `force`.
    /// Refused while a worktree has the branch checked out. Git refuses an
    /// unmerged branch under `-d`, and its message is the error. Human only.
    DeleteBranch {
        name: String,
        force: bool,
    },
    /// `git fetch --all --prune`: every remote is fetched, and the remote-tracking
    /// branches a remote has deleted are removed. Human only. Runs off the
    /// engine thread; the status and the branches follow.
    Fetch,
    /// `git pull --ff-only` on the current branch, against its upstream. It only
    /// fast-forwards, so it never makes a merge commit or a rebase. Human only.
    Pull,
    /// `git push --force-with-lease` of the current branch alone: to its upstream
    /// when it has one, otherwise to the only remote, which becomes its upstream.
    /// Never pushes tags or other branches. Human only.
    PushWithLease,
    /// Lists the worktrees of the repository, the main checkout first. Never
    /// records anything.
    ListWorktrees,
    /// Creates a linked worktree at `path`, which must not exist yet. Human
    /// only, for now (D31: no agent path for worktrees).
    CreateWorktree {
        path: String,
        mode: WorktreeMode,
    },
    /// Reads what removing the worktree at `path` would lose or refuse. Never
    /// changes anything, so it is not an operation the log records as a change.
    InspectWorktree {
        path: String,
    },
    /// Reads what moving the Working Copy change of `path` to `target` would
    /// refuse (D109). Never changes anything visible and is not recorded in the
    /// command log. Answered by `MovePreviewed`.
    PreviewMoveChanges {
        path: String,
        target: MoveTarget,
    },
    /// Moves the Working Copy change of `path` to `target` (D109). Human only,
    /// and recorded in the command log. A branch target needs `message`, the
    /// commit message; a worktree target ignores it. Answered by `ChangesMoved`.
    MoveChanges {
        path: String,
        target: MoveTarget,
        message: Option<String>,
    },
    /// Removes the linked worktree at `path` with `git worktree remove`; the
    /// folder is deleted, never by hand. Human only (D31). Refused while a hard
    /// blocker applies (main, the window's own worktree, a missing folder). A
    /// dirty, unpushed or locked worktree is refused unless `force` is set: the
    /// human ticked the confirmation that the listed changes go.
    RemoveWorktree {
        path: String,
        force: bool,
    },
    /// Locks the worktree at `path` with `git worktree lock`; an empty `reason`
    /// locks it without one. Human only.
    LockWorktree {
        path: String,
        reason: String,
    },
    /// Unlocks the worktree at `path`. Human only.
    UnlockWorktree {
        path: String,
    },
    /// Lists the admin records `git worktree prune` would remove, without
    /// removing them. Never changes anything.
    ListPrunable,
    /// Removes the admin records named in `names`, the ones the last
    /// `PrunableListed` showed. Refused when the list has changed since.
    /// Human only.
    PruneWorktrees {
        names: Vec<String>,
    },
    /// Lists the local branches merged into the base branch, without deleting
    /// anything. The base is `origin/HEAD`'s branch, else the first of `main`,
    /// `master`, `trunk`, `develop` that exists, else the current branch. Never
    /// records anything in the command log. Remote branches are not listed.
    ListMergedBranches,
    /// Deletes the local branches `branches`, which the last `MergedBranchesListed`
    /// showed: each with `git branch -d`, never `-D`. Refused when the merged list
    /// has changed since. A branch Git refuses is reported, and the others still go.
    /// Human only.
    DeleteMergedBranches {
        branches: Vec<String>,
    },
    /// Lists the stashes, newest first (B2, D94). Answers `StashesListed`. A
    /// read: never recorded in the command log (D28).
    ListStashes,
    /// Stashes the local changes (`git stash push`), with `message` when it is
    /// not blank, and the untracked files too when `include_untracked` is set.
    /// Refused, with Git's text, when there is nothing to stash. Human only.
    CreateStash {
        message: Option<String>,
        include_untracked: bool,
    },
    /// Applies `stash@{index}` without `--index`, which must still be the stash
    /// `oid` the last `StashesListed` showed; otherwise `STASH_LIST_CHANGED`. The
    /// stash stays in the list. A conflict is Git's error. Human only.
    ApplyStash {
        index: u32,
        oid: String,
    },
    /// Applies `stash@{index}` (as `ApplyStash`) and drops it when Git applied it
    /// cleanly. A conflict keeps the stash in the list. Human only.
    PopStash {
        index: u32,
        oid: String,
    },
    /// Drops `stash@{index}`, the stash `oid` the last `StashesListed` showed.
    /// Human only.
    DropStash {
        index: u32,
        oid: String,
    },
    /// Reads the intent of `branch`. A read: never recorded (D28). Answers `BranchDescriptionRead`.
    ReadBranchDescription {
        branch: String,
        /// The workspace member the command acts on (D214 (5)); absent in a plain repository.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        member: Option<String>,
    },
    /// Reads the conflicted file `path` of the operation that stopped (D114):
    /// the three stages merged into zdiff3 text, with the sides named by role.
    /// Answers `ConflictRead`. A read: never recorded (D28).
    ReadConflict {
        path: String,
    },
    /// Writes `text` as the resolution of the conflicted file `path`, refused
    /// while markers remain, then stages it. `origins` holds who resolved each
    /// hunk, in order; an older payload without it has none. Human only, and
    /// recorded in the command log. Answers `ConflictResolved`.
    ResolveConflict {
        path: String,
        text: String,
        #[serde(default)]
        origins: Vec<HunkOrigin>,
    },
    /// Forgets the resolution Git recorded for the conflicted file `path` and
    /// restores its conflict markers in the working tree. Refused when nothing is
    /// recorded or the file is not conflicted. Human only, and recorded in the
    /// command log. Answers `RecordedResolutionForgotten`.
    ForgetRecordedResolution {
        path: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Command {
    pub actor: Actor,
    pub kind: CommandKind,
}

/// `Requested → Gating → AwaitingApproval → Executing → Done | Failed |
/// Vetoed | Cancelled` (design/architecture.md, rule 2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum OperationState {
    Requested,
    Gating,
    AwaitingApproval,
    Executing,
    Done,
    Failed,
    Vetoed,
    Cancelled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IllegalTransition {
    pub from: OperationState,
    pub to: OperationState,
}

impl OperationState {
    pub const ALL: [Self; 8] = [
        Self::Requested,
        Self::Gating,
        Self::AwaitingApproval,
        Self::Executing,
        Self::Done,
        Self::Failed,
        Self::Vetoed,
        Self::Cancelled,
    ];

    pub fn is_terminal(self) -> bool {
        matches!(
            self,
            Self::Done | Self::Failed | Self::Vetoed | Self::Cancelled
        )
    }

    pub fn can_move_to(self, to: Self) -> bool {
        use OperationState::{
            AwaitingApproval, Cancelled, Done, Executing, Failed, Gating, Requested, Vetoed,
        };
        matches!(
            (self, to),
            (Requested, Gating | Cancelled)
                | (
                    Gating,
                    AwaitingApproval | Executing | Vetoed | Failed | Cancelled
                )
                | (AwaitingApproval, Executing | Vetoed | Cancelled)
                | (Executing, Done | Failed | Cancelled)
        )
    }

    pub fn move_to(self, to: Self) -> Result<Self, IllegalTransition> {
        if self.can_move_to(to) {
            Ok(to)
        } else {
            Err(IllegalTransition { from: self, to })
        }
    }
}

/// What front-ends subscribe to.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    OperationChanged {
        id: OperationId,
        actor: Actor,
        state: OperationState,
        /// Failure reason, when `state` is `failed`.
        detail: Option<String>,
    },
    StatusLoaded {
        id: OperationId,
        status: RepoStatus,
    },
    DiffLoaded {
        id: OperationId,
        side: DiffSide,
        diff: FileDiff,
    },
    /// Answers `LoadChangeStats`.
    ChangeStatsLoaded {
        id: OperationId,
        stats: ChangeStats,
    },
    Committed {
        id: OperationId,
        oid: String,
    },
    BranchesLoaded {
        id: OperationId,
        branches: Vec<BranchEntry>,
        /// The configured `user.email`, without angle brackets; `None` when unset.
        user_email: Option<String>,
    },
    /// Answers `ListRepoBranches`: the branches of `repo`, as `BranchesLoaded` lists them (D195).
    RepoBranchesLoaded {
        id: OperationId,
        repo: String,
        branches: Vec<BranchEntry>,
    },
    /// Answers `LoadHistory`.
    HistoryLoaded {
        id: OperationId,
        history: History,
    },
    /// Answers `LoadReflog`: the entries after `skip`, and whether more follow.
    ReflogLoaded {
        id: OperationId,
        skip: u32,
        entries: Vec<ReflogEntry>,
        has_more: bool,
    },
    /// Answers `LoadSubmodule`.
    SubmoduleLoaded {
        id: OperationId,
        submodule: SubmoduleDetail,
    },
    /// Answers `ListMembers`: the paths of the checked-out submodules.
    MembersListed {
        id: OperationId,
        members: Vec<String>,
    },
    /// Answers `ListWorkspaces`: the workspaces under `root`, the folder that was listed.
    WorkspacesListed {
        id: OperationId,
        workspaces: Vec<WorkspaceRow>,
        root: String,
    },
    /// Answers `PlanWorkspace`: each member's branch plan and the problems that refuse the
    /// workspace. `path` is the folder the workspace would have.
    WorkspacePlanned {
        id: OperationId,
        path: String,
        members: Vec<MemberPlan>,
        problems: Vec<WorkspaceProblem>,
    },
    /// Answers `CreateWorkspace`: the workspace folder exists, with its members.
    WorkspaceCreated {
        id: OperationId,
        path: String,
    },
    /// Answers `AddWorkspaceMembers`: the members, by folder name, are in the workspace at `path`.
    WorkspaceMembersAdded {
        id: OperationId,
        path: String,
        members: Vec<String>,
    },
    /// Answers `PlanClone`: the folder a clone of `url` would go to, and why it cannot, when it
    /// cannot (the folder exists, or the URL names no folder).
    ClonePlanned {
        id: OperationId,
        url: String,
        path: Option<String>,
        problem: Option<String>,
    },
    /// Answers `CloneRepository`: `url` is cloned into the folder `path`.
    RepositoryCloned {
        id: OperationId,
        url: String,
        path: String,
    },
    /// Answers `UpdateWorkspace`: one row per member of the workspace at `path`, in the order of
    /// its `.gitmodules`.
    WorkspaceUpdated {
        id: OperationId,
        path: String,
        members: Vec<MemberUpdate>,
    },
    /// Answers `InspectMemberRemoval`: what would stop the removal of the member; none when it
    /// would work.
    MemberRemovalInspected {
        id: OperationId,
        workspace: String,
        member: String,
        blockers: Vec<RemovalBlocker>,
    },
    /// Answers `RemoveWorkspaceMember`: the member is out of the workspace; its branch is kept.
    WorkspaceMemberRemoved {
        id: OperationId,
        workspace: String,
        member: String,
    },
    /// Answers `InspectWorkspaceRemoval`: what would stop the removal; none when it would work.
    WorkspaceRemovalInspected {
        id: OperationId,
        path: String,
        blockers: Vec<RemovalBlocker>,
    },
    /// Answers `RemoveWorkspace`: the workspace folder is gone; the branches are kept.
    WorkspaceRemoved {
        id: OperationId,
        path: String,
    },
    /// Answers `SearchFiles`.
    FilesFound {
        id: OperationId,
        search: FileSearch,
    },
    /// Answers `ListDirectory`.
    DirectoryListed {
        id: OperationId,
        listing: DirListing,
    },
    /// Answers `SearchText`.
    TextFound {
        id: OperationId,
        result: GrepResult,
    },
    /// Answers `ReadFile`.
    FileRead {
        id: OperationId,
        file: FileView,
    },
    /// Answers `ReadImage`: the bytes of `path` at `at`, or why there are none.
    ImageRead {
        id: OperationId,
        path: String,
        at: ImageAt,
        image: ImageBytes,
    },
    /// The colors of the file `FileRead` carried, sent right after it when the
    /// language has a grammar (N4). `id` is the read's. Spans are in order, do
    /// not overlap, and fall on character boundaries of the text. Not sent when
    /// the file is superseded, too large to parse in time, or in a language
    /// with no grammar.
    FileHighlighted {
        id: OperationId,
        spans: Vec<HighlightSpan>,
    },
    /// The file list was (re)read: `files` paths now. Asked for by `IndexFiles`;
    /// whoever shows a search or a folder listing asks again.
    FilesIndexed {
        id: OperationId,
        files: usize,
    },
    /// Answers `LoadCommitDetail`.
    CommitDetailLoaded {
        id: OperationId,
        detail: CommitDetail,
    },
    /// Answers `LoadBlame`: one entry per line of `path`, in order.
    BlameLoaded {
        id: OperationId,
        path: String,
        lines: Vec<BlameEntry>,
    },
    /// Answers `LoadCommitStack`: one diff per listed file, in the same order.
    CommitStackLoaded {
        id: OperationId,
        diffs: Vec<FileDiff>,
    },
    /// Answers `LoadRevisionRange`.
    RevisionRangeLoaded {
        id: OperationId,
        range: RevisionRange,
    },
    /// Answers `LoadRevisionStack`: one diff per listed file, in the same order.
    RevisionStackLoaded {
        id: OperationId,
        diffs: Vec<FileDiff>,
    },
    /// Answers `ListTags`: the tag names, newest first.
    TagsListed {
        id: OperationId,
        tags: Vec<String>,
    },
    /// Answers `ListWorktrees`, and follows each `RefreshStatus` and
    /// `OpenRepo`, so the worktree list is as fresh as the status.
    WorktreesLoaded {
        id: OperationId,
        worktrees: Vec<WorktreeEntry>,
    },
    /// Answers `InspectWorktree`: what removing the worktree would lose or refuse.
    WorktreeInspected {
        id: OperationId,
        inspection: WorktreeInspection,
    },
    /// Answers `PreviewMoveChanges`: the blockers of the move, none when it would work.
    MovePreviewed {
        id: OperationId,
        preview: MovePreview,
    },
    /// Answers `MoveChanges`: what the move did. Follows the status, as after a
    /// change to the worktrees.
    ChangesMoved {
        id: OperationId,
        moved: MoveOutcome,
    },
    /// Answers `ListPrunable`: the admin records a prune would remove.
    PrunableListed {
        id: OperationId,
        candidates: Vec<PruneCandidate>,
    },
    /// Answers `ListMergedBranches`: the base the check used (`None` when there
    /// is none, as on a detached HEAD with no base branch) and the branches.
    MergedBranchesListed {
        id: OperationId,
        base: Option<String>,
        branches: Vec<MergedBranch>,
    },
    /// Answers `ListStashes`, and follows each stash write (after the status), so
    /// the list is as fresh as the status.
    StashesListed {
        id: OperationId,
        stashes: Vec<StashEntry>,
    },
    /// Answers `DeleteMergedBranches` with what was removed and what Git refused,
    /// before the operation's own terminal event.
    MergedBranchesDeleted {
        id: OperationId,
        deleted: Vec<String>,
        failures: Vec<BranchFailure>,
    },
    /// Answers `ReadBranchDescription`: the intent of `branch` as
    /// stored, `None` when there is none.
    BranchDescriptionRead {
        id: OperationId,
        branch: String,
        text: Option<String>,
    },
    /// Answers `ReadConflict`.
    ConflictRead {
        id: OperationId,
        read: ConflictFileRead,
    },
    /// Answers `ResolveConflict`: the file is staged with the resolution. Follows
    /// the status, as after any stage.
    ConflictResolved {
        id: OperationId,
        path: String,
    },
    /// Answers `ForgetRecordedResolution`: the conflict markers are back in the
    /// working tree file.
    RecordedResolutionForgotten {
        id: OperationId,
        path: String,
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn checkout_command_wire_format_is_tagged() {
        let command = CommandKind::Checkout {
            branch: "origin/feature".into(),
        };
        let json = serde_json::to_value(&command).unwrap();
        assert_eq!(json["type"], "checkout");
        assert_eq!(json["branch"], "origin/feature");
        let list = serde_json::to_value(CommandKind::ListBranches).unwrap();
        assert_eq!(list["type"], "list_branches");
    }

    #[test]
    fn branch_commands_wire_format_is_tagged() {
        let create = serde_json::to_value(CommandKind::CreateBranch {
            name: "topic".into(),
            start_point: None,
            checkout: true,
        })
        .unwrap();
        assert_eq!(create["type"], "create_branch");
        assert_eq!(create["checkout"], true);
        assert!(create["start_point"].is_null());
        let delete = serde_json::to_value(CommandKind::DeleteBranch {
            name: "topic".into(),
            force: false,
        })
        .unwrap();
        assert_eq!(delete["type"], "delete_branch");
        assert_eq!(delete["force"], false);
    }

    #[test]
    fn merged_branch_commands_wire_format_is_tagged() {
        let list = serde_json::to_value(CommandKind::ListMergedBranches).unwrap();
        assert_eq!(list["type"], "list_merged_branches");
        let delete = serde_json::to_value(CommandKind::DeleteMergedBranches {
            branches: vec!["topic".into()],
        })
        .unwrap();
        assert_eq!(delete["type"], "delete_merged_branches");
        assert_eq!(delete["branches"][0], "topic");
    }

    #[test]
    fn discard_file_wire_format_is_tagged() {
        let discard = serde_json::to_value(CommandKind::DiscardFile {
            path: "src/main.rs".into(),
            include_staged: true,
        })
        .unwrap();
        assert_eq!(discard["type"], "discard_file");
        assert_eq!(discard["path"], "src/main.rs");
        assert_eq!(discard["include_staged"], true);
        let back: CommandKind = serde_json::from_value(discard).unwrap();
        assert_eq!(
            back,
            CommandKind::DiscardFile {
                path: "src/main.rs".into(),
                include_staged: true,
            }
        );
    }

    #[test]
    fn stash_commands_wire_format_is_tagged() {
        let create = serde_json::to_value(CommandKind::CreateStash {
            message: Some("wip".into()),
            include_untracked: true,
        })
        .unwrap();
        assert_eq!(create["type"], "create_stash");
        assert_eq!(create["include_untracked"], true);
        let pop = serde_json::to_value(CommandKind::PopStash {
            index: 2,
            oid: "a".repeat(40),
        })
        .unwrap();
        assert_eq!(pop["type"], "pop_stash");
        assert_eq!(pop["index"], 2);
        let back: CommandKind = serde_json::from_value(pop).unwrap();
        assert_eq!(
            back,
            CommandKind::PopStash {
                index: 2,
                oid: "a".repeat(40),
            }
        );
        let list = serde_json::to_value(CommandKind::ListStashes).unwrap();
        assert_eq!(list["type"], "list_stashes");
    }

    #[test]
    fn branch_description_commands_wire_format_is_tagged() {
        let describe = serde_json::to_value(CommandKind::ReadBranchDescription {
            branch: "b".into(),
            member: None,
        })
        .unwrap();
        assert_eq!(describe["type"], "read_branch_description");
        let text = Event::BranchDescriptionRead {
            id: OperationId(6),
            branch: "b".into(),
            text: Some("line one\nline \"two\"".into()),
        };
        let json = serde_json::to_value(&text).unwrap();
        assert_eq!(json["type"], "branch_description_read");
        assert_eq!(serde_json::from_value::<Event>(json).unwrap(), text);
    }

    #[test]
    fn reflog_commands_wire_format_is_tagged() {
        let load = serde_json::to_value(CommandKind::LoadReflog { skip: 200 }).unwrap();
        assert_eq!(load["type"], "load_reflog");
        assert_eq!(load["skip"], 200);
        let checkout = serde_json::to_value(CommandKind::CheckoutCommit {
            oid: "a".repeat(40),
        })
        .unwrap();
        assert_eq!(checkout["type"], "checkout_commit");
        let back: CommandKind = serde_json::from_value(checkout).unwrap();
        assert_eq!(
            back,
            CommandKind::CheckoutCommit {
                oid: "a".repeat(40),
            }
        );
    }

    #[test]
    fn remote_commands_wire_format_is_tagged() {
        let fetch = serde_json::to_value(CommandKind::Fetch).unwrap();
        assert_eq!(fetch["type"], "fetch");
        let pull = serde_json::to_value(CommandKind::Pull).unwrap();
        assert_eq!(pull["type"], "pull");
        let push = serde_json::to_value(CommandKind::PushWithLease).unwrap();
        assert_eq!(push["type"], "push_with_lease");
    }

    #[test]
    fn branches_loaded_wire_format_is_tagged() {
        let event = Event::BranchesLoaded {
            id: OperationId(2),
            branches: vec![BranchEntry {
                name: "main".into(),
                is_remote: false,
                is_current: true,
                upstream: Some("origin/main".into()),
                author_email: Some("ana@example.com".into()),
            }],
            user_email: Some("me@example.com".into()),
        };
        let json = serde_json::to_value(&event).unwrap();
        assert_eq!(json["type"], "branches_loaded");
        assert_eq!(json["branches"][0]["is_current"], true);
        assert_eq!(json["branches"][0]["upstream"], "origin/main");
        assert_eq!(json["branches"][0]["author_email"], "ana@example.com");
        assert_eq!(json["user_email"], "me@example.com");
    }

    #[test]
    fn repo_branches_wire_format_is_tagged() {
        let list = serde_json::to_value(CommandKind::ListRepoBranches {
            repo: "/home/me/src/billing".into(),
        })
        .unwrap();
        assert_eq!(list["type"], "list_repo_branches");
        assert_eq!(list["repo"], "/home/me/src/billing");
        let event = Event::RepoBranchesLoaded {
            id: OperationId(3),
            repo: "/home/me/src/billing".into(),
            branches: vec![BranchEntry {
                name: "origin/feat".into(),
                is_remote: true,
                is_current: false,
                upstream: None,
                author_email: None,
            }],
        };
        let json = serde_json::to_value(&event).unwrap();
        assert_eq!(json["type"], "repo_branches_loaded");
        assert_eq!(json["repo"], "/home/me/src/billing");
        assert_eq!(json["branches"][0]["is_remote"], true);
    }

    fn any_state() -> impl Strategy<Value = OperationState> {
        proptest::sample::select(OperationState::ALL.to_vec())
    }

    proptest! {
        #[test]
        fn terminal_states_never_move(from in any_state(), to in any_state()) {
            if from.is_terminal() {
                prop_assert!(!from.can_move_to(to));
            }
        }

        #[test]
        fn nothing_moves_back_to_requested(from in any_state()) {
            prop_assert!(!from.can_move_to(OperationState::Requested));
        }
    }

    #[test]
    fn approval_cannot_be_skipped_into_done() {
        assert!(!OperationState::Gating.can_move_to(OperationState::Done));
        assert!(!OperationState::AwaitingApproval.can_move_to(OperationState::Done));
    }

    #[test]
    fn event_wire_format_is_tagged() {
        let event = Event::OperationChanged {
            id: OperationId(1),
            actor: Actor::Agent {
                name: "agent".into(),
            },
            state: OperationState::AwaitingApproval,
            detail: None,
        };
        let json = serde_json::to_value(&event).unwrap();
        assert_eq!(json["type"], "operation_changed");
        assert_eq!(json["actor"]["type"], "agent");
        assert_eq!(json["state"], "awaiting_approval");
    }
}
