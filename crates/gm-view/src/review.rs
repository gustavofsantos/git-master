//! Review comments as the front ends show them: whose turn a thread is, the word for where it
//! stands, who wrote it, where it is, and which threads show under a line of the working tree.
//! The threads come from the engine's review commands, already placed in the working tree.

use gm_schema::{PlacedThread, ReviewPlacement, ReviewStatus};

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

/// One row of a thread drawn under the line it ends on, in a list of rows of one height.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThreadPart {
    /// Its place, state and actions.
    Header,
    /// Its lines changed since it was written: a note, then the lines as written and as they
    /// read now.
    Changed,
    Was(usize),
    Now(usize),
    /// Who wrote message `0` (the comment) or `n` (reply `n - 1`), and when.
    Author(usize),
    /// One line of a message's text: bytes `start..end` of it.
    Text {
        message: usize,
        start: usize,
        end: usize,
    },
}

/// Whether a thread starts folded to its header: a resolved one does.
#[must_use]
pub fn starts_folded(placed: &PlacedThread) -> bool {
    placed.thread.status == ReviewStatus::Resolved
}

/// Message `message` of a thread: its author, its time (Unix seconds) and its text. Message `0`
/// is the comment, the others its replies in order.
#[must_use]
pub fn message(placed: &PlacedThread, message: usize) -> Option<(&str, i64, &str)> {
    let thread = &placed.thread;
    if message == 0 {
        return Some((&thread.author, thread.created_at, &thread.body));
    }
    let reply = thread.replies.get(message - 1)?;
    Some((&reply.author, reply.created_at, &reply.body))
}

/// The rows of a thread: its header, then, unless `folded`, the code it was written on when
/// that changed, and each message with its text cut into lines. `wrap` gives, for one line of
/// text, the byte offsets where each further row starts.
pub fn thread_parts(
    placed: &PlacedThread,
    folded: bool,
    wrap: &mut dyn FnMut(&str) -> Vec<usize>,
) -> Vec<ThreadPart> {
    let mut parts = vec![ThreadPart::Header];
    if folded {
        return parts;
    }
    if !matches!(placed.placement, ReviewPlacement::At { .. }) {
        parts.push(ThreadPart::Changed);
        parts.extend((0..placed.thread.anchor.lines.len()).map(ThreadPart::Was));
        parts.extend((0..placed.now.len()).map(ThreadPart::Now));
    }
    for index in 0..=placed.thread.replies.len() {
        let Some((_, _, body)) = message(placed, index) else {
            continue;
        };
        parts.push(ThreadPart::Author(index));
        let mut offset = 0;
        for line in body.split('\n') {
            let mut start = 0;
            for at in wrap(line) {
                if at > start && at < line.len() && line.is_char_boundary(at) {
                    parts.push(ThreadPart::Text {
                        message: index,
                        start: offset + start,
                        end: offset + at,
                    });
                    start = at;
                }
            }
            parts.push(ThreadPart::Text {
                message: index,
                start: offset + start,
                end: offset + line.len(),
            });
            offset += line.len() + 1;
        }
    }
    parts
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
                severity: None,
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

    #[test]
    fn a_thread_lists_each_message_with_its_text_cut_where_wrap_says() {
        let mut thread = placed(1, ReviewStatus::Open, &["agent:claude"]);
        thread.thread.body = "abcdef\nxy".into();
        let mut wrap = |line: &str| if line.len() > 4 { vec![4] } else { Vec::new() };
        let parts = thread_parts(&thread, false, &mut wrap);
        assert_eq!(
            parts,
            vec![
                ThreadPart::Header,
                ThreadPart::Author(0),
                ThreadPart::Text {
                    message: 0,
                    start: 0,
                    end: 4
                },
                ThreadPart::Text {
                    message: 0,
                    start: 4,
                    end: 6
                },
                ThreadPart::Text {
                    message: 0,
                    start: 7,
                    end: 9
                },
                ThreadPart::Author(1),
                ThreadPart::Text {
                    message: 1,
                    start: 0,
                    end: 2
                },
            ]
        );
        let (_, _, body) = message(&thread, 0).unwrap();
        assert_eq!(&body[7..9], "xy");
        assert_eq!(
            thread_parts(&thread, true, &mut wrap),
            vec![ThreadPart::Header]
        );
    }

    #[test]
    fn a_thread_whose_lines_changed_shows_them_as_written_and_as_now() {
        let mut thread = placed(1, ReviewStatus::Open, &[]);
        thread.placement = ReviewPlacement::Changed { start: 2, end: 3 };
        thread.now = vec!["a".into(), "b".into()];
        let parts = thread_parts(&thread, false, &mut |_| Vec::new());
        assert_eq!(
            &parts[..5],
            &[
                ThreadPart::Header,
                ThreadPart::Changed,
                ThreadPart::Was(0),
                ThreadPart::Now(0),
                ThreadPart::Now(1),
            ]
        );
        assert!(starts_folded(&placed(2, ReviewStatus::Resolved, &[])));
    }
}
