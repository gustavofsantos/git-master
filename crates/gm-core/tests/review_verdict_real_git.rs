//! `gitmaster review change`, `verdict`, `verdicts`, `reviewer` and `add --severity`
//! (docs/reference/cli.md, "Reviewers and verdicts") against real repositories in temporary
//! directories: reviewers kept in `.git`, the change frozen with its uncommitted part, findings as
//! ordinary comments with a severity, and a verdict that goes outdated when the content changes
//! but not when only the commits do.

use std::path::{Path, PathBuf};
use std::process::Command as Process;

use gm_core::review_cli::{self, Env};
use serde_json::Value;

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

/// A repository on `topic`, one commit ahead of `main`, with `src/ledger.rs`.
fn repo(base: &Path) -> PathBuf {
    let repo = base.join("repo");
    std::fs::create_dir_all(repo.join("src")).unwrap();
    git_in(&repo, &["init", "-q", "-b", "main"]);
    std::fs::write(repo.join("README"), "hi\n").unwrap();
    git_in(&repo, &["add", "."]);
    git_in(&repo, &["commit", "-q", "-m", "init"]);
    git_in(&repo, &["checkout", "-q", "-b", "topic"]);
    std::fs::write(repo.join("src/ledger.rs"), "fn total() {}\n").unwrap();
    git_in(&repo, &["add", "."]);
    git_in(&repo, &["commit", "-q", "-m", "ledger"]);
    repo
}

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

const MONEY: &str = "---\ntitle: Money divergence\ndescription: Can totals disagree with the ledger?\n---\n\n## Point of view\nTotals.\n";

#[test]
fn reviewers_live_in_git_and_never_in_the_working_tree() {
    let base = tempfile::tempdir().unwrap();
    let repo = repo(&base.path().canonicalize().unwrap());
    let (code, out, err) = review(&repo, None, &["reviewer", "add", "money", "-"], MONEY);
    assert_eq!(code, 0, "{err}");
    assert_eq!(out, "money\n");
    assert!(repo.join(".git/gitmaster/reviewers/money.md").is_file());
    assert_eq!(git_in(&repo, &["status", "--porcelain"]), "");
    assert_eq!(
        review(&repo, None, &["reviewer", "add", "money", "x"], "").0,
        1
    );
    assert_eq!(
        review(&repo, None, &["reviewer", "add", "Bad Name", "x"], "").0,
        1
    );
    let (_, out, _) = review(&repo, None, &["reviewer", "list"], "");
    assert_eq!(
        out,
        "name,title,description\nmoney,Money divergence,Can totals disagree with the ledger?\n"
    );
    let (_, out, _) = review(&repo.join("src"), None, &["reviewer", "show", "money"], "");
    assert_eq!(out, MONEY);
    assert_eq!(
        review(&repo, None, &["reviewer", "remove", "money"], "").0,
        0
    );
    assert_eq!(review(&repo, None, &["reviewer", "show", "money"], "").0, 1);
    assert_eq!(review(&repo, None, &["reviewer"], "").0, 2);
}

#[test]
fn the_change_holds_the_uncommitted_part_and_leaves_the_index_alone() {
    let base = tempfile::tempdir().unwrap();
    let repo = repo(&base.path().canonicalize().unwrap());
    std::fs::write(repo.join("src/fee.rs"), "fn fee() -> f32 { 0.1 }\n").unwrap();
    let (code, out, err) = review(&repo, None, &["change"], "");
    assert_eq!(code, 0, "{err}");
    let change: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(change["branch"], "topic");
    assert_eq!(change["base_ref"], "main");
    assert_eq!(change["base"], git_in(&repo, &["rev-parse", "main"]));
    let paths: Vec<&str> = change["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["path"].as_str().unwrap())
        .collect();
    assert_eq!(paths, ["src/fee.rs", "src/ledger.rs"]);
    let diff = change["diff"].as_str().unwrap();
    let args: Vec<&str> = diff.split(' ').skip(1).collect();
    assert!(git_in(&repo, &args).contains("fn fee()"));
    assert_eq!(git_in(&repo, &["status", "--porcelain"]), "?? src/fee.rs");
}

#[test]
fn findings_are_comments_with_a_severity() {
    let base = tempfile::tempdir().unwrap();
    let repo = repo(&base.path().canonicalize().unwrap());
    let words = [
        "add",
        "src/ledger.rs",
        "1",
        "Rounds twice.",
        "--severity",
        "high",
    ];
    let (code, out, err) = review(&repo, Some("coder/money"), &words, "");
    assert_eq!(code, 0, "{err}");
    assert_eq!(out, "1\n");
    let (_, out, _) = review(&repo, None, &["list"], "");
    assert!(
        out.ends_with(
            "1,open,src/ledger.rs,1,1,false,agent:coder/money,0,high,Rounds twice.\n"
        ),
        "{out}"
    );
    let (_, out, _) = review(&repo, None, &["list", "--format", "json"], "");
    let listed: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(listed[0]["severity"], "high");
    let bad = ["add", "src/ledger.rs", "1", "x", "--severity", "huge"];
    assert_eq!(review(&repo, None, &bad, "").0, 2);
}

#[test]
fn a_verdict_stays_current_through_a_commit_of_the_same_content_and_goes_outdated_on_an_edit() {
    let base = tempfile::tempdir().unwrap();
    let repo = repo(&base.path().canonicalize().unwrap());
    review(&repo, None, &["reviewer", "add", "money", "-"], MONEY);
    std::fs::write(repo.join("src/fee.rs"), "fn fee() -> f32 { 0.1 }\n").unwrap();
    let agent = Some("coder/money");
    // An unknown reviewer is refused, and so is an empty summary.
    let unknown = ["verdict", "risk", "Fees use f32.", "--reviewer", "mony"];
    assert_eq!(review(&repo, agent, &unknown, "").0, 1);
    let empty = ["verdict", "risk", "-", "--reviewer", "money"];
    assert_eq!(review(&repo, agent, &empty, " \n").0, 1);
    let words = ["verdict", "risk", "Fees use f32.", "--reviewer", "money"];
    let (code, out, err) = review(&repo, agent, &words, "");
    assert_eq!(code, 0, "{err}");
    assert!(
        out.ends_with("money,risk,true,agent:coder/money,1700000000,Fees use f32.\n"),
        "{out}"
    );
    // A new commit of the same content keeps it current.
    git_in(&repo, &["add", "."]);
    git_in(&repo, &["commit", "-q", "-m", "fee"]);
    let (_, out, _) = review(&repo, None, &["verdicts"], "");
    assert!(out.contains("\nmoney,risk,true,"), "{out}");
    // Changing the content makes it outdated.
    std::fs::write(repo.join("src/fee.rs"), "fn fee() -> i64 { 10 }\n").unwrap();
    let (_, out, _) = review(&repo, None, &["verdicts", "--format", "json"], "");
    let listed: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(listed[0]["reviewer"], "money");
    assert_eq!(listed[0]["current"], false);
    // A verdict on the change a review started from records that change, not the one now.
    let (_, out, _) = review(&repo, None, &["change", "--format", "text"], "");
    let token = out
        .lines()
        .next()
        .unwrap()
        .strip_prefix("change: ")
        .unwrap()
        .to_owned();
    std::fs::write(repo.join("src/fee.rs"), "fn fee() -> i64 { 11 }\n").unwrap();
    let words = [
        "verdict",
        "pass",
        "Integer fees.",
        "--reviewer",
        "money",
        "--change",
        &token,
    ];
    let (_, out, _) = review(&repo, agent, &words, "");
    assert!(out.contains("\nmoney,pass,false,"), "{out}");
    // It replaced the earlier verdict; another branch has none.
    let (_, out, _) = review(&repo, None, &["verdicts", "--format", "json"], "");
    assert_eq!(
        serde_json::from_str::<Value>(&out)
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
        1
    );
    git_in(&repo, &["stash", "-q"]);
    git_in(&repo, &["checkout", "-q", "main"]);
    let (_, out, _) = review(&repo, None, &["verdicts"], "");
    assert_eq!(out, "reviewer,status,current,author,created_at,summary\n");
}

#[test]
fn without_a_reviewer_the_verdict_is_the_authors() {
    let base = tempfile::tempdir().unwrap();
    let repo = repo(&base.path().canonicalize().unwrap());
    let (code, out, err) = review(&repo, None, &["verdict", "pass", "Looks right."], "");
    assert_eq!(code, 0, "{err}");
    assert!(
        out.ends_with("human,pass,true,human,1700000000,Looks right.\n"),
        "{out}"
    );
    assert_eq!(review(&repo, None, &["verdict", "great", "x"], "").0, 2);
}
