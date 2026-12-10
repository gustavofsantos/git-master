//! The rows of the Branches page: which branches it lists and in what order. Pure, so the
//! rules are tested on their own.
//!
//! The page lists the local or the remote branches. The branch checked out comes first, then
//! the names without a prefix, then each prefix (`feature/`, `fix/`) under its heading, with
//! how many branches it holds. The filter keeps the names that match it as the palette does.

use gm_schema::BranchEntry;

use crate::fuzzy;

/// One row of the page's list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PageRow<'a> {
    /// The heading of a prefix, such as `feature/`, and how many branches it holds.
    Group {
        prefix: String,
        count: usize,
    },
    Branch(&'a BranchEntry),
}

/// The rows for `branches`: the remote ones when `remote`, else the local ones, kept by
/// `query`.
#[must_use]
pub fn rows<'a>(branches: &'a [BranchEntry], remote: bool, query: &str) -> Vec<PageRow<'a>> {
    let kept: Vec<&BranchEntry> = branches
        .iter()
        .filter(|branch| branch.is_remote == remote)
        .filter(|branch| fuzzy::fuzzy_match(query, &branch.name).is_some())
        .collect();
    let mut rows: Vec<PageRow<'a>> = kept
        .iter()
        .filter(|branch| branch.is_current)
        .map(|branch| PageRow::Branch(branch))
        .collect();
    let others = || kept.iter().filter(|branch| !branch.is_current);
    rows.extend(
        others()
            .filter(|branch| prefix(&branch.name).is_none())
            .map(|branch| PageRow::Branch(branch)),
    );
    let mut prefixes: Vec<&str> = others().filter_map(|branch| prefix(&branch.name)).collect();
    prefixes.sort_unstable();
    prefixes.dedup();
    for group in prefixes {
        let members: Vec<&&BranchEntry> = others()
            .filter(|branch| prefix(&branch.name) == Some(group))
            .collect();
        rows.push(PageRow::Group {
            prefix: format!("{group}/"),
            count: members.len(),
        });
        rows.extend(members.into_iter().map(|branch| PageRow::Branch(branch)));
    }
    rows
}

/// The part of `name` before its first `/`, when it has one.
fn prefix(name: &str) -> Option<&str> {
    name.split_once('/').map(|(head, _)| head)
}

/// How far a branch is from its upstream, as the row shows it: `↑2 ↓5`, `↑2`, `↓5` or nothing.
#[must_use]
pub fn distance(ahead: u32, behind: u32) -> String {
    match (ahead, behind) {
        (0, 0) => String::new(),
        (ahead, 0) => format!("↑{ahead}"),
        (0, behind) => format!("↓{behind}"),
        (ahead, behind) => format!("↑{ahead} ↓{behind}"),
    }
}

/// How long ago the tip was committed, short enough for the row: `12m`, `3h`, `2d`, `1w`,
/// `4mo`, `2y`.
#[must_use]
pub fn short_age(now: i64, then: i64) -> String {
    const MINUTE: i64 = 60;
    const HOUR: i64 = 60 * MINUTE;
    const DAY: i64 = 24 * HOUR;
    const WEEK: i64 = 7 * DAY;
    const MONTH: i64 = 30 * DAY;
    const YEAR: i64 = 365 * DAY;
    let age = (now - then).max(0);
    if age < HOUR {
        format!("{}m", (age / MINUTE).max(1))
    } else if age < DAY {
        format!("{}h", age / HOUR)
    } else if age < WEEK {
        format!("{}d", age / DAY)
    } else if age < MONTH {
        format!("{}w", age / WEEK)
    } else if age < YEAR {
        format!("{}mo", age / MONTH)
    } else {
        format!("{}y", age / YEAR)
    }
}

/// What Checkout Branch will do, or why it cannot run, and whether it is the reason.
#[must_use]
pub fn checkout_consequence(branch: &BranchEntry, uncommitted: usize) -> (String, bool) {
    if branch.is_current {
        return ("You are on this branch.".to_owned(), true);
    }
    let base = if branch.is_remote {
        "Creates a local branch that tracks it."
    } else {
        ""
    };
    let files = match uncommitted {
        0 => String::new(),
        1 => "Your uncommitted file comes along.".to_owned(),
        n => format!("Your {n} uncommitted files come along."),
    };
    let text = match (base.is_empty(), files.is_empty()) {
        (true, true) => format!("Switches this window to {}.", branch.name),
        (false, true) => base.to_owned(),
        (true, false) => files,
        (false, false) => format!("{base} {files}"),
    };
    (text, false)
}

/// What a worktree row says in its Changes column: `clean`, `1 file`, `3 files`, or nothing when
/// they were not counted. `warn` is set when files wait to be committed.
#[must_use]
pub fn worktree_changes(changes: Option<u32>) -> Option<(String, bool)> {
    match changes? {
        0 => Some(("clean".to_owned(), false)),
        1 => Some(("1 file".to_owned(), true)),
        count => Some((format!("{count} files"), true)),
    }
}

/// `path` with the home folder written `~`, as the inspector shows it: `~/code/wt`. A path
/// outside the home folder is kept as it is.
#[must_use]
pub fn home_relative(path: &str, home: Option<&str>) -> String {
    let Some(home) = home
        .map(|home| home.trim_end_matches('/'))
        .filter(|h| !h.is_empty())
    else {
        return path.to_owned();
    };
    match path.strip_prefix(home) {
        Some("") => "~".to_owned(),
        Some(rest) if rest.starts_with('/') => format!("~{rest}"),
        _ => path.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn branch(name: &str, remote: bool, current: bool) -> BranchEntry {
        BranchEntry {
            tip_subject: None,
            tip_time: None,
            ahead: 0,
            behind: 0,
            compared_with: None,
            recent: Vec::new(),
            name: name.into(),
            is_remote: remote,
            is_current: current,
            upstream: None,
            author_email: None,
        }
    }

    fn names(rows: &[PageRow<'_>]) -> Vec<String> {
        rows.iter()
            .map(|row| match row {
                PageRow::Group { prefix, count } => format!("{prefix} {count}"),
                PageRow::Branch(branch) => branch.name.clone(),
            })
            .collect()
    }

    #[test]
    fn the_current_branch_comes_first_then_plain_names_then_each_prefix() {
        let branches = [
            branch("fix/b", false, false),
            branch("feature/a", false, false),
            branch("main", false, false),
            branch("feature/review", false, true),
            branch("feature/c", false, false),
            branch("origin/main", true, false),
        ];
        assert_eq!(
            names(&rows(&branches, false, "")),
            [
                "feature/review",
                "main",
                "feature/ 2",
                "feature/a",
                "feature/c",
                "fix/ 1",
                "fix/b"
            ]
        );
    }

    #[test]
    fn remote_branches_are_their_own_list() {
        let branches = [
            branch("main", false, true),
            branch("origin/main", true, false),
        ];
        assert_eq!(
            names(&rows(&branches, true, "")),
            ["origin/ 1", "origin/main"]
        );
    }

    #[test]
    fn the_filter_keeps_matching_names() {
        let branches = [
            branch("main", false, false),
            branch("feature/ledger", false, false),
        ];
        assert_eq!(
            names(&rows(&branches, false, "ledg")),
            ["feature/ 1", "feature/ledger"]
        );
    }

    #[test]
    fn the_distance_shows_only_what_is_not_zero() {
        assert_eq!(distance(0, 0), "");
        assert_eq!(distance(2, 0), "↑2");
        assert_eq!(distance(0, 5), "↓5");
        assert_eq!(distance(2, 5), "↑2 ↓5");
    }

    #[test]
    fn the_age_is_short() {
        assert_eq!(short_age(1_000, 1_000), "1m");
        assert_eq!(short_age(12 * 60, 0), "12m");
        assert_eq!(short_age(3 * 3600, 0), "3h");
        assert_eq!(short_age(2 * 86_400, 0), "2d");
        assert_eq!(short_age(8 * 86_400, 0), "1w");
        assert_eq!(short_age(400 * 86_400, 0), "1y");
    }

    #[test]
    fn checkout_says_what_comes_along_or_why_not() {
        let current = branch("main", false, true);
        assert_eq!(
            checkout_consequence(&current, 0),
            ("You are on this branch.".to_owned(), true)
        );
        let other = branch("feature/x", false, false);
        assert_eq!(
            checkout_consequence(&other, 0).0,
            "Switches this window to feature/x."
        );
        assert_eq!(
            checkout_consequence(&other, 3).0,
            "Your 3 uncommitted files come along."
        );
        let remote = branch("origin/x", true, false);
        assert_eq!(
            checkout_consequence(&remote, 1).0,
            "Creates a local branch that tracks it. Your uncommitted file comes along."
        );
    }

    #[test]
    fn a_worktree_row_says_whether_its_files_wait_to_be_committed() {
        assert_eq!(worktree_changes(None), None);
        assert_eq!(worktree_changes(Some(0)), Some(("clean".to_owned(), false)));
        assert_eq!(worktree_changes(Some(1)), Some(("1 file".to_owned(), true)));
        assert_eq!(
            worktree_changes(Some(3)),
            Some(("3 files".to_owned(), true))
        );
    }

    #[test]
    fn a_path_in_the_home_folder_is_written_from_tilde() {
        let home = Some("/home/u");
        assert_eq!(home_relative("/home/u/code/wt", home), "~/code/wt");
        assert_eq!(home_relative("/home/u", home), "~");
        assert_eq!(home_relative("/home/user2/wt", home), "/home/user2/wt");
        assert_eq!(home_relative("/tmp/wt", home), "/tmp/wt");
        assert_eq!(home_relative("/tmp/wt", None), "/tmp/wt");
    }
}
