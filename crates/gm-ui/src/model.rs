//! The window's state, with no GPUI in it: the status the engine reported, the
//! selected file, the diffs being loaded for it and the last message. The view
//! renders it and forwards keys to it.

use gm_schema::{
    CommitFile, CommitSummary, DiffSide, Event, FileDiff, History, OperationId, OperationState,
    RepoStatus, StatusEntry, WorktreeEntry,
};

use crate::branch_delete::Deleting;
use crate::branches::Branches;
use crate::code_page::CodePage;
use crate::compare::CompareState;
use crate::file_discard::Discarding;
use crate::history_graph::GraphLayout;
use crate::history_scope::ScopeChoice;
use crate::icon::Icon;
use crate::merged_branches::Merging;
use crate::move_file::MoveFile;
use crate::new_branch::BranchCreate;
use crate::new_stash::StashCreate;
use crate::quick_open::QuickOpen;
use crate::reflog::{DetachedCheckout, ReflogList};
use crate::remote_op::{Outcome, RemoteOp};
use crate::review::ReviewState;
use crate::stash_apply::Applying;
use crate::stash_drop::Dropping;
use crate::stashes::StashList;
use crate::submodule::Submodules;
use crate::text_search::TextSearch;
use crate::workspace_branch::RepoBranches;
use crate::workspace_clone::{CloneSuggestion, Cloning, Members};
use crate::workspace_create::{Answer, Making, Planning};
use crate::workspace_list::WorkspaceList;
use crate::workspace_remove::{WorkspaceRemoval, member_key};
use crate::worktree_create::Creating;
use crate::worktree_prune::Pruning;
use crate::worktree_remove::Removal;
use gm_view::conflict::ResolverState;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Model {
    status: Option<RepoStatus>,
    /// The members of the workspace the window shows, each with its own status; empty
    /// outside a workspace. Read with every status of the workspace.
    member_statuses: Vec<gm_schema::MemberStatus>,
    /// The workspace's entries with every member's changed files, while it has members.
    merged: Vec<StatusEntry>,
    /// Path of the selected file. Kept across status changes while it exists.
    selected: Option<String>,
    /// The two diffs being loaded for the selected file.
    diffs: Option<DiffSlots>,
    /// Why the last operation failed. Cleared by the next status.
    pub error: Option<String>,
    /// A transient line: a commit made, or a reason a commit did not start.
    pub notice: Option<String>,
    /// The icon drawn before the notice, if it has one.
    pub notice_icon: Option<Icon>,
    /// The folder the notice offers to open, as **Switch to Worktree** does.
    pub notice_open: Option<String>,
    notice_generation: u64,
    pub loading: bool,
    /// The refresh the indicator follows, while it runs.
    refresh: Option<OperationId>,
    /// Set once `refresh` has run past the indicator delay.
    refresh_slow: bool,
    /// The last operation that reached a final state. Ids follow dispatch
    /// order, so every id at or below it has ended.
    settled: Option<OperationId>,
    /// The `OpenRepo` the window waits for. Its `StatusLoaded` replaces the
    /// repository and resets the view state that belonged to the old one.
    pending_open: Option<OperationId>,
    /// Events older than this belong to the repository being left and are dropped.
    floor: Option<OperationId>,
    /// Set by the open that just succeeded, until the view takes it.
    switched: Option<Switched>,
    /// The branch picker's listing, filter and checkout in flight.
    pub branches: Branches,
    /// The scope of the History list chosen for this window, and the one on screen.
    pub(crate) history_scope: ScopeChoice,
    /// The worktrees of the open repository, main checkout first.
    pub worktrees: Vec<WorktreeEntry>,
    /// The fetch, pull or push with lease in flight, if any.
    pub remote: RemoteOp,
    /// The history page's listing: the request in flight, or what answered it.
    pub history: HistoryList,
    /// The commit detail panel: the read in flight, or what answered it.
    pub commit: CommitPane,
    /// The stacked diff of the open commit, which replaces the commit view (H4c).
    pub commit_stack: OpenStack,
    /// The Changes page's Branch and Compare tabs: the tab, the revisions and the reads in flight.
    pub compare: CompareState,
    /// The stacked diff of the file a compare tab selected.
    pub compare_stack: OpenStack,
    /// The Stashes page's detail panel: the read in flight, or the selected stash's answer (B2).
    pub stash_commit: CommitPane,
    /// The Stashes page's stacked diff of the selected stash (B2).
    pub stash_stack: OpenStack,
    /// The Stashes page's list: the read in flight, what answered it and the selection (B2).
    pub stashes: StashList,
    /// The Reflog page's list: the entries shown, the read in flight and the selection (B3).
    pub reflog: ReflogList,
    /// The Reflog page's detail panel: the read in flight, or the selected entry's answer (B3).
    pub reflog_commit: CommitPane,
    /// The Reflog page's stacked diff of the selected entry (B3).
    pub reflog_stack: OpenStack,
    /// The detached checkout started from the Reflog page, and its outcome (B3).
    pub reflog_checkout: DetachedCheckout,
    /// The submodules of the status: the state each read answered, and the reads in flight.
    pub submodules: Submodules,
    /// Quick Open: its query, the search in flight and the last answer (N1).
    pub quick_open: QuickOpen,
    /// The Code page: the folder tree and the file viewer (N2).
    pub code: CodePage,
    /// The text search page: the query, the options and the last answer (N3).
    pub text_search: TextSearch,
    /// Folders the Code page needs listed next; the window asks the engine.
    wanted_listings: Vec<String>,
    /// The engine finished reading the file list since the window last looked.
    files_indexed: bool,
    /// The create-worktree dialog's operation in flight, and its outcome.
    pub creating: Creating,
    /// The remove-worktree dialog's inspection, removal in flight and outcome.
    pub removal: Removal,
    /// The workspaces under the root, as the sidebar lists them, and the listing in flight.
    pub workspaces: WorkspaceList,
    /// The New Workspace dialog's plan: the edit it answers, the plan in flight and its answer.
    pub workspace_plan: Planning,
    /// The branch listings of the repositories the New Workspace dialog asked for.
    pub workspace_branches: RepoBranches,
    /// The New Workspace dialog's create in flight, and its outcome.
    pub workspace_making: Making,
    /// The Remove Workspace dialog's inspection, removal in flight and outcome.
    pub workspace_removal: WorkspaceRemoval,
    /// The suggested folder and the clone in flight of **Clone from URL…**.
    pub(crate) workspace_clone: Cloning,
    /// The members of the workspace the window shows, which Remove from Workspace picks.
    pub(crate) members: Members,
    /// The prune dialog's listing, prune in flight and outcome.
    pub pruning: Pruning,
    /// The new-branch dialog's create in flight, and its outcome.
    pub branch_create: BranchCreate,
    /// The delete-branch dialog's delete in flight, and its outcome.
    pub branch_delete: Deleting,
    /// The discard dialog's discard in flight, and its outcome.
    pub discarding: Discarding,
    /// The stash dialog's create in flight, and its outcome (B2).
    pub stash_create: StashCreate,
    /// The apply or pop of a stash in flight, and its outcome (B2).
    pub stash_apply: Applying,
    /// The drop dialog's drop in flight, and its outcome (B2).
    pub stash_drop: Dropping,
    /// The branch switch of a workspace member in flight, and Git's refusals under the rows.
    pub member_switch: crate::members_page::Switching,
    /// The delete-merged-branches dialog's listing, delete in flight and outcome.
    pub merging: Merging,
    /// The conflict resolver of the file read last: its panes, choices and staged note (C3b).
    pub conflict: Option<ResolverState>,
    /// The read that opened the resolver, until the view takes it and shows the page.
    conflict_opened: Option<OperationId>,
    /// The file to read again after its recorded resolution was forgotten.
    conflict_reread: Option<String>,
    /// Moving a changed file to a branch or a worktree: the drag, the hover check,
    /// the popover and the move in flight.
    pub move_file: MoveFile,
    /// The review comments of the repository, placed in its working tree.
    pub review: ReviewState,
}

/// The page a commit read belongs to: the history (H3, H4), the Stashes page
/// (B2) or the Reflog page (B3). Each keeps its own detail panel and stacked diff.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommitPage {
    History,
    Stashes,
    Reflog,
}

/// The stacked diff of the open commit (H4c): every file's diff, shown in one
/// list. Only the answer to the request in flight is shown; an answer to a
/// superseded or closed request is dropped.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OpenStack {
    view: StackView,
    /// The diffs that arrived for the request in flight, until the view takes them.
    fresh: Option<Fresh>,
}

/// The answer to a stack request: the files it listed, how many more the detail
/// did not list, one diff per listed file, and the file the view starts at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fresh {
    pub files: Vec<CommitFile>,
    pub more: usize,
    pub diffs: Vec<FileDiff>,
    pub focus: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
enum StackView {
    /// No commit diff is open: the commit view is shown.
    #[default]
    Closed,
    Loading {
        id: OperationId,
        focus: usize,
        files: Vec<CommitFile>,
        more: usize,
    },
    Shown,
    Failed {
        message: String,
    },
}

impl OpenStack {
    /// Opens the stack of the commit's `files` (and `more` unlisted ones) as the
    /// request `id`, starting at file `focus`. Whatever was open before is replaced.
    pub fn request(&mut self, id: OperationId, focus: usize, files: Vec<CommitFile>, more: usize) {
        *self = Self {
            view: StackView::Loading {
                id,
                focus,
                files,
                more,
            },
            fresh: None,
        };
    }

    /// Back to the commit view; an answer still on its way is dropped.
    pub fn close(&mut self) {
        *self = Self::default();
    }

    /// Whether the stack is open, whether read or still loading.
    pub fn is_open(&self) -> bool {
        !matches!(self.view, StackView::Closed)
    }

    pub fn is_shown(&self) -> bool {
        matches!(self.view, StackView::Shown)
    }

    /// git's message when the stack could not be read.
    pub fn failure(&self) -> Option<&str> {
        match &self.view {
            StackView::Failed { message } => Some(message),
            _ => None,
        }
    }

    /// The diffs that arrived since the last call, for the view to show once.
    pub fn take_fresh(&mut self) -> Option<Fresh> {
        self.fresh.take()
    }

    fn received(&mut self, id: OperationId, diffs: Vec<FileDiff>) {
        if let StackView::Loading {
            id: wanted,
            focus,
            files,
            more,
        } = std::mem::take(&mut self.view)
        {
            if wanted == id {
                self.view = StackView::Shown;
                self.fresh = Some(Fresh {
                    files,
                    more,
                    diffs,
                    focus,
                });
            } else {
                self.view = StackView::Loading {
                    id: wanted,
                    focus,
                    files,
                    more,
                };
            }
        }
    }

    fn failed(&mut self, id: OperationId, message: String) {
        if let StackView::Loading { id: wanted, .. } = self.view
            && wanted == id
        {
            self.view = StackView::Failed { message };
        }
    }

    /// Whether the request in flight is `id`.
    #[must_use]
    pub fn awaits(&self, id: OperationId) -> bool {
        matches!(self.view, StackView::Loading { id: wanted, .. } if wanted == id)
    }
}

/// The history page's listing. A reply to a request that was superseded is
/// dropped, so a page never lands in a list it was not read for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum HistoryList {
    /// Nothing requested yet, or the page was closed by a repository switch.
    #[default]
    Idle,
    /// The first page could not be read; the reason is in the status bar.
    Failed,
    Shown(Listing),
}

/// The commit detail panel (H3). Only the answer to the request in flight is
/// shown; an answer to a superseded request is dropped.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum CommitPane {
    /// No commit selected.
    #[default]
    Empty,
    /// The read of the selected commit, in flight.
    Loading(OperationId),
    Shown(gm_schema::CommitDetail),
    /// The read failed; the text is git's own message.
    Failed(String),
}

impl CommitPane {
    /// Starts showing the read `id`, which replaces whatever the panel held.
    pub fn request(&mut self, id: OperationId) {
        *self = Self::Loading(id);
    }

    /// Shows the answer when it is the read in flight.
    pub fn received(&mut self, id: OperationId, detail: gm_schema::CommitDetail) {
        if *self == Self::Loading(id) {
            *self = Self::Shown(detail);
        }
    }

    /// Shows the failure when it is the read in flight.
    pub fn failed(&mut self, id: OperationId, message: String) {
        if *self == Self::Loading(id) {
            *self = Self::Failed(message);
        }
    }

    /// Clears the panel when the read in flight was cancelled.
    pub fn cancelled(&mut self, id: OperationId) {
        if *self == Self::Loading(id) {
            *self = Self::Empty;
        }
    }

    /// Whether the read in flight is `id`.
    #[must_use]
    pub fn awaits(&self, id: OperationId) -> bool {
        *self == Self::Loading(id)
    }
}

/// What the history page holds, and the requests in flight for it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Listing {
    /// The commits read so far, newest first.
    pub history: History,
    /// The graph lanes of `history.commits`: one row per commit, in step with
    /// them (H5).
    pub graph: GraphLayout,
    /// Whether the first page has been read. A refresh keeps the list until
    /// its answer comes.
    pub loaded: bool,
    /// The request for the first page, while it is in flight.
    pub top: Option<OperationId>,
    /// The request for the next page, while it is in flight.
    pub page: Option<OperationId>,
    /// A page failed, so no more pages are asked for until the list refreshes.
    pub page_failed: bool,
    /// The commit the user selected, by id. Kept across refreshes.
    pub selected: Option<String>,
}

impl HistoryList {
    /// Asks for the first page. A list already shown stays on screen until the
    /// answer replaces it, and any next-page request in flight is abandoned.
    pub fn request_top(&mut self, id: OperationId) {
        match self {
            Self::Shown(listing) => {
                listing.top = Some(id);
                listing.page = None;
                listing.page_failed = false;
            }
            _ => {
                *self = Self::Shown(Listing {
                    top: Some(id),
                    ..Listing::default()
                });
            }
        }
    }

    /// Whether a shown list may be refreshed now.
    #[must_use]
    pub fn can_refresh(&self) -> bool {
        matches!(self, Self::Shown(listing) if listing.loaded && listing.top.is_none())
    }

    /// Whether the next page should be asked for: the list is loaded, more
    /// commits follow, and nothing is in flight or has failed.
    #[must_use]
    pub fn can_page(&self) -> bool {
        matches!(
            self,
            Self::Shown(listing)
                if listing.loaded
                    && listing.history.more
                    && listing.top.is_none()
                    && listing.page.is_none()
                    && !listing.page_failed
        )
    }

    /// The oid of the last commit listed: the cursor the next page follows.
    #[must_use]
    pub fn last_oid(&self) -> Option<&str> {
        match self {
            Self::Shown(listing) => listing.history.commits.last().map(|c| c.oid.as_str()),
            _ => None,
        }
    }

    /// Records the request for the next page.
    pub fn request_page(&mut self, id: OperationId) {
        if let Self::Shown(listing) = self {
            listing.page = Some(id);
        }
    }

    /// Applies an answer. A first page replaces the list, keeping the selection;
    /// a next page adds the commits the list does not hold yet. Anything else is dropped.
    pub fn received(&mut self, id: OperationId, history: History) {
        let Self::Shown(listing) = self else {
            return;
        };
        if listing.top == Some(id) {
            listing.top = None;
            listing.loaded = true;
            listing.graph = GraphLayout::from_commits(&history.commits);
            listing.history = history;
        } else if listing.page == Some(id) {
            listing.page = None;
            let held: std::collections::BTreeSet<String> = listing
                .history
                .commits
                .iter()
                .map(|c| c.oid.clone())
                .collect();
            listing.history.more = history.more;
            let added: Vec<CommitSummary> = history
                .commits
                .into_iter()
                .filter(|commit| !held.contains(&commit.oid))
                .collect();
            listing.graph.extend(&added);
            listing.history.commits.extend(added);
        }
    }

    /// A request ended without an answer. A refresh that fails keeps the list
    /// it had; the first page failing shows the failure.
    pub fn failed(&mut self, id: OperationId) {
        let Self::Shown(listing) = self else {
            return;
        };
        if listing.top == Some(id) {
            listing.top = None;
            if !listing.loaded {
                *self = Self::Failed;
            }
        } else if listing.page == Some(id) {
            listing.page = None;
            listing.page_failed = true;
        }
    }

    /// Selects a commit by id.
    pub fn select(&mut self, oid: &str) {
        if let Self::Shown(listing) = self {
            listing.selected = Some(oid.to_owned());
        }
    }
}

/// A repository replaced by a successful open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Switched {
    /// The root git resolved for the opened folder.
    pub root: String,
    /// Whether the previous repository had the same root.
    pub same_root: bool,
    /// The root the window showed before, when it is a different one, with the path
    /// of the file selected in its Working Copy. `None` for the first
    /// repository and for a reopened root.
    pub left: Option<(String, Option<String>)>,
}

/// The two sides of the selected file, ready to show. `None` means the side
/// has no diff, or its load failed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Diffs {
    pub unstaged: Option<FileDiff>,
    pub staged: Option<FileDiff>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Slot {
    /// Waiting for the `LoadDiff` operation with this id.
    Waiting(OperationId),
    Settled(Option<FileDiff>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct DiffSlots {
    path: String,
    unstaged: Slot,
    staged: Slot,
}

impl DiffSlots {
    /// The side whose load is `id`, if one is still waiting for it.
    fn waiting_side(&self, id: OperationId) -> Option<DiffSide> {
        if self.unstaged == Slot::Waiting(id) {
            Some(DiffSide::Unstaged)
        } else if self.staged == Slot::Waiting(id) {
            Some(DiffSide::Staged)
        } else {
            None
        }
    }

    fn ready(&self) -> Option<Diffs> {
        match (&self.unstaged, &self.staged) {
            (Slot::Settled(unstaged), Slot::Settled(staged)) => Some(Diffs {
                unstaged: unstaged.clone(),
                staged: staged.clone(),
            }),
            _ => None,
        }
    }
}

impl Model {
    /// The Branch tab's read `id` was sent.
    pub fn request_branch_view(&mut self, id: OperationId) {
        self.compare.request_branch(id);
    }

    /// The Compare tab's read `id` was sent.
    pub fn request_compare_view(&mut self, id: OperationId) {
        self.compare.request_compare(id);
    }

    /// The `ListTags` `id` was sent, for the pickers' suggestions.
    pub fn request_tags(&mut self, id: OperationId) {
        self.compare.request_tags(id);
    }

    /// The detail panel of `page`.
    #[must_use]
    pub fn commit_pane(&self, page: CommitPage) -> &CommitPane {
        match page {
            CommitPage::History => &self.commit,
            CommitPage::Stashes => &self.stash_commit,
            CommitPage::Reflog => &self.reflog_commit,
        }
    }

    /// The stacked diff of `page`.
    #[must_use]
    pub fn commit_stack(&self, page: CommitPage) -> &OpenStack {
        match page {
            CommitPage::History => &self.commit_stack,
            CommitPage::Stashes => &self.stash_stack,
            CommitPage::Reflog => &self.reflog_stack,
        }
    }

    pub fn commit_stack_mut(&mut self, page: CommitPage) -> &mut OpenStack {
        match page {
            CommitPage::History => &mut self.commit_stack,
            CommitPage::Stashes => &mut self.stash_stack,
            CommitPage::Reflog => &mut self.reflog_stack,
        }
    }

    /// Folds one engine event into the state. Returns both diffs once the
    /// selected file's two loads have both finished (succeeded or failed).
    #[must_use]
    #[allow(clippy::too_many_lines)] // one arm per event; the create's arm adds one more
    pub fn apply(&mut self, event: Event) -> Option<Diffs> {
        if self.floor.is_some_and(|floor| event_id(&event) < floor) {
            return None;
        }
        if let Event::OperationChanged { id, state, .. } = &event
            && state.is_terminal()
        {
            self.end_refresh(*id);
        }
        // A review write the engine refused says why on the status bar.
        if let Event::OperationChanged {
            id, state, detail, ..
        } = &event
            && state.is_terminal()
            && self.review.is_write(*id)
        {
            self.review.ended(*id);
            if *state == OperationState::Failed {
                self.error = Some(
                    detail
                        .clone()
                        .unwrap_or_else(|| "The review comment was not written.".to_owned()),
                );
            }
        }
        match event {
            Event::StatusLoaded { id, status } => {
                // A successful checkout ends with its status; the repaint is the same as any other.
                let _ = self.branches.finish_checkout(id);
                let old_row = self.selected_row();
                if self.pending_open == Some(id) {
                    self.pending_open = None;
                    self.floor = Some(id);
                    // Captured before the reset clears the selection.
                    let old_root = self.status.as_ref().map(|old| old.root.clone());
                    let same_root = old_root.as_deref() == Some(status.root.as_str());
                    let left = old_root
                        .filter(|_| !same_root)
                        .map(|root| (root, self.selected.clone()));
                    self.switched = Some(Switched {
                        root: status.root.clone(),
                        same_root,
                        left,
                    });
                    self.reset_for_repo();
                }
                self.status = Some(status);
                // A workspace's members follow in `MemberStatusesLoaded`; until then the
                // last ones stay, so a selected member file stays selected.
                self.merge_members();
                // Every submodule is read again for the new status.
                self.submodules.status_changed(
                    self.status.as_ref().map_or(&[][..], |status| status.entries.as_slice()),
                );
                // Every answer about the old status may be stale now.
                self.move_file.hover.status_changed();
                self.reconcile_selection(old_row);
                self.error = None;
                self.loading = false;
                None
            }
            // The last member leaves no `.gitmodules`, so no member list follows: the removed
            // member goes from the window's list here.
            Event::WorkspaceMemberRemoved {
                workspace, member, ..
            } => {
                let here = self.status.as_ref().is_some_and(|status| {
                    status.root.trim_end_matches('/') == workspace.trim_end_matches('/')
                });
                if here {
                    let old_row = self.selected_row();
                    self.member_statuses.retain(|status| status.member != member);
                    self.merge_members();
                    self.reconcile_selection(old_row);
                }
                None
            }
            Event::MemberStatusesLoaded { members, .. } => {
                self.member_switch.keep_members(&members);
                self.member_statuses = members;
                let old_row = self.selected_row();
                self.merge_members();
                self.reconcile_selection(old_row);
                None
            }
            // A worktree create's outcome belongs to its dialog, not to the status bar.
            Event::OperationChanged {
                id, state, detail, ..
            } if self.creating.owns(id) => {
                self.creating.settle(state, detail);
                None
            }
            // A remove's inspection and outcome belong to its dialog, not to the status bar.
            Event::WorktreeInspected { id, inspection } if self.removal.owns(id) => {
                self.removal.inspected(inspection);
                None
            }
            Event::OperationChanged {
                id, state, detail, ..
            } if self.removal.owns(id) => {
                self.removal.settle(state, detail);
                None
            }
            // The dialogs' own operations belong to them, not to the status bar: a failed plan is
            // shown in the New Workspace dialog, and so are a failed create or removal.
            Event::OperationChanged { id, state, .. }
                if state == OperationState::Failed && self.workspace_branches.owns(id) =>
            {
                let _ = self.workspace_branches.failed(id);
                None
            }
            Event::OperationChanged {
                id, state, detail, ..
            } if state.is_terminal() && self.workspace_plan.owns(id) => {
                let _ = self.workspace_plan.settled(id, state, detail);
                None
            }
            Event::OperationChanged {
                id, state, detail, ..
            } if self.workspace_making.owns(id) => {
                self.workspace_making.settle(state, detail);
                None
            }
            Event::OperationChanged {
                id, state, detail, ..
            } if self.workspace_removal.owns(id) => {
                self.workspace_removal.settle(state, detail);
                None
            }
            Event::OperationChanged {
                id, state, detail, ..
            } if self.workspace_clone.owns(id) => {
                self.workspace_clone.settle(id, state, detail);
                None
            }
            // A branch create or delete belongs to its dialog, not to the status bar.
            Event::OperationChanged {
                id, state, detail, ..
            } if self.branch_create.owns(id) => {
                self.branch_create.settle(state, detail);
                None
            }
            Event::OperationChanged {
                id, state, detail, ..
            } if self.branch_delete.owns(id) => {
                self.branch_delete.settle(state, detail);
                None
            }
            // A move's preview answers the hover check of its row.
            Event::MovePreviewed { id, preview } => {
                let _ = self.move_file.answered(id, preview);
                None
            }
            // A finished move is the status bar's notice, with its Switch to Worktree offer.
            Event::ChangesMoved { id, moved } => {
                if let Some(notice) = self.move_file.moved(id, &moved) {
                    self.set_notice(notice.text);
                    self.notice_icon = Some(Icon::CheckCircle);
                    self.notice_open = notice.open_worktree;
                }
                None
            }
            // A preview that ended without an answer belongs to its row, not to the status bar.
            Event::OperationChanged { id, state, .. } if self.move_file.hover.awaits(id) => {
                self.move_file.hover.ended(id, state);
                None
            }
            // A move that failed stays in its popover, or else says why in the status bar.
            Event::OperationChanged {
                id, state, detail, ..
            } if self.move_file.owns(id) => {
                if let Some(message) = self.move_file.settle(id, state, detail) {
                    self.error = Some(message);
                }
                None
            }
            // A file discard's outcome belongs to its dialog, not to the status bar.
            Event::OperationChanged {
                id, state, detail, ..
            } if self.discarding.owns(id) => {
                self.discarding.settle(state, detail);
                None
            }
            // A stash create's outcome belongs to its dialog, not to the status bar (B2).
            Event::OperationChanged {
                id, state, detail, ..
            } if self.stash_create.owns(id) => {
                self.stash_create.settle(state, detail);
                None
            }
            // An apply's or a pop's outcome belongs to its message, not to the status bar (B2).
            Event::OperationChanged {
                id, state, detail, ..
            } if self.stash_apply.owns(id) => {
                self.stash_apply.settle(state, detail);
                None
            }
            // A member's switch belongs to its row on the Members page.
            Event::OperationChanged {
                id, state, detail, ..
            } if self.member_switch.owns(id) => {
                self.member_switch.settle(state, detail);
                None
            }
            // A drop's outcome belongs to its dialog (B2).
            Event::OperationChanged {
                id, state, detail, ..
            } if self.stash_drop.owns(id) => {
                self.stash_drop.settle(state, detail);
                None
            }
            // A detached checkout's outcome belongs to its message, not to the status bar (B3).
            Event::OperationChanged {
                id, state, detail, ..
            } if self.reflog_checkout.owns(id) => {
                self.reflog_checkout.settle(state, detail);
                None
            }
            // A failed list read belongs to the Stashes page, which shows it there.
            Event::OperationChanged {
                id, state, detail, ..
            } if self.stashes.owns(id) => {
                self.stashes.ended(id, state, detail);
                None
            }
            // A failed read of the Reflog page is shown on the page (B3).
            Event::OperationChanged {
                id, state, detail, ..
            } if self.reflog.owns(id) => {
                self.reflog.ended(id, state, detail);
                None
            }
            Event::PrunableListed { id, candidates } if self.pruning.owns(id) => {
                self.pruning.listed(candidates);
                None
            }
            Event::MergedBranchesListed { id, base, branches } if self.merging.owns(id) => {
                self.merging.listed(base, branches);
                None
            }
            Event::MergedBranchesDeleted {
                id,
                deleted,
                failures,
            } if self.merging.owns(id) => {
                self.merging.reported(deleted.len(), failures);
                None
            }
            Event::OperationChanged {
                id, state, detail, ..
            } if self.merging.owns(id) => {
                self.merging.settle(state, detail);
                None
            }
            Event::OperationChanged {
                id, state, detail, ..
            } if self.pruning.owns(id) => {
                self.pruning.settle(state, detail);
                None
            }
            // A remote operation's answer is the status bar's notice, or its error.
            Event::OperationChanged {
                id, state, detail, ..
            } if self.remote.owns(id) => {
                match self.remote.settle(id, state, detail) {
                    Some(Outcome::Done(message)) => {
                        self.set_notice(message);
                    }
                    Some(Outcome::Failed(message)) => self.error = Some(message),
                    None => {}
                }
                None
            }
            Event::OperationChanged {
                id,
                state: OperationState::Failed,
                detail,
                ..
            } => {
                // A failed Compare, Branch or tags read, or the stack of a range's files, says
                // why on its own tab or not at all, so the status bar keeps it out.
                // Checked before the reads below forget which id they await.
                let inline = self.compare.failure_stays_inline(id) || self.compare_stack.awaits(id);
                let text = detail
                    .clone()
                    .unwrap_or_else(|| "git could not read the commit".to_owned());
                self.commit.failed(id, text.clone());
                self.reflog_commit.failed(id, text.clone());
                self.stash_commit.failed(id, text);
                let diff = detail
                    .clone()
                    .unwrap_or_else(|| "git could not read the commit's diff".to_owned());
                self.commit_stack.failed(id, diff.clone());
                self.compare_stack.failed(id, diff.clone());
                let revisions = detail
                    .clone()
                    .unwrap_or_else(|| "git could not read the revisions".to_owned());
                // A failed range read leaves no list to pick a file from, so the diff of the
                // previous result goes too. A superseded read is not awaited and changes nothing.
                if self.compare.awaits_range(id) {
                    self.compare.forget_stack();
                    self.compare_stack.close();
                }
                self.compare.failed(id, revisions);
                self.reflog_stack.failed(id, diff.clone());
                self.stash_stack.failed(id, diff);
                // A refused checkout keeps the branch; git's reason, first line only, is the notice.
                if self.branches.finish_checkout(id) {
                    self.error = Some(checkout_message(detail.as_deref()));
                    return None;
                }
                let _ = self.branches.list_failed(id);
                if self.pending_open == Some(id) {
                    self.pending_open = None;
                }
                let message = detail.unwrap_or_else(|| "the operation failed".to_owned());
                if !inline {
                    self.error = Some(message);
                }
                self.loading = false;
                self.settle(id, None, None)
            }
            Event::DiffLoaded { id, side, diff } => self.settle(id, Some(side), Some(diff)),
            Event::Committed { oid, .. } => {
                let short: String = oid.chars().take(7).collect();
                self.set_notice(format!("Committed {short}"));
                self.notice_icon = Some(Icon::CheckCircle);
                None
            }
            Event::BranchesLoaded { id, branches, .. } => {
                let _ = self.branches.listed(id, branches);
                None
            }
            Event::WorktreesLoaded { worktrees, .. } => {
                self.worktrees = worktrees;
                None
            }
            Event::WorkspacesListed {
                id,
                workspaces,
                root,
            } => {
                let _ = self.workspaces.listed(id, workspaces, root);
                None
            }
            // A branch listing belongs to the dialog that asked for it.
            Event::RepoBranchesLoaded {
                id,
                repo,
                branches,
                worktrees,
            } => {
                if self.workspace_branches.listed(id, &repo, branches) {
                    self.workspace_branches.set_worktrees(&repo, worktrees);
                }
                None
            }
            // The plan is kept for the dialog, which drops it when the form has moved on.
            Event::WorkspacePlanned {
                id,
                path,
                members,
                problems,
            } => {
                let _ = self
                    .workspace_plan
                    .answered(id, Answer { path, members, problems });
                None
            }
            // Adding members ends the same dialog as a create does.
            Event::WorkspaceCreated { id, path } | Event::WorkspaceMembersAdded { id, path, .. } => {
                let _ = self.workspace_making.created(id, path);
                None
            }
            Event::MembersListed { id, members } => {
                self.members.listed_by(id, members);
                None
            }
            Event::ClonePlanned {
                id,
                url,
                path,
                problem,
            } => {
                let _ = self
                    .workspace_clone
                    .suggested(id, CloneSuggestion { url, path, problem });
                None
            }
            Event::RepositoryCloned { id, path, .. } => {
                let _ = self.workspace_clone.cloned(id, path);
                None
            }
            // The inspection is kept for the dialog that asked it.
            Event::WorkspaceRemovalInspected { id, path, blockers } => {
                if self.workspace_removal.owns(id) {
                    self.workspace_removal.inspected(&path, blockers);
                }
                None
            }
            // The same dialog removes one member.
            Event::MemberRemovalInspected {
                id,
                workspace,
                member,
                blockers,
            } => {
                if self.workspace_removal.owns(id) {
                    self.workspace_removal
                        .inspected(&member_key(&workspace, &member), blockers);
                }
                None
            }
            Event::HistoryLoaded { id, history } => {
                self.history.received(id, history);
                None
            }
            Event::CommitDetailLoaded { id, detail } => {
                if self.stash_commit.awaits(id) {
                    self.stash_commit.received(id, detail);
                } else if self.reflog_commit.awaits(id) {
                    self.reflog_commit.received(id, detail);
                } else {
                    self.commit.received(id, detail);
                }
                None
            }
            Event::RevisionRangeLoaded { id, range } => {
                // A range with no files has no diff to show: the stacked diff goes with it.
                let empty = range.files.is_empty();
                if self.compare.range_received(id, range) && empty {
                    self.compare.forget_stack();
                    self.compare_stack.close();
                }
                None
            }
            Event::RevisionStackLoaded { id, diffs } => {
                self.compare_stack.received(id, diffs);
                None
            }
            Event::TagsListed { id, tags } => {
                self.compare.tags_listed(id, tags);
                None
            }
            Event::CommitStackLoaded { id, diffs } => {
                if self.stash_stack.awaits(id) {
                    self.stash_stack.received(id, diffs);
                } else if self.reflog_stack.awaits(id) {
                    self.reflog_stack.received(id, diffs);
                } else {
                    self.commit_stack.received(id, diffs);
                }
                None
            }
            Event::StashesListed { id, stashes } => {
                self.list_stashes(id, stashes);
                None
            }
            // The conflict resolver's view is not built yet (slice C3).
            Event::ReflogLoaded {
                id,
                skip,
                entries,
                has_more,
            } => {
                self.list_reflog(id, skip, entries, has_more);
                None
            }
            // A submodule's state is kept for its row and its commit pane.
            Event::SubmoduleLoaded { id, submodule } => {
                self.submodules.loaded(id, submodule);
                None
            }
            Event::FilesFound { id, search } => {
                self.quick_open.received(id, search);
                None
            }
            Event::DirectoryListed { id, listing } => {
                let wanted = self.code.listed(id, listing);
                self.wanted_listings.extend(wanted);
                None
            }
            Event::FileRead { id, file } => {
                self.code.file_received(id, file);
                None
            }
            Event::FileHighlighted { id, spans } => {
                self.code.file_highlighted(id, spans);
                None
            }
            Event::TextFound { id, result } => {
                self.text_search.received(id, result);
                None
            }
            Event::FilesIndexed { .. } => {
                self.files_indexed = true;
                None
            }
            // An operation that ends without a status (failed, cancelled) ends its checkout too.
            Event::OperationChanged {
                id,
                state,
                detail,
                ..
            } => {
                if matches!(
                    state,
                    OperationState::Done | OperationState::Cancelled
                ) {
                    let _ = self.branches.finish_checkout(id);
                }
                if matches!(
                    state,
                    OperationState::Failed | OperationState::Cancelled
                ) {
                    self.history.failed(id);
                    self.quick_open.failed(id);
                    self.code.listing_failed(id);
                }
                if state == OperationState::Failed {
                    self.text_search.failed(
                        id,
                        detail.as_deref().unwrap_or("the search could not be run"),
                    );
                    self.code
                        .file_failed(id, detail.as_deref().unwrap_or("the file could not be read"));
                }
                if state == OperationState::Cancelled {
                    self.commit.cancelled(id);
                    self.stash_commit.cancelled(id);
                    self.reflog_commit.cancelled(id);
                    self.code.file_cancelled(id);
                    self.text_search.cancelled(id);
                }
                None
            }
            // The failure reason arrives on the operation's own event; a cancel has no text.
            // An inspection nobody asked for is dropped; pruning's preview is shown by its
            // dialog (W6), not here yet.
            // The app does not start Update Workspace yet.
            | Event::WorkspaceUpdated { .. }
            | Event::WorktreeInspected { .. }
            | Event::PrunableListed { .. }
            | Event::MergedBranchesListed { .. }
            | Event::MergedBranchesDeleted { .. }
            // The removal's outcome is the settled operation's, which the dialog takes.
            | Event::WorkspaceRemoved { .. }
            // The member dialogs read these from the view as they come.
        // A branch intent is read by the window from S5 on; the model keeps none yet.
        | Event::BranchDescriptionRead { .. }
        // Images are drawn by the terminal companion; the window does not ask.
        | Event::ImageRead { .. }
        // Line counts and whole-file blame are read by the terminal companion; the window does
        // not ask.
        | Event::ChangeStatsLoaded { .. }
        | Event::BlameLoaded { .. }
        // The new thread's id says nothing the listing after it does not.
        | Event::ReviewCommentAdded { .. } => None,
            Event::ReviewCommentsListed {
                id,
                threads,
                messages,
            } => {
                self.review.listed(id, threads, messages);
                None
            }
            // The read opens the resolver; the staged note is the resolver's own.
            Event::ConflictRead { id, read } => {
                // A read after a forget keeps the note that says so.
                let after_forget = self
                    .conflict
                    .as_ref()
                    .is_some_and(|conflict| conflict.needs_reread() && conflict.path() == read.path);
                self.conflict = Some(
                    if after_forget {
                        ResolverState::reread_after_forget(&read)
                    } else {
                        ResolverState::new(&read)
                    },
                );
                self.conflict_opened = Some(id);
                None
            }
            Event::ConflictResolved { .. } => {
                if let Some(conflict) = self.conflict.as_mut() {
                    conflict.on_event(&event);
                }
                None
            }
            Event::RecordedResolutionForgotten { .. } => {
                self.recorded_forgotten(&event);
                None
            }
        }
    }

    /// Folds a forgotten recorded resolution into the resolver. When it is the
    /// resolver's file, the file is asked for again (see `take_conflict_reread`).
    fn recorded_forgotten(&mut self, event: &Event) {
        if let Some(conflict) = self.conflict.as_mut()
            && conflict.on_event(event)
        {
            self.conflict_reread = Some(conflict.path().to_owned());
        }
    }

    /// Applies a stash listing. When the selected stash is gone, its detail and
    /// diff go with it, so the panel never shows a stash the list does not have.
    fn list_stashes(&mut self, id: OperationId, stashes: Vec<gm_schema::StashEntry>) {
        let had_selection = self.stashes.selected().is_some();
        if self.stashes.listed(id, stashes) && had_selection && self.stashes.selected().is_none() {
            self.stash_commit = CommitPane::Empty;
            self.stash_stack.close();
        }
    }

    /// Applies a reflog page. When the selected entry is gone after the first
    /// page, its detail and diff go with it, as a stash's do (B3).
    fn list_reflog(
        &mut self,
        id: OperationId,
        skip: u32,
        entries: Vec<gm_schema::ReflogEntry>,
        has_more: bool,
    ) {
        let had_selection = self.reflog.has_selection();
        if self.reflog.listed(id, skip, entries, has_more)
            && had_selection
            && !self.reflog.has_selection()
        {
            self.reflog_commit = CommitPane::Empty;
            self.reflog_stack.close();
        }
    }

    /// Waits for the `OpenRepo` `id`. Until it succeeds or fails, the current
    /// repository stays on screen.
    pub fn request_open(&mut self, id: OperationId) {
        self.pending_open = Some(id);
        self.loading = true;
    }

    /// Whether an open is in flight. Nothing may change the repository meanwhile.
    #[must_use]
    pub fn is_opening(&self) -> bool {
        self.pending_open.is_some()
    }

    /// The repository a successful open replaced, once. It is taken, so the
    /// caller acts on it only once.
    pub fn take_switched(&mut self) -> Option<Switched> {
        self.switched.take()
    }

    /// The read that opened the resolver since the view last asked, if one did. The
    /// view then shows the Conflicts page; it is taken, so it acts once.
    pub fn take_conflict_opened(&mut self) -> Option<OperationId> {
        self.conflict_opened.take()
    }

    /// The file whose recorded resolution was forgotten and must be read again, since
    /// the last ask. The view sends `ReadConflict` for it, once.
    pub fn take_conflict_reread(&mut self) -> Option<String> {
        self.conflict_reread.take()
    }

    /// Clears what belonged to the repository being left. The status stays
    /// until the new one replaces it.
    fn reset_for_repo(&mut self) {
        self.member_statuses.clear();
        self.merged.clear();
        self.conflict = None;
        self.conflict_opened = None;
        self.conflict_reread = None;
        self.selected = None;
        self.diffs = None;
        self.notice = None;
        self.notice_icon = None;
        self.notice_open = None;
        self.move_file = MoveFile::default();
        self.review.reset();
        self.history = HistoryList::default();
        self.commit = CommitPane::Empty;
        self.history_scope.reset();
        self.stashes = StashList::default();
        self.stash_commit = CommitPane::Empty;
        self.stash_stack = OpenStack::default();
        self.compare.reset_for_new_repo();
        self.compare_stack = OpenStack::default();
        self.reflog = ReflogList::default();
        self.reflog_commit = CommitPane::Empty;
        self.reflog_stack = OpenStack::default();
        self.submodules = Submodules::default();
        self.quick_open = QuickOpen::default();
        self.code.reset();
        self.text_search = TextSearch::default();
        self.wanted_listings.clear();
        self.files_indexed = false;
    }

    /// The folders the Code page needs listed, once: the window asks for each.
    pub fn take_wanted_listings(&mut self) -> Vec<String> {
        std::mem::take(&mut self.wanted_listings)
    }

    /// Whether the file list was read again since the last call: whoever shows
    /// a search or a folder asks the engine again.
    pub fn take_files_indexed(&mut self) -> bool {
        std::mem::take(&mut self.files_indexed)
    }

    /// Resolves the diff side waiting for `id`. A `DiffLoaded` must name the
    /// side it waits on; a failure names none.
    fn settle(
        &mut self,
        id: OperationId,
        side: Option<DiffSide>,
        diff: Option<FileDiff>,
    ) -> Option<Diffs> {
        let slots = self.diffs.as_mut()?;
        let waiting = slots.waiting_side(id)?;
        if side.is_some_and(|given| given != waiting) {
            return None;
        }
        let slot = match waiting {
            DiffSide::Unstaged => &mut slots.unstaged,
            DiffSide::Staged => &mut slots.staged,
        };
        *slot = Slot::Settled(diff);
        slots.ready()
    }

    /// Records that the diffs of `path` are being loaded by these operations.
    /// Replaces any earlier request; its replies are dropped from now on.
    pub fn expect_diffs(&mut self, path: String, unstaged: OperationId, staged: OperationId) {
        self.diffs = Some(DiffSlots {
            path,
            unstaged: Slot::Waiting(unstaged),
            staged: Slot::Waiting(staged),
        });
    }

    pub fn forget_diffs(&mut self) {
        self.diffs = None;
    }

    /// Whether the diffs shown or being loaded are those of `path`.
    #[must_use]
    pub fn diffs_are_for(&self, path: &str) -> bool {
        self.diffs.as_ref().is_some_and(|slots| slots.path == path)
    }

    /// Starts tracking the refresh `id`. False when it has already ended: the
    /// watcher's notice can arrive after the event that ends the refresh.
    pub fn begin_refresh(&mut self, id: OperationId) -> bool {
        if self.settled.is_some_and(|done| id <= done) {
            return false;
        }
        self.refresh = Some(id);
        self.refresh_slow = false;
        true
    }

    /// Marks the refresh `id` as slow, once the indicator delay has passed.
    /// True when it is still running, so the indicator should show.
    pub fn refresh_is_slow(&mut self, id: OperationId) -> bool {
        if self.refresh != Some(id) {
            return false;
        }
        self.refresh_slow = true;
        true
    }

    /// Whether "Updating…" shows: a refresh has run past the indicator delay.
    /// Quick refreshes never show it, so they do not flash.
    pub fn updating(&self) -> bool {
        self.refresh_slow
    }

    fn end_refresh(&mut self, id: OperationId) {
        self.settled = Some(self.settled.map_or(id, |done| done.max(id)));
        if self.refresh == Some(id) {
            self.refresh = None;
            self.refresh_slow = false;
        }
    }

    /// Shows `text` on the notice line. Returns a generation for `expire_notice`.
    pub fn set_notice(&mut self, text: String) -> u64 {
        self.notice = Some(text);
        self.notice_icon = None;
        self.notice_open = None;
        self.notice_generation += 1;
        self.notice_generation
    }

    /// Clears the notice if it is still the one `generation` named.
    pub fn expire_notice(&mut self, generation: u64) {
        if self.notice_generation == generation {
            self.notice = None;
            self.notice_icon = None;
            self.notice_open = None;
        }
    }

    pub fn notice_generation(&self) -> u64 {
        self.notice_generation
    }

    /// Selects the file on `row`. Returns whether the selected file changed.
    pub fn select_row(&mut self, row: usize) -> bool {
        match self.entries().get(row).map(|entry| entry.path.clone()) {
            Some(path) => self.choose(path),
            None => false,
        }
    }

    /// Selects the file at `path`, when the status lists it. Returns whether it did.
    pub fn select_path(&mut self, path: &str) -> bool {
        if self.entries().iter().any(|entry| entry.path == path) {
            self.choose(path.to_owned());
            true
        } else {
            false
        }
    }

    /// Moves the selection to the next (or previous) file. Returns whether the
    /// selected file changed.
    pub fn select_file_step(&mut self, down: bool) -> bool {
        let count = self.entry_count();
        let target = match (self.selected_row(), down) {
            (Some(row), true) => row.checked_add(1).filter(|&next| next < count),
            (Some(row), false) => row.checked_sub(1),
            (None, true) => (count > 0).then_some(0),
            (None, false) => count.checked_sub(1),
        };
        target.is_some_and(|row| self.select_row(row))
    }

    #[must_use]
    /// The members of the workspace the window shows, with their statuses; empty outside one.
    pub fn member_statuses(&self) -> &[gm_schema::MemberStatus] {
        &self.member_statuses
    }

    pub fn status(&self) -> Option<&RepoStatus> {
        self.status.as_ref()
    }

    /// The status entries, or none before the first status arrives.
    #[must_use]
    pub fn entries(&self) -> &[StatusEntry] {
        if !self.member_statuses.is_empty() {
            return &self.merged;
        }
        self.status
            .as_ref()
            .map_or(&[], |status| status.entries.as_slice())
    }

    /// Rebuilds the list of a workspace with its members' changed files.
    fn merge_members(&mut self) {
        self.merged = match &self.status {
            Some(status) if !self.member_statuses.is_empty() => {
                crate::member_changes::merge(&status.entries, &self.member_statuses)
            }
            _ => Vec::new(),
        };
    }

    /// The member the commit composer commits in: the one whose folder holds the selected
    /// file. `None` commits in the open repository.
    #[must_use]
    pub fn commit_member(&self) -> Option<&str> {
        crate::member_changes::member_of(self.selected_path()?, &self.member_statuses)
    }

    /// How many staged files the commit would take, in the repository it commits in.
    #[must_use]
    pub fn commit_staged_count(&self) -> usize {
        crate::member_changes::staged_in(
            self.entries(),
            &self.member_statuses,
            self.commit_member(),
        )
    }

    #[must_use]
    pub fn selected_path(&self) -> Option<&str> {
        self.selected.as_deref()
    }

    /// The status entry of the selected file, when the file is listed.
    #[must_use]
    pub fn selected_entry(&self) -> Option<&StatusEntry> {
        let path = self.selected.as_deref()?;
        self.entries().iter().find(|entry| entry.path == path)
    }

    /// The selected row, when it is a submodule.
    #[must_use]
    pub fn selected_submodule(&self) -> Option<&StatusEntry> {
        let path = self.selected_path()?;
        self.entries()
            .iter()
            .find(|entry| entry.path == path && entry.submodule.is_some())
    }

    /// The path whose diff the selection shows. A submodule has none: its row
    /// shows its commits instead, so no diff is read for it.
    #[must_use]
    pub fn diff_path(&self) -> Option<&str> {
        match self.selected_submodule() {
            Some(_) => None,
            None => self.selected_path(),
        }
    }

    /// The row of the selected file in the list.
    #[must_use]
    pub fn selected_row(&self) -> Option<usize> {
        let path = self.selected.as_deref()?;
        self.entries().iter().position(|entry| entry.path == path)
    }

    /// The count of changed paths.
    #[must_use]
    pub fn entry_count(&self) -> usize {
        self.entries().len()
    }

    /// Selects `path`. Returns whether the selected file changed.
    fn choose(&mut self, path: String) -> bool {
        let changed = self.selected.as_deref() != Some(path.as_str());
        self.selected = Some(path);
        changed
    }

    /// Keeps the selection by path while the file is listed. When it is gone,
    /// the file now at its old row is selected, or the last one.
    fn reconcile_selection(&mut self, old_row: Option<usize>) {
        if self.selected.is_none() || self.selected_row().is_some() {
            return;
        }
        let count = self.entry_count();
        let next = old_row.filter(|_| count > 0).map(|row| row.min(count - 1));
        self.selected = next.map(|row| self.entries()[row].path.clone());
    }
}

/// The notice for a refused checkout: git's first non-empty line.
fn checkout_message(detail: Option<&str>) -> String {
    detail
        .and_then(|text| text.lines().map(str::trim).find(|line| !line.is_empty()))
        .unwrap_or("the checkout failed")
        .to_owned()
}

/// The operation an event answers.
#[allow(clippy::too_many_lines)] // one arm per event
fn event_id(event: &Event) -> OperationId {
    match event {
        Event::StatusLoaded { id, .. }
        | Event::MemberStatusesLoaded { id, .. }
        | Event::OperationChanged { id, .. }
        | Event::DiffLoaded { id, .. }
        | Event::ChangeStatsLoaded { id, .. }
        | Event::BlameLoaded { id, .. }
        | Event::Committed { id, .. }
        | Event::BranchesLoaded { id, .. }
        | Event::HistoryLoaded { id, .. }
        | Event::CommitDetailLoaded { id, .. }
        | Event::CommitStackLoaded { id, .. }
        | Event::RevisionRangeLoaded { id, .. }
        | Event::RevisionStackLoaded { id, .. }
        | Event::TagsListed { id, .. }
        | Event::FilesFound { id, .. }
        | Event::DirectoryListed { id, .. }
        | Event::FileRead { id, .. }
        | Event::FileHighlighted { id, .. }
        | Event::TextFound { id, .. }
        | Event::FilesIndexed { id, .. }
        | Event::WorktreesLoaded { id, .. }
        | Event::WorktreeInspected { id, .. }
        | Event::MovePreviewed { id, .. }
        | Event::ChangesMoved { id, .. }
        | Event::PrunableListed { id, .. }
        | Event::MergedBranchesListed { id, .. }
        | Event::MergedBranchesDeleted { id, .. }
        | Event::StashesListed { id, .. }
        | Event::ReflogLoaded { id, .. }
        | Event::SubmoduleLoaded { id, .. }
        | Event::MembersListed { id, .. }
        | Event::RepoBranchesLoaded { id, .. }
        | Event::WorkspacesListed { id, .. }
        | Event::WorkspacePlanned { id, .. }
        | Event::WorkspaceCreated { id, .. }
        | Event::WorkspaceRemovalInspected { id, .. }
        | Event::WorkspaceRemoved { id, .. }
        | Event::WorkspaceMembersAdded { id, .. }
        | Event::ClonePlanned { id, .. }
        | Event::RepositoryCloned { id, .. }
        | Event::WorkspaceUpdated { id, .. }
        | Event::MemberRemovalInspected { id, .. }
        | Event::WorkspaceMemberRemoved { id, .. }
        | Event::ConflictRead { id, .. }
        | Event::ConflictResolved { id, .. }
        | Event::RecordedResolutionForgotten { id, .. }
        | Event::BranchDescriptionRead { id, .. }
        | Event::ReviewCommentsListed { id, .. }
        | Event::ReviewCommentAdded { id, .. }
        | Event::ImageRead { id, .. } => *id,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gm_schema::{BranchInfo, Change};

    fn entry(path: &str) -> StatusEntry {
        StatusEntry {
            path: path.to_owned(),
            orig_path: None,
            staged: None,
            unstaged: Some(Change::Modified),
            untracked: false,
            conflicted: false,
            submodule: None,
        }
    }

    fn status(paths: &[&str]) -> RepoStatus {
        RepoStatus {
            root: "/r".to_owned(),
            branch: BranchInfo::default(),
            entries: paths.iter().map(|p| entry(p)).collect(),
        }
    }

    fn loaded(paths: &[&str]) -> Event {
        Event::StatusLoaded {
            id: OperationId(1),
            status: status(paths),
        }
    }

    #[test]
    fn member_files_join_the_list_and_the_commit_follows_the_selected_file() {
        let mut model = Model::default();
        let _ = model.apply(loaded(&["billing", "notes.md"]));
        let mut staged = entry("a.rs");
        staged.staged = Some(gm_schema::Change::Modified);
        let _ = model.apply(Event::MemberStatusesLoaded {
            id: OperationId(1),
            members: vec![gm_schema::MemberStatus {
                member: "billing".into(),
                repo: "/src/billing".into(),
                branch: Some("feat".into()),
                mirror: None,
                recorded: None,
                new_commits: 0,
                missing: false,
                status: Some(status(&[])).map(|mut status| {
                    status.entries = vec![staged];
                    status
                }),
                error: None,
            }],
        });
        let paths: Vec<_> = model.entries().iter().map(|e| e.path.as_str()).collect();
        assert_eq!(paths, ["billing", "billing/a.rs", "notes.md"]);
        assert!(model.select_path("billing/a.rs"));
        assert_eq!(model.commit_member(), Some("billing"));
        assert_eq!(model.commit_staged_count(), 1);
        // A new status of the workspace keeps the members' files until they are read again.
        let _ = model.apply(loaded(&["billing", "notes.md"]));
        assert_eq!(model.selected_path(), Some("billing/a.rs"));
        assert!(model.select_path("notes.md"));
        assert_eq!(model.commit_member(), None);
        assert_eq!(model.commit_staged_count(), 0);
    }

    #[test]
    fn a_removed_member_leaves_the_list_even_without_a_member_list_after() {
        let mut model = Model::default();
        let _ = model.apply(loaded(&["billing"]));
        let _ = model.apply(Event::MemberStatusesLoaded {
            id: OperationId(1),
            members: vec![gm_schema::MemberStatus {
                member: "billing".into(),
                repo: "/src/billing".into(),
                branch: Some("feat".into()),
                mirror: None,
                recorded: None,
                new_commits: 0,
                missing: false,
                status: Some(status(&["a.rs"])),
                error: None,
            }],
        });
        assert_eq!(model.member_statuses().len(), 1);
        let _ = model.apply(Event::WorkspaceMemberRemoved {
            id: OperationId(2),
            workspace: "/r".into(),
            member: "billing".into(),
        });
        assert!(model.member_statuses().is_empty());
        assert!(
            model
                .entries()
                .iter()
                .all(|e| !e.path.starts_with("billing/"))
        );
    }

    fn file_diff(path: &str) -> FileDiff {
        FileDiff {
            path: path.to_owned(),
            old_path: None,
            binary: false,
            hunks: Vec::new(),
        }
    }

    fn diff_loaded(id: u64, side: DiffSide, path: &str) -> Event {
        Event::DiffLoaded {
            id: OperationId(id),
            side,
            diff: file_diff(path),
        }
    }

    fn failed(id: u64, detail: Option<&str>) -> Event {
        Event::OperationChanged {
            id: OperationId(id),
            state: OperationState::Failed,
            detail: detail.map(str::to_owned),
        }
    }

    /// A model with `paths` loaded and `path` selected, plus two pending diffs.
    fn selected(paths: &[&str], path: &str) -> Model {
        let mut model = Model::default();
        let _ = model.apply(loaded(paths));
        let row = model
            .entries()
            .iter()
            .position(|entry| entry.path == path)
            .expect("path is listed");
        let _ = model.select_row(row);
        model.expect_diffs(path.to_owned(), OperationId(10), OperationId(11));
        model
    }

    #[test]
    fn a_status_replaces_the_old_one_and_ends_loading() {
        let mut model = Model {
            loading: true,
            error: Some("old".into()),
            ..Model::default()
        };
        let _ = model.apply(loaded(&["a", "b", "c"]));
        assert_eq!(model.entry_count(), 3);
        assert!(!model.loading);
        assert_eq!(model.error, None);
    }

    #[test]
    fn a_failed_operation_sets_the_error_and_ends_loading() {
        let mut model = Model {
            loading: true,
            ..Model::default()
        };
        let _ = model.apply(failed(2, Some("not supported")));
        assert_eq!(model.error.as_deref(), Some("not supported"));
        assert!(!model.loading);
    }

    #[test]
    fn a_failed_operation_without_detail_still_says_so() {
        let mut model = Model::default();
        let _ = model.apply(failed(2, None));
        assert_eq!(model.error.as_deref(), Some("the operation failed"));
    }

    #[test]
    fn selection_stays_on_the_same_path_when_rows_move() {
        let mut model = selected(&["a/x", "b", "c"], "b");
        let _ = model.apply(loaded(&["z", "b", "c", "a/x"]));
        assert_eq!(model.selected_path(), Some("b"));
        assert_eq!(model.selected_row(), Some(1));
    }

    #[test]
    fn a_vanished_selection_moves_to_the_nearest_file() {
        let mut model = selected(&["a", "b", "c"], "b");
        let _ = model.apply(loaded(&["a", "c"]));
        assert_eq!(model.selected_path(), Some("c"));
        let _ = model.apply(loaded(&["a"]));
        assert_eq!(model.selected_path(), Some("a"));
        let _ = model.apply(loaded(&[]));
        assert_eq!(model.selected_path(), None);
        assert_eq!(model.selected_row(), None);
    }

    #[test]
    fn an_empty_list_has_no_selection() {
        let mut model = Model::default();
        assert!(!model.select_file_step(true));
        assert!(!model.select_file_step(false));
        assert_eq!(model.selected_path(), None);
    }

    #[test]
    fn steps_move_through_the_files_and_stop_at_both_ends() {
        let mut model = Model::default();
        let _ = model.apply(loaded(&["dir/a", "dir/b"]));
        assert!(model.select_file_step(true));
        assert_eq!(model.selected_path(), Some("dir/a"));
        assert!(model.select_file_step(true));
        assert_eq!(model.selected_path(), Some("dir/b"));
        assert!(!model.select_file_step(true));
        assert!(model.select_file_step(false));
        assert_eq!(model.selected_path(), Some("dir/a"));
        assert!(!model.select_file_step(false));
    }

    #[test]
    fn both_diffs_are_returned_once_both_arrive() {
        let mut model = selected(&["a"], "a");
        assert_eq!(model.apply(diff_loaded(10, DiffSide::Unstaged, "a")), None);
        let ready = model.apply(diff_loaded(11, DiffSide::Staged, "a"));
        assert_eq!(
            ready,
            Some(Diffs {
                unstaged: Some(file_diff("a")),
                staged: Some(file_diff("a")),
            })
        );
        // A repeated reply for a settled side is ignored.
        assert_eq!(model.apply(diff_loaded(10, DiffSide::Unstaged, "a")), None);
    }

    #[test]
    fn a_stale_diff_is_dropped() {
        let mut model = selected(&["a", "b"], "a");
        model.expect_diffs("b".into(), OperationId(20), OperationId(21));
        assert_eq!(model.apply(diff_loaded(10, DiffSide::Unstaged, "a")), None);
        assert_eq!(model.apply(diff_loaded(11, DiffSide::Staged, "a")), None);
        assert_eq!(model.apply(diff_loaded(20, DiffSide::Unstaged, "b")), None);
        assert!(
            model
                .apply(diff_loaded(21, DiffSide::Staged, "b"))
                .is_some()
        );
    }

    #[test]
    fn a_diff_on_the_wrong_side_is_dropped() {
        let mut model = selected(&["a"], "a");
        assert_eq!(model.apply(diff_loaded(10, DiffSide::Staged, "a")), None);
        assert_eq!(model.apply(diff_loaded(10, DiffSide::Unstaged, "a")), None);
    }

    #[test]
    fn one_side_failing_while_the_other_loads_still_shows_both() {
        let mut model = selected(&["a"], "a");
        assert_eq!(model.apply(failed(10, Some("not supported"))), None);
        assert_eq!(model.error.as_deref(), Some("not supported"));
        let ready = model.apply(diff_loaded(11, DiffSide::Staged, "a"));
        assert_eq!(
            ready,
            Some(Diffs {
                unstaged: None,
                staged: Some(file_diff("a")),
            })
        );
    }

    #[test]
    fn both_sides_failing_is_ready_with_nothing() {
        let mut model = selected(&["a"], "a");
        assert_eq!(model.apply(failed(11, None)), None);
        assert_eq!(model.apply(failed(10, None)), Some(Diffs::default()));
    }

    #[test]
    fn a_failure_of_an_unrelated_operation_settles_nothing() {
        let mut model = selected(&["a"], "a");
        assert_eq!(model.apply(failed(99, Some("stage failed"))), None);
        assert_eq!(model.error.as_deref(), Some("stage failed"));
        assert!(model.diffs_are_for("a"));
    }

    #[test]
    fn a_failed_compare_read_stays_out_of_the_status_bar() {
        use crate::compare::RangeView;
        let mut model = Model::default();
        model.request_compare_view(OperationId(5));
        let _ = model.apply(failed(5, Some("fatal: unknown revision 'nope'")));
        assert_eq!(model.error, None);
        assert_eq!(
            model.compare.compare_view,
            RangeView::Failed("fatal: unknown revision 'nope'".into())
        );

        model.request_branch_view(OperationId(6));
        let _ = model.apply(failed(6, Some("fatal: bad revision")));
        assert_eq!(model.error, None);

        model.request_tags(OperationId(7));
        let _ = model.apply(failed(7, Some("fatal: no tags")));
        assert_eq!(model.error, None);
        assert_eq!(model.compare.tags_id, None);

        model
            .compare_stack
            .request(OperationId(8), 0, Vec::new(), 0);
        let _ = model.apply(failed(8, Some("fatal: bad object")));
        assert_eq!(model.error, None);
        assert!(model.compare_stack.failure().is_some());

        let _ = model.apply(failed(9, Some("stage failed")));
        assert_eq!(model.error.as_deref(), Some("stage failed"));
    }

    #[test]
    fn a_new_request_drops_the_old_ids() {
        let mut model = selected(&["a", "b"], "a");
        model.forget_diffs();
        assert_eq!(model.apply(diff_loaded(10, DiffSide::Unstaged, "a")), None);
        assert!(!model.diffs_are_for("b"));
    }

    #[test]
    fn a_commit_notice_shows_the_short_id_and_expires_by_generation() {
        let mut model = Model::default();
        let _ = model.apply(Event::Committed {
            id: OperationId(3),
            oid: "0123456789abcdef".into(),
        });
        assert_eq!(model.notice.as_deref(), Some("Committed 0123456"));
        let generation = model.notice_generation();
        let _ = model.set_notice("nothing staged".into());
        model.expire_notice(generation);
        assert_eq!(model.notice.as_deref(), Some("nothing staged"));
    }

    fn status_at(root: &str, paths: &[&str]) -> RepoStatus {
        RepoStatus {
            root: root.to_owned(),
            branch: BranchInfo::default(),
            entries: paths.iter().map(|p| entry(p)).collect(),
        }
    }

    /// A model showing repository `/r` with `a` selected and a notice up, with
    /// `a`'s diffs pending as ids 10 and 11.
    fn busy() -> Model {
        let mut model = Model::default();
        let _ = model.apply(loaded(&["a", "dir/b"]));
        let _ = model.set_notice("nothing staged".into());
        let _ = model.select_row(0);
        model.expect_diffs("a".to_owned(), OperationId(10), OperationId(11));
        model
    }

    #[test]
    fn a_successful_open_resets_what_belonged_to_the_old_repo() {
        let mut model = busy();
        model.request_open(OperationId(20));
        assert!(model.is_opening());
        let _ = model.apply(Event::StatusLoaded {
            id: OperationId(20),
            status: status_at("/b", &["x"]),
        });
        assert!(!model.is_opening());
        assert_eq!(model.selected_path(), None);
        assert!(!model.diffs_are_for("a"));
        assert_eq!(model.notice, None);
        assert_eq!(model.entries().len(), 1);
        assert_eq!(
            model.take_switched(),
            Some(Switched {
                root: "/b".into(),
                same_root: false,
                left: Some(("/r".into(), Some("a".into()))),
            })
        );
        assert_eq!(model.take_switched(), None);
    }

    #[test]
    fn the_first_repository_has_no_root_left_behind() {
        let mut model = Model::default();
        model.request_open(OperationId(20));
        let _ = model.apply(Event::StatusLoaded {
            id: OperationId(20),
            status: status_at("/b", &["x"]),
        });
        assert_eq!(model.take_switched().map(|s| s.left), Some(None));
    }

    #[test]
    fn leaving_a_root_without_a_selection_keeps_no_path() {
        let mut model = Model::default();
        let _ = model.apply(loaded(&["a"]));
        model.request_open(OperationId(20));
        let _ = model.apply(Event::StatusLoaded {
            id: OperationId(20),
            status: status_at("/b", &["x"]),
        });
        assert_eq!(
            model.take_switched().map(|s| s.left),
            Some(Some(("/r".into(), None)))
        );
    }

    #[test]
    fn reopening_the_same_root_leaves_nothing_behind() {
        let mut model = busy();
        model.request_open(OperationId(20));
        let _ = model.apply(Event::StatusLoaded {
            id: OperationId(20),
            status: status_at("/r", &["a"]),
        });
        assert_eq!(model.take_switched().map(|s| s.left), Some(None));
    }

    #[test]
    fn select_path_selects_a_listed_file_only() {
        let mut model = Model::default();
        let _ = model.apply(loaded(&["a", "dir/b"]));
        assert!(model.select_path("dir/b"));
        assert_eq!(model.selected_path(), Some("dir/b"));
        assert!(!model.select_path("gone"));
        assert_eq!(model.selected_path(), Some("dir/b"));
    }

    #[test]
    fn reopening_the_same_root_says_so() {
        let mut model = busy();
        model.request_open(OperationId(20));
        let _ = model.apply(Event::StatusLoaded {
            id: OperationId(20),
            status: status_at("/r", &["a"]),
        });
        assert_eq!(model.take_switched().map(|s| s.same_root), Some(true));
    }

    #[test]
    fn a_failed_open_keeps_the_current_repo_and_its_state() {
        let mut model = busy();
        model.request_open(OperationId(20));
        let _ = model.apply(failed(20, Some("not a git repository")));
        assert!(!model.is_opening());
        assert_eq!(model.error.as_deref(), Some("not a git repository"));
        assert_eq!(model.status().map(|s| s.root.as_str()), Some("/r"));
        assert_eq!(model.selected_path(), Some("a"));
        assert!(model.diffs_are_for("a"));
        assert_eq!(model.take_switched(), None);
    }

    #[test]
    fn a_diff_requested_for_the_old_repo_is_dropped_after_the_switch() {
        let mut model = busy();
        model.request_open(OperationId(20));
        let _ = model.apply(Event::StatusLoaded {
            id: OperationId(20),
            status: status_at("/b", &["a"]),
        });
        // Both replies to the old repo's diff requests arrive late.
        assert_eq!(model.apply(diff_loaded(10, DiffSide::Unstaged, "a")), None);
        assert_eq!(model.apply(diff_loaded(11, DiffSide::Staged, "a")), None);
        assert!(!model.diffs_are_for("a"));
    }

    #[test]
    fn an_event_older_than_the_switch_changes_nothing() {
        let mut model = busy();
        model.request_open(OperationId(20));
        let _ = model.apply(Event::StatusLoaded {
            id: OperationId(20),
            status: status_at("/b", &["x"]),
        });
        let _ = model.apply(failed(5, Some("stale failure")));
        assert_eq!(model.error, None);
    }

    fn branch(name: &str, current: bool) -> gm_schema::BranchEntry {
        gm_schema::BranchEntry {
            name: name.to_owned(),
            is_remote: false,
            is_current: current,
            upstream: None,
            author_email: None,
        }
    }

    #[test]
    fn a_refused_checkout_shows_git_first_line_and_keeps_the_branch() {
        let mut model = Model::default();
        let _ = model.apply(loaded(&["a"]));
        model.branches.begin_checkout(OperationId(7));
        let _ = model.apply(failed(
            7,
            Some("error: local changes would be overwritten\n\tapi/routes.rs\nAborting"),
        ));
        assert_eq!(
            model.error.as_deref(),
            Some("error: local changes would be overwritten")
        );
        assert!(!model.branches.checkout_in_flight());
        assert_eq!(model.status().map(|s| s.root.as_str()), Some("/r"));
        assert!(!model.is_opening());
    }

    #[test]
    fn a_refused_checkout_without_detail_says_so() {
        let mut model = Model::default();
        model.branches.begin_checkout(OperationId(7));
        let _ = model.apply(failed(7, Some("  \n")));
        assert_eq!(model.error.as_deref(), Some("the checkout failed"));
    }

    #[test]
    fn a_successful_checkout_ends_with_its_status() {
        let mut model = Model::default();
        model.branches.begin_checkout(OperationId(7));
        let _ = model.apply(Event::StatusLoaded {
            id: OperationId(7),
            status: status_at("/r", &["a"]),
        });
        assert!(!model.branches.checkout_in_flight());
        assert_eq!(model.error, None);
    }

    #[test]
    fn the_worktree_list_is_replaced_by_each_listing() {
        let entry = |path: &str| WorktreeEntry {
            path: path.into(),
            head: None,
            branch: None,
            detached: true,
            bare: false,
            is_main: false,
            locked: None,
            prunable: None,
        };
        let mut model = Model::default();
        let _ = model.apply(Event::WorktreesLoaded {
            id: OperationId(1),
            worktrees: vec![entry("/a"), entry("/b")],
        });
        assert_eq!(model.worktrees.len(), 2);
        let _ = model.apply(Event::WorktreesLoaded {
            id: OperationId(2),
            worktrees: vec![entry("/a")],
        });
        assert_eq!(model.worktrees, vec![entry("/a")]);
    }

    #[test]
    fn a_cancelled_checkout_ends_too() {
        let mut model = Model::default();
        model.branches.begin_checkout(OperationId(7));
        let _ = model.apply(Event::OperationChanged {
            id: OperationId(7),
            state: OperationState::Cancelled,
            detail: None,
        });
        assert!(!model.branches.checkout_in_flight());
    }

    #[test]
    fn a_listing_reply_to_an_older_request_is_dropped() {
        let mut model = Model::default();
        model.branches.request(OperationId(2));
        let _ = model.apply(Event::BranchesLoaded {
            id: OperationId(1),
            branches: vec![branch("old", true)],
            user_email: None,
        });
        assert!(model.branches.lines().is_empty());
        let _ = model.apply(Event::BranchesLoaded {
            id: OperationId(2),
            branches: vec![branch("new", true)],
            user_email: None,
        });
        assert_eq!(
            model.branches.highlighted().map(|b| b.name.as_str()),
            Some("new")
        );
    }

    #[test]
    fn a_failed_listing_is_recorded_as_a_failed_listing() {
        let mut model = Model::default();
        model.branches.request(OperationId(2));
        let _ = model.apply(failed(2, Some("not a repository")));
        assert!(model.branches.is_failed());
        assert_eq!(model.error.as_deref(), Some("not a repository"));
    }

    fn done(id: u64) -> Event {
        Event::OperationChanged {
            id: OperationId(id),
            state: OperationState::Done,
            detail: None,
        }
    }

    #[test]
    fn a_refresh_does_not_set_loading() {
        let mut model = Model::default();
        assert!(model.begin_refresh(OperationId(4)));
        assert!(!model.loading);
    }

    #[test]
    fn updating_shows_only_once_the_refresh_is_slow() {
        let mut model = Model::default();
        assert!(model.begin_refresh(OperationId(9)));
        assert!(!model.updating(), "a fresh refresh does not show it");
        assert!(model.refresh_is_slow(OperationId(9)));
        assert!(model.updating());
        let _ = model.apply(done(9));
        assert!(!model.updating(), "it ends with the refresh");
    }

    #[test]
    fn a_quick_refresh_never_shows_updating() {
        let mut model = Model::default();
        assert!(model.begin_refresh(OperationId(9)));
        let _ = model.apply(done(9));
        assert!(
            !model.refresh_is_slow(OperationId(9)),
            "the timer finds it over"
        );
        assert!(!model.updating());
    }

    #[test]
    fn a_notice_that_arrives_after_its_refresh_ended_is_ignored() {
        let mut model = Model::default();
        let _ = model.apply(done(9));
        assert!(!model.begin_refresh(OperationId(9)));
        assert!(!model.begin_refresh(OperationId(8)));
        assert!(model.begin_refresh(OperationId(10)));
    }
}

#[cfg(test)]
mod history_list_tests {
    use super::*;

    fn commit(oid: &str) -> CommitSummary {
        CommitSummary {
            oid: oid.into(),
            parents: Vec::new(),
            short: oid.chars().take(7).collect(),
            subject: oid.into(),
            refs: Vec::new(),
            author_time: 0,
        }
    }

    fn page(oids: &[&str], more: bool) -> History {
        History {
            commits: oids.iter().map(|oid| commit(oid)).collect(),
            unborn: false,
            more,
        }
    }

    fn shown(list: &HistoryList) -> &Listing {
        match list {
            HistoryList::Shown(listing) => listing,
            other => panic!("expected a shown list, got {other:?}"),
        }
    }

    fn oids(list: &HistoryList) -> Vec<String> {
        shown(list)
            .history
            .commits
            .iter()
            .map(|c| c.oid.clone())
            .collect()
    }

    #[test]
    fn the_first_page_is_shown() {
        let mut list = HistoryList::default();
        list.request_top(OperationId(4));
        list.received(OperationId(4), page(&["c", "b"], true));
        assert_eq!(oids(&list), ["c", "b"]);
        assert!(shown(&list).loaded);
        assert!(list.can_page());
    }

    #[test]
    fn the_graph_has_one_row_per_commit_across_pages_and_refreshes() {
        let mut list = HistoryList::default();
        list.request_top(OperationId(1));
        list.received(OperationId(1), page(&["c", "b"], true));
        assert_eq!(shown(&list).graph.len(), 2);

        // A page that repeats a commit adds only the ones the list lacks.
        list.request_page(OperationId(2));
        list.received(OperationId(2), page(&["b", "a"], false));
        assert_eq!(oids(&list), ["c", "b", "a"]);
        assert_eq!(shown(&list).graph.len(), 3);

        // A refresh replaces the commits, and the graph with them.
        list.request_top(OperationId(3));
        list.received(OperationId(3), page(&["d", "c"], true));
        assert_eq!(shown(&list).graph.len(), 2);
    }

    #[test]
    fn a_reply_to_an_older_request_is_dropped() {
        let mut list = HistoryList::default();
        list.request_top(OperationId(4));
        list.request_top(OperationId(9));
        list.received(OperationId(4), page(&["old"], false));
        assert!(!shown(&list).loaded);
        assert_eq!(shown(&list).top, Some(OperationId(9)));
    }

    #[test]
    fn a_failed_first_page_shows_the_failure() {
        let mut list = HistoryList::default();
        list.request_top(OperationId(4));
        list.failed(OperationId(4));
        assert_eq!(list, HistoryList::Failed);
    }

    #[test]
    fn a_failed_refresh_keeps_the_list_it_had() {
        let mut list = HistoryList::default();
        list.request_top(OperationId(4));
        list.received(OperationId(4), page(&["c"], false));
        list.request_top(OperationId(5));
        list.failed(OperationId(5));
        assert_eq!(oids(&list), ["c"]);
        assert!(shown(&list).top.is_none());
    }

    #[test]
    fn a_next_page_adds_the_commits_after_the_last() {
        let mut list = HistoryList::default();
        list.request_top(OperationId(1));
        list.received(OperationId(1), page(&["c", "b"], true));
        assert_eq!(list.last_oid(), Some("b"));
        list.request_page(OperationId(2));
        list.received(OperationId(2), page(&["a"], false));
        assert_eq!(oids(&list), ["c", "b", "a"]);
        assert!(!list.can_page());
    }

    #[test]
    fn a_page_never_repeats_a_commit_already_listed() {
        let mut list = HistoryList::default();
        list.request_top(OperationId(1));
        list.received(OperationId(1), page(&["c", "b"], true));
        list.request_page(OperationId(2));
        list.received(OperationId(2), page(&["b", "a"], false));
        assert_eq!(oids(&list), ["c", "b", "a"]);
    }

    #[test]
    fn a_refresh_puts_the_new_top_above_and_keeps_the_selection() {
        let mut list = HistoryList::default();
        list.request_top(OperationId(1));
        list.received(OperationId(1), page(&["b", "a"], false));
        list.select("a");
        list.request_top(OperationId(2));
        list.received(OperationId(2), page(&["new", "b", "a"], false));
        assert_eq!(oids(&list), ["new", "b", "a"]);
        assert_eq!(shown(&list).selected.as_deref(), Some("a"));
    }

    #[test]
    fn a_refresh_drops_a_page_still_in_flight() {
        let mut list = HistoryList::default();
        list.request_top(OperationId(1));
        list.received(OperationId(1), page(&["c"], true));
        list.request_page(OperationId(2));
        list.request_top(OperationId(3));
        list.received(OperationId(2), page(&["b"], false));
        assert_eq!(oids(&list), ["c"]);
        assert!(!list.can_page());
    }

    #[test]
    fn a_failed_page_stops_paging_until_a_refresh() {
        let mut list = HistoryList::default();
        list.request_top(OperationId(1));
        list.received(OperationId(1), page(&["c"], true));
        list.request_page(OperationId(2));
        list.failed(OperationId(2));
        assert!(!list.can_page());
        list.request_top(OperationId(3));
        list.received(OperationId(3), page(&["c"], true));
        assert!(list.can_page());
    }
}

#[cfg(test)]
mod commit_pane_tests {
    use super::*;
    use gm_schema::{CommitDetail, OperationState};

    fn detail(subject: &str) -> CommitDetail {
        CommitDetail {
            subject: subject.into(),
            ..CommitDetail::default()
        }
    }

    fn shown_subject(pane: &CommitPane) -> &str {
        match pane {
            CommitPane::Shown(detail) => &detail.subject,
            other => panic!("expected the detail to be shown, got {other:?}"),
        }
    }

    fn changed(id: u64, state: OperationState, detail: Option<&str>) -> Event {
        Event::OperationChanged {
            id: OperationId(id),
            state,
            detail: detail.map(str::to_owned),
        }
    }

    fn answered(id: u64, subject: &str) -> Event {
        Event::CommitDetailLoaded {
            id: OperationId(id),
            detail: detail(subject),
        }
    }

    #[test]
    fn nothing_is_shown_until_a_commit_is_selected() {
        assert_eq!(Model::default().commit, CommitPane::Empty);
    }

    #[test]
    fn the_answer_to_the_request_in_flight_is_shown() {
        let mut model = Model::default();
        model.commit.request(OperationId(4));

        let _ = model.apply(answered(4, "feat: x"));

        assert_eq!(shown_subject(&model.commit), "feat: x");
    }

    #[test]
    fn an_answer_to_a_superseded_request_is_dropped() {
        let mut model = Model::default();
        model.commit.request(OperationId(4));
        model.commit.request(OperationId(5));

        let _ = model.apply(answered(4, "stale"));

        assert_eq!(model.commit, CommitPane::Loading(OperationId(5)));
    }

    #[test]
    fn a_failed_read_shows_gits_message() {
        let mut model = Model::default();
        model.commit.request(OperationId(4));

        let _ = model.apply(changed(
            4,
            OperationState::Failed,
            Some("fatal: bad object"),
        ));

        assert_eq!(model.commit, CommitPane::Failed("fatal: bad object".into()));
    }

    #[test]
    fn a_failed_read_without_text_still_says_so() {
        let mut model = Model::default();
        model.commit.request(OperationId(4));

        let _ = model.apply(changed(4, OperationState::Failed, None));

        assert!(matches!(&model.commit, CommitPane::Failed(text) if !text.is_empty()));
    }

    #[test]
    fn a_superseded_cancellation_leaves_the_current_request_alone() {
        let mut model = Model::default();
        model.commit.request(OperationId(4));
        model.commit.request(OperationId(5));

        let _ = model.apply(changed(4, OperationState::Cancelled, None));

        assert_eq!(model.commit, CommitPane::Loading(OperationId(5)));
    }

    #[test]
    fn a_cancelled_current_read_clears_the_pane() {
        let mut model = Model::default();
        model.commit.request(OperationId(4));

        let _ = model.apply(changed(4, OperationState::Cancelled, None));

        assert_eq!(model.commit, CommitPane::Empty);
    }

    #[test]
    fn a_repository_switch_empties_the_pane() {
        let mut model = Model::default();
        model.commit.request(OperationId(4));
        let _ = model.apply(answered(4, "feat: x"));

        model.reset_for_repo();

        assert_eq!(model.commit, CommitPane::Empty);
    }
}

#[cfg(test)]
mod commit_stack_tests {
    use super::*;
    use gm_schema::{FileDiff, OperationState};

    fn diff(path: &str) -> FileDiff {
        FileDiff {
            path: path.into(),
            old_path: None,
            binary: false,
            hunks: Vec::new(),
        }
    }

    fn listed(paths: &[&str]) -> Vec<CommitFile> {
        paths
            .iter()
            .map(|path| CommitFile {
                path: (*path).into(),
                old_path: None,
                change: gm_schema::Change::Modified,
                added: 1,
                deleted: 0,
                binary: false,
            })
            .collect()
    }

    #[test]
    fn the_answer_to_the_request_in_flight_is_taken_once_with_its_focus() {
        let mut model = Model::default();
        model
            .commit_stack
            .request(OperationId(4), 1, listed(&["a.txt", "b.txt"]), 0);
        assert!(model.commit_stack.is_open());
        assert!(!model.commit_stack.is_shown());
        assert_eq!(
            model.apply(Event::CommitStackLoaded {
                id: OperationId(4),
                diffs: vec![diff("a.txt"), diff("b.txt")],
            }),
            None
        );
        let fresh = model.commit_stack.take_fresh().unwrap();
        assert_eq!(fresh.focus, 1);
        assert_eq!(fresh.files.len(), 2);
        assert_eq!(fresh.diffs.len(), 2);
        assert_eq!(model.commit_stack.take_fresh(), None);
        assert!(model.commit_stack.is_shown());
    }

    #[test]
    fn an_answer_to_a_superseded_request_is_dropped() {
        let mut model = Model::default();
        model
            .commit_stack
            .request(OperationId(4), 2, listed(&["old.txt"]), 0);
        model
            .commit_stack
            .request(OperationId(5), 0, listed(&["new.txt"]), 0);
        let _ = model.apply(Event::CommitStackLoaded {
            id: OperationId(4),
            diffs: vec![diff("old.txt")],
        });
        assert_eq!(model.commit_stack.take_fresh(), None);
        assert!(!model.commit_stack.is_shown());
    }

    #[test]
    fn closing_the_stack_drops_the_answer_still_on_its_way() {
        let mut model = Model::default();
        model
            .commit_stack
            .request(OperationId(4), 0, listed(&["a.txt"]), 0);
        model.commit_stack.close();
        let _ = model.apply(Event::CommitStackLoaded {
            id: OperationId(4),
            diffs: vec![diff("a.txt")],
        });
        assert_eq!(model.commit_stack.take_fresh(), None);
        assert!(!model.commit_stack.is_open());
    }

    #[test]
    fn a_failed_stack_read_keeps_gits_message() {
        let mut model = Model::default();
        model
            .commit_stack
            .request(OperationId(4), 0, listed(&["a.txt"]), 0);
        let _ = model.apply(Event::OperationChanged {
            id: OperationId(4),
            state: OperationState::Failed,
            detail: Some("fatal: bad object".into()),
        });
        assert_eq!(model.commit_stack.failure(), Some("fatal: bad object"));
    }
}

#[cfg(test)]
mod stash_tests {
    use super::*;
    use gm_schema::{CommitDetail, FileDiff, StashEntry};

    fn stash(index: u32, oid: &str) -> StashEntry {
        StashEntry {
            index,
            oid: oid.repeat(40),
            message: format!("On main: {index}"),
            branch: Some("main".into()),
            time: 0,
        }
    }

    fn detail(oid: &str) -> CommitDetail {
        CommitDetail {
            oid: oid.repeat(40),
            subject: format!("stash {oid}"),
            ..CommitDetail::default()
        }
    }

    fn changed(id: u64, state: OperationState, detail: Option<&str>) -> Event {
        Event::OperationChanged {
            id: OperationId(id),
            state,
            detail: detail.map(str::to_owned),
        }
    }

    #[test]
    fn a_stash_listing_reaches_the_list_and_its_count() {
        let mut model = Model::default();
        model.stashes.request(OperationId(3));
        let _ = model.apply(Event::StashesListed {
            id: OperationId(3),
            stashes: vec![stash(0, "a"), stash(1, "b")],
        });
        assert_eq!(model.stashes.count(), Some(2));
    }

    #[test]
    fn a_failed_stash_read_belongs_to_the_page_and_not_the_status_bar() {
        let mut model = Model::default();
        model.stashes.request(OperationId(3));
        let _ = model.apply(changed(3, OperationState::Failed, Some("fatal: no stash")));
        assert_eq!(model.stashes.failure(), Some("fatal: no stash"));
        assert_eq!(model.error, None);
    }

    #[test]
    fn a_stash_detail_fills_the_stash_panel_and_leaves_the_history_one() {
        let mut model = Model::default();
        model.stash_commit.request(OperationId(7));
        model.commit.request(OperationId(8));
        let _ = model.apply(Event::CommitDetailLoaded {
            id: OperationId(7),
            detail: detail("a"),
        });
        assert!(matches!(model.stash_commit, CommitPane::Shown(_)));
        assert_eq!(model.commit, CommitPane::Loading(OperationId(8)));
        assert_eq!(model.commit_pane(CommitPage::Stashes), &model.stash_commit);
        assert_eq!(model.commit_pane(CommitPage::History), &model.commit);
    }

    #[test]
    fn a_stash_stack_answer_goes_to_the_stash_stack() {
        let mut model = Model::default();
        model.stash_stack.request(OperationId(4), 0, Vec::new(), 0);
        model.commit_stack.request(OperationId(5), 0, Vec::new(), 0);
        let _ = model.apply(Event::CommitStackLoaded {
            id: OperationId(4),
            diffs: vec![FileDiff {
                path: "a.txt".into(),
                old_path: None,
                binary: false,
                hunks: Vec::new(),
            }],
        });
        assert!(model.stash_stack.is_shown());
        assert!(model.commit_stack.is_open());
        assert!(!model.commit_stack.is_shown());
    }

    #[test]
    fn a_selected_stash_that_is_gone_takes_its_panel_with_it() {
        let mut model = Model::default();
        model.stashes.request(OperationId(3));
        let _ = model.apply(Event::StashesListed {
            id: OperationId(3),
            stashes: vec![stash(0, "a")],
        });
        assert!(model.stashes.select(&stash(0, "a").oid));
        model.stash_commit.request(OperationId(4));
        let _ = model.apply(Event::CommitDetailLoaded {
            id: OperationId(4),
            detail: detail("a"),
        });
        // The stash was popped: the list no longer has it.
        model.stashes.request(OperationId(5));
        let _ = model.apply(Event::StashesListed {
            id: OperationId(5),
            stashes: Vec::new(),
        });
        assert_eq!(model.stashes.selected(), None);
        assert_eq!(model.stash_commit, CommitPane::Empty);
    }

    #[test]
    fn a_new_repository_starts_with_no_stash_list_and_no_stash_panel() {
        let mut model = Model::default();
        model.stashes.request(OperationId(3));
        let _ = model.apply(Event::StashesListed {
            id: OperationId(3),
            stashes: vec![stash(0, "a")],
        });
        model.stash_commit.request(OperationId(4));
        model.request_open(OperationId(9));
        let _ = model.apply(Event::StatusLoaded {
            id: OperationId(9),
            status: RepoStatus {
                root: "/other".into(),
                ..RepoStatus::default()
            },
        });
        assert_eq!(model.stashes, StashList::default());
        assert_eq!(model.stash_commit, CommitPane::Empty);
    }

    #[test]
    fn a_stash_create_settles_on_its_own_operation_only() {
        let mut model = Model::default();
        model.stash_create.start(OperationId(6));
        let _ = model.apply(changed(5, OperationState::Done, None));
        assert!(model.stash_create.is_pending());
        let _ = model.apply(changed(6, OperationState::Failed, Some("No local changes")));
        assert_eq!(
            model.stash_create.take(),
            Some(Err("No local changes".to_owned()))
        );
        assert_eq!(model.error, None);
    }

    #[test]
    fn a_conflicting_apply_is_its_trackers_outcome_and_not_the_status_bars() {
        use crate::stash_apply::{Kind, Outcome};
        let mut model = Model::default();
        model.stash_apply.start(OperationId(9), Kind::Apply, 1);
        let text = "CONFLICT (content): Merge conflict in a.txt";
        let _ = model.apply(changed(9, OperationState::Failed, Some(text)));
        assert_eq!(model.error, None);
        assert_eq!(model.notice, None);
        assert_eq!(
            model.stash_apply.take(),
            Some(Outcome::Failed {
                kind: Kind::Apply,
                index: 1,
                text: text.to_owned(),
            })
        );
    }

    #[test]
    fn a_pop_is_announced_by_its_tracker_and_the_listing_after_it_is_shown() {
        use crate::stash_apply::{Kind, Outcome};
        let mut model = Model::default();
        model.stashes.request(OperationId(8));
        model.stash_apply.start(OperationId(9), Kind::Pop, 0);
        let _ = model.apply(changed(9, OperationState::Executing, None));
        assert_eq!(model.stash_apply.take(), None);
        let _ = model.apply(changed(9, OperationState::Done, None));
        assert_eq!(
            model.stash_apply.take(),
            Some(Outcome::Done {
                kind: Kind::Pop,
                index: 0,
            })
        );
        // The stash-write listing comes after the operation and replaces the list.
        let _ = model.apply(Event::StashesListed {
            id: OperationId(9),
            stashes: Vec::new(),
        });
        assert_eq!(model.stashes.count(), Some(0));
    }

    #[test]
    fn a_drop_outcome_is_its_dialogs_and_a_refused_drop_keeps_the_message() {
        use crate::stash_drop::Outcome;
        let mut model = Model::default();
        model.stash_drop.start(OperationId(12), 2);
        let _ = model.apply(changed(
            12,
            OperationState::Failed,
            Some(gm_schema::STASH_LIST_CHANGED),
        ));
        assert_eq!(model.error, None);
        assert_eq!(
            model.stash_drop.take(),
            Some(Outcome::Failed(gm_schema::STASH_LIST_CHANGED.to_owned()))
        );
    }

    fn reflog_entry(index: u32, oid: char, time: i64) -> gm_schema::ReflogEntry {
        gm_schema::ReflogEntry {
            index,
            oid: oid.to_string().repeat(40),
            action: "commit".into(),
            detail: format!("entry {index}"),
            subject: None,
            time,
        }
    }

    fn reflog_failed(id: u64, detail: Option<&str>) -> Event {
        Event::OperationChanged {
            id: OperationId(id),
            state: gm_schema::OperationState::Failed,
            detail: detail.map(str::to_owned),
        }
    }

    #[test]
    fn a_reflog_page_is_applied_only_when_it_answers_the_read_in_flight() {
        let mut model = Model::default();
        model.reflog.request(OperationId(4));
        let answer = |id: u64| Event::ReflogLoaded {
            id: OperationId(id),
            skip: 0,
            entries: vec![reflog_entry(0, 'a', 1)],
            has_more: true,
        };
        let _ = model.apply(answer(3));
        assert!(!model.reflog.is_loaded());
        let _ = model.apply(answer(4));
        assert!(model.reflog.is_loaded());
        assert_eq!(model.reflog.entries().len(), 1);
        assert!(model.reflog.can_page());
    }

    #[test]
    fn a_failed_reflog_read_is_shown_on_its_page_and_not_in_the_status_bar() {
        let mut model = Model::default();
        model.reflog.request(OperationId(5));
        let _ = model.apply(reflog_failed(5, Some("fatal: bad revision")));
        assert_eq!(model.error, None);
        assert_eq!(model.reflog.failure(), Some("fatal: bad revision"));
    }

    #[test]
    fn a_detached_checkout_that_fails_goes_to_its_message_and_not_the_status_bar() {
        use crate::reflog::CheckoutOutcome;

        let mut model = Model::default();
        model.reflog_checkout.start(OperationId(6), &"a".repeat(40));
        let git = "error: Your local changes would be overwritten by checkout.";
        let _ = model.apply(reflog_failed(6, Some(git)));
        assert_eq!(model.error, None);
        assert_eq!(
            model.reflog_checkout.take(),
            Some(CheckoutOutcome::Failed {
                short: "aaaaaaa".into(),
                text: git.into(),
            })
        );
    }

    #[test]
    fn a_reload_that_drops_the_selected_entry_clears_its_detail_and_diff() {
        let mut model = Model::default();
        model.reflog.request(OperationId(1));
        let _ = model.apply(Event::ReflogLoaded {
            id: OperationId(1),
            skip: 0,
            entries: vec![reflog_entry(0, 'a', 1), reflog_entry(1, 'b', 2)],
            has_more: false,
        });
        assert!(
            model
                .reflog
                .select(&crate::reflog::EntryKey::of(&reflog_entry(1, 'b', 2)))
        );
        model.reflog_commit = CommitPane::Loading(OperationId(2));
        // The same entry is kept across a reload: its detail stays.
        model.reflog.request(OperationId(3));
        let _ = model.apply(Event::ReflogLoaded {
            id: OperationId(3),
            skip: 0,
            entries: vec![reflog_entry(0, 'c', 3), reflog_entry(1, 'b', 2)],
            has_more: false,
        });
        assert_eq!(model.reflog_commit, CommitPane::Loading(OperationId(2)));
        // Once it is gone, the panel goes with it.
        model.reflog.request(OperationId(4));
        let _ = model.apply(Event::ReflogLoaded {
            id: OperationId(4),
            skip: 0,
            entries: vec![reflog_entry(0, 'c', 3)],
            has_more: false,
        });
        assert_eq!(model.reflog_commit, CommitPane::Empty);
        assert!(!model.reflog.has_selection());
    }
}

#[cfg(test)]
mod move_file_tests {
    use gm_schema::{BranchInfo, MoveBlocker, MoveOutcome, MovePreview, OperationState};

    use super::*;
    use crate::move_file::{DropTarget, Moving, PopoverState};

    fn done(id: u64) -> Event {
        Event::OperationChanged {
            id: OperationId(id),
            state: OperationState::Done,
            detail: None,
        }
    }

    fn failed(id: u64, detail: Option<&str>) -> Event {
        Event::OperationChanged {
            id: OperationId(id),
            state: OperationState::Failed,
            detail: detail.map(str::to_owned),
        }
    }

    fn branch(name: &str) -> DropTarget {
        DropTarget::Branch {
            name: name.to_owned(),
        }
    }

    /// A model with a drag of `a.txt` resting on the branch `feature`, its check sent as `id`.
    fn checking(id: u64) -> Model {
        let mut model = Model::default();
        model.move_file.begin_drag("a.txt");
        model
            .move_file
            .hover
            .enter(branch("feature"), std::time::Instant::now());
        model.move_file.hover.sent(OperationId(id));
        model
    }

    #[test]
    fn a_preview_answers_the_check_of_its_row_and_a_late_one_is_dropped() {
        let mut model = checking(1);
        let _ = model.apply(Event::MovePreviewed {
            id: OperationId(9),
            preview: MovePreview::default(),
        });
        assert_eq!(model.move_file.hover.preview(&branch("feature")), None);
        let blocked = MovePreview {
            blockers: vec![MoveBlocker::BranchExists],
        };
        let _ = model.apply(Event::MovePreviewed {
            id: OperationId(1),
            preview: blocked.clone(),
        });
        assert_eq!(
            model.move_file.hover.preview(&branch("feature")),
            Some(&blocked)
        );
    }

    #[test]
    fn a_preview_that_fails_is_not_shown_as_an_error_and_is_not_asked_again_at_once() {
        let mut model = checking(2);
        let _ = model.apply(failed(2, Some("git refused")));
        assert_eq!(model.error, None);
        assert_eq!(
            model
                .move_file
                .hover
                .due(std::time::Instant::now() + std::time::Duration::from_secs(1)),
            None
        );
    }

    #[test]
    fn a_new_status_makes_every_answer_ask_again() {
        let mut model = checking(3);
        let _ = model.apply(Event::MovePreviewed {
            id: OperationId(3),
            preview: MovePreview::default(),
        });
        let _ = model.apply(Event::StatusLoaded {
            id: OperationId(4),
            status: RepoStatus {
                root: "/r".to_owned(),
                branch: BranchInfo::default(),
                entries: Vec::new(),
            },
        });
        assert_eq!(model.move_file.hover.preview(&branch("feature")), None);
    }

    #[test]
    fn a_worktree_move_says_it_and_offers_to_open_the_worktree() {
        let mut model = Model::default();
        let id = OperationId(5);
        model.move_file.sent_move(Moving {
            id,
            file: "a.txt".into(),
            target: DropTarget::Worktree {
                path: "/w/ui".into(),
            },
            worktree: "ui".into(),
            from_popover: false,
        });
        let _ = model.apply(Event::ChangesMoved {
            id,
            moved: MoveOutcome::default(),
        });
        assert_eq!(model.notice.as_deref(), Some("Moved a.txt to ui."));
        assert_eq!(model.notice_icon, Some(Icon::CheckCircle));
        assert_eq!(model.notice_open.as_deref(), Some("/w/ui"));
        let _ = model.apply(done(5));
        assert!(model.move_file.moving.is_none());
        model.set_notice("Something else".to_owned());
        assert_eq!(model.notice_open, None);
    }

    #[test]
    fn a_branch_move_closes_its_popover_and_names_the_commit_branch() {
        let mut model = Model::default();
        let id = OperationId(6);
        model
            .move_file
            .open_popover(PopoverState::existing("a.txt", "feature"));
        model.move_file.sent_move(Moving {
            id,
            file: "a.txt".into(),
            target: branch("feature"),
            worktree: String::new(),
            from_popover: true,
        });
        let _ = model.apply(Event::ChangesMoved {
            id,
            moved: MoveOutcome {
                commit: Some("abc1234".into()),
                kept: None,
            },
        });
        assert_eq!(model.notice.as_deref(), Some("Committed a.txt to feature."));
        assert_eq!(model.notice_open, None);
        assert!(model.move_file.popover.is_none());
    }

    #[test]
    fn a_failed_branch_move_stays_in_its_popover_with_the_reason() {
        let mut model = Model::default();
        let id = OperationId(7);
        model
            .move_file
            .open_popover(PopoverState::existing("a.txt", "feature"));
        model.move_file.sent_move(Moving {
            id,
            file: "a.txt".into(),
            target: branch("feature"),
            worktree: String::new(),
            from_popover: true,
        });
        let _ = model.apply(failed(7, Some("the branch moved")));
        assert!(model.move_file.popover.is_some());
        assert_eq!(
            model.move_file.popover_error.as_deref(),
            Some("the branch moved")
        );
        assert_eq!(model.error, None);
    }

    #[test]
    fn a_failed_worktree_move_is_an_error_of_the_status_bar() {
        let mut model = Model::default();
        let id = OperationId(8);
        model.move_file.sent_move(Moving {
            id,
            file: "a.txt".into(),
            target: DropTarget::Worktree {
                path: "/w/ui".into(),
            },
            worktree: "ui".into(),
            from_popover: false,
        });
        let _ = model.apply(failed(8, Some("a conflict")));
        assert_eq!(model.error.as_deref(), Some("a conflict"));
        assert!(model.move_file.moving.is_none());
    }

    #[test]
    fn a_move_in_flight_is_owned_by_its_own_operation_only() {
        let mut model = Model::default();
        model.move_file.sent_move(Moving {
            id: OperationId(10),
            file: "a.txt".into(),
            target: branch("feature"),
            worktree: String::new(),
            from_popover: false,
        });
        assert!(model.move_file.owns(OperationId(10)));
        let _ = model.apply(done(11));
        assert!(model.move_file.owns(OperationId(10)));
    }

    fn conflict_read(path: &str, id: u64) -> Event {
        use gm_schema::{ConflictFileRead, ConflictOperation, ConflictSide};
        let side = |branch: &str, role: &str| ConflictSide {
            branch: branch.into(),
            role: role.into(),
            subject: "Add the parser".into(),
        };
        Event::ConflictRead {
            id: OperationId(id),
            read: ConflictFileRead {
                path: path.into(),
                operation: ConflictOperation::Merge,
                left: side("main", "current branch"),
                right: side("feature/x", "merged branch"),
                text: "<<<<<<< main\nleft\n=======\nright\n>>>>>>> feature/x\n".into(),
                has_base: false,
                recorded: None,
            },
        }
    }

    #[test]
    fn a_conflict_read_opens_the_resolver_on_its_file_and_asks_for_the_page() {
        let mut model = Model::default();
        let _ = model.apply(conflict_read("a.txt", 3));
        let conflict = model.conflict.as_ref().expect("the resolver is open");
        assert_eq!(conflict.path(), "a.txt");
        assert_eq!(conflict.counter_label(), "0 of 1 conflict resolved");
        assert_eq!(model.take_conflict_opened(), Some(OperationId(3)));
        assert_eq!(
            model.take_conflict_opened(),
            None,
            "the page is asked for once"
        );
    }

    #[test]
    fn a_resolved_event_marks_only_the_resolvers_own_file_as_staged() {
        let mut model = Model::default();
        let _ = model.apply(conflict_read("a.txt", 3));
        let _ = model.apply(Event::ConflictResolved {
            id: OperationId(4),
            path: "b.txt".into(),
        });
        let conflict = model.conflict.as_ref().expect("the resolver is open");
        assert!(!conflict.is_staged());
        assert_eq!(conflict.applied_note(), None);
        let _ = model.apply(Event::ConflictResolved {
            id: OperationId(5),
            path: "a.txt".into(),
        });
        let conflict = model.conflict.as_ref().expect("the resolver is open");
        assert!(conflict.is_staged());
        assert_eq!(conflict.applied_note(), Some("Resolved and staged."));
    }

    #[test]
    fn a_resolved_event_with_no_resolver_open_is_ignored() {
        let mut model = Model::default();
        let _ = model.apply(Event::ConflictResolved {
            id: OperationId(4),
            path: "a.txt".into(),
        });
        assert!(model.conflict.is_none());
        assert_eq!(model.error, None);
    }

    fn conflict_read_recorded(path: &str, id: u64) -> Event {
        let Event::ConflictRead { id, mut read } = conflict_read(path, id) else {
            unreachable!("conflict_read builds a ConflictRead");
        };
        read.recorded = Some(gm_schema::RecordedResolution {
            text: "plain\n".into(),
        });
        Event::ConflictRead { id, read }
    }

    #[test]
    fn a_forgotten_resolution_of_the_open_file_asks_for_one_read_and_the_read_keeps_the_note() {
        let mut model = Model::default();
        let _ = model.apply(conflict_read_recorded("a.txt", 3));
        let conflict = model.conflict.as_ref().expect("the resolver is open");
        assert_eq!(
            conflict.recorded_banner(),
            Some("Resolved by recorded resolution")
        );
        let _ = model.apply(Event::RecordedResolutionForgotten {
            id: OperationId(4),
            path: "a.txt".into(),
        });
        assert_eq!(model.take_conflict_reread(), Some("a.txt".to_owned()));
        assert_eq!(
            model.take_conflict_reread(),
            None,
            "the read is asked for once"
        );
        let conflict = model.conflict.as_ref().expect("the resolver is open");
        assert_eq!(conflict.recorded_banner(), None);
        assert!(conflict.needs_reread());
        let _ = model.apply(conflict_read("a.txt", 5));
        let conflict = model.conflict.as_ref().expect("the resolver is open");
        assert!(!conflict.needs_reread());
        assert_eq!(
            conflict.applied_note(),
            Some("Recorded resolution forgotten. The conflict is open again.")
        );
    }

    #[test]
    fn a_forgotten_resolution_of_another_file_asks_for_no_read() {
        let mut model = Model::default();
        let _ = model.apply(conflict_read_recorded("a.txt", 3));
        let _ = model.apply(Event::RecordedResolutionForgotten {
            id: OperationId(4),
            path: "b.txt".into(),
        });
        assert_eq!(model.take_conflict_reread(), None);
        let conflict = model.conflict.as_ref().expect("the resolver is open");
        assert!(conflict.recorded_banner().is_some());
    }
}

#[cfg(test)]
mod submodule_tests {
    use super::*;
    use gm_schema::{BranchInfo, Change, SubmoduleChange, SubmoduleDetail};

    fn listed(path: &str, submodule: bool) -> StatusEntry {
        StatusEntry {
            path: path.to_owned(),
            orig_path: None,
            staged: None,
            unstaged: Some(Change::Modified),
            untracked: false,
            conflicted: false,
            submodule: submodule.then(SubmoduleChange::default),
        }
    }

    /// A status whose listed paths are submodules where `submodule` is set.
    fn status_with_submodules(paths: &[(&str, bool)]) -> RepoStatus {
        RepoStatus {
            root: "/r".to_owned(),
            branch: BranchInfo::default(),
            entries: paths.iter().map(|(path, sub)| listed(path, *sub)).collect(),
        }
    }

    fn submodule_detail(path: &str) -> SubmoduleDetail {
        SubmoduleDetail {
            path: path.to_owned(),
            branch: Some("main".to_owned()),
            detached: false,
            head: None,
            recorded: None,
            checked_out: true,
            commits: Vec::new(),
            more: false,
            missing_commits: 0,
            repo: None,
        }
    }

    #[test]
    fn a_status_asks_for_each_submodule_and_no_file() {
        let mut model = Model::default();
        let _ = model.apply(Event::StatusLoaded {
            id: OperationId(1),
            status: status_with_submodules(&[("a.rs", false), ("libs/x", true), ("libs/y", true)]),
        });
        assert_eq!(model.submodules.take_wanted(), ["libs/x", "libs/y"]);
    }

    #[test]
    fn a_submodule_answer_is_applied_to_its_read_only() {
        let mut model = Model::default();
        let _ = model.apply(Event::StatusLoaded {
            id: OperationId(1),
            status: status_with_submodules(&[("libs/x", true)]),
        });
        let _ = model.submodules.take_wanted();
        model
            .submodules
            .request("libs/x".to_owned(), OperationId(5));
        let _ = model.apply(Event::SubmoduleLoaded {
            id: OperationId(4),
            submodule: submodule_detail("libs/x"),
        });
        assert!(model.submodules.detail("libs/x").is_none());
        let _ = model.apply(Event::SubmoduleLoaded {
            id: OperationId(5),
            submodule: submodule_detail("libs/x"),
        });
        assert!(model.submodules.detail("libs/x").is_some());
    }

    #[test]
    fn selecting_a_submodule_row_selects_it_and_reads_no_diff() {
        let mut model = Model::default();
        let _ = model.apply(Event::StatusLoaded {
            id: OperationId(1),
            status: status_with_submodules(&[("a.rs", false), ("libs/x", true)]),
        });
        assert!(model.select_row(1));
        assert_eq!(
            model.selected_submodule().map(|e| e.path.as_str()),
            Some("libs/x")
        );
        assert_eq!(model.diff_path(), None);
        assert!(model.select_row(0));
        assert_eq!(model.selected_submodule(), None);
        assert_eq!(model.diff_path(), Some("a.rs"));
    }

    #[test]
    fn a_reset_for_another_repository_forgets_the_submodules() {
        let mut model = Model::default();
        let _ = model.apply(Event::StatusLoaded {
            id: OperationId(1),
            status: status_with_submodules(&[("libs/x", true)]),
        });
        let _ = model.submodules.take_wanted();
        model
            .submodules
            .request("libs/x".to_owned(), OperationId(2));
        let _ = model.apply(Event::SubmoduleLoaded {
            id: OperationId(2),
            submodule: submodule_detail("libs/x"),
        });
        model.reset_for_repo();
        assert!(model.submodules.detail("libs/x").is_none());
    }
}

#[cfg(test)]
mod workspace_tests {
    use super::*;
    use gm_schema::{
        BranchEntry, BranchHow, MemberPlan, RemovalBlocker, RemovalBlockerKind, WorkspaceRow,
    };

    fn row(name: &str) -> WorkspaceRow {
        WorkspaceRow {
            name: name.to_owned(),
            path: format!("/w/{name}"),
            members: 1,
        }
    }

    #[test]
    fn the_workspace_list_is_replaced_only_by_its_newest_listing() {
        let mut model = Model::default();
        model.workspaces.request(OperationId(1));
        model.workspaces.request(OperationId(2));
        let _ = model.apply(Event::WorkspacesListed {
            id: OperationId(1),
            workspaces: vec![row("old")],
            root: "/w".to_owned(),
        });
        assert!(model.workspaces.workspaces().is_empty());
        let _ = model.apply(Event::WorkspacesListed {
            id: OperationId(2),
            workspaces: vec![row("billing")],
            root: "/w".to_owned(),
        });
        assert_eq!(model.workspaces.workspaces()[0].name, "billing");
        assert_eq!(model.workspaces.root(), Some("/w"));
    }

    #[test]
    fn a_plan_is_applied_by_its_id_and_a_late_answer_to_an_older_form_is_dropped() {
        let mut model = Model::default();
        model.workspace_plan.edited();
        model.workspace_plan.sent(OperationId(4));
        // The form moved on: the plan in flight no longer describes it.
        model.workspace_plan.edited();
        model.workspace_plan.sent(OperationId(5));
        let member = MemberPlan {
            repo: "/r".to_owned(),
            member: "r".to_owned(),
            branch: "feat".to_owned(),
            how: BranchHow::CheckOut,
        };
        let _ = model.apply(Event::WorkspacePlanned {
            id: OperationId(4),
            path: "/w/x".to_owned(),
            members: Vec::new(),
            problems: Vec::new(),
        });
        assert!(model.workspace_plan.answer().is_none());
        let _ = model.apply(Event::WorkspacePlanned {
            id: OperationId(5),
            path: "/w/x".to_owned(),
            members: vec![member],
            problems: Vec::new(),
        });
        assert_eq!(
            model
                .workspace_plan
                .answer()
                .map(|answer| answer.members.len()),
            Some(1)
        );
        assert!(model.workspace_plan.ready());
    }

    #[test]
    fn a_failed_plan_is_shown_by_the_dialog_and_not_the_status_bar() {
        let mut model = Model::default();
        model.workspace_plan.edited();
        model.workspace_plan.sent(OperationId(6));
        let _ = model.apply(Event::OperationChanged {
            id: OperationId(6),
            state: OperationState::Failed,
            detail: Some("'bad' is not a workspace name".to_owned()),
        });
        assert_eq!(
            model.workspace_plan.failure(),
            Some("'bad' is not a workspace name")
        );
        assert_eq!(model.error, None);
    }

    #[test]
    fn a_branch_listing_is_kept_for_the_request_its_repository_waits_for() {
        let mut model = Model::default();
        model.workspace_branches.request("/billing", OperationId(8));
        let _ = model.apply(Event::RepoBranchesLoaded {
            worktrees: Vec::new(),
            id: OperationId(7),
            repo: "/billing".to_owned(),
            branches: Vec::new(),
        });
        assert!(
            model.workspace_branches.owns(OperationId(8)),
            "a stale answer is dropped"
        );
        let _ = model.apply(Event::RepoBranchesLoaded {
            worktrees: Vec::new(),
            id: OperationId(8),
            repo: "/billing".to_owned(),
            branches: vec![BranchEntry {
                name: "main".to_owned(),
                is_remote: false,
                is_current: true,
                upstream: None,
                author_email: None,
            }],
        });
        assert!(!model.workspace_branches.owns(OperationId(8)));
        assert!(matches!(
            model.workspace_branches.known("/billing"),
            crate::workspace_branch::Known::Listed(branches) if branches.len() == 1
        ));
    }

    #[test]
    fn a_failed_branch_listing_is_recorded_and_not_shown_in_the_status_bar() {
        let mut model = Model::default();
        model.workspace_branches.request("/plain", OperationId(9));
        let _ = model.apply(Event::OperationChanged {
            id: OperationId(9),
            state: OperationState::Failed,
            detail: Some("not a git repository".to_owned()),
        });
        assert_eq!(
            model.workspace_branches.known("/plain"),
            crate::workspace_branch::Known::Failed
        );
        assert_eq!(model.error, None);
    }

    #[test]
    fn a_created_workspace_is_the_outcome_of_its_operation() {
        let mut model = Model::default();
        model.workspace_making.start(OperationId(7));
        let _ = model.apply(Event::WorkspaceCreated {
            id: OperationId(7),
            path: "/w/x".to_owned(),
        });
        let _ = model.apply(Event::OperationChanged {
            id: OperationId(7),
            state: OperationState::Done,
            detail: None,
        });
        assert_eq!(model.workspace_making.take(), Some(Ok("/w/x".to_owned())));
    }

    #[test]
    fn added_members_end_the_dialog_as_a_create_does() {
        let mut model = Model::default();
        model.workspace_making.start(OperationId(7));
        let _ = model.apply(Event::WorkspaceMembersAdded {
            id: OperationId(7),
            path: "/w/x".to_owned(),
            members: vec!["billing".to_owned()],
        });
        let _ = model.apply(Event::OperationChanged {
            id: OperationId(7),
            state: OperationState::Done,
            detail: None,
        });
        assert_eq!(model.workspace_making.take(), Some(Ok("/w/x".to_owned())));
    }

    #[test]
    fn a_member_inspection_is_kept_under_its_member_and_not_the_workspace() {
        let mut model = Model::default();
        let key = member_key("/w/x", "billing");
        model
            .workspace_removal
            .begin_inspect(OperationId(8), key.clone());
        let _ = model.apply(Event::MemberRemovalInspected {
            id: OperationId(8),
            workspace: "/w/x".to_owned(),
            member: "billing".to_owned(),
            blockers: Vec::new(),
        });
        assert_eq!(
            model.workspace_removal.inspection(&key).map(<[_]>::len),
            Some(0)
        );
        assert!(model.workspace_removal.inspection("/w/x").is_none());
    }

    #[test]
    fn a_clone_and_its_suggestion_stay_out_of_the_status_bar() {
        let mut model = Model::default();
        model.workspace_clone.suggest(OperationId(4));
        let _ = model.apply(Event::ClonePlanned {
            id: OperationId(4),
            url: "https://h/pay.git".to_owned(),
            path: Some("/s/pay".to_owned()),
            problem: None,
        });
        assert_eq!(
            model
                .workspace_clone
                .take_suggestion()
                .and_then(|suggestion| suggestion.path),
            Some("/s/pay".to_owned())
        );
        model.workspace_clone.start(OperationId(5));
        let _ = model.apply(Event::OperationChanged {
            id: OperationId(5),
            state: OperationState::Failed,
            detail: Some("repository not found".to_owned()),
        });
        assert_eq!(model.error, None);
        assert_eq!(
            model.workspace_clone.take_outcome(),
            Some(Err("repository not found".to_owned()))
        );
    }

    #[test]
    fn a_removal_inspection_is_kept_for_the_dialog_that_asked_for_it() {
        let mut model = Model::default();
        model
            .workspace_removal
            .begin_inspect(OperationId(8), "/w/billing".to_owned());
        let blockers = vec![RemovalBlocker {
            kind: RemovalBlockerKind::MemberDirty,
            member: Some("billing".to_owned()),
            detail: "It has uncommitted changes.".to_owned(),
            overridable: true,
        }];
        let _ = model.apply(Event::WorkspaceRemovalInspected {
            id: OperationId(9),
            path: "/w/billing".to_owned(),
            blockers: blockers.clone(),
        });
        assert!(model.workspace_removal.inspection("/w/billing").is_none());
        let _ = model.apply(Event::WorkspaceRemovalInspected {
            id: OperationId(8),
            path: "/w/billing".to_owned(),
            blockers,
        });
        assert_eq!(
            model
                .workspace_removal
                .inspection("/w/billing")
                .map(<[_]>::len),
            Some(1)
        );
    }
}

#[cfg(test)]
mod compare_tests {
    use super::*;
    use gm_schema::{Change, CommitFile, FileDiff, OperationState, RevisionRange};

    use crate::compare::{ChangesTab, RangeView};

    fn diff(path: &str) -> FileDiff {
        FileDiff {
            path: path.into(),
            old_path: None,
            binary: false,
            hunks: Vec::new(),
        }
    }

    fn file(path: &str) -> CommitFile {
        CommitFile {
            path: path.into(),
            old_path: None,
            change: Change::Modified,
            added: 1,
            deleted: 0,
            binary: false,
        }
    }

    fn range(files: &[&str]) -> RevisionRange {
        RevisionRange {
            from_oid: "a".repeat(40),
            to_oid: "b".repeat(40),
            from_short: "aaaaaaa".into(),
            to_short: "bbbbbbb".into(),
            from_name: "main".into(),
            to_name: "feature".into(),
            base: "c".repeat(40),
            tip: "b".repeat(40),
            files: files.iter().map(|path| file(path)).collect(),
            more_files: 0,
            added: 1,
            deleted: 0,
        }
    }

    fn failed(id: u64, detail: Option<&str>) -> Event {
        Event::OperationChanged {
            id: OperationId(id),
            state: OperationState::Failed,
            detail: detail.map(str::to_owned),
        }
    }

    #[test]
    fn a_late_range_answer_is_dropped_and_the_one_in_flight_is_shown() {
        let mut model = Model::default();
        model.request_compare_view(OperationId(5));
        let _ = model.apply(Event::RevisionRangeLoaded {
            id: OperationId(4),
            range: range(&["a.txt"]),
        });
        assert_eq!(
            model.compare.compare_view,
            RangeView::Loading {
                id: OperationId(5),
                previous: None,
            }
        );
        let _ = model.apply(Event::RevisionRangeLoaded {
            id: OperationId(5),
            range: range(&["a.txt"]),
        });
        assert!(model.compare.compare_view.range().is_some());
    }

    #[test]
    fn a_failed_range_read_keeps_gits_message_on_its_view() {
        let mut model = Model::default();
        model.request_compare_view(OperationId(5));
        let _ = model.apply(failed(5, Some("fatal: unknown revision 'v9'")));
        assert_eq!(
            model.compare.compare_view,
            RangeView::Failed("fatal: unknown revision 'v9'".into())
        );
    }

    #[test]
    fn a_failed_range_read_without_text_says_what_failed() {
        let mut model = Model::default();
        model.request_branch_view(OperationId(5));
        let _ = model.apply(failed(5, None));
        assert_eq!(
            model.compare.branch_view,
            RangeView::Failed("git could not read the revisions".into())
        );
    }

    #[test]
    fn an_empty_range_asks_for_no_stack_and_a_range_with_files_asks_for_its_own() {
        let mut model = Model::default();
        model.request_branch_view(OperationId(2));
        let _ = model.apply(Event::RevisionRangeLoaded {
            id: OperationId(2),
            range: range(&[]),
        });
        assert_eq!(model.compare.take_stack_request(), None);

        model.request_branch_view(OperationId(3));
        let _ = model.apply(Event::RevisionRangeLoaded {
            id: OperationId(3),
            range: range(&["a.txt", "b.txt"]),
        });
        let request = model.compare.take_stack_request().expect("a stack request");
        assert_eq!(request.base, "c".repeat(40));
        assert_eq!(request.tip, "b".repeat(40));
        assert_eq!(request.files.len(), 2);
    }

    #[test]
    fn an_answer_for_the_other_tab_is_not_mixed_up() {
        let mut model = Model::default();
        model.request_branch_view(OperationId(5));
        model.request_compare_view(OperationId(6));
        // The engine superseded the branch read: its late answer changes nothing.
        let _ = model.apply(Event::RevisionRangeLoaded {
            id: OperationId(5),
            range: range(&["a.txt"]),
        });
        assert_eq!(model.compare.branch_view, RangeView::Idle);
        assert!(matches!(
            model.compare.compare_view,
            RangeView::Loading { .. }
        ));
        let _ = model.apply(Event::RevisionRangeLoaded {
            id: OperationId(6),
            range: range(&["b.txt"]),
        });
        assert_eq!(model.compare.branch_view, RangeView::Idle);
        assert_eq!(
            model
                .compare
                .compare_view
                .range()
                .map(|range| range.files[0].path.as_str()),
            Some("b.txt")
        );
    }

    #[test]
    fn a_stacked_diff_of_a_compare_tab_goes_to_the_compare_stack() {
        let mut model = Model::default();
        model
            .compare_stack
            .request(OperationId(7), 0, Vec::new(), 0);
        model.commit_stack.request(OperationId(8), 0, Vec::new(), 0);
        let _ = model.apply(Event::RevisionStackLoaded {
            id: OperationId(7),
            diffs: vec![diff("a.txt")],
        });
        assert!(model.compare_stack.is_shown());
        assert!(model.commit_stack.is_open());
        assert!(!model.commit_stack.is_shown());
    }

    /// A compare tab with `a.txt` shown and its diff open in the stack; the pending
    /// stack request of the range is taken, so only a later one can be pending.
    fn compare_model_with_stack_open() -> Model {
        let mut model = Model::default();
        model.request_compare_view(OperationId(1));
        let _ = model.apply(Event::RevisionRangeLoaded {
            id: OperationId(1),
            range: range(&["a.txt"]),
        });
        let _ = model.compare.take_stack_request();
        model
            .compare_stack
            .request(OperationId(9), 0, Vec::new(), 0);
        let _ = model.apply(Event::RevisionStackLoaded {
            id: OperationId(9),
            diffs: vec![diff("a.txt")],
        });
        assert!(model.compare_stack.is_shown());
        model
    }

    #[test]
    fn a_failed_range_read_closes_the_stack_and_drops_its_pending_request() {
        let mut model = compare_model_with_stack_open();
        // A new result with files leaves a stack request pending for the next answer.
        model.request_compare_view(OperationId(2));
        let _ = model.apply(Event::RevisionRangeLoaded {
            id: OperationId(2),
            range: range(&["b.txt"]),
        });
        model.request_compare_view(OperationId(3));
        let _ = model.apply(failed(3, Some("unknown revision `v9`")));
        assert!(!model.compare_stack.is_open());
        assert_eq!(model.compare.take_stack_request(), None);
        assert_eq!(
            model.compare.compare_view,
            RangeView::Failed("unknown revision `v9`".into())
        );
    }

    #[test]
    fn a_late_failure_of_a_superseded_range_read_keeps_the_stack() {
        let mut model = compare_model_with_stack_open();
        model.request_compare_view(OperationId(2));
        model.request_compare_view(OperationId(3));
        let _ = model.apply(failed(2, Some("unknown revision `v9`")));
        assert!(model.compare_stack.is_shown());
        assert!(matches!(
            model.compare.compare_view,
            RangeView::Loading { .. }
        ));
    }

    #[test]
    fn a_late_answer_of_a_superseded_range_read_does_not_reopen_a_failed_stack() {
        let mut model = compare_model_with_stack_open();
        model.request_compare_view(OperationId(2));
        model.request_compare_view(OperationId(3));
        let _ = model.apply(failed(3, Some("unknown revision `v9`")));
        assert!(!model.compare_stack.is_open());
        let _ = model.apply(Event::RevisionRangeLoaded {
            id: OperationId(2),
            range: range(&["b.txt"]),
        });
        assert!(!model.compare_stack.is_open());
        assert_eq!(model.compare.take_stack_request(), None);
    }

    #[test]
    fn tags_are_taken_only_for_the_read_in_flight() {
        let mut model = Model::default();
        model.request_tags(OperationId(3));
        let _ = model.apply(Event::TagsListed {
            id: OperationId(2),
            tags: vec!["old".into()],
        });
        assert!(model.compare.tags.is_empty());
        let _ = model.apply(Event::TagsListed {
            id: OperationId(3),
            tags: vec!["v2.0".into()],
        });
        assert_eq!(model.compare.tags, ["v2.0"]);
        assert_eq!(model.compare.tags_id, None);
    }

    #[test]
    fn a_new_repository_takes_the_compare_tab_back_to_uncommitted() {
        let mut model = Model::default();
        model.compare.set_tab(ChangesTab::Compare);
        assert_eq!(model.compare.tab, ChangesTab::Compare);
        model.compare.reset_for_new_repo();
        assert_eq!(model.compare.tab, ChangesTab::Uncommitted);
    }
}
