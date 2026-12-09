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

use gm_schema::{PlacedThread, ReviewAnchor, ReviewReply, ReviewStatus, ReviewStore, ReviewThread};

/// Lines kept before and after a comment's own lines, to tell copies of its text apart.
pub const CONTEXT_LINES: usize = 3;
/// How many lines more than its own a changed comment's place may hold: room for the code that
/// replaced it to grow, not so much that lines far apart are taken for its surroundings.
pub const CHANGED_SPAN: usize = 40;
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
pub use gm_schema::ReviewPlacement as Placement;

/// Two lines are the same when they differ only in trailing whitespace (and so in line endings).
fn same(a: &str, b: &str) -> bool {
    a.trim_end() == b.trim_end()
}

/// Where `anchor` is in `text`, the file as a checkout has it now. The comment's lines must appear
/// whole; when they appear more than once, the copy whose surrounding lines match the most of the
/// anchor's wins, and a tie leaves the comment outdated. When its lines are gone but the lines
/// around them are still there, once and close together, it is `Changed` and sits on what is
/// between them: the usual case once someone has done what the comment asked.
#[must_use]
pub fn locate(anchor: &ReviewAnchor, text: &str) -> Placement {
    let file: Vec<&str> = text.lines().collect();
    position(anchor, &file).0
}

/// Places `thread` in `text`, its file as a checkout has it now, with the text of the lines it
/// sits on there.
#[must_use]
pub fn place(thread: &ReviewThread, text: &str) -> PlacedThread {
    let file: Vec<&str> = text.lines().collect();
    let (placement, now) = position(&thread.anchor, &file);
    PlacedThread {
        thread: thread.clone(),
        placement,
        now,
    }
}

/// `locate` on a file cut into lines, with the lines the comment sits on.
fn position(anchor: &ReviewAnchor, file: &[&str]) -> (Placement, Vec<String>) {
    let own = |from: usize, to: usize| file[from..to].iter().map(|l| (*l).to_owned()).collect();
    let line = |index: usize| u32::try_from(index + 1).ok();
    let at = |at: usize| {
        let to = at + anchor.lines.len();
        match (line(at), line(to - 1)) {
            (Some(start), Some(end)) => (Placement::At { start, end }, own(at, to)),
            _ => (Placement::Outdated, Vec::new()),
        }
    };
    let found = exact(anchor, file);
    // A copy of its lines with every line around it in place is its place. A copy without them
    // may be another one, such as the same call in another function, while its own lines
    // changed: the lines around it, found whole, come first then.
    let whole = anchor.before.len() + anchor.after.len();
    if let Some((index, score)) = found
        && score == whole
    {
        return at(index);
    }
    if let Some((from, to)) = between(anchor, file) {
        // Nothing left between the lines around it: it sits on the line above, or the first.
        let (first, last) = if to > from {
            (from, to - 1)
        } else {
            let above = from.saturating_sub(1);
            (above, above)
        };
        let now: Vec<String> = own(from, to);
        // Its own lines, unchanged, where copies elsewhere kept them from being told apart.
        let unchanged = now.len() == anchor.lines.len()
            && now.iter().zip(&anchor.lines).all(|(a, b)| same(a, b));
        if let (Some(start), Some(end)) = (line(first), line(last)) {
            let placement = if unchanged {
                Placement::At { start, end }
            } else {
                Placement::Changed { start, end }
            };
            return (placement, now);
        }
    }
    found.map_or((Placement::Outdated, Vec::new()), |(index, _)| at(index))
}

/// The index of the first line of the anchor's own lines in `file`, when they are there whole and
/// the lines around them tell one copy apart, with how many of those lines match.
fn exact(anchor: &ReviewAnchor, file: &[&str]) -> Option<(usize, usize)> {
    let size = anchor.lines.len();
    if size == 0 || size > file.len() {
        return None;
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
    let scores: Vec<usize> = candidates.iter().map(|&at| score(at)).collect();
    let best = scores.iter().copied().max()?;
    let mut winners = candidates.iter().zip(&scores).filter(|(_, s)| **s == best);
    match (winners.next(), winners.next()) {
        (Some((at, score)), None) => Some((*at, *score)),
        _ => None,
    }
}

/// The lines between the anchor's surrounding lines, `from..to`, when those lines are in `file`
/// whole, at most `CHANGED_SPAN` lines more than the comment's own apart, and in one place only.
/// An edge of the file stands in for the lines that a comment at that edge has none of. Lines
/// around it that are all blank tell nothing, and place nothing.
fn between(anchor: &ReviewAnchor, file: &[&str]) -> Option<(usize, usize)> {
    let telling = |lines: &[String]| lines.iter().any(|line| !line.trim().is_empty());
    if !telling(&anchor.before) && !telling(&anchor.after) {
        return None;
    }
    let found = |block: &[String]| -> Vec<usize> {
        if block.len() > file.len() {
            return Vec::new();
        }
        (0..=file.len() - block.len())
            .filter(|&at| block.iter().zip(&file[at..]).all(|(a, b)| same(a, b)))
            .collect()
    };
    let starts: Vec<usize> = if anchor.before.is_empty() {
        vec![0]
    } else {
        found(&anchor.before)
            .into_iter()
            .map(|at| at + anchor.before.len())
            .collect()
    };
    let ends: Vec<usize> = if anchor.after.is_empty() {
        vec![file.len()]
    } else {
        found(&anchor.after)
    };
    let span = anchor.lines.len() + CHANGED_SPAN;
    let mut pairs = starts.iter().flat_map(|&from| {
        ends.iter()
            .filter(move |&&to| to >= from && to - from <= span)
            .map(move |&to| (from, to))
    });
    match (pairs.next(), pairs.next()) {
        (Some(one), None) => Some(one),
        _ => None,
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
        severity: None,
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

/// Sets the Review message of `branch`: what the person says about the review as a whole. Only
/// the person writes it; a blank `text` removes it. The text is kept as written, trimmed.
pub fn set_message(
    store: &mut ReviewStore,
    author: &Author,
    branch: &str,
    text: &str,
) -> Result<(), String> {
    if let Author::Agent(_) = author {
        return Err("only the person writes the Review message".to_owned());
    }
    let branch = branch.trim();
    if branch.is_empty() {
        return Err("the Review message belongs to a branch: check one out first".to_owned());
    }
    let text = text.trim();
    if text.is_empty() {
        store.messages.remove(branch);
    } else {
        store.messages.insert(branch.to_owned(), text.to_owned());
    }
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
                    messages: std::collections::BTreeMap::new(),
                    verdicts: Vec::new(),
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
    fn the_review_message_is_the_persons_one_per_branch() {
        let mut store = ReviewStore::default();
        set_message(&mut store, &Author::Human, "topic", "  Look at rounding.\n").unwrap();
        assert_eq!(store.messages["topic"], "Look at rounding.");
        assert!(set_message(&mut store, &Author::agent("claude").unwrap(), "topic", "x").is_err());
        assert!(set_message(&mut store, &Author::Human, " ", "x").is_err());
        set_message(&mut store, &Author::Human, "topic", "  ").unwrap();
        assert!(store.messages.is_empty());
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
    fn a_comment_whose_lines_changed_sits_between_the_lines_around_them() {
        let thread = ReviewThread {
            id: 1,
            anchor: anchor(6, 6),
            status: ReviewStatus::Handled,
            author: "human".into(),
            body: "Call two here.".into(),
            created_at: 0,
            replies: Vec::new(),
            severity: None,
        };
        // `one();` in b became two lines, and the file grew above it.
        let fixed = "// top\nfn a() {\n    one();\n}\n\nfn b() {\n    two();\n    three();\n}\n";
        let placed = place(&thread, fixed);
        assert_eq!(placed.placement, Placement::Changed { start: 7, end: 8 });
        assert_eq!(placed.now, ["    two();", "    three();"]);
        // Its lines removed outright: it sits on the line above.
        let gone = "fn a() {\n    one();\n}\n\nfn b() {\n}\n";
        let placed = place(&thread, gone);
        assert_eq!(placed.placement, Placement::Changed { start: 5, end: 5 });
        assert!(placed.now.is_empty());
        // The lines around it twice: nothing tells which, so it is outdated.
        let twice = format!("{gone}{gone}");
        assert_eq!(locate(&thread.anchor, &twice), Placement::Outdated);
        // Too far apart: what is between is not its place.
        let far = format!(
            "fn a() {{\n    zero();\n}}\n\nfn b() {{\n{}}}\n",
            "    x();\n".repeat(CHANGED_SPAN + 2)
        );
        assert_eq!(locate(&thread.anchor, &far), Placement::Outdated);
    }

    #[test]
    fn a_comment_at_the_top_of_a_file_takes_the_top_for_the_lines_above_it() {
        let a = anchor(1, 1);
        assert!(a.before.is_empty());
        let changed = "fn a(x: u8) {\n    one();\n}\n\nfn b() {\n    one();\n}\n";
        assert_eq!(locate(&a, changed), Placement::Changed { start: 1, end: 1 });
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
