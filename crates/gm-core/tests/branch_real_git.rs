//! Branch listing and checkout against real repositories in temporary
//! directories. The remote is a second repository on disk, cloned to get
//! `origin`.

use std::path::{Path, PathBuf};
use std::process::Command;

use gm_core::GitPort;
use gm_core::command_log::CommandLog;
use gm_core::git::SubprocessGit;
use gm_schema::BranchEntry;

fn git_in(dir: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .args([
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

fn write(dir: &Path, name: &str, content: &str) {
    std::fs::write(dir.join(name), content).unwrap();
}

fn current(dir: &Path) -> String {
    git_in(dir, &["branch", "--show-current"])
        .trim_end()
        .to_owned()
}

/// A repository with one commit on `main` holding `a.txt`.
fn origin_repo(dir: &Path) {
    git_in(dir, &["init", "-q", "-b", "main"]);
    write(dir, "a.txt", "one\n");
    git_in(dir, &["add", "."]);
    git_in(dir, &["commit", "-q", "-m", "init"]);
}

/// `origin` has `main` and `remote-only`. The clone, returned as its path,
/// has `main`, a local `wip`, and `origin/main` plus `origin/remote-only`.
fn fixture() -> (tempfile::TempDir, PathBuf) {
    let base = tempfile::tempdir().unwrap();
    let origin = base.path().join("origin");
    std::fs::create_dir(&origin).unwrap();
    origin_repo(&origin);
    git_in(&origin, &["branch", "remote-only"]);

    let clone = base.path().join("clone");
    let status = Command::new("git")
        .args(["clone", "-q"])
        .arg(&origin)
        .arg(&clone)
        .status()
        .unwrap();
    assert!(status.success());
    git_in(&clone, &["branch", "wip"]);
    git_in(&clone, &["fetch", "-q", "origin"]);
    (base, clone)
}

fn entry(name: &str, is_remote: bool, is_current: bool, upstream: Option<&str>) -> BranchEntry {
    BranchEntry {
        tip_subject: None,
        tip_time: None,
        ahead: 0,
        behind: 0,
        compared_with: None,
        recent: Vec::new(),
        name: name.into(),
        is_remote,
        is_current,
        upstream: upstream.map(str::to_owned),
        // Every commit in the fixtures is made by `t <t@t>`.
        author_email: Some("t@t".into()),
    }
}

/// The listing without what each test of it does not fix: the newest commits and the counts
/// against the default branch.
fn without_tips(mut branches: Vec<BranchEntry>) -> Vec<BranchEntry> {
    for branch in &mut branches {
        branch.tip_subject = None;
        branch.tip_time = None;
        branch.ahead = 0;
        branch.behind = 0;
        branch.compared_with = None;
        branch.recent.clear();
    }
    branches
}

fn logged_port() -> (SubprocessGit, CommandLog) {
    let log = CommandLog::default();
    let port = SubprocessGit {
        log: Some(log.clone()),
        ..SubprocessGit::default()
    };
    (port, log)
}

#[test]
fn lists_local_then_remote_branches_and_flags_the_current_one() {
    let (_base, clone) = fixture();

    let branches = without_tips(SubprocessGit::default().branches(&clone).unwrap());

    assert_eq!(
        branches,
        [
            entry("main", false, true, Some("origin/main")),
            entry("wip", false, false, None),
            entry("origin/main", true, false, None),
            entry("origin/remote-only", true, false, None),
        ]
    );
}

#[test]
fn switches_to_a_local_branch() {
    let (_base, clone) = fixture();

    SubprocessGit::default().checkout(&clone, "wip").unwrap();

    assert_eq!(current(&clone), "wip");
}

#[test]
fn a_remote_only_branch_gets_a_local_tracking_branch() {
    let (_base, clone) = fixture();

    SubprocessGit::default()
        .checkout(&clone, "origin/remote-only")
        .unwrap();

    assert_eq!(current(&clone), "remote-only");
    let upstream = git_in(
        &clone,
        &["rev-parse", "--abbrev-ref", "remote-only@{upstream}"],
    );
    assert_eq!(upstream.trim_end(), "origin/remote-only");
}

#[test]
fn a_remote_branch_with_a_local_namesake_switches_to_the_local_one() {
    let (_base, clone) = fixture();
    git_in(&clone, &["branch", "remote-only", "origin/main"]);

    SubprocessGit::default()
        .checkout(&clone, "origin/remote-only")
        .unwrap();

    assert_eq!(current(&clone), "remote-only");
    assert_eq!(
        git_in(&clone, &["rev-parse", "HEAD"]),
        git_in(&clone, &["rev-parse", "origin/main"])
    );
}

#[test]
fn a_refused_checkout_returns_git_error_and_leaves_head_alone() {
    let (_base, clone) = fixture();
    // `wip` changes a.txt; `main` gets an uncommitted change to the same file.
    git_in(&clone, &["switch", "-q", "wip"]);
    write(&clone, "a.txt", "wip\n");
    git_in(&clone, &["commit", "-q", "-am", "wip change"]);
    git_in(&clone, &["switch", "-q", "main"]);
    write(&clone, "a.txt", "dirty\n");

    let error = SubprocessGit::default()
        .checkout(&clone, "wip")
        .unwrap_err();

    assert!(error.0.contains("would be overwritten"), "{error}");
    assert_eq!(current(&clone), "main");
    assert_eq!(
        std::fs::read_to_string(clone.join("a.txt")).unwrap(),
        "dirty\n"
    );
    assert!(!clone.join(".git/index.lock").exists());
}

#[test]
fn a_name_starting_with_a_dash_is_rejected_before_git_runs() {
    let (_base, clone) = fixture();
    let (port, log) = logged_port();

    let error = port.checkout(&clone, "--detach").unwrap_err();

    assert!(error.0.contains("invalid branch name"), "{error}");
    assert_eq!(current(&clone), "main");
    assert!(log.entries().is_empty());
}

#[test]
fn an_empty_name_is_rejected() {
    let (_base, clone) = fixture();
    assert!(SubprocessGit::default().checkout(&clone, "").is_err());
}

#[test]
fn listing_records_nothing_and_checkout_is_logged_as_switch() {
    let (_base, clone) = fixture();
    let (port, log) = logged_port();

    port.branches(&clone).unwrap();
    assert!(log.entries().is_empty());

    port.checkout(&clone, "wip").unwrap();

    let entries = log.entries();
    assert_eq!(entries.len(), 1, "{entries:?}");
    assert_eq!(entries[0].args[0], "switch");
    assert!(entries[0].succeeded());
}

/// Writes an executable script from a child process. Writing it here and running it at once
/// races with other test threads' forks, which inherit the open file and make the exec fail
/// with "Text file busy" (ETXTBSY).
#[cfg(unix)]
fn write_script(path: &Path, text: &str) {
    use std::io::Write;
    let mut child = std::process::Command::new("sh")
        .args(["-c", "cat > \"$1\" && chmod 755 \"$1\"", "sh"])
        .arg(path)
        .stdin(std::process::Stdio::piped())
        .spawn()
        .expect("sh");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(text.as_bytes())
        .expect("write");
    assert!(child.wait().expect("wait").success());
}

#[cfg(unix)]
#[test]
fn checkout_runs_the_post_checkout_hook() {
    let (_base, clone) = fixture();
    let hook = clone.join(".git/hooks/post-checkout");
    write_script(
        &hook,
        "#!/bin/sh\ntouch \"$(git rev-parse --git-dir)/hook-ran\"\n",
    );

    SubprocessGit::default().checkout(&clone, "wip").unwrap();

    assert!(clone.join(".git/hook-ran").exists());
}

#[test]
fn each_branch_reports_the_author_of_its_tip_and_user_email_is_the_configured_one() {
    let base = tempfile::tempdir().unwrap();
    let dir = base.path();
    git_in(dir, &["init", "-q", "-b", "main"]);
    git_in(dir, &["config", "user.email", "me@example.com"]);
    write(dir, "a.txt", "one\n");
    git_in(dir, &["add", "."]);
    git_in(
        dir,
        &[
            "commit",
            "-q",
            "--author=Ana <ana@example.com>",
            "-m",
            "init",
        ],
    );
    git_in(dir, &["switch", "-q", "-c", "feature"]);
    write(dir, "a.txt", "two\n");
    git_in(
        dir,
        &[
            "commit",
            "-q",
            "--author=Bruno <Bruno@Example.com>",
            "-am",
            "feature",
        ],
    );

    let port = SubprocessGit::default();
    let branches = without_tips(port.branches(dir).unwrap());

    assert_eq!(
        branches,
        [
            BranchEntry {
                tip_subject: None,
                tip_time: None,
                ahead: 0,
                behind: 0,
                compared_with: None,
                recent: Vec::new(),
                name: "feature".into(),
                is_remote: false,
                is_current: true,
                upstream: None,
                author_email: Some("Bruno@Example.com".into()),
            },
            BranchEntry {
                tip_subject: None,
                tip_time: None,
                ahead: 0,
                behind: 0,
                compared_with: None,
                recent: Vec::new(),
                name: "main".into(),
                is_remote: false,
                is_current: false,
                upstream: None,
                author_email: Some("ana@example.com".into()),
            },
        ]
    );
    assert_eq!(
        port.user_email(dir).unwrap(),
        Some("me@example.com".to_owned())
    );
}

#[test]
fn each_branch_carries_its_newest_commits_and_how_far_it_is_from_the_default_branch() {
    let (_base, clone) = fixture();
    write(&clone, "b.txt", "local\n");
    git_in(&clone, &["add", "."]);
    git_in(&clone, &["commit", "-q", "-m", "local work"]);

    let branches = SubprocessGit::default().branches(&clone).unwrap();

    // The default branch is counted against its upstream.
    let main = branches.iter().find(|b| b.name == "main").unwrap();
    assert_eq!(main.tip_subject.as_deref(), Some("local work"));
    assert!(main.tip_time.is_some_and(|time| time > 0));
    assert_eq!((main.ahead, main.behind), (1, 0));
    assert_eq!(main.compared_with.as_deref(), Some("origin/main"));
    let subjects: Vec<&str> = main.recent.iter().map(|c| c.subject.as_str()).collect();
    assert_eq!(subjects, ["local work", "init"]);
    assert_eq!(main.recent[0].short_id.len(), 7);
    // Any other branch against the default branch, through its remote branch.
    let wip = branches.iter().find(|b| b.name == "wip").unwrap();
    assert_eq!((wip.ahead, wip.behind), (0, 0));
    assert_eq!(wip.compared_with.as_deref(), Some("main"));
}
