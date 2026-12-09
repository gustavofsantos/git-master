//! `gitmaster review …` (docs/reference/cli.md, "Review") against real repositories in temporary
//! directories: comments shared by the worktrees of a clone, placed again in each checkout's copy
//! of the file, named by member from a workspace's root, and the person's decisions.

use std::path::{Path, PathBuf};
use std::process::Command as Process;

use gm_core::git::SubprocessGit;
use gm_core::review_cli::{self, Env};

fn git_in(dir: &Path, args: &[&str]) -> String {
    let output = Process::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

/// The first line of the CSV output.
const HEAD: &str = "id,status,path,start_line,end_line,outdated,author,replies,severity,body\n";

const LEDGER: &str = "fn total() {\n    let sum = items.unwrap();\n    sum\n}\n";

struct Scratch {
    base: tempfile::TempDir,
}

impl Scratch {
    fn new() -> Self {
        Self {
            base: tempfile::tempdir().unwrap(),
        }
    }

    fn path(&self) -> PathBuf {
        self.base.path().canonicalize().unwrap()
    }

    /// A repository `<base>/<name>` on `main` with `src/ledger.rs` committed.
    fn repo(&self, name: &str) -> PathBuf {
        let repo = self.path().join(name);
        std::fs::create_dir_all(repo.join("src")).unwrap();
        git_in(&repo, &["init", "-q", "-b", "main"]);
        std::fs::write(repo.join("src/ledger.rs"), LEDGER).unwrap();
        git_in(&repo, &["add", "."]);
        git_in(&repo, &["commit", "-q", "-m", "init"]);
        repo
    }
}

/// Runs `gitmaster review <words>` in `cwd`, as `agent` when given.
fn review(cwd: &Path, agent: Option<&str>, words: &[&str], stdin: &str) -> (i32, String, String) {
    let words: Vec<String> = words.iter().map(|w| (*w).to_owned()).collect();
    let env = Env {
        cwd: cwd.to_path_buf(),
        agent: agent.map(str::to_owned),
        now: 1_700_000_000,
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = review_cli::run(&words, &env, &mut stdin.as_bytes(), &mut out, &mut err);
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

/// Runs it as the person and asserts success; returns the standard output.
fn ok(cwd: &Path, words: &[&str]) -> String {
    let (code, out, err) = review(cwd, None, words, "");
    assert_eq!(code, 0, "review {words:?} failed: {err}");
    out
}

#[test]
fn a_comment_written_in_one_worktree_shows_in_another_at_its_own_lines() {
    let s = Scratch::new();
    let repo = s.repo("app");
    let other = s.path().join("app-feature");
    git_in(
        &repo,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "feature",
            other.to_str().unwrap(),
        ],
    );
    assert_eq!(
        ok(
            &repo,
            &["add", "src/ledger.rs", "2", "Return an error here."]
        ),
        "1\n"
    );
    // The feature worktree moved the line down by two.
    std::fs::write(
        other.join("src/ledger.rs"),
        format!("// Totals.\n\n{LEDGER}"),
    )
    .unwrap();
    assert_eq!(
        ok(&other, &["list"]),
        format!("{HEAD}1,open,src/ledger.rs,4,4,false,human,0,,Return an error here.\n")
    );
    assert_eq!(
        ok(&repo, &["list"]),
        format!("{HEAD}1,open,src/ledger.rs,2,2,false,human,0,,Return an error here.\n")
    );
    // Nothing went into either working tree.
    assert_eq!(git_in(&repo, &["status", "--porcelain"]), "");
    assert!(
        PathBuf::from(git_in(&repo, &["rev-parse", "--absolute-git-dir"]))
            .join("gitmaster/review/comments.json")
            .is_file()
    );
}

#[test]
fn a_changed_comment_sits_between_its_neighbors_and_without_them_is_outdated() {
    let s = Scratch::new();
    let repo = s.repo("app");
    ok(&repo, &["add", "src/ledger.rs", "2-3", "Unwrap panics."]);
    // Done as asked: the lines changed, the lines around them did not.
    std::fs::write(repo.join("src/ledger.rs"), "fn total() {\n    0\n}\n").unwrap();
    assert_eq!(
        ok(&repo, &["list"]),
        format!("{HEAD}1,open,src/ledger.rs,2,2,false,human,0,,Unwrap panics.\n")
    );
    let json: serde_json::Value =
        serde_json::from_str(&ok(&repo, &["show", "1", "--format", "json"])).unwrap();
    assert_eq!(json["changed"], true);
    assert_eq!(json["start_line"], 2);
    assert!(ok(&repo, &["show", "1"]).starts_with("1 open src/ledger.rs:2 (changed) by human\n"));
    // Nothing of it is left.
    std::fs::write(
        repo.join("src/ledger.rs"),
        "pub fn sum() -> u8 {\n    0\n}\n",
    )
    .unwrap();
    assert_eq!(
        ok(&repo, &["list"]),
        format!("{HEAD}1,open,src/ledger.rs,,,true,human,0,,Unwrap panics.\n")
    );
    let json: serde_json::Value =
        serde_json::from_str(&ok(&repo, &["show", "1", "--format", "json"])).unwrap();
    assert_eq!(json["outdated"], true);
    assert_eq!(json["changed"], false);
    assert_eq!(json["start_line"], serde_json::Value::Null);
    assert_eq!(json["written_on"]["start_line"], 2);
    assert_eq!(json["written_on"]["branch"], "main");
    assert_eq!(
        json["anchor_text"],
        "    let sum = items.unwrap();\n    sum"
    );
}

#[test]
fn an_agent_handles_and_the_person_resolves() {
    let s = Scratch::new();
    let repo = s.repo("app");
    ok(
        &repo,
        &["add", "src/ledger.rs", "2", "Return an error here."],
    );
    let (code, out, _) = review(
        &repo,
        Some("claude"),
        &["handle", "1", "-"],
        "Returned LedgerError::Empty.\n",
    );
    assert_eq!(code, 0);
    assert_eq!(
        out,
        format!("{HEAD}1,handled,src/ledger.rs,2,2,false,human,1,,Return an error here.\n")
    );
    let (code, _, err) = review(&repo, Some("claude"), &["resolve", "1"], "");
    assert_eq!(code, 1);
    assert!(err.contains("only the person resolves"), "{err}");
    // The person's reply sends it back to the agent.
    ok(&repo, &["reply", "1", "Also the caller."]);
    assert_eq!(ok(&repo, &["list", "--status", "open"]).lines().count(), 2);
    ok(&repo, &["resolve", "1"]);
    assert_eq!(ok(&repo, &["list"]), HEAD);
    assert_eq!(ok(&repo, &["list", "--status", "all"]).lines().count(), 2);
    let (code, _, err) = review(&repo, Some("claude"), &["reply", "1", "?"], "");
    assert_eq!(code, 1);
    assert!(err.contains("resolved"), "{err}");
    let json: serde_json::Value =
        serde_json::from_str(&ok(&repo, &["list", "--status", "all", "--format", "json"])).unwrap();
    let replies = json[0]["replies"].as_array().unwrap();
    assert_eq!(replies[0]["author"], "agent:claude");
    assert_eq!(replies[0]["body"], "Returned LedgerError::Empty.");
    assert_eq!(replies[1]["author"], "human");
}

#[test]
fn csv_quotes_a_text_with_commas_quotes_or_line_breaks() {
    let s = Scratch::new();
    let repo = s.repo("app");
    let (code, _, err) = review(
        &repo,
        None,
        &["add", "src/ledger.rs", "2", "-"],
        "Use \"?\", not unwrap,\nhere.\n",
    );
    assert_eq!(code, 0, "{err}");
    assert_eq!(
        ok(&repo, &["list"]),
        format!(
            "{HEAD}1,open,src/ledger.rs,2,2,false,human,0,,\"Use \"\"?\"\", not unwrap,\nhere.\"\n"
        )
    );
}

#[test]
fn wrong_input_is_refused_with_the_reason() {
    let s = Scratch::new();
    let repo = s.repo("app");
    let (code, _, err) = review(&repo, None, &["add", "src/ledger.rs", "9", "x"], "");
    assert_eq!(code, 1);
    assert!(err.contains("has 4 lines"), "{err}");
    let (code, _, _) = review(&repo, None, &["add", "src/ledger.rs", "x", "y"], "");
    assert_eq!(code, 2);
    let (code, _, err) = review(&repo, None, &["add", "src/ledger.rs", "1", " "], "");
    assert_eq!(code, 1);
    assert!(err.contains("empty"), "{err}");
    let (code, _, err) = review(&repo, None, &["show", "4"], "");
    assert_eq!(code, 1);
    assert!(err.contains("no review comment 4"), "{err}");
    let (code, _, _) = review(&repo, Some("not valid"), &["reply", "1", "x"], "");
    assert_eq!(code, 2);
    let (code, _, err) = review(&repo, None, &[], "");
    assert_eq!(code, 2);
    assert!(err.contains("usage: gitmaster review"), "{err}");
}

#[test]
fn from_a_workspace_root_members_comments_are_named_by_member() {
    let s = Scratch::new();
    let billing = s.repo("billing");
    let identity = s.path().join("identity.gitconfig");
    std::fs::write(
        &identity,
        "[user]\n\tname = t\n\temail = t@t\n[commit]\n\tgpgsign = false\n",
    )
    .unwrap();
    let git = SubprocessGit {
        global_config: Some(identity.clone()),
        ..SubprocessGit::default()
    };
    let workspace = |words: &[&str]| {
        let words: Vec<String> = words.iter().map(|w| (*w).to_owned()).collect();
        let env = gm_core::worktree_cli::Env {
            cwd: s.path(),
            home: Some(s.path().join("home")),
            worktrees_home: None,
        };
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = gm_core::workspace_cli::run_with(
            &words,
            &env,
            &git,
            Some(&identity),
            &mut &b""[..],
            &mut out,
            &mut err,
        );
        assert_eq!(code, 0, "{}", String::from_utf8_lossy(&err));
    };
    let root = s.path().join("ws");
    workspace(&["create", "pay", "--root", root.to_str().unwrap()]);
    let ws = root.join("pay");
    workspace(&[
        "add",
        billing.to_str().unwrap(),
        "fix",
        "--workspace",
        ws.to_str().unwrap(),
    ]);

    assert_eq!(
        ok(&ws, &["add", "billing/src/ledger.rs", "2", "Check this."]),
        "billing/1\n"
    );
    assert_eq!(
        ok(&ws, &["list"]),
        format!("{HEAD}billing/1,open,billing/src/ledger.rs,2,2,false,human,0,,Check this.\n")
    );
    // The member is a worktree of the clone: the clone's own checkout sees the comment too.
    assert_eq!(
        ok(&billing, &["list"]),
        format!("{HEAD}1,open,src/ledger.rs,2,2,false,human,0,,Check this.\n")
    );
    ok(&ws, &["resolve", "billing/1"]);
    assert_eq!(ok(&ws, &["list", "--path", "billing/src"]), HEAD);
    let (code, _, err) = review(&ws, None, &["show", "nobody/1"], "");
    assert_eq!(code, 1);
    assert!(err.contains("no workspace member 'nobody'"), "{err}");
}

#[test]
fn the_review_message_belongs_to_a_branch_and_every_worktree_reads_it() {
    let scratch = Scratch::new();
    let repo = scratch.repo("app");
    let other = scratch.path().join("app-topic");
    git_in(
        &repo,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "topic",
            other.to_str().unwrap(),
        ],
    );
    assert_eq!(ok(&other, &["message"]), "");
    let (code, _, err) = review(
        &other,
        Some("claude"),
        &["message", "Mind the rounding."],
        "",
    );
    assert_eq!(code, 1, "an agent does not write it");
    assert!(err.contains("only the person"), "{err}");
    let (code, _, _) = review(&other, None, &["message", "-"], "  Mind the rounding.\n");
    assert_eq!(code, 0);
    assert_eq!(ok(&other, &["message"]), "Mind the rounding.\n");
    assert_eq!(ok(&repo, &["message"]), "", "main has none");
    assert_eq!(
        ok(&repo, &["message", "--branch", "topic"]),
        "Mind the rounding.\n"
    );
    ok(&repo, &["message", "--branch", "topic", "--clear"]);
    assert_eq!(ok(&other, &["message"]), "");
    let (code, _, _) = review(&repo, None, &["message", "a", "b"], "");
    assert_eq!(code, 2);
}
