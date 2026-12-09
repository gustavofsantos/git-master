//! The review subcommands for agent reviewers (docs/reference/cli.md, "Reviewers and verdicts"):
//! `change` prints the change a review judges, `verdict` records what the review says of it as a
//! whole, `verdicts` reads them back, and `reviewer` keeps the reviewers' instructions. The
//! findings of a review are ordinary review comments (`review add --severity`). The rules are in
//! `reviewers`.

use std::io::{Read, Write};
use std::path::PathBuf;

use gm_schema::{ReviewSnapshot, ReviewVerdict, VerdictStatus};
use serde_json::{Value, json};

use crate::review::Store;
use crate::review_cli::{Env, author, base_dir, csv_field, git, git_maybe, text_of, toplevel};
use crate::reviewers::{self, Reviewers};
use crate::worktree_cli::{Args, Failure};

/// Git's empty tree, the base of a change on a branch with no base to compare with.
const EMPTY_TREE: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";

/// The repository a command works on: its working tree and its common Git directory.
struct Repo {
    root: PathBuf,
    common: PathBuf,
}

impl Repo {
    fn of(args: &Args, env: &Env) -> Result<Self, Failure> {
        let root = toplevel(&base_dir(args, env)?)?;
        let common = PathBuf::from(git(
            &root,
            &["rev-parse", "--path-format=absolute", "--git-common-dir"],
        )?);
        Ok(Self { root, common })
    }

    fn reviewers(&self) -> Reviewers {
        Reviewers::of(&self.common)
    }

    fn store(&self) -> Store {
        Store::of(&self.common)
    }

    fn snapshot(&self) -> Result<ReviewSnapshot, Failure> {
        reviewers::snapshot_at(&self.root).map_err(Failure::Run)
    }
}

fn format_of<'a>(args: &'a Args, allowed: &[&str], default: &'a str) -> Result<&'a str, Failure> {
    let format = args.option("format").unwrap_or(default);
    if allowed.contains(&format) {
        Ok(format)
    } else {
        Err(Failure::Usage(format!("unknown format '{format}'")))
    }
}

fn base_of(snapshot: &ReviewSnapshot) -> &str {
    snapshot.base.as_deref().unwrap_or(EMPTY_TREE)
}

/// `<base>..<tree>`: the change, as `change` prints it and `verdict --change` takes it.
fn change_token(snapshot: &ReviewSnapshot) -> String {
    format!("{}..{}", base_of(snapshot), snapshot.tree)
}

/// The command that prints the change a snapshot froze.
fn diff_command(snapshot: &ReviewSnapshot) -> String {
    format!("git diff {} {}", base_of(snapshot), snapshot.tree)
}

/// `change`: the change the working tree holds now, frozen, for a review to judge.
pub(crate) fn change(words: &[String], env: &Env, out: &mut dyn Write) -> Result<(), Failure> {
    let args = Args::parse(words, &["repo", "format"], &[])?;
    args.exactly(0, "no argument")?;
    let format = format_of(&args, &["json", "text"], "json")?;
    let repo = Repo::of(&args, env)?;
    let snapshot = repo.snapshot()?;
    let files: Vec<(String, String)> = git(
        &repo.root,
        &[
            "diff",
            "--name-status",
            "--no-renames",
            base_of(&snapshot),
            &snapshot.tree,
        ],
    )?
    .lines()
    .filter_map(|line| {
        let (status, path) = line.split_once('\t')?;
        Some((status.to_owned(), path.to_owned()))
    })
    .collect();
    if format == "text" {
        writeln!(out, "change: {}", change_token(&snapshot))?;
        writeln!(out, "diff: {}", diff_command(&snapshot))?;
        for (status, path) in &files {
            writeln!(out, "{status}\t{path}")?;
        }
        return Ok(());
    }
    let value = json!({
        "change": change_token(&snapshot),
        "branch": snapshot.branch,
        "head": snapshot.head,
        "base_ref": snapshot.base_ref,
        "base": snapshot.base,
        "tree": snapshot.tree,
        "diff": diff_command(&snapshot),
        "files": files.iter().map(|(status, path)| json!({ "status": status, "path": path })).collect::<Vec<_>>(),
    });
    writeln!(
        out,
        "{}",
        serde_json::to_string_pretty(&value).unwrap_or_default()
    )?;
    Ok(())
}

/// `verdict`: what the review says of the change as a whole.
pub(crate) fn verdict(
    words: &[String],
    env: &Env,
    stdin: &mut dyn Read,
    out: &mut dyn Write,
) -> Result<(), Failure> {
    let args = Args::parse(words, &["repo", "agent", "reviewer", "change"], &[])?;
    args.exactly(2, "a status (pass, attention or risk) and a summary")?;
    let author = author(&args, env)?;
    let word = &args.positional[0];
    let status = VerdictStatus::parse(word).ok_or_else(|| {
        Failure::Usage(format!(
            "unknown status '{word}': use pass, attention or risk"
        ))
    })?;
    let summary = text_of(&args.positional[1], stdin)?;
    let repo = Repo::of(&args, env)?;
    let reviewer = match args.option("reviewer") {
        Some(name) => {
            // A reviewer the repository does not define is a typo more often than not.
            repo.reviewers().text(name).map_err(Failure::Run)?;
            name.to_owned()
        }
        None => author.label(),
    };
    let now = repo.snapshot()?;
    let mut snapshot = now.clone();
    if let Some(token) = args.option("change") {
        let (base, tree) = token.split_once("..").ok_or_else(|| {
            Failure::Usage(format!(
                "'{token}' is not a change: pass the `change` that `gitmaster review change` printed"
            ))
        })?;
        snapshot.base = (base != EMPTY_TREE).then(|| base.to_owned());
        tree.clone_into(&mut snapshot.tree);
    }
    let verdict = repo
        .store()
        .update(|store| {
            reviewers::record_verdict(
                store, &reviewer, &author, status, &summary, snapshot, env.now,
            )
        })
        .map_err(Failure::Run)?;
    writeln!(out, "{CSV_HEADER}")?;
    writeln!(
        out,
        "{}",
        csv_row(&verdict, Some(verdict.snapshot.same_change(&now)))
    )?;
    Ok(())
}

/// The columns of `verdicts`' CSV output.
const CSV_HEADER: &str = "reviewer,status,current,author,created_at,summary";

fn csv_row(verdict: &ReviewVerdict, current: Option<bool>) -> String {
    [
        verdict.reviewer.clone(),
        verdict.status.as_str().to_owned(),
        current.map_or_default(|c| c.to_string()),
        verdict.author.clone(),
        verdict.created_at.to_string(),
        verdict.summary.clone(),
    ]
    .iter()
    .map(|f| csv_field(f))
    .collect::<Vec<_>>()
    .join(",")
}

fn verdict_json(verdict: &ReviewVerdict, current: Option<bool>) -> Value {
    json!({
        "reviewer": verdict.reviewer,
        "status": verdict.status.as_str(),
        "current": current,
        "author": verdict.author,
        "created_at": verdict.created_at,
        "summary": verdict.summary,
        "branch": verdict.snapshot.branch,
        "head": verdict.snapshot.head,
        "base_ref": verdict.snapshot.base_ref,
        "base": verdict.snapshot.base,
        "tree": verdict.snapshot.tree,
        "change": change_token(&verdict.snapshot),
    })
}

/// `verdicts`: the verdicts on the branch checked out, or every one with `--all`.
pub(crate) fn verdicts(words: &[String], env: &Env, out: &mut dyn Write) -> Result<(), Failure> {
    let args = Args::parse(words, &["repo", "format"], &["all"])?;
    args.exactly(0, "no argument")?;
    let format = format_of(&args, &["csv", "json"], "csv")?;
    let repo = Repo::of(&args, env)?;
    let store = repo.store().load().map_err(Failure::Run)?;
    let now = if store.verdicts.is_empty() {
        None
    } else {
        Some(repo.snapshot()?)
    };
    let current = |v: &ReviewVerdict| now.as_ref().map(|now| v.snapshot.same_change(now));
    let branch = git_maybe(&repo.root, &["symbolic-ref", "--short", "-q", "HEAD"]);
    let shown: Vec<&ReviewVerdict> = if args.switch("all") {
        store.verdicts.iter().collect()
    } else {
        reviewers::of_branch(&store.verdicts, branch.as_deref())
    };
    if format == "json" {
        let all: Vec<Value> = shown.iter().map(|v| verdict_json(v, current(v))).collect();
        writeln!(out, "{}", Value::Array(all))?;
    } else {
        writeln!(out, "{CSV_HEADER}")?;
        for v in shown {
            writeln!(out, "{}", csv_row(v, current(v)))?;
        }
    }
    Ok(())
}

/// `reviewer list|show|add|remove`: the reviewers' instructions.
pub(crate) fn reviewer(
    words: &[String],
    env: &Env,
    stdin: &mut dyn Read,
    out: &mut dyn Write,
) -> Result<(), Failure> {
    let Some((name, rest)) = words.split_first() else {
        return Err(Failure::Usage(
            "expected list, show, add or remove after reviewer".to_owned(),
        ));
    };
    match name.as_str() {
        "list" => {
            let args = Args::parse(rest, &["repo", "format"], &[])?;
            args.exactly(0, "no argument")?;
            let format = format_of(&args, &["csv", "json"], "csv")?;
            let list = Repo::of(&args, env)?
                .reviewers()
                .list()
                .map_err(Failure::Run)?;
            if format == "json" {
                writeln!(out, "{}", serde_json::to_string(&list).unwrap_or_default())?;
            } else {
                writeln!(out, "name,title,description")?;
                for r in &list {
                    writeln!(
                        out,
                        "{},{},{}",
                        csv_field(&r.name),
                        csv_field(&r.title),
                        csv_field(&r.description)
                    )?;
                }
            }
            Ok(())
        }
        "show" => {
            let args = Args::parse(rest, &["repo"], &[])?;
            args.exactly(1, "a reviewer name")?;
            let text = Repo::of(&args, env)?
                .reviewers()
                .text(&args.positional[0])
                .map_err(Failure::Run)?;
            write!(out, "{text}")?;
            Ok(())
        }
        "add" => {
            let args = Args::parse(rest, &["repo"], &["replace"])?;
            args.exactly(2, "a reviewer name and its instructions")?;
            let text = if args.positional[1] == "-" {
                let mut text = String::new();
                stdin.read_to_string(&mut text)?;
                text
            } else {
                args.positional[1].clone()
            };
            let written = Repo::of(&args, env)?
                .reviewers()
                .write(&args.positional[0], &text, args.switch("replace"))
                .map_err(Failure::Run)?;
            writeln!(out, "{}", written.name)?;
            Ok(())
        }
        "remove" => {
            let args = Args::parse(rest, &["repo"], &[])?;
            args.exactly(1, "a reviewer name")?;
            Repo::of(&args, env)?
                .reviewers()
                .remove(&args.positional[0])
                .map_err(Failure::Run)
        }
        other => Err(Failure::Usage(format!(
            "unknown reviewer subcommand '{other}'"
        ))),
    }
}
