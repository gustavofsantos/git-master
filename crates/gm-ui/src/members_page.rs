//! The Members page of a workspace: one row per member with its branch, its upstream, its working
//! tree and what the workspace records, and the branch switch of one member at a time. Pure: the
//! texts and the switch's state are tested here; `shell_members` draws them.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use gm_schema::{MemberStatus, OperationId, OperationState};

/// What the branch button of a member shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum BranchCell {
    /// The member is on this branch.
    On(String),
    /// The member mirrors this remote branch, on a detached HEAD by design.
    Mirrors(String),
    /// The member should be on a branch and is on a detached HEAD at this short commit.
    Detached(String),
    /// The member's folder is gone.
    Missing,
    /// Git could not read the member.
    Unreadable,
}

impl BranchCell {
    /// The label of the branch button.
    #[must_use]
    pub(crate) fn label(&self) -> String {
        match self {
            Self::On(branch) => branch.clone(),
            Self::Mirrors(remote) => format!("mirrors {remote}"),
            Self::Detached(short) => format!("detached · {short}"),
            Self::Missing => "missing".to_owned(),
            Self::Unreadable => "unreadable".to_owned(),
        }
    }

    /// Whether the button opens the branch picker: a member Git can read.
    #[must_use]
    pub(crate) fn opens_picker(&self) -> bool {
        !matches!(self, Self::Missing | Self::Unreadable)
    }
}

/// One row of the page, as the window draws it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Row {
    /// The member's folder, relative to the workspace: its name everywhere.
    pub(crate) member: String,
    /// The main checkout of the member's repository.
    pub(crate) repo: String,
    pub(crate) branch: BranchCell,
    /// The member against its upstream: `Push ↑2`, `Pull ↓1`, `Up to date`, `No upstream`.
    pub(crate) upstream: String,
    /// How many files of the member have changes: staged, unstaged, untracked or conflicted.
    pub(crate) changed: usize,
    /// What the workspace records of the member: `Recorded`, `2 new commits`, `Not recorded`.
    pub(crate) records: String,
    /// Git's message when the member could not be read.
    pub(crate) error: Option<String>,
}

/// The rows of the page, in the order of `.gitmodules`.
#[must_use]
pub(crate) fn rows(members: &[MemberStatus]) -> Vec<Row> {
    members.iter().map(row).collect()
}

fn row(member: &MemberStatus) -> Row {
    Row {
        member: member.member.clone(),
        repo: member.repo.clone(),
        branch: branch_cell(member),
        upstream: upstream(member),
        changed: member.status.as_ref().map_or(0, |status| {
            status
                .entries
                .iter()
                .filter(|entry| {
                    entry.staged.is_some()
                        || entry.unstaged.is_some()
                        || entry.untracked
                        || entry.conflicted
                })
                .count()
        }),
        records: records(member),
        error: member.error.clone(),
    }
}

fn branch_cell(member: &MemberStatus) -> BranchCell {
    if member.missing {
        return BranchCell::Missing;
    }
    let Some(status) = &member.status else {
        return BranchCell::Unreadable;
    };
    match (&status.branch.head, &member.mirror) {
        (Some(branch), _) => BranchCell::On(branch.clone()),
        (None, Some(mirror)) => BranchCell::Mirrors(mirror.clone()),
        (None, None) => BranchCell::Detached(short(status.branch.oid.as_deref().unwrap_or(""))),
    }
}

/// The first seven characters of a commit id.
fn short(oid: &str) -> String {
    oid.chars().take(7).collect()
}

/// The member against what it keeps up with. A mirror member is compared with the remote
/// branch it mirrors only by what the engine read, which is its upstream when it has one.
fn upstream(member: &MemberStatus) -> String {
    let Some(status) = &member.status else {
        return String::new();
    };
    let branch = &status.branch;
    if branch.head.is_none() {
        return match &member.mirror {
            Some(mirror) => format!("On {mirror}"),
            None => String::new(),
        };
    }
    if branch.upstream.is_none() {
        return "No upstream".to_owned();
    }
    match (branch.ahead, branch.behind) {
        (0, 0) => "Up to date".to_owned(),
        (ahead, 0) => format!("Push ↑{ahead}"),
        (0, behind) => format!("Pull ↓{behind}"),
        (ahead, behind) => format!("Pull ↓{behind} ↑{ahead}"),
    }
}

fn records(member: &MemberStatus) -> String {
    if member.recorded.is_none() {
        return "Not recorded".to_owned();
    }
    match member.new_commits {
        0 => "Recorded".to_owned(),
        1 => "1 new commit".to_owned(),
        count => format!("{count} new commits"),
    }
}

/// The line under the page's title: how many members, and how many mirror a remote branch.
#[must_use]
pub(crate) fn summary(members: &[MemberStatus]) -> String {
    let count = members.len();
    let mut text = if count == 1 {
        "1 member".to_owned()
    } else {
        format!("{count} members")
    };
    let mirroring = members
        .iter()
        .filter(|member| member.mirror.is_some())
        .count();
    if mirroring > 0 {
        let _ = write!(text, " · {mirroring} mirroring");
    }
    let changed: usize = rows(members).iter().filter(|row| row.changed > 0).count();
    if changed > 0 {
        let _ = write!(text, " · {changed} with changes");
    }
    text
}

/// Where a member is sent: onto a branch, or to mirror a remote branch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Target {
    Branch(String),
    Mirror(String),
}

impl Target {
    /// The branch button's text while Git runs.
    #[must_use]
    pub(crate) fn running_label(&self) -> String {
        match self {
            Self::Branch(branch) => format!("Switching to {branch}…"),
            Self::Mirror(remote) => format!("Mirroring {remote}…"),
        }
    }

    /// The status line once it is done: "Switched billing to feat/x", "billing mirrors origin/main".
    #[must_use]
    pub(crate) fn done_notice(&self, member: &str) -> String {
        match self {
            Self::Branch(branch) => format!("Switched {member} to {branch}"),
            Self::Mirror(remote) => format!("{member} mirrors {remote}"),
        }
    }

    fn unfinished(&self) -> String {
        match self {
            Self::Branch(branch) => format!("The switch to {branch} did not finish."),
            Self::Mirror(remote) => format!("Mirroring {remote} did not finish."),
        }
    }
}

/// How a switch ended, until the window takes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    Done { member: String, target: Target },
    Failed { member: String, text: String },
}

/// The branch switch of the members: the one in flight, Git's refusal kept under each member's
/// row until it is closed or the member switches, and the outcome the window has not taken.
/// Engine events for other operations never touch it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Switching {
    pending: Option<(OperationId, String, Target)>,
    refusals: BTreeMap<String, String>,
    outcome: Option<Outcome>,
}

impl Switching {
    /// The switch of `member` to `target` was sent as `id`. Its old refusal goes.
    pub(crate) fn start(&mut self, id: OperationId, member: &str, target: Target) {
        self.refusals.remove(member);
        self.pending = Some((id, member.to_owned(), target));
    }

    /// Whether a switch is in flight: one at a time.
    #[must_use]
    pub(crate) fn is_running(&self) -> bool {
        self.pending.is_some()
    }

    /// Where `member` is going, while its switch runs.
    #[must_use]
    pub(crate) fn running(&self, member: &str) -> Option<&Target> {
        self.pending
            .as_ref()
            .filter(|(_, pending, _)| pending == member)
            .map(|(_, _, target)| target)
    }

    #[must_use]
    pub(crate) fn owns(&self, id: OperationId) -> bool {
        self.pending
            .as_ref()
            .is_some_and(|(pending, ..)| *pending == id)
    }

    /// Takes the final state of the switch in flight; other states change nothing.
    pub(crate) fn settle(&mut self, state: OperationState, detail: Option<String>) {
        let outcome = match state {
            OperationState::Done => {
                let Some((_, member, target)) = self.pending.take() else {
                    return;
                };
                Outcome::Done { member, target }
            }
            OperationState::Failed | OperationState::Cancelled => {
                let Some((_, member, target)) = self.pending.take() else {
                    return;
                };
                let text = detail
                    .filter(|text| !text.trim().is_empty())
                    .unwrap_or_else(|| target.unfinished());
                self.refusals.insert(member.clone(), text.clone());
                Outcome::Failed { member, text }
            }
            OperationState::Requested | OperationState::Executing => return,
        };
        self.outcome = Some(outcome);
    }

    /// The outcome of the last switch, once.
    pub(crate) fn take(&mut self) -> Option<Outcome> {
        self.outcome.take()
    }

    /// Git's refusal shown under `member`'s row, if any.
    #[must_use]
    pub(crate) fn refusal(&self, member: &str) -> Option<&str> {
        self.refusals.get(member).map(String::as_str)
    }

    /// Closes the refusal under `member`'s row.
    pub(crate) fn dismiss(&mut self, member: &str) {
        self.refusals.remove(member);
    }

    /// Forgets the refusals of members the workspace no longer has.
    pub(crate) fn keep_members(&mut self, members: &[MemberStatus]) {
        self.refusals
            .retain(|name, _| members.iter().any(|member| &member.member == name));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gm_schema::{BranchInfo, Change, RepoStatus, StatusEntry};

    fn status(head: Option<&str>, upstream: Option<&str>, ahead: u32, behind: u32) -> RepoStatus {
        RepoStatus {
            root: "/w/m".into(),
            branch: BranchInfo {
                head: head.map(str::to_owned),
                oid: Some("4f2a9c1d00000000000000000000000000000000".into()),
                upstream: upstream.map(str::to_owned),
                ahead,
                behind,
            },
            entries: Vec::new(),
        }
    }

    fn member(name: &str, status: Option<RepoStatus>) -> MemberStatus {
        MemberStatus {
            member: name.into(),
            repo: format!("/src/{name}"),
            branch: Some("feat/x".into()),
            mirror: None,
            recorded: Some("4f2a9c1".into()),
            new_commits: 0,
            missing: false,
            status,
            error: None,
        }
    }

    fn changed(path: &str) -> StatusEntry {
        StatusEntry {
            path: path.into(),
            orig_path: None,
            staged: None,
            unstaged: Some(Change::Modified),
            untracked: false,
            conflicted: false,
            submodule: None,
        }
    }

    #[test]
    fn a_row_says_the_branch_upstream_changes_and_records() {
        let mut on = member(
            "billing",
            Some(status(Some("feat/x"), Some("origin/feat/x"), 2, 0)),
        );
        on.status.as_mut().unwrap().entries = vec![changed("a.rs"), changed("b.rs")];
        on.new_commits = 2;
        let row = &rows(&[on])[0];
        assert_eq!(row.branch, BranchCell::On("feat/x".into()));
        assert_eq!(row.upstream, "Push ↑2");
        assert_eq!(row.changed, 2);
        assert_eq!(row.records, "2 new commits");
    }

    #[test]
    fn the_upstream_reads_like_the_sync_button() {
        let text = |ahead, behind| {
            upstream(&member(
                "m",
                Some(status(Some("b"), Some("o/b"), ahead, behind)),
            ))
        };
        assert_eq!(text(0, 0), "Up to date");
        assert_eq!(text(0, 3), "Pull ↓3");
        assert_eq!(text(1, 3), "Pull ↓3 ↑1");
        assert_eq!(
            upstream(&member("m", Some(status(Some("b"), None, 0, 0)))),
            "No upstream"
        );
    }

    #[test]
    fn mirroring_detached_missing_and_unreadable_members_say_so() {
        let mut mirrors = member("lib", Some(status(None, None, 0, 0)));
        mirrors.mirror = Some("origin/main".into());
        mirrors.branch = None;
        let detached = member("api", Some(status(None, None, 0, 0)));
        let mut missing = member("gone", None);
        missing.missing = true;
        let mut broken = member("odd", None);
        broken.error = Some("fatal: not a git repository".into());
        let rows = rows(&[mirrors, detached, missing, broken]);
        assert_eq!(rows[0].branch.label(), "mirrors origin/main");
        assert_eq!(rows[0].upstream, "On origin/main");
        assert_eq!(rows[1].branch.label(), "detached · 4f2a9c1");
        assert_eq!(rows[2].branch, BranchCell::Missing);
        assert!(!rows[2].branch.opens_picker());
        assert_eq!(rows[3].branch, BranchCell::Unreadable);
        assert_eq!(
            rows[3].error.as_deref(),
            Some("fatal: not a git repository")
        );
    }

    #[test]
    fn records_counts_the_new_commits() {
        let mut one = member("m", Some(status(Some("b"), None, 0, 0)));
        one.new_commits = 1;
        assert_eq!(records(&one), "1 new commit");
        one.recorded = None;
        assert_eq!(records(&one), "Not recorded");
    }

    #[test]
    fn the_summary_counts_members_mirrors_and_changes() {
        let mut mirrors = member("lib", Some(status(None, None, 0, 0)));
        mirrors.mirror = Some("origin/main".into());
        let mut dirty = member("api", Some(status(Some("b"), None, 0, 0)));
        dirty.status.as_mut().unwrap().entries = vec![changed("x")];
        assert_eq!(
            summary(&[mirrors, dirty]),
            "2 members · 1 mirroring · 1 with changes"
        );
        assert_eq!(summary(&[member("a", None)]), "1 member");
    }

    #[test]
    fn a_failed_switch_keeps_git_message_under_its_row_until_closed() {
        let mut switching = Switching::default();
        switching.start(OperationId(4), "api", Target::Branch("feat/y".into()));
        assert_eq!(
            switching
                .running("api")
                .map(Target::running_label)
                .as_deref(),
            Some("Switching to feat/y…")
        );
        assert!(switching.owns(OperationId(4)));
        switching.settle(OperationState::Executing, None);
        assert!(switching.is_running());
        switching.settle(
            OperationState::Failed,
            Some("error: Your local changes would be overwritten".into()),
        );
        assert!(!switching.is_running());
        assert_eq!(
            switching.take(),
            Some(Outcome::Failed {
                member: "api".into(),
                text: "error: Your local changes would be overwritten".into()
            })
        );
        assert_eq!(
            switching.refusal("api"),
            Some("error: Your local changes would be overwritten")
        );
        switching.dismiss("api");
        assert_eq!(switching.refusal("api"), None);
    }

    #[test]
    fn a_new_switch_clears_the_old_refusal_and_success_is_noticed() {
        let mut switching = Switching::default();
        switching.start(OperationId(1), "api", Target::Branch("x".into()));
        switching.settle(OperationState::Failed, None);
        let _ = switching.take();
        assert!(switching.refusal("api").is_some());
        switching.start(OperationId(2), "api", Target::Mirror("origin/y".into()));
        assert_eq!(switching.refusal("api"), None);
        switching.settle(OperationState::Done, None);
        assert_eq!(
            switching.take(),
            Some(Outcome::Done {
                member: "api".into(),
                target: Target::Mirror("origin/y".into())
            })
        );
        assert_eq!(
            Target::Mirror("origin/y".into()).done_notice("api"),
            "api mirrors origin/y"
        );
        assert_eq!(
            Target::Branch("y".into()).done_notice("api"),
            "Switched api to y"
        );
        assert_eq!(
            Target::Mirror("origin/y".into()).running_label(),
            "Mirroring origin/y…"
        );
    }

    #[test]
    fn refusals_of_members_that_left_are_forgotten() {
        let mut switching = Switching::default();
        switching.start(OperationId(1), "gone", Target::Branch("x".into()));
        switching.settle(OperationState::Failed, Some("no".into()));
        switching.keep_members(&[member("api", None)]);
        assert_eq!(switching.refusal("gone"), None);
    }
}
