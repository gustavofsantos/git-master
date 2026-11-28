//! The rows of the sidebar's branch tree. Pure: the view draws what this lists.
//!
//! The Branches section is the classic view: local, then remote, grouped by the prefix before
//! the first slash.

use gm_schema::BranchEntry;

/// A section of the sidebar that folds away under its header.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Branches,
    Worktrees,
    /// The workspaces under the root (D183).
    Workspaces,
}

/// Which sections are folded. When a window starts, Branches is open and the others are folded
/// (D184, UI redesign); the choice is kept for the window only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Folded {
    /// Indexed by `Section::index`.
    folded: [bool; 3],
}

impl Default for Folded {
    /// The state a new window starts in: Branches open, the others folded.
    fn default() -> Self {
        Self {
            folded: [false, true, true],
        }
    }
}

impl Section {
    fn index(self) -> usize {
        match self {
            Section::Branches => 0,
            Section::Worktrees => 1,
            Section::Workspaces => 2,
        }
    }
}

impl Folded {
    #[must_use]
    pub fn is_folded(self, section: Section) -> bool {
        self.folded[section.index()]
    }

    pub fn toggle(&mut self, section: Section) {
        let flag = &mut self.folded[section.index()];
        *flag = !*flag;
    }
}

/// One row of the tree. Every row is drawn at the same height.
#[derive(Debug, PartialEq, Eq)]
pub enum Row<'a> {
    Header(&'static str),
    /// A prefix such as `feature/`, above the branches that share it.
    Group(&'a str),
    Branch {
        branch: &'a BranchEntry,
        /// The name as drawn: without the group's prefix when under a group.
        label: &'a str,
        /// Levels of indent: one under a prefix group.
        indent: u32,
    },
}

/// The tree's rows for `branches`: the branches the filter kept, in the order listed, local
/// then remote. Empty until a listing has arrived. A header whose section has no branch left
/// is not drawn.
#[must_use]
pub fn rows<'a>(branches: &[&'a BranchEntry]) -> Vec<Row<'a>> {
    let mut rows = Vec::new();
    let local = branches.iter().copied().filter(|branch| !branch.is_remote);
    let remote = branches.iter().copied().filter(|branch| branch.is_remote);
    if branches.iter().any(|branch| !branch.is_remote) {
        rows.push(Row::Header("Local"));
        grouped(&mut rows, local);
    }
    if branches.iter().any(|branch| branch.is_remote) {
        rows.push(Row::Header("Remote"));
        grouped(&mut rows, remote);
    }
    rows
}

/// Appends `branches` with a `Group` row before each run of branches that share
/// a prefix. A name without a slash stays at the top level. The listing is
/// sorted by name, so the members of a group are already adjacent.
fn grouped<'a>(rows: &mut Vec<Row<'a>>, branches: impl Iterator<Item = &'a BranchEntry>) {
    let mut open: Option<&'a str> = None;
    for branch in branches {
        if let Some((prefix, rest)) = branch.name.split_once('/') {
            if open != Some(prefix) {
                rows.push(Row::Group(prefix));
                open = Some(prefix);
            }
            rows.push(Row::Branch {
                branch,
                label: rest,
                indent: 1,
            });
        } else {
            open = None;
            rows.push(Row::Branch {
                branch,
                label: &branch.name,
                indent: 0,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_window_starts_with_the_branches_open_and_the_rest_folded() {
        let folded = Folded::default();
        assert!(!folded.is_folded(Section::Branches));
        assert!(folded.is_folded(Section::Worktrees));
        assert!(folded.is_folded(Section::Workspaces));
    }

    #[test]
    fn toggling_a_section_opens_or_folds_only_that_section() {
        let mut folded = Folded::default();
        folded.toggle(Section::Worktrees);
        assert!(!folded.is_folded(Section::Worktrees));
        assert!(!folded.is_folded(Section::Branches));
        assert!(folded.is_folded(Section::Workspaces));
        folded.toggle(Section::Branches);
        assert!(folded.is_folded(Section::Branches));
        assert!(!folded.is_folded(Section::Worktrees));
    }

    fn branch(name: &str, remote: bool) -> BranchEntry {
        BranchEntry {
            name: name.to_owned(),
            is_remote: remote,
            is_current: false,
            upstream: None,
            author_email: None,
        }
    }

    /// The branches as the filter hands them over: all of them, in order.
    fn refs(all: &[BranchEntry]) -> Vec<&BranchEntry> {
        all.iter().collect()
    }

    /// The rows as short text, for comparing whole trees.
    fn texts(shown: &[Row<'_>]) -> Vec<String> {
        shown
            .iter()
            .map(|row| match row {
                Row::Header(title) => format!("# {title}"),
                Row::Group(prefix) => format!("{prefix}/"),
                Row::Branch { label, indent, .. } => {
                    format!("{}{label}", "  ".repeat(*indent as usize))
                }
            })
            .collect()
    }

    #[test]
    fn nothing_is_listed_before_a_listing_arrives() {
        assert!(rows(&[]).is_empty());
    }

    #[test]
    fn a_shared_prefix_is_grouped_and_remotes_come_last() {
        let all = [
            branch("feature/a", false),
            branch("feature/b", false),
            branch("main", false),
            branch("origin/main", true),
        ];
        assert_eq!(
            texts(&rows(&refs(&all))),
            [
                "# Local", "feature/", "  a", "  b", "main", "# Remote", "origin/", "  main"
            ]
        );
    }

    #[test]
    fn an_empty_remote_section_is_left_out() {
        let all = [branch("main", false)];
        assert!(!rows(&refs(&all)).contains(&Row::Header("Remote")));
    }

    #[test]
    fn a_filtered_out_group_leaves_no_header_behind() {
        let all = [
            branch("feature/a", false),
            branch("main", false),
            branch("origin/feature/a", true),
        ];
        // The filter kept `main` and the remote branch only.
        let kept = [&all[1], &all[2]];
        assert_eq!(
            texts(&rows(&kept)),
            ["# Local", "main", "# Remote", "origin/", "  feature/a"]
        );
        let local_gone = [&all[2]];
        assert_eq!(
            texts(&rows(&local_gone)),
            ["# Remote", "origin/", "  feature/a"]
        );
    }
}
