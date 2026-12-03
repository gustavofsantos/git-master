//! The changed files of a workspace's members in Changes › Uncommitted. Each member's files are
//! listed under its folder, as `member/path`, right after the member's own row, so the list groups
//! them under the member; the engine runs a command on such a path in the member's repository.
//! The commit composer commits where the selected file lives: in its member, or in the workspace
//! repository. Pure: the model and the window use what this computes.

use gm_schema::{MemberStatus, StatusEntry};

/// The workspace's entries and every member's, each member's path under its folder, ordered so a
/// member's files follow its row and the files of one folder stay together.
#[must_use]
pub(crate) fn merge(workspace: &[StatusEntry], members: &[MemberStatus]) -> Vec<StatusEntry> {
    let mut entries = workspace.to_vec();
    for member in members {
        let Some(status) = &member.status else {
            continue;
        };
        let prefix = format!("{}/", member.member.trim_end_matches('/'));
        entries.extend(status.entries.iter().map(|entry| {
            let mut entry = entry.clone();
            entry.path.insert_str(0, &prefix);
            if let Some(orig) = entry.orig_path.as_mut() {
                orig.insert_str(0, &prefix);
            }
            entry
        }));
    }
    // A `/` sorts before any other character, so `billing/x` comes right after `billing` and
    // before `billing.md`.
    entries.sort_by(|a, b| sort_key(&a.path).cmp(sort_key(&b.path)));
    entries
}

fn sort_key(path: &str) -> impl Iterator<Item = char> + '_ {
    path.chars().map(|c| if c == '/' { '\0' } else { c })
}

/// The member whose folder holds `path`, by its folder name. The member's own row, `billing`,
/// belongs to the workspace repository, which records its commit.
#[must_use]
pub(crate) fn member_of<'a>(path: &str, members: &'a [MemberStatus]) -> Option<&'a str> {
    members
        .iter()
        .map(|member| member.member.trim_end_matches('/'))
        .filter(|name| {
            path.len() > name.len() + 1
                && path.starts_with(name)
                && path.as_bytes()[name.len()] == b'/'
        })
        .max_by_key(|name| name.len())
}

/// How many files the commit would take: the staged files of `member`, or of the workspace
/// repository itself when `member` is `None`.
#[must_use]
pub(crate) fn staged_in(
    entries: &[StatusEntry],
    members: &[MemberStatus],
    member: Option<&str>,
) -> usize {
    entries
        .iter()
        .filter(|entry| entry.staged.is_some() && member_of(&entry.path, members) == member)
        .count()
}

/// The line over the commit button while it commits in a member: "Committing in billing".
#[must_use]
pub(crate) fn committing_in(member: &str) -> String {
    format!("Committing in {member}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use gm_schema::{BranchInfo, Change, RepoStatus};

    fn entry(path: &str, staged: bool) -> StatusEntry {
        StatusEntry {
            path: path.into(),
            orig_path: None,
            staged: staged.then_some(Change::Modified),
            unstaged: (!staged).then_some(Change::Modified),
            untracked: false,
            conflicted: false,
            submodule: None,
        }
    }

    fn member(name: &str, entries: Vec<StatusEntry>) -> MemberStatus {
        MemberStatus {
            member: name.into(),
            repo: format!("/src/{name}"),
            branch: Some("b".into()),
            follow: None,
            recorded: None,
            new_commits: 0,
            missing: false,
            status: Some(RepoStatus {
                root: format!("/w/{name}"),
                branch: BranchInfo::default(),
                entries,
            }),
            error: None,
        }
    }

    #[test]
    fn member_files_follow_the_member_row_under_its_folder() {
        let workspace = [entry("billing", false), entry("billing.md", false)];
        let mut renamed = entry("new.rs", true);
        renamed.orig_path = Some("old.rs".into());
        let members = [member("billing", vec![entry("src/a.rs", false), renamed])];
        let paths: Vec<_> = merge(&workspace, &members)
            .into_iter()
            .map(|entry| (entry.path, entry.orig_path))
            .collect();
        assert_eq!(
            paths,
            vec![
                ("billing".into(), None),
                ("billing/new.rs".into(), Some("billing/old.rs".into())),
                ("billing/src/a.rs".into(), None),
                ("billing.md".into(), None),
            ]
        );
    }

    #[test]
    fn a_path_belongs_to_the_member_whose_folder_holds_it() {
        let members = [member("billing", vec![]), member("billing/sub", vec![])];
        assert_eq!(member_of("billing/a.rs", &members), Some("billing"));
        assert_eq!(member_of("billing/sub/a.rs", &members), Some("billing/sub"));
        assert_eq!(member_of("billing", &members), None);
        assert_eq!(member_of("billing.md", &members), None);
        assert_eq!(member_of("notes.md", &members), None);
    }

    #[test]
    fn the_commit_counts_only_the_staged_files_of_its_repository() {
        let members = [member("billing", vec![])];
        let entries = [
            entry("notes.md", true),
            entry("billing/a.rs", true),
            entry("billing/b.rs", true),
            entry("billing/c.rs", false),
        ];
        assert_eq!(staged_in(&entries, &members, None), 1);
        assert_eq!(staged_in(&entries, &members, Some("billing")), 2);
        assert_eq!(committing_in("billing"), "Committing in billing");
    }
}
