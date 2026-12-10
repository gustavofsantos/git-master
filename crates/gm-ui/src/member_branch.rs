//! The branch list under a member's row on the Members page: the lines a filter leaves, in two
//! modes. In the branch mode a pick switches the member to a branch, or creates one; a branch
//! another worktree has checked out cannot be switched to, so it is offered as a mirror of its
//! remote branch, or shown and not offered when it has none. The last line opens the mirror mode,
//! which lists the remote branches to mirror. Pure: `shell_members` draws the lines.

use gm_schema::{BranchEntry, WorktreeEntry};

use crate::fuzzy;
use crate::workspace_branch::{Choice, Known, SHOWN, choices, short_name};

/// What the list shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Mode {
    /// The member's branches, to switch to.
    #[default]
    Branches,
    /// The repository's remote branches, to mirror.
    Mirror,
}

/// One line of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Line {
    /// Switch to this branch; a remote-only one is named by its short name.
    Switch { name: String, remote_only: bool },
    /// Create this branch at the member's HEAD and switch to it.
    Create(String),
    /// A branch checked out in the worktree at `at`, offered as a mirror of `remote`.
    MirrorHeld {
        branch: String,
        remote: String,
        at: String,
    },
    /// A branch checked out in the worktree at `at` with no remote branch: shown, not picked.
    Held { branch: String, at: String },
    /// Mirror this remote branch.
    Mirror(String),
    /// Opens the mirror mode.
    MirrorMode,
}

impl Line {
    /// Whether a click or Enter on the line does something.
    #[must_use]
    pub(crate) fn pickable(&self) -> bool {
        !matches!(self, Self::Held { .. })
    }

    /// The line's text.
    #[must_use]
    pub(crate) fn label(&self) -> String {
        match self {
            Self::Switch { name, .. } | Self::Held { branch: name, .. } => name.clone(),
            Self::Create(name) => format!("Create branch '{name}' here"),
            Self::MirrorHeld { remote, .. } | Self::Mirror(remote) => format!("Mirror {remote}"),
            Self::MirrorMode => "Mirror a remote branch…".to_owned(),
        }
    }

    /// The muted text after the label, if any.
    #[must_use]
    pub(crate) fn note(&self) -> Option<String> {
        match self {
            Self::Switch {
                remote_only: true, ..
            } => Some("remote only".to_owned()),
            Self::MirrorHeld { branch, at, .. } => Some(format!("{branch} is checked out at {at}")),
            Self::Held { at, .. } => Some(format!("checked out at {at}")),
            _ => None,
        }
    }
}

/// The lines `filter` leaves in `mode`, for the member whose folder is `member_dir`.
#[must_use]
pub(crate) fn lines(
    filter: &str,
    known: Known<'_>,
    worktrees: &[WorktreeEntry],
    member_dir: &str,
    mode: Mode,
) -> Vec<Line> {
    let branches: &[BranchEntry] = match known {
        Known::Listed(branches) => branches,
        Known::Loading | Known::Failed => &[],
    };
    match mode {
        Mode::Mirror => remote_lines(filter, branches),
        Mode::Branches => {
            let mut list: Vec<Line> = choices(filter, known)
                .into_iter()
                .map(|choice| branch_line(choice, branches, worktrees, member_dir))
                .collect();
            if branches.iter().any(|branch| branch.is_remote) {
                list.push(Line::MirrorMode);
            }
            list
        }
    }
}

fn branch_line(
    choice: Choice,
    branches: &[BranchEntry],
    worktrees: &[WorktreeEntry],
    member_dir: &str,
) -> Line {
    let (name, remote_only) = match choice {
        Choice::Create(name) => return Line::Create(name),
        Choice::Branch { name, remote_only } => (name, remote_only),
    };
    let held = (!remote_only)
        .then(|| holder(&name, worktrees, member_dir))
        .flatten();
    match held {
        None => Line::Switch { name, remote_only },
        Some(at) => match remote_of(&name, branches) {
            Some(remote) => Line::MirrorHeld {
                branch: name,
                remote,
                at,
            },
            None => Line::Held { branch: name, at },
        },
    }
}

/// The worktree other than the member's that has `branch` checked out.
fn holder(branch: &str, worktrees: &[WorktreeEntry], member_dir: &str) -> Option<String> {
    let member_dir = member_dir.trim_end_matches('/');
    worktrees
        .iter()
        .find(|tree| {
            tree.branch.as_deref() == Some(branch) && tree.path.trim_end_matches('/') != member_dir
        })
        .map(|tree| tree.path.clone())
}

/// The remote branch to mirror for the local `branch`: its upstream when the repository has it,
/// or else a remote branch of the same name.
fn remote_of(branch: &str, branches: &[BranchEntry]) -> Option<String> {
    let remotes = || branches.iter().filter(|entry| entry.is_remote);
    let upstream = branches
        .iter()
        .find(|entry| !entry.is_remote && entry.name == branch)
        .and_then(|entry| entry.upstream.as_deref())
        .filter(|upstream| remotes().any(|entry| entry.name == *upstream));
    upstream.map(str::to_owned).or_else(|| {
        remotes()
            .find(|entry| short_name(&entry.name) == branch)
            .map(|entry| entry.name.clone())
    })
}

/// The remote branches the filter matches, best first, at most `SHOWN`.
fn remote_lines(filter: &str, branches: &[BranchEntry]) -> Vec<Line> {
    let needle = filter.trim();
    let mut found: Vec<(i64, &str)> = branches
        .iter()
        .filter(|entry| entry.is_remote)
        .filter_map(|entry| {
            fuzzy::fuzzy_match(needle, &entry.name).map(|hit| (hit.score, entry.name.as_str()))
        })
        .collect();
    found.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    found
        .into_iter()
        .take(SHOWN)
        .map(|(_, name)| Line::Mirror(name.to_owned()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn local(name: &str, upstream: Option<&str>) -> BranchEntry {
        BranchEntry {
            tip_subject: None,
            tip_time: None,
            ahead: 0,
            behind: 0,
            compared_with: None,
            recent: Vec::new(),
            name: name.into(),
            is_remote: false,
            is_current: false,
            upstream: upstream.map(str::to_owned),
            author_email: None,
        }
    }

    fn remote(name: &str) -> BranchEntry {
        BranchEntry {
            tip_subject: None,
            tip_time: None,
            ahead: 0,
            behind: 0,
            compared_with: None,
            recent: Vec::new(),
            name: name.into(),
            is_remote: true,
            is_current: false,
            upstream: None,
            author_email: None,
        }
    }

    fn tree(path: &str, branch: &str) -> WorktreeEntry {
        WorktreeEntry {
            path: path.into(),
            head: None,
            branch: Some(branch.into()),
            detached: false,
            bare: false,
            is_main: false,
            locked: None,
            prunable: None,
            changes: None,
            head_time: None,
            head_subject: None,
        }
    }

    #[test]
    fn a_branch_held_elsewhere_is_offered_as_a_mirror_of_its_remote_branch() {
        let branches = [
            local("feat/x", None),
            local("main", Some("origin/main")),
            local("scratch", None),
            remote("origin/main"),
        ];
        let worktrees = [
            tree("/src/billing", "main"),
            tree("/src/billing-scratch", "scratch"),
            tree("/ws/pay/billing", "feat/x"),
        ];
        let list = lines(
            "",
            Known::Listed(&branches),
            &worktrees,
            "/ws/pay/billing/",
            Mode::Branches,
        );
        assert_eq!(
            list,
            vec![
                // The member's own branch is not held by another worktree.
                Line::Switch {
                    name: "feat/x".into(),
                    remote_only: false
                },
                Line::MirrorHeld {
                    branch: "main".into(),
                    remote: "origin/main".into(),
                    at: "/src/billing".into()
                },
                Line::Held {
                    branch: "scratch".into(),
                    at: "/src/billing-scratch".into()
                },
                Line::MirrorMode,
            ]
        );
        assert_eq!(list[1].label(), "Mirror origin/main");
        assert_eq!(
            list[1].note().as_deref(),
            Some("main is checked out at /src/billing")
        );
        assert!(!list[2].pickable());
        assert_eq!(list[3].label(), "Mirror a remote branch…");
    }

    #[test]
    fn a_held_branch_without_upstream_mirrors_the_remote_branch_of_its_name() {
        let branches = [local("main", None), remote("upstream/main")];
        let list = lines(
            "main",
            Known::Listed(&branches),
            &[tree("/src/a", "main")],
            "/ws/a",
            Mode::Branches,
        );
        assert_eq!(
            list[0],
            Line::MirrorHeld {
                branch: "main".into(),
                remote: "upstream/main".into(),
                at: "/src/a".into()
            }
        );
    }

    #[test]
    fn the_mirror_mode_lists_the_remote_branches_the_filter_matches() {
        let branches = [
            local("main", None),
            remote("origin/main"),
            remote("origin/feat/pay"),
        ];
        let all = lines("", Known::Listed(&branches), &[], "/ws/a", Mode::Mirror);
        assert_eq!(all.len(), 2);
        let some = lines("pay", Known::Listed(&branches), &[], "/ws/a", Mode::Mirror);
        assert_eq!(some, vec![Line::Mirror("origin/feat/pay".into())]);
        assert!(lines("", Known::Loading, &[], "/ws/a", Mode::Mirror).is_empty());
    }

    #[test]
    fn no_remote_branch_means_no_mirror_mode_and_a_new_name_is_created() {
        let branches = [local("main", None)];
        let list = lines(
            "feat/new",
            Known::Listed(&branches),
            &[],
            "/ws/a",
            Mode::Branches,
        );
        assert_eq!(list, vec![Line::Create("feat/new".into())]);
        assert_eq!(list[0].label(), "Create branch 'feat/new' here");
    }
}
