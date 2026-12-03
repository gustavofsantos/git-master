//! Review comments as the front ends show them: whose turn a thread is, the word for where it
//! stands, who wrote it, where it is, and which threads show under a line of the working tree.
//! The threads come from the engine's review commands, already placed in the working tree.

use gm_schema::{PlacedThread, ReviewStatus};

/// Whose turn a thread is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Turn {
    /// Handled by an agent, or asked by one: the person reads it next.
    Waiting,
    /// Open, waiting for someone to work on it.
    Open,
    Resolved,
}

impl Turn {
    #[must_use]
    pub fn title(self) -> &'static str {
        match self {
            Turn::Waiting => "Waiting for you",
            Turn::Open => "Open",
            Turn::Resolved => "Resolved",
        }
    }
}

/// Who wrote the last word of a thread: its latest reply, else the comment.
#[must_use]
pub fn last_author(placed: &PlacedThread) -> &str {
    placed
        .thread
        .replies
        .last()
        .map_or(placed.thread.author.as_str(), |reply| reply.author.as_str())
}

/// Whether `author` is an agent (`agent:<name>`) rather than the person.
#[must_use]
pub fn is_agent(author: &str) -> bool {
    author.starts_with("agent:")
}

/// Whose turn `placed` is: a handled thread waits for the person, and so does an open one whose
/// last word is an agent's, a question or a comment of its own.
#[must_use]
pub fn turn(placed: &PlacedThread) -> Turn {
    match placed.thread.status {
        ReviewStatus::Resolved => Turn::Resolved,
        ReviewStatus::Handled => Turn::Waiting,
        ReviewStatus::Open if is_agent(last_author(placed)) => Turn::Waiting,
        ReviewStatus::Open => Turn::Open,
    }
}

/// The word for where a thread stands: `open`, `handled`, `resolved`, or `asked` for an open
/// thread whose last word is an agent's.
#[must_use]
pub fn state_word(placed: &PlacedThread) -> &'static str {
    match (placed.thread.status, turn(placed)) {
        (ReviewStatus::Open, Turn::Waiting) => "asked",
        (ReviewStatus::Open, _) => "open",
        (ReviewStatus::Handled, _) => "handled",
        (ReviewStatus::Resolved, _) => "resolved",
    }
}

/// An author as a person reads it: `you`, or the agent's name.
#[must_use]
pub fn who(author: &str) -> &str {
    match author.strip_prefix("agent:") {
        Some(name) => name,
        None => "you",
    }
}

/// `path:12`, `path:12–15`, or the path alone when the thread is outdated.
#[must_use]
pub fn place(placed: &PlacedThread) -> String {
    let path = &placed.thread.anchor.path;
    match placed.placement.lines() {
        Some((start, end)) if start == end => format!("{path}:{start}"),
        Some((start, end)) => format!("{path}:{start}–{end}"),
        None => path.clone(),
    }
}

/// The threads in the order a list shows them: by file, then by line, outdated last, then by id.
#[must_use]
pub fn ordered(threads: &[PlacedThread]) -> Vec<&PlacedThread> {
    let mut out: Vec<&PlacedThread> = threads.iter().collect();
    out.sort_by(|a, b| {
        let key = |placed: &PlacedThread| {
            (
                placed
                    .placement
                    .lines()
                    .map_or(u32::MAX, |(start, _)| start),
                placed.thread.id,
            )
        };
        a.thread
            .anchor
            .path
            .cmp(&b.thread.anchor.path)
            .then_with(|| key(a).cmp(&key(b)))
    });
    out
}

/// How many threads wait for the person, are open and are resolved.
#[must_use]
pub fn counts(threads: &[PlacedThread]) -> (usize, usize, usize) {
    let of = |wanted| threads.iter().filter(|p| turn(p) == wanted).count();
    (of(Turn::Waiting), of(Turn::Open), of(Turn::Resolved))
}

/// The thread with id `id`.
#[must_use]
pub fn find(threads: &[PlacedThread], id: u64) -> Option<&PlacedThread> {
    threads.iter().find(|placed| placed.thread.id == id)
}

/// The threads that are not resolved on the file at `path`.
#[must_use]
pub fn unresolved_on(threads: &[PlacedThread], path: &str) -> usize {
    threads
        .iter()
        .filter(|placed| {
            placed.thread.anchor.path == path && placed.thread.status != ReviewStatus::Resolved
        })
        .count()
}

/// The threads shown on a line: those whose lines hold `line` of `path`, resolved ones only when
/// `resolved` is on.
pub fn on_line<'a, 'p>(
    threads: &'a [PlacedThread],
    path: &'p str,
    line: u32,
    resolved: bool,
) -> impl Iterator<Item = &'a PlacedThread> + use<'a, 'p> {
    threads.iter().filter(move |placed| {
        placed.thread.anchor.path == path
            && (resolved || placed.thread.status != ReviewStatus::Resolved)
            && placed
                .placement
                .lines()
                .is_some_and(|(start, end)| (start..=end).contains(&line))
    })
}

/// The threads that end on `line` of `path`, whose last line there reads `text`: each shows under
/// that line. A thread whose lines were all removed sits on the line above, which is not its own
/// text, so it is not checked.
#[must_use]
pub fn ending_on<'a>(
    threads: &'a [PlacedThread],
    path: &str,
    line: u32,
    text: &str,
    resolved: bool,
) -> Vec<&'a PlacedThread> {
    on_line(threads, path, line, resolved)
        .filter(|placed| {
            placed.placement.lines().is_some_and(|(_, end)| end == line)
                && placed
                    .now
                    .last()
                    .is_none_or(|last| last.trim_end() == text.trim_end())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use gm_schema::{ReviewAnchor, ReviewPlacement, ReviewReply, ReviewThread};

    fn placed(id: u64, status: ReviewStatus, replies: &[&str]) -> PlacedThread {
        PlacedThread {
            thread: ReviewThread {
                id,
                anchor: ReviewAnchor {
                    path: "src/a.rs".into(),
                    start_line: 2,
                    end_line: 2,
                    lines: vec!["    one();".into()],
                    before: Vec::new(),
                    after: Vec::new(),
                    commit: None,
                    branch: None,
                },
                status,
                author: "human".into(),
                body: "Why one?".into(),
                created_at: 0,
                replies: replies
                    .iter()
                    .map(|author| ReviewReply {
                        author: (*author).into(),
                        body: "ok".into(),
                        created_at: 0,
                    })
                    .collect(),
            },
            placement: ReviewPlacement::At { start: 2, end: 2 },
            now: vec!["    one();".into()],
        }
    }

    #[test]
    fn a_handled_thread_or_an_agents_question_waits_for_the_person() {
        let handled = placed(1, ReviewStatus::Handled, &["agent:claude"]);
        let asked = placed(2, ReviewStatus::Open, &["agent:claude"]);
        let answered = placed(3, ReviewStatus::Open, &["agent:claude", "human"]);
        assert_eq!(turn(&handled), Turn::Waiting);
        assert_eq!((turn(&asked), state_word(&asked)), (Turn::Waiting, "asked"));
        assert_eq!(
            (turn(&answered), state_word(&answered)),
            (Turn::Open, "open")
        );
        assert_eq!(
            turn(&placed(4, ReviewStatus::Resolved, &[])),
            Turn::Resolved
        );
    }

    #[test]
    fn a_thread_ends_on_its_last_line_only_while_that_line_reads_the_same() {
        let threads = vec![placed(1, ReviewStatus::Open, &[])];
        assert_eq!(
            ending_on(&threads, "src/a.rs", 2, "    one();", false).len(),
            1
        );
        assert!(ending_on(&threads, "src/a.rs", 2, "    two();", false).is_empty());
        assert!(ending_on(&threads, "src/b.rs", 2, "    one();", false).is_empty());
    }

    #[test]
    fn resolved_threads_show_on_a_line_only_when_asked_for() {
        let threads = vec![placed(1, ReviewStatus::Resolved, &[])];
        assert_eq!(on_line(&threads, "src/a.rs", 2, false).count(), 0);
        assert_eq!(on_line(&threads, "src/a.rs", 2, true).count(), 1);
        assert_eq!(unresolved_on(&threads, "src/a.rs"), 0);
    }

    #[test]
    fn the_list_order_is_by_path_then_line_with_outdated_last() {
        let mut a = placed(1, ReviewStatus::Open, &[]);
        a.placement = ReviewPlacement::Outdated;
        let b = placed(2, ReviewStatus::Open, &[]);
        let mut c = placed(3, ReviewStatus::Open, &[]);
        c.thread.anchor.path = "src/0.rs".into();
        let threads = vec![a, b, c];
        let ids: Vec<u64> = ordered(&threads).iter().map(|p| p.thread.id).collect();
        assert_eq!(ids, vec![3, 2, 1]);
    }
}
