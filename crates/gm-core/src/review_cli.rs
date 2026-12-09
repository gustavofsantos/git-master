//! `gitmaster review …` (docs/reference/cli.md, "Review").
//!
//! One-shot commands that read and write local review comments, for the person in a shell and for
//! an agent that works through the comments. The comments live with the repository's common Git
//! directory (`review::Store`), so every worktree of the clone and every workspace member that is a
//! worktree of it sees the same ones, each placed in that checkout's copy of the file. From a
//! workspace's root, `list` also reads the members, and their comments are named `<member>/<id>`.
//!
//! Output for programs: CSV with a header line, or JSON, on standard output; messages on standard
//! error. Exit status `0` on success, `1` when the work fails, `2` for a wrong command line.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use gm_schema::{ReviewStatus, ReviewThread, Severity};
use serde_json::{Value, json};

use crate::review::{self, Author, Placement, Store};
use crate::worktree_cli::{Args, Failure};

const USAGE: &str = "usage: gitmaster review list [--status open|handled|resolved|unresolved|all] [--path <path>] [--format csv|json]
       gitmaster review show <id> [--format text|json]
       gitmaster review add <path> <line>[-<line>] <text|-> [--severity high|medium|low]
       gitmaster review reply <id> <text|->
       gitmaster review handle <id> <summary|->
       gitmaster review resolve <id>
       gitmaster review reopen <id>
       gitmaster review message [<text|->] [--branch <name>] [--clear]
       gitmaster review change [--format json|text]
       gitmaster review verdict pass|attention|risk <summary|-> [--reviewer <name>] [--change <base>..<tree>]
       gitmaster review verdicts [--all] [--format csv|json]
       gitmaster review reviewer list [--format csv|json]
       gitmaster review reviewer show <name>
       gitmaster review reviewer add <name> <text|-> [--replace]
       gitmaster review reviewer remove <name>

Every command takes --repo <path> to work on another repository, and --agent <name> to write as
an agent (default: $GITMASTER_AGENT, else the person). A text of - is read from standard input.
`message` prints the Review message of the branch checked out, or of --branch; with a text, or
with --clear, the person sets or removes it. `change` prints the change a review judges, `verdict`
records the review's verdict on it, and `reviewer` keeps the instructions of agent reviewers.
";

/// The variable that names the agent a command writes as, when `--agent` does not.
pub const AGENT_VAR: &str = "GITMASTER_AGENT";

/// What the commands need from the process.
#[derive(Clone, Debug)]
pub struct Env {
    /// The directory the command runs in.
    pub cwd: PathBuf,
    /// `GITMASTER_AGENT`: the agent the command writes as.
    pub agent: Option<String>,
    /// The time, in Unix seconds, that new comments and replies get.
    pub now: i64,
}

impl Env {
    /// The environment of the running process.
    #[must_use]
    pub fn from_process() -> Self {
        Self {
            cwd: std::env::current_dir().unwrap_or_default(),
            agent: std::env::var(AGENT_VAR).ok().filter(|v| !v.is_empty()),
            now: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .ok()
                .and_then(|d| i64::try_from(d.as_secs()).ok())
                .unwrap_or_default(),
        }
    }
}

/// Runs `gitmaster review <words…>` and returns its exit status.
pub fn command(
    words: &[String],
    stdin: &mut dyn Read,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    run(words, &Env::from_process(), stdin, out, err)
}

/// `command` with the environment passed in.
pub fn run(
    words: &[String],
    env: &Env,
    stdin: &mut dyn Read,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let Some((name, rest)) = words.split_first() else {
        let _ = write!(err, "{USAGE}");
        return 2;
    };
    let result = match name.as_str() {
        "list" => list(rest, env, out),
        "show" => show(rest, env, out),
        "add" => add(rest, env, stdin, out),
        "reply" | "handle" => answer(name, rest, env, stdin, out),
        "resolve" | "reopen" => decide(name, rest, env, out),
        "message" => message(rest, env, stdin, out),
        "change" => crate::review_verdict_cli::change(rest, env, out),
        "verdict" => crate::review_verdict_cli::verdict(rest, env, stdin, out),
        "verdicts" => crate::review_verdict_cli::verdicts(rest, env, out),
        "reviewer" => crate::review_verdict_cli::reviewer(rest, env, stdin, out),
        "--help" | "-h" | "help" => {
            let _ = write!(out, "{USAGE}");
            Ok(())
        }
        _ => Err(Failure::Usage(format!("unknown subcommand '{name}'"))),
    };
    match result {
        Ok(()) => 0,
        Err(Failure::Usage(message)) => {
            let _ = writeln!(err, "gitmaster: {message}");
            let _ = write!(err, "{USAGE}");
            2
        }
        Err(Failure::Run(message)) => {
            let _ = writeln!(err, "gitmaster: {message}");
            1
        }
    }
}

/// The options every review command takes.
const COMMON: [&str; 2] = ["repo", "agent"];

fn parse(words: &[String], extra: &[&str]) -> Result<Args, Failure> {
    let valued: Vec<&str> = COMMON.iter().chain(extra).copied().collect();
    Args::parse(words, &valued, &[])
}

/// Who the command writes as.
pub(crate) fn author(args: &Args, env: &Env) -> Result<Author, Failure> {
    match args.option("agent").or(env.agent.as_deref()) {
        Some(name) => Author::agent(name).map_err(Failure::Usage),
        None => Ok(Author::Human),
    }
}

/// A checkout whose comments a command reads: the repository the command works on, or a member of
/// it when it is a workspace.
struct Checkout {
    /// The top folder of its working tree.
    root: PathBuf,
    /// Its common Git directory, where the comments are.
    common: PathBuf,
    /// What its ids and paths start with: empty for the repository itself, `<member>/` for a
    /// member.
    prefix: String,
}

impl Checkout {
    fn at(root: PathBuf, prefix: String) -> Result<Self, Failure> {
        let common = PathBuf::from(git(
            &root,
            &["rev-parse", "--path-format=absolute", "--git-common-dir"],
        )?);
        Ok(Self {
            root,
            common,
            prefix,
        })
    }

    fn store(&self) -> Store {
        Store::of(&self.common)
    }

    /// Where `thread` is in this checkout's copy of its file.
    fn place(&self, thread: &ReviewThread) -> Placement {
        std::fs::read_to_string(self.root.join(&thread.anchor.path))
            .map_or(Placement::Outdated, |text| {
                review::locate(&thread.anchor, &text)
            })
    }
}

/// `git <args>` in `dir`, its output without the final newline. Never takes `index.lock`.
pub(crate) fn git(dir: &Path, args: &[&str]) -> Result<String, Failure> {
    let output = Command::new("git")
        .arg("--no-optional-locks")
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| Failure::Run(format!("cannot run git: {e}")))?;
    if !output.status.success() {
        let message = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return Err(Failure::Run(if message.is_empty() {
            format!("git {} failed", args.join(" "))
        } else {
            message
        }));
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .trim_end_matches('\n')
        .to_owned())
}

/// `git <args>` in `dir`, or `None` when Git has no answer, as for `HEAD` on an unborn branch.
pub(crate) fn git_maybe(dir: &Path, args: &[&str]) -> Option<String> {
    git(dir, args).ok().filter(|text| !text.is_empty())
}

/// The top folder of the working tree that contains `dir`.
pub(crate) fn toplevel(dir: &Path) -> Result<PathBuf, Failure> {
    git(dir, &["rev-parse", "--show-toplevel"])
        .map(PathBuf::from)
        .map_err(|_| Failure::Run(format!("{} is not inside a git repository", dir.display())))
}

/// The folder the command works from: `--repo`, else the current directory.
pub(crate) fn base_dir(args: &Args, env: &Env) -> Result<PathBuf, Failure> {
    match args.option("repo") {
        Some(spec) => {
            let dir = env.cwd.join(spec);
            if dir.is_dir() {
                Ok(dir)
            } else {
                Err(Failure::Run(format!("'{spec}' is not a folder")))
            }
        }
        None => Ok(env.cwd.clone()),
    }
}

/// The repository the command works on, then each checked-out workspace member of it.
fn checkouts(base: &Path) -> Result<Vec<Checkout>, Failure> {
    let root = toplevel(base)?;
    let mut out = Vec::new();
    for member in crate::members::checked_out(&root) {
        out.push(Checkout::at(
            root.join(&member.name),
            format!("{}/", member.name),
        )?);
    }
    out.insert(0, Checkout::at(root, String::new())?);
    Ok(out)
}

/// The checkout and the number an id names: `7` in the repository, `<member>/7` in a member.
fn by_id(base: &Path, id: &str) -> Result<(Checkout, u64), Failure> {
    let (member, number) = match id.rsplit_once('/') {
        Some((member, number)) => (Some(member), number),
        None => (None, id),
    };
    let number: u64 = number
        .parse()
        .map_err(|_| Failure::Usage(format!("'{id}' is not a comment id")))?;
    let root = toplevel(base)?;
    let Some(member) = member else {
        return Ok((Checkout::at(root, String::new())?, number));
    };
    let known = crate::members::checked_out(&root)
        .into_iter()
        .any(|m| m.name == member);
    if !known {
        return Err(Failure::Run(format!(
            "no workspace member '{member}' here: run the command from the workspace's root"
        )));
    }
    Ok((
        Checkout::at(root.join(member), format!("{member}/"))?,
        number,
    ))
}

/// A text argument: itself, or standard input for `-`.
pub(crate) fn text_of(word: &str, stdin: &mut dyn Read) -> Result<String, Failure> {
    let text = if word == "-" {
        let mut text = String::new();
        stdin.read_to_string(&mut text)?;
        text
    } else {
        word.to_owned()
    };
    review::body(&text).map_err(Failure::Run)
}

/// `12` or `12-15`.
pub(crate) fn line_range(word: &str) -> Result<(u32, u32), Failure> {
    let wrong = || Failure::Usage(format!("'{word}' is not a line or a range such as 12-15"));
    let (start, end) = word.split_once('-').unwrap_or((word, word));
    let start: u32 = start.parse().map_err(|_| wrong())?;
    let end: u32 = end.parse().map_err(|_| wrong())?;
    Ok((start, end))
}

/// A comment as a command shows it: where it is in the checkout that read it.
struct Shown<'a> {
    checkout: &'a Checkout,
    thread: &'a ReviewThread,
    placement: Placement,
}

impl Shown<'_> {
    fn id(&self) -> String {
        format!("{}{}", self.checkout.prefix, self.thread.id)
    }

    fn path(&self) -> String {
        format!("{}{}", self.checkout.prefix, self.thread.anchor.path)
    }

    /// `path:12`, `path:12-15`, `path:12-15 (changed)` or `path:outdated`.
    fn place(&self) -> String {
        let changed = if matches!(self.placement, Placement::Changed { .. }) {
            " (changed)"
        } else {
            ""
        };
        match self.placement.lines() {
            Some((start, end)) if start == end => format!("{}:{start}{changed}", self.path()),
            Some((start, end)) => format!("{}:{start}-{end}{changed}", self.path()),
            None => format!("{}:outdated", self.path()),
        }
    }

    /// The comment's row under `CSV_HEADER`.
    fn csv(&self) -> String {
        let (start, end) = self
            .placement
            .lines()
            .map_or_default(|(start, end)| (start.to_string(), end.to_string()));
        let fields = [
            self.id(),
            self.thread.status.as_str().to_owned(),
            self.path(),
            start,
            end,
            (self.placement == Placement::Outdated).to_string(),
            self.thread.author.clone(),
            self.thread.replies.len().to_string(),
            self.thread
                .severity
                .map_or_default(|s| s.as_str().to_owned()),
            self.thread.body.clone(),
        ];
        fields
            .iter()
            .map(|f| csv_field(f))
            .collect::<Vec<_>>()
            .join(",")
    }

    fn json(&self) -> Value {
        let (start, end) = self.placement.lines().unzip();
        let anchor = &self.thread.anchor;
        json!({
            "id": self.id(),
            "path": self.path(),
            "status": self.thread.status.as_str(),
            "outdated": self.placement == Placement::Outdated,
            "changed": matches!(self.placement, Placement::Changed { .. }),
            "start_line": start,
            "end_line": end,
            "anchor_text": anchor.lines.join("\n"),
            "written_on": {
                "start_line": anchor.start_line,
                "end_line": anchor.end_line,
                "commit": anchor.commit,
                "branch": anchor.branch,
            },
            "author": self.thread.author,
            "severity": self.thread.severity.map(Severity::as_str),
            "body": self.thread.body,
            "created_at": self.thread.created_at,
            "replies": self.thread.replies.iter().map(|r| json!({
                "author": r.author,
                "body": r.body,
                "created_at": r.created_at,
            })).collect::<Vec<_>>(),
        })
    }
}

/// The columns of the CSV output, its first line.
const CSV_HEADER: &str = "id,status,path,start_line,end_line,outdated,author,replies,severity,body";

/// A CSV field (RFC 4180): quoted, with its quotes doubled, when it holds a comma, a quote or a
/// line break.
pub(crate) fn csv_field(text: &str) -> String {
    if text.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text.to_owned()
    }
}

fn wants(status: ReviewStatus, filter: &str) -> bool {
    match filter {
        "all" => true,
        "unresolved" => status != ReviewStatus::Resolved,
        other => status.as_str() == other,
    }
}

fn list(words: &[String], env: &Env, out: &mut dyn Write) -> Result<(), Failure> {
    let args = parse(words, &["status", "path", "format"])?;
    args.exactly(0, "no argument")?;
    let status = args.option("status").unwrap_or("unresolved");
    if !matches!(
        status,
        "open" | "handled" | "resolved" | "unresolved" | "all"
    ) {
        return Err(Failure::Usage(format!("unknown status '{status}'")));
    }
    let format = args.option("format").unwrap_or("csv");
    if !matches!(format, "csv" | "json") {
        return Err(Failure::Usage(format!("unknown format '{format}'")));
    }
    let path = args.option("path").map(|p| p.trim_end_matches('/'));
    let checkouts = checkouts(&base_dir(&args, env)?)?;
    let stores = checkouts
        .iter()
        .map(|c| c.store().load().map_err(Failure::Run))
        .collect::<Result<Vec<_>, _>>()?;
    let mut shown: Vec<Shown<'_>> = Vec::new();
    for (checkout, store) in checkouts.iter().zip(&stores) {
        for thread in &store.threads {
            if !wants(thread.status, status) {
                continue;
            }
            let item = Shown {
                checkout,
                thread,
                placement: checkout.place(thread),
            };
            let in_path = path.is_none_or(|p| {
                let full = item.path();
                full == p || full.starts_with(&format!("{p}/"))
            });
            if in_path {
                shown.push(item);
            }
        }
    }
    // By file, then by place in it, outdated last; the id breaks ties so the order is stable.
    shown.sort_by_key(|s| {
        let line = s.placement.lines().map_or(u32::MAX, |(start, _)| start);
        (s.path(), line, s.checkout.prefix.clone(), s.thread.id)
    });
    if format == "json" {
        let all: Vec<Value> = shown.iter().map(Shown::json).collect();
        writeln!(out, "{}", Value::Array(all))?;
    } else {
        writeln!(out, "{CSV_HEADER}")?;
        for item in &shown {
            writeln!(out, "{}", item.csv())?;
        }
    }
    Ok(())
}

fn show(words: &[String], env: &Env, out: &mut dyn Write) -> Result<(), Failure> {
    let args = parse(words, &["format"])?;
    args.exactly(1, "a comment id")?;
    let format = args.option("format").unwrap_or("text");
    if !matches!(format, "text" | "json") {
        return Err(Failure::Usage(format!("unknown format '{format}'")));
    }
    let (checkout, id) = by_id(&base_dir(&args, env)?, &args.positional[0])?;
    let store = checkout.store().load().map_err(Failure::Run)?;
    let thread = find(&store.threads, &checkout, id)?;
    let item = Shown {
        checkout: &checkout,
        thread,
        placement: checkout.place(thread),
    };
    if format == "json" {
        writeln!(out, "{}", item.json())?;
        return Ok(());
    }
    writeln!(
        out,
        "{} {} {} by {}",
        item.id(),
        thread.status.as_str(),
        item.place(),
        thread.author
    )?;
    let first = match item.placement {
        Placement::At { start, .. } => Some(start),
        Placement::Changed { .. } | Placement::Outdated => None,
    };
    if let Placement::Changed { .. } = item.placement {
        writeln!(
            out,
            "  (its lines changed since the comment; they read, as written:)"
        )?;
    }
    if item.placement == Placement::Outdated {
        writeln!(
            out,
            "  (not in this checkout; written on lines {}-{} of {})",
            thread.anchor.start_line,
            thread.anchor.end_line,
            thread
                .anchor
                .commit
                .as_deref()
                .map_or("an unborn branch", |c| &c[..c.len().min(7)])
        )?;
    }
    for (at, line) in thread.anchor.lines.iter().enumerate() {
        match first {
            Some(start) => writeln!(out, "{:>6} | {line}", start as usize + at)?,
            None => writeln!(out, "       | {line}")?,
        }
    }
    writeln!(out)?;
    writeln!(out, "{}", thread.body)?;
    for reply in &thread.replies {
        writeln!(out)?;
        writeln!(out, "-- {}", reply.author)?;
        writeln!(out, "{}", reply.body)?;
    }
    Ok(())
}

fn find<'a>(
    threads: &'a [ReviewThread],
    at: &Checkout,
    id: u64,
) -> Result<&'a ReviewThread, Failure> {
    threads
        .iter()
        .find(|t| t.id == id)
        .ok_or_else(|| Failure::Run(format!("no review comment {}{id}", at.prefix)))
}

fn add(
    words: &[String],
    env: &Env,
    stdin: &mut dyn Read,
    out: &mut dyn Write,
) -> Result<(), Failure> {
    let args = parse(words, &["severity"])?;
    args.exactly(3, "a path, a line or range of lines, and the comment")?;
    let author = author(&args, env)?;
    let severity = args
        .option("severity")
        .map(|word| {
            Severity::parse(word)
                .ok_or_else(|| Failure::Usage(format!("unknown severity '{word}'")))
        })
        .transpose()?;
    let base = base_dir(&args, env)?;
    let (start, end) = line_range(&args.positional[1])?;
    let file = base.join(&args.positional[0]);
    if !file.is_file() {
        return Err(Failure::Run(format!(
            "'{}' is not a file",
            args.positional[0]
        )));
    }
    let text = text_of(&args.positional[2], stdin)?;
    let parent = file.parent().unwrap_or(&base);
    let root = toplevel(parent)?;
    let canonical = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_owned());
    let relative = canonical(&file)
        .strip_prefix(canonical(&root))
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .map_err(|_| Failure::Run(format!("'{}' is not in a working tree", file.display())))?;
    // The id is named from where the command runs: a member's comment is `<member>/<id>`.
    let base_root = toplevel(&base)?;
    let prefix = if canonical(&root) == canonical(&base_root) {
        String::new()
    } else {
        let member = canonical(&root)
            .strip_prefix(canonical(&base_root))
            .map(|p| p.to_string_lossy().replace('\\', "/"))
            .ok()
            .filter(|name| {
                crate::members::checked_out(&base_root)
                    .iter()
                    .any(|m| &m.name == name)
            })
            .ok_or_else(|| {
                Failure::Run(format!(
                    "'{}' belongs to another repository: run the command there",
                    args.positional[0]
                ))
            })?;
        format!("{member}/")
    };
    let content = std::fs::read_to_string(&file)
        .map_err(|e| Failure::Run(format!("cannot read '{}': {e}", args.positional[0])))?;
    let anchor = review::anchor_at(
        &relative,
        &content,
        start,
        end,
        git_maybe(&root, &["rev-parse", "--verify", "-q", "HEAD"]),
        git_maybe(&root, &["symbolic-ref", "--short", "-q", "HEAD"]),
    )
    .map_err(Failure::Run)?;
    let checkout = Checkout::at(root, prefix)?;
    let id = checkout
        .store()
        .update(|store| {
            let id = review::open(store, anchor, &author, text, env.now);
            if let Some(thread) = store.threads.iter_mut().find(|t| t.id == id) {
                thread.severity = severity;
            }
            Ok(id)
        })
        .map_err(Failure::Run)?;
    writeln!(out, "{}{id}", checkout.prefix)?;
    Ok(())
}

/// `reply` and `handle`: a text on a thread.
fn answer(
    name: &str,
    words: &[String],
    env: &Env,
    stdin: &mut dyn Read,
    out: &mut dyn Write,
) -> Result<(), Failure> {
    let args = parse(words, &[])?;
    args.exactly(2, "a comment id and a text")?;
    let author = author(&args, env)?;
    let (checkout, id) = by_id(&base_dir(&args, env)?, &args.positional[0])?;
    let text = text_of(&args.positional[1], stdin)?;
    change(&checkout, id, out, |thread| match name {
        "handle" => review::handle(thread, &author, text, env.now),
        _ => review::reply(thread, &author, text, env.now),
    })
}

/// `resolve` and `reopen`: the person's decision.
fn decide(name: &str, words: &[String], env: &Env, out: &mut dyn Write) -> Result<(), Failure> {
    let args = parse(words, &[])?;
    args.exactly(1, "a comment id")?;
    let author = author(&args, env)?;
    let (checkout, id) = by_id(&base_dir(&args, env)?, &args.positional[0])?;
    change(&checkout, id, out, |thread| match name {
        "resolve" => review::resolve(thread, &author),
        _ => review::reopen(thread, &author),
    })
}

/// `message`: prints the Review message of a branch, or sets or removes it as the person.
fn message(
    words: &[String],
    env: &Env,
    stdin: &mut dyn Read,
    out: &mut dyn Write,
) -> Result<(), Failure> {
    let args = Args::parse(words, &["repo", "agent", "branch"], &["clear"])?;
    if args.positional.len() > 1 || (args.switch("clear") && !args.positional.is_empty()) {
        return Err(Failure::Usage(
            "expected one text, or --clear, or nothing to print the message".to_owned(),
        ));
    }
    let root = toplevel(&base_dir(&args, env)?)?;
    let branch = match args.option("branch") {
        Some(branch) => branch.to_owned(),
        None => git_maybe(&root, &["symbolic-ref", "--short", "-q", "HEAD"]).ok_or_else(|| {
            Failure::Run("HEAD is detached: name the branch with --branch".to_owned())
        })?,
    };
    let store = Checkout::at(root, String::new())?.store();
    let text = match args.positional.first() {
        Some(word) => text_of(word, stdin)?,
        None if args.switch("clear") => String::new(),
        None => {
            let messages = store.load().map_err(Failure::Run)?.messages;
            if let Some(text) = messages.get(&branch) {
                writeln!(out, "{text}")?;
            }
            return Ok(());
        }
    };
    let author = author(&args, env)?;
    store
        .update(|store| review::set_message(store, &author, &branch, &text))
        .map_err(Failure::Run)
}

/// Changes thread `id` under the store's lock and prints it as CSV, as `list` does.
fn change(
    checkout: &Checkout,
    id: u64,
    out: &mut dyn Write,
    apply: impl FnOnce(&mut ReviewThread) -> Result<(), String>,
) -> Result<(), Failure> {
    let prefix = &checkout.prefix;
    let thread = checkout
        .store()
        .update(|store| {
            let thread = store
                .threads
                .iter_mut()
                .find(|t| t.id == id)
                .ok_or_else(|| format!("no review comment {prefix}{id}"))?;
            apply(thread)?;
            Ok(thread.clone())
        })
        .map_err(Failure::Run)?;
    let item = Shown {
        checkout,
        thread: &thread,
        placement: checkout.place(&thread),
    };
    writeln!(out, "{CSV_HEADER}")?;
    writeln!(out, "{}", item.csv())?;
    Ok(())
}
