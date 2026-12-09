//! Agent reviewers (docs/reference/cli.md, "Reviewers and verdicts"): narrow points of view a
//! coding agent reviews a change from, such as "can this process a payment twice?", and the
//! verdict a review gives the change as a whole.
//!
//! Reviews by agents are ordinary reviews: what an agent finds is a review comment on the lines,
//! by the agent, with a severity. What this adds is the reviewers' instructions, each a Markdown
//! file `<name>.md` in the repository's common Git directory (`paths::reviewers_dir`), and the
//! verdict: Pass, Attention or Risk with a summary, kept in the review store with the comments.
//! The person's coding agent runs a review: the app never starts an agent nor calls a model.
//!
//! A verdict records the change it judged (`ReviewSnapshot`): the working tree's content and the
//! commit where the branch left its base. It judged the change the working tree holds now when
//! both are the same (`ReviewSnapshot::same_change`); otherwise it is outdated. Verdicts only
//! inform: nothing is blocked by them.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use gm_schema::{BranchEntry, ReviewSnapshot, ReviewStore, ReviewVerdict, Reviewer, VerdictStatus};

use crate::review::Author;

/// The longest reviewer name, in characters.
pub const NAME_LIMIT: usize = 40;
/// The longest reviewer file, in bytes.
pub const REVIEWER_LIMIT: usize = 64 * 1024;
/// The longest summary, in characters.
pub const SUMMARY_LIMIT: usize = 4_000;

/// Fails unless `name` names a reviewer: 1 to 40 of `a-z`, `0-9` and `-`, not starting with `-`.
pub fn check_name(name: &str) -> Result<(), String> {
    let valid = (1..=NAME_LIMIT).contains(&name.len())
        && !name.starts_with('-')
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if valid {
        Ok(())
    } else {
        Err(format!(
            "'{name}' is not a reviewer name: use 1 to {NAME_LIMIT} of a-z, 0-9 and '-', such as duplicate-processing"
        ))
    }
}

/// The reviewer a file defines: its `title` and `description` from the front matter, if any. A
/// reviewer without a title is called by its name.
#[must_use]
pub fn parse_reviewer(name: &str, text: &str) -> Reviewer {
    let mut title = None;
    let mut description = None;
    let mut lines = text.lines();
    if lines.next().is_some_and(|line| line.trim_end() == "---") {
        for line in lines {
            if line.trim_end() == "---" {
                break;
            }
            let Some((key, value)) = line.split_once(':') else {
                continue;
            };
            let value = value.trim().trim_matches('"').trim();
            if value.is_empty() {
                continue;
            }
            match key.trim() {
                "title" => title = Some(value.to_owned()),
                "description" => description = Some(value.to_owned()),
                _ => {}
            }
        }
    }
    Reviewer {
        name: name.to_owned(),
        title: title.unwrap_or_else(|| name.to_owned()),
        description: description.unwrap_or_default(),
    }
}

/// The reviewers of a repository, defined in the folder `paths::reviewers_dir` gives.
#[derive(Clone, Debug)]
pub struct Reviewers {
    dir: PathBuf,
}

impl Reviewers {
    /// The reviewers of the repository whose common Git directory is `common_dir`.
    #[must_use]
    pub fn of(common_dir: &Path) -> Self {
        Self {
            dir: crate::paths::reviewers_dir(common_dir),
        }
    }

    fn file(&self, name: &str) -> PathBuf {
        self.dir.join(format!("{name}.md"))
    }

    /// Every reviewer, by name; none when the folder does not exist. A file whose name is not a
    /// reviewer name is left out.
    pub fn list(&self) -> Result<Vec<Reviewer>, String> {
        let entries = match fs::read_dir(&self.dir) {
            Ok(entries) => entries,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(format!("cannot read {}: {error}", self.dir.display())),
        };
        let mut names: Vec<String> = entries
            .filter_map(Result::ok)
            .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
            .filter_map(|entry| {
                let name = entry.file_name().to_str()?.strip_suffix(".md")?.to_owned();
                check_name(&name).is_ok().then_some(name)
            })
            .collect();
        names.sort();
        names
            .into_iter()
            .map(|name| self.text(&name).map(|text| parse_reviewer(&name, &text)))
            .collect()
    }

    /// The text of reviewer `name`.
    pub fn text(&self, name: &str) -> Result<String, String> {
        check_name(name)?;
        let path = self.file(name);
        fs::read_to_string(&path).map_err(|error| match error.kind() {
            ErrorKind::NotFound => format!("there is no reviewer '{name}'"),
            _ => format!("cannot read {}: {error}", path.display()),
        })
    }

    /// Writes reviewer `name`. An existing one is replaced only when `replace` is set.
    pub fn write(&self, name: &str, text: &str, replace: bool) -> Result<Reviewer, String> {
        check_name(name)?;
        if text.trim().is_empty() {
            return Err("the reviewer is empty".to_owned());
        }
        if text.len() > REVIEWER_LIMIT {
            return Err(format!(
                "the reviewer is longer than {REVIEWER_LIMIT} bytes"
            ));
        }
        let path = self.file(name);
        if !replace && path.exists() {
            return Err(format!(
                "there is a reviewer '{name}' already: pass --replace to change it"
            ));
        }
        fs::create_dir_all(&self.dir)
            .map_err(|error| format!("cannot create {}: {error}", self.dir.display()))?;
        let temp = self.dir.join(format!(".{name}.md.tmp"));
        let mut text = text.trim_end().to_owned();
        text.push('\n');
        fs::write(&temp, &text)
            .and_then(|()| fs::rename(&temp, &path))
            .map_err(|error| format!("cannot write {}: {error}", path.display()))?;
        Ok(parse_reviewer(name, &text))
    }

    /// Removes reviewer `name`. Its verdicts and comments stay.
    pub fn remove(&self, name: &str) -> Result<(), String> {
        check_name(name)?;
        let path = self.file(name);
        fs::remove_file(&path).map_err(|error| match error.kind() {
            ErrorKind::NotFound => format!("there is no reviewer '{name}'"),
            _ => format!("cannot remove {}: {error}", path.display()),
        })
    }
}

/// Records `author`'s verdict as reviewer `reviewer` on the change of `snapshot`. It replaces the
/// reviewer's earlier verdict on the same branch.
pub fn record_verdict(
    store: &mut ReviewStore,
    reviewer: &str,
    author: &Author,
    status: VerdictStatus,
    summary: &str,
    snapshot: ReviewSnapshot,
    now: i64,
) -> Result<ReviewVerdict, String> {
    let summary = summary.trim();
    if summary.is_empty() {
        return Err("the summary is empty: say what was checked and what was found".to_owned());
    }
    if summary.chars().count() > SUMMARY_LIMIT {
        return Err(format!(
            "the summary is longer than {SUMMARY_LIMIT} characters"
        ));
    }
    let verdict = ReviewVerdict {
        reviewer: reviewer.to_owned(),
        author: author.label(),
        status,
        summary: summary.to_owned(),
        snapshot,
        created_at: now,
    };
    store.verdicts.retain(|old| {
        old.reviewer != verdict.reviewer || old.snapshot.branch != verdict.snapshot.branch
    });
    store.verdicts.push(verdict.clone());
    Ok(verdict)
}

/// The verdicts on `branch`, by reviewer.
#[must_use]
pub fn of_branch<'a>(
    verdicts: &'a [ReviewVerdict],
    branch: Option<&str>,
) -> Vec<&'a ReviewVerdict> {
    let mut out: Vec<&ReviewVerdict> = verdicts
        .iter()
        .filter(|verdict| verdict.snapshot.branch.as_deref() == branch)
        .collect();
    out.sort_by(|a, b| a.reviewer.cmp(&b.reviewer));
    out
}

/// Runs `git` the way the caller sets it up (`make`), and returns its output without the final
/// newline; `None` for the exit codes in `absent`, Git's way of saying there is no answer.
fn git_text(
    make: &dyn Fn() -> Command,
    args: &[&str],
    index: Option<&Path>,
    absent: &[i32],
) -> Result<Option<String>, String> {
    let mut command = make();
    command.args(args).stdin(Stdio::null());
    if let Some(index) = index {
        command.env("GIT_INDEX_FILE", index);
    }
    let output = command
        .output()
        .map_err(|error| format!("cannot run git: {error}"))?;
    if output.status.success() {
        return Ok(Some(
            String::from_utf8_lossy(&output.stdout)
                .trim_end_matches('\n')
                .to_owned(),
        ));
    }
    if output
        .status
        .code()
        .is_some_and(|code| absent.contains(&code))
    {
        return Ok(None);
    }
    let message = String::from_utf8_lossy(&output.stderr).trim().to_owned();
    Err(if message.is_empty() {
        format!("git {} failed", args.join(" "))
    } else {
        message
    })
}

/// The branches `branch::default_base` picks from, as `for-each-ref` lists them.
fn branch_entries(make: &dyn Fn() -> Command) -> Result<Vec<BranchEntry>, String> {
    let raw = git_text(
        make,
        &[
            "for-each-ref",
            "--format=%(refname)%00%(upstream:short)",
            "refs/heads",
            "refs/remotes",
        ],
        None,
        &[],
    )?
    .unwrap_or_default();
    Ok(raw
        .lines()
        .filter_map(|line| {
            let (name, upstream) = line.split_once('\0')?;
            let (name, is_remote) = match name.strip_prefix("refs/heads/") {
                Some(local) => (local, false),
                None => (name.strip_prefix("refs/remotes/")?, true),
            };
            if is_remote && name.ends_with("/HEAD") {
                return None;
            }
            Some(BranchEntry {
                name: name.to_owned(),
                is_remote,
                is_current: false,
                upstream: (!upstream.is_empty()).then(|| upstream.to_owned()),
                author_email: None,
                tip_subject: None,
                tip_time: None,
                ahead: 0,
                behind: 0,
                compared_with: None,
                recent: Vec::new(),
            })
        })
        .collect())
}

/// The change the checkout whose `git` commands `make` builds holds now: the branch and `HEAD`,
/// the merge base with the default base branch (the one the Changes page compares with), and the
/// tree of the working tree's content.
///
/// The tree is written through a copy of the checkout's index, so the real index is never
/// touched and Git's stat cache keeps it fast: `git add -A` into the copy, then `git write-tree`.
/// That writes objects into the repository's object store, never into the working tree.
pub fn snapshot(make: &dyn Fn() -> Command) -> Result<ReviewSnapshot, String> {
    let head = git_text(make, &["rev-parse", "--verify", "-q", "HEAD"], None, &[1])?;
    let branch = git_text(make, &["symbolic-ref", "--short", "-q", "HEAD"], None, &[1])?;
    let origin = git_text(
        make,
        &["symbolic-ref", "--short", "-q", "refs/remotes/origin/HEAD"],
        None,
        &[1, 128],
    )?;
    let base_ref = crate::branch::default_base(origin.as_deref(), &branch_entries(make)?)
        .map(|base| base.compared);
    let base = match (&base_ref, &head) {
        (Some(base_ref), Some(head)) => {
            git_text(make, &["merge-base", base_ref, head], None, &[1])?
        }
        _ => None,
    };
    let index = git_text(
        make,
        &["rev-parse", "--path-format=absolute", "--git-path", "index"],
        None,
        &[],
    )?
    .unwrap_or_default();
    let temp = tempfile::Builder::new()
        .prefix("gitmaster-snapshot-")
        .tempdir()
        .map_err(|error| format!("cannot create a temporary folder: {error}"))?;
    let copy = temp.path().join("index");
    match fs::copy(&index, &copy) {
        Ok(_) => {}
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => return Err(format!("cannot copy the index {index}: {error}")),
    }
    git_text(make, &["add", "-A", "--", "."], Some(&copy), &[])?;
    let tree = git_text(make, &["write-tree"], Some(&copy), &[])?.unwrap_or_default();
    Ok(ReviewSnapshot {
        branch,
        head,
        base_ref,
        base,
        tree,
    })
}

/// `snapshot` with plain `git` run in `root`, as the command line runs it.
pub fn snapshot_at(root: &Path) -> Result<ReviewSnapshot, String> {
    let root = root.to_owned();
    snapshot(&move || {
        let mut command = Command::new("git");
        command.arg("--no-optional-locks").current_dir(&root);
        command
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snap(tree: &str, branch: &str) -> ReviewSnapshot {
        ReviewSnapshot {
            branch: Some(branch.to_owned()),
            head: Some("h".into()),
            base_ref: Some("origin/main".into()),
            base: Some("b".into()),
            tree: tree.to_owned(),
        }
    }

    #[test]
    fn reviewer_names_are_plain_words() {
        assert!(check_name("duplicate-processing").is_ok());
        assert!(check_name("money2").is_ok());
        for bad in ["", "-x", "Money", "a b", "a_b", "../x", &"x".repeat(41)] {
            assert!(check_name(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_reviewer_reads_its_title_and_description_from_the_front_matter() {
        let text = "---\ntitle: Duplicate processing\ndescription: \"Can a job run twice?\"\n---\n\n# Scope\n";
        let reviewer = parse_reviewer("dup", text);
        assert_eq!(reviewer.title, "Duplicate processing");
        assert_eq!(reviewer.description, "Can a job run twice?");
        let bare = parse_reviewer("dup", "# Just text\ntitle: no\n");
        assert_eq!(bare.title, "dup");
        assert_eq!(bare.description, "");
    }

    #[test]
    fn reviewer_files_are_written_listed_and_removed() {
        let dir = tempfile::tempdir().unwrap();
        let reviewers = Reviewers::of(dir.path());
        assert!(reviewers.list().unwrap().is_empty());
        reviewers
            .write("money", "---\ntitle: Money\n---\nbody", false)
            .unwrap();
        reviewers.write("dup", "body", false).unwrap();
        assert!(reviewers.write("dup", "again", false).is_err());
        reviewers.write("dup", "again", true).unwrap();
        std::fs::write(
            crate::paths::reviewers_dir(dir.path()).join("Bad Name.md"),
            "x",
        )
        .unwrap();
        let names: Vec<String> = reviewers
            .list()
            .unwrap()
            .into_iter()
            .map(|s| s.name)
            .collect();
        assert_eq!(names, ["dup", "money"]);
        assert_eq!(reviewers.text("dup").unwrap(), "again\n");
        reviewers.remove("dup").unwrap();
        assert!(reviewers.text("dup").is_err());
        assert!(reviewers.remove("dup").is_err());
    }

    #[test]
    fn a_verdict_replaces_the_reviewers_last_one_on_the_branch() {
        let agent = Author::agent("coder/money").unwrap();
        let mut store = ReviewStore::default();
        let pass = VerdictStatus::Pass;
        assert!(
            record_verdict(
                &mut store,
                "money",
                &agent,
                pass,
                " ",
                snap("t", "topic"),
                1
            )
            .is_err()
        );
        record_verdict(
            &mut store,
            "money",
            &agent,
            pass,
            "Fine.",
            snap("t", "topic"),
            1,
        )
        .unwrap();
        record_verdict(
            &mut store,
            "money",
            &agent,
            pass,
            "Fine.",
            snap("t", "other"),
            1,
        )
        .unwrap();
        record_verdict(
            &mut store,
            "dup",
            &agent,
            pass,
            "Fine.",
            snap("t", "topic"),
            1,
        )
        .unwrap();
        let risk = VerdictStatus::Risk;
        let newer = record_verdict(
            &mut store,
            "money",
            &agent,
            risk,
            "Rounds.",
            snap("t2", "topic"),
            2,
        )
        .unwrap();
        assert_eq!(newer.author, "agent:coder/money");
        assert_eq!(store.verdicts.len(), 3);
        let topic = of_branch(&store.verdicts, Some("topic"));
        let names: Vec<&str> = topic.iter().map(|v| v.reviewer.as_str()).collect();
        assert_eq!(names, ["dup", "money"]);
        assert_eq!(topic[1].status, VerdictStatus::Risk);
    }

    #[test]
    fn the_same_change_is_the_same_content_on_the_same_base() {
        let a = snap("t1", "topic");
        let mut amended = a.clone();
        amended.head = Some("other".into());
        assert!(a.same_change(&amended));
        assert!(!a.same_change(&snap("t2", "topic")));
        let mut rebased = a.clone();
        rebased.base = Some("c".into());
        assert!(!a.same_change(&rebased));
    }
}
