//! Local review (docs/reference/cli.md, "Review"): comments on lines of code, each the root of a
//! thread of replies.
//!
//! A comment keeps the text of its lines and a few lines around them, never only their numbers,
//! so it is placed again in whatever checkout reads it: another worktree of the clone, a member of
//! a workspace, or the same checkout after the lines moved. The threads of a repository live in
//! one file under its common Git directory (`paths::review_dir`), shared by every checkout of the
//! clone. Writers take a lock file around read-change-write, since several processes (the person's
//! shell and an agent's) may write at once.
//!
//! Who may do what: anyone writes a comment, replies and marks a thread handled; only the person
//! resolves or reopens one. An agent says it is one (`Author::Agent`).

use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use gm_schema::{ReviewAnchor, ReviewReply, ReviewStatus, ReviewStore, ReviewThread};

/// Lines kept before and after a comment's own lines, to tell copies of its text apart.
pub const CONTEXT_LINES: usize = 3;
/// The most lines one comment covers.
pub const LINE_LIMIT: u32 = 500;
/// The longest comment or reply, in characters.
pub const BODY_LIMIT: usize = 10_000;
/// The format of the store file this build reads and writes.
pub const STORE_VERSION: u32 = 1;

const STORE_FILE: &str = "comments.json";
const LOCK_FILE: &str = "lock";
/// How long a writer waits for another one to finish.
const LOCK_WAIT: Duration = Duration::from_secs(3);
/// A lock older than this was left by a process that died while it wrote.
const LOCK_STALE: Duration = Duration::from_secs(30);

/// Who writes: the person, or an agent that names itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Author {
    Human,
    Agent(String),
}

impl Author {
    /// An agent by its name: 1 to 40 letters, digits, `.`, `_`, `-` or `/`, such as
    /// `claude-code/billing`.
    pub fn agent(name: &str) -> Result<Self, String> {
        let valid = (1..=40).contains(&name.chars().count())
            && name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '/'));
        if valid {
            Ok(Self::Agent(name.to_owned()))
        } else {
            Err(format!(
                "'{name}' is not an agent name: use 1 to 40 letters, digits, '.', '_', '-' or '/'"
            ))
        }
    }

    /// As stored: `human` or `agent:<name>`.
    #[must_use]
    pub fn label(&self) -> String {
        match self {
            Self::Human => "human".to_owned(),
            Self::Agent(name) => format!("agent:{name}"),
        }
    }
}

/// Where a comment is in a checkout's copy of its file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placement {
    /// Its lines, 1-based and inclusive.
    At { start: u32, end: u32 },
    /// Its text is not in the file, or is there more than once with nothing to tell the copies
    /// apart: it is not placed, rather than placed on a guess.
    Outdated,
}

/// Two lines are the same when they differ only in trailing whitespace (and so in line endings).
fn same(a: &str, b: &str) -> bool {
    a.trim_end() == b.trim_end()
}

/// Where `anchor` is in `text`, the file as a checkout has it now. The comment's lines must appear
/// whole; when they appear more than once, the copy whose surrounding lines match the most of the
/// anchor's wins, and a tie leaves the comment outdated.
#[must_use]
pub fn locate(anchor: &ReviewAnchor, text: &str) -> Placement {
    let file: Vec<&str> = text.lines().collect();
    let size = anchor.lines.len();
    if size == 0 || size > file.len() {
        return Placement::Outdated;
    }
    let candidates: Vec<usize> = (0..=file.len() - size)
        .filter(|&at| {
            anchor
                .lines
                .iter()
                .zip(&file[at..at + size])
                .all(|(a, b)| same(a, b))
        })
        .collect();
    let score = |at: usize| {
        let above = anchor
            .before
            .iter()
            .rev()
            .zip(file[..at].iter().rev())
            .take_while(|(a, b)| same(a, b))
            .count();
        let below = anchor
            .after
            .iter()
            .zip(&file[at + size..])
            .take_while(|(a, b)| same(a, b))
            .count();
        above + below
    };
    let at = match candidates.as_slice() {
        [] => return Placement::Outdated,
        [one] => *one,
        many => {
            let scores: Vec<usize> = many.iter().map(|&at| score(at)).collect();
            let best = scores.iter().copied().max().unwrap_or(0);
            let mut winners = many.iter().zip(&scores).filter(|(_, s)| **s == best);
            match (winners.next(), winners.next()) {
                (Some((at, _)), None) => *at,
                _ => return Placement::Outdated,
            }
        }
    };
    match (u32::try_from(at + 1), u32::try_from(at + size)) {
        (Ok(start), Ok(end)) => Placement::At { start, end },
        _ => Placement::Outdated,
    }
}

/// The anchor of a comment on lines `start..=end` (1-based) of `text`, the file at `path`.
pub fn anchor_at(
    path: &str,
    text: &str,
    start: u32,
    end: u32,
    commit: Option<String>,
    branch: Option<String>,
) -> Result<ReviewAnchor, String> {
    let file: Vec<&str> = text.lines().collect();
    let count = file.len();
    if start == 0 || end < start {
        return Err(format!("{start}-{end} is not a range of lines"));
    }
    if end as usize > count {
        return Err(format!("{path} has {count} lines: there is no line {end}"));
    }
    if end - start + 1 > LINE_LIMIT {
        return Err(format!("a comment covers at most {LINE_LIMIT} lines"));
    }
    let (first, last) = (start as usize - 1, end as usize);
    let lines: Vec<String> = file[first..last].iter().map(|l| (*l).to_owned()).collect();
    if lines.iter().all(|line| line.trim().is_empty()) {
        return Err("the lines are blank: comment on lines that hold code".to_owned());
    }
    let own = |slice: &[&str]| slice.iter().map(|l| (*l).to_owned()).collect::<Vec<_>>();
    Ok(ReviewAnchor {
        path: path.to_owned(),
        start_line: start,
        end_line: end,
        lines,
        before: own(&file[first.saturating_sub(CONTEXT_LINES)..first]),
        after: own(&file[last..(last + CONTEXT_LINES).min(count)]),
        commit,
        branch,
    })
}

/// The text of a comment or a reply, without trailing blank lines; refused when it is empty or too
/// long.
pub fn body(text: &str) -> Result<String, String> {
    let text = text.trim_end();
    if text.trim().is_empty() {
        return Err("the text is empty".to_owned());
    }
    if text.chars().count() > BODY_LIMIT {
        return Err(format!("the text is longer than {BODY_LIMIT} characters"));
    }
    Ok(text.to_owned())
}

/// Opens a thread: a new comment, open, with no reply.
pub fn open(
    store: &mut ReviewStore,
    anchor: ReviewAnchor,
    author: &Author,
    text: String,
    now: i64,
) -> u64 {
    let id = store.next_id.max(1);
    store.next_id = id + 1;
    store.threads.push(ReviewThread {
        id,
        anchor,
        status: ReviewStatus::Open,
        author: author.label(),
        body: text,
        created_at: now,
        replies: Vec::new(),
    });
    id
}

fn add_reply(thread: &mut ReviewThread, author: &Author, text: String, now: i64) {
    thread.replies.push(ReviewReply {
        author: author.label(),
        body: text,
        created_at: now,
    });
}

/// Replies on a thread. The person's reply on a handled thread opens it again; an agent's reply
/// leaves the status as it is, so an agent can ask a question without claiming any work. Nobody
/// replies on a resolved thread.
pub fn reply(
    thread: &mut ReviewThread,
    author: &Author,
    text: String,
    now: i64,
) -> Result<(), String> {
    if thread.status == ReviewStatus::Resolved {
        return Err(match author {
            Author::Human => "the comment is resolved: reopen it to reply".to_owned(),
            Author::Agent(_) => "the comment is resolved: only the person reopens it".to_owned(),
        });
    }
    add_reply(thread, author, text, now);
    if *author == Author::Human && thread.status == ReviewStatus::Handled {
        thread.status = ReviewStatus::Open;
    }
    Ok(())
}

/// Marks a thread handled, with a summary of what was done, kept as a reply. Marking it handled
/// again adds another reply.
pub fn handle(
    thread: &mut ReviewThread,
    author: &Author,
    summary: String,
    now: i64,
) -> Result<(), String> {
    if thread.status == ReviewStatus::Resolved {
        return Err("the comment is already resolved".to_owned());
    }
    add_reply(thread, author, summary, now);
    thread.status = ReviewStatus::Handled;
    Ok(())
}

/// Resolves a thread: the person confirms it is done. An agent is refused.
pub fn resolve(thread: &mut ReviewThread, author: &Author) -> Result<(), String> {
    if let Author::Agent(_) = author {
        return Err(
            "only the person resolves a comment: an agent marks it handled with a summary"
                .to_owned(),
        );
    }
    if thread.status == ReviewStatus::Resolved {
        return Err("the comment is already resolved".to_owned());
    }
    thread.status = ReviewStatus::Resolved;
    Ok(())
}

/// Reopens a handled or resolved thread. An agent is refused.
pub fn reopen(thread: &mut ReviewThread, author: &Author) -> Result<(), String> {
    if let Author::Agent(_) = author {
        return Err("only the person reopens a comment".to_owned());
    }
    if thread.status == ReviewStatus::Open {
        return Err("the comment is already open".to_owned());
    }
    thread.status = ReviewStatus::Open;
    Ok(())
}

/// The review threads of one repository, in the folder `paths::review_dir` gives.
#[derive(Clone, Debug)]
pub struct Store {
    dir: PathBuf,
}

impl Store {
    /// The store of the repository whose common Git directory is `common_dir`.
    #[must_use]
    pub fn of(common_dir: &Path) -> Self {
        Self {
            dir: crate::paths::review_dir(common_dir),
        }
    }

    /// Every thread, oldest first; empty when no comment was ever written.
    pub fn load(&self) -> Result<ReviewStore, String> {
        let path = self.dir.join(STORE_FILE);
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == ErrorKind::NotFound => {
                return Ok(ReviewStore {
                    version: STORE_VERSION,
                    next_id: 1,
                    threads: Vec::new(),
                });
            }
            Err(error) => return Err(format!("cannot read {}: {error}", path.display())),
        };
        let store: ReviewStore = serde_json::from_str(&text)
            .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
        if store.version > STORE_VERSION {
            return Err(format!(
                "{} was written by a newer gitmaster: update it to read the comments",
                path.display()
            ));
        }
        Ok(store)
    }

    /// Reads the threads, lets `change` change them and writes them back, holding the lock from
    /// the read to the write. Nothing is written when `change` fails.
    pub fn update<T>(
        &self,
        change: impl FnOnce(&mut ReviewStore) -> Result<T, String>,
    ) -> Result<T, String> {
        fs::create_dir_all(&self.dir)
            .map_err(|error| format!("cannot create {}: {error}", self.dir.display()))?;
        let _lock = Lock::take(&self.dir.join(LOCK_FILE))?;
        let mut store = self.load()?;
        let value = change(&mut store)?;
        store.version = STORE_VERSION;
        self.save(&store)?;
        Ok(value)
    }

    /// Writes the whole file anew and moves it into place, so a reader never sees half of it.
    fn save(&self, store: &ReviewStore) -> Result<(), String> {
        let path = self.dir.join(STORE_FILE);
        let temp = self.dir.join(format!("{STORE_FILE}.tmp"));
        let text = serde_json::to_string_pretty(store).map_err(|error| error.to_string())?;
        let write = || -> std::io::Result<()> {
            let mut file = File::create(&temp)?;
            file.write_all(text.as_bytes())?;
            file.write_all(b"\n")?;
            file.sync_all()?;
            fs::rename(&temp, &path)
        };
        write().map_err(|error| format!("cannot write {}: {error}", path.display()))
    }
}

/// The store's lock file, held while it exists; removed on drop.
struct Lock {
    path: PathBuf,
}

impl Lock {
    fn take(path: &Path) -> Result<Self, String> {
        let deadline = SystemTime::now() + LOCK_WAIT;
        loop {
            match OpenOptions::new().write(true).create_new(true).open(path) {
                Ok(mut file) => {
                    let _ = writeln!(file, "{}", std::process::id());
                    return Ok(Self {
                        path: path.to_owned(),
                    });
                }
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {
                    let stale = fs::metadata(path)
                        .and_then(|meta| meta.modified())
                        .ok()
                        .and_then(|at| at.elapsed().ok())
                        .is_some_and(|age| age > LOCK_STALE);
                    if stale {
                        let _ = fs::remove_file(path);
                        continue;
                    }
                    if SystemTime::now() > deadline {
                        return Err(format!(
                            "the review comments are locked by another gitmaster ({}); try again",
                            path.display()
                        ));
                    }
                    std::thread::sleep(Duration::from_millis(20));
                }
                Err(error) => return Err(format!("cannot lock {}: {error}", path.display())),
            }
        }
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "fn a() {\n    one();\n}\n\nfn b() {\n    one();\n}\n";

    fn anchor(start: u32, end: u32) -> ReviewAnchor {
        anchor_at("src/lib.rs", FILE, start, end, None, None).unwrap()
    }

    #[test]
    fn a_comment_keeps_its_lines_and_the_lines_around_them() {
        let a = anchor(2, 2);
        assert_eq!(a.lines, ["    one();"]);
        assert_eq!(a.before, ["fn a() {"]);
        assert_eq!(a.after, ["}", "", "fn b() {"]);
    }

    #[test]
    fn a_comment_follows_its_lines_when_they_move() {
        let a = anchor(6, 6);
        let moved = format!("// a header\n\n{FILE}");
        assert_eq!(locate(&a, &moved), Placement::At { start: 8, end: 8 });
        // The same text twice: the lines around it tell the copies apart.
        assert_eq!(
            locate(&anchor(2, 2), FILE),
            Placement::At { start: 2, end: 2 }
        );
    }

    #[test]
    fn a_comment_whose_text_is_gone_or_ambiguous_is_outdated() {
        let a = anchor(2, 2);
        assert_eq!(locate(&a, "fn a() {\n    two();\n}\n"), Placement::Outdated);
        let twins = "x\n    one();\ny\nx\n    one();\ny\n";
        let bare = ReviewAnchor {
            before: Vec::new(),
            after: Vec::new(),
            ..a
        };
        assert_eq!(locate(&bare, twins), Placement::Outdated);
    }

    #[test]
    fn trailing_whitespace_does_not_move_a_comment() {
        let a = anchor(2, 2);
        let crlf = FILE.replace('\n', "  \r\n");
        assert_eq!(locate(&a, &crlf), Placement::At { start: 2, end: 2 });
    }

    #[test]
    fn a_range_must_be_in_the_file_and_hold_code() {
        assert!(anchor_at("f", FILE, 0, 1, None, None).is_err());
        assert!(anchor_at("f", FILE, 3, 2, None, None).is_err());
        assert!(anchor_at("f", FILE, 7, 8, None, None).is_err());
        assert!(anchor_at("f", FILE, 4, 4, None, None).is_err());
    }

    #[test]
    fn only_the_person_resolves_and_reopens() {
        let agent = Author::agent("claude").unwrap();
        let mut store = ReviewStore::default();
        let id = open(&mut store, anchor(2, 2), &Author::Human, "Why?".into(), 1);
        assert_eq!(id, 1);
        let thread = &mut store.threads[0];
        // An agent's question leaves it open; its summary marks it handled.
        reply(thread, &agent, "Which case?".into(), 2).unwrap();
        assert_eq!(thread.status, ReviewStatus::Open);
        handle(thread, &agent, "Returned an error.".into(), 3).unwrap();
        assert_eq!(thread.status, ReviewStatus::Handled);
        assert!(resolve(thread, &agent).is_err());
        // The person's reply sends it back.
        reply(thread, &Author::Human, "Not quite.".into(), 4).unwrap();
        assert_eq!(thread.status, ReviewStatus::Open);
        resolve(thread, &Author::Human).unwrap();
        assert!(reply(thread, &agent, "More?".into(), 5).is_err());
        assert!(handle(thread, &agent, "Again.".into(), 5).is_err());
        assert!(reopen(thread, &agent).is_err());
        reopen(thread, &Author::Human).unwrap();
        assert_eq!(thread.status, ReviewStatus::Open);
        assert_eq!(thread.replies.len(), 3);
        assert_eq!(thread.replies[1].author, "agent:claude");
    }

    #[test]
    fn agent_names_are_short_plain_words() {
        assert!(Author::agent("claude-code/billing").is_ok());
        assert!(Author::agent("").is_err());
        assert!(Author::agent("has space").is_err());
        assert!(Author::agent(&"x".repeat(41)).is_err());
    }

    #[test]
    fn ids_are_never_reused() {
        let mut store = ReviewStore::default();
        open(&mut store, anchor(2, 2), &Author::Human, "a".into(), 0);
        store.threads.clear();
        assert_eq!(
            open(&mut store, anchor(2, 2), &Author::Human, "b".into(), 0),
            2
        );
    }

    #[test]
    fn the_store_survives_a_round_trip_and_takes_turns() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::of(dir.path());
        assert!(store.load().unwrap().threads.is_empty());
        let id = store
            .update(|s| Ok(open(s, anchor(2, 2), &Author::Human, "x".into(), 0)))
            .unwrap();
        // A failed change writes nothing and leaves no lock behind.
        let failed: Result<(), String> = store.update(|s| {
            s.threads.clear();
            Err("no".into())
        });
        assert!(failed.is_err());
        let read = store.load().unwrap();
        assert_eq!(read.threads.len(), 1);
        assert_eq!(read.threads[0].id, id);
        assert!(
            !crate::paths::review_dir(dir.path())
                .join(LOCK_FILE)
                .exists()
        );
    }
}
