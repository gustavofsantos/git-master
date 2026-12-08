//! What a diff line is drawn with beyond its text: the part of a changed line that differs from
//! the line it replaces (word marks), and the syntax roles of its text. Pure: a hunk in, ranges
//! out.

use std::ops::Range;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use gm_core::syntax::{Language, highlight_within};
use gm_schema::{HighlightSpan, Hunk, LineKind, SyntaxRole};

use crate::diff_rows::TAB_STOP;

/// How long the syntax of one hunk may take. A hunk that needs more is drawn with no color.
const HUNK_BUDGET: Duration = Duration::from_millis(50);

/// For each line of `hunk`, the bytes of its text that differ from the line it is paired with,
/// when only part of the line changed. In a run of removed lines followed by a run of added
/// lines, the first removed line pairs with the first added line, and so on. A whole line that
/// changed, or an unpaired one, has no mark: its tint already says it changed.
#[must_use]
pub fn word_marks(hunk: &Hunk) -> Vec<Option<Range<usize>>> {
    let lines = &hunk.lines;
    let mut marks = vec![None; lines.len()];
    let mut at = 0;
    while at < lines.len() {
        if lines[at].kind != LineKind::Removed {
            at += 1;
            continue;
        }
        let removed_start = at;
        while at < lines.len() && lines[at].kind == LineKind::Removed {
            at += 1;
        }
        let added_start = at;
        while at < lines.len() && lines[at].kind == LineKind::Added {
            at += 1;
        }
        let removed = removed_start..added_start;
        let added = added_start..at;
        for (old, new) in removed.zip(added) {
            if let Some((old_range, new_range)) = changed_part(&lines[old].text, &lines[new].text) {
                marks[old] = Some(old_range);
                marks[new] = Some(new_range);
            }
        }
    }
    marks
}

/// The middle of `old` and of `new` that differ, after their common start and end, when the
/// lines share enough to make the mark worth drawing: something in common, and not all of
/// either line changed.
fn changed_part(old: &str, new: &str) -> Option<(Range<usize>, Range<usize>)> {
    let prefix: usize = old
        .chars()
        .zip(new.chars())
        .take_while(|(a, b)| a == b)
        .map(|(a, _)| a.len_utf8())
        .sum();
    let old_rest = &old[prefix..];
    let new_rest = &new[prefix..];
    let suffix: usize = old_rest
        .chars()
        .rev()
        .zip(new_rest.chars().rev())
        .take_while(|(a, b)| a == b)
        .map(|(a, _)| a.len_utf8())
        .sum();
    let old_range = whole_words(old, prefix, old.len() - suffix);
    let new_range = whole_words(new, prefix, new.len() - suffix);
    let prefix = old_range.start.min(new_range.start);
    let suffix = (old.len() - old_range.end).min(new.len() - new_range.end);
    let shared = old[..prefix].trim().len() + old[old.len() - suffix..].trim().len();
    if shared == 0 || (old_range.is_empty() && new_range.is_empty()) {
        return None;
    }
    // A line that changed almost everywhere reads better as a plain changed line.
    let longest = old.trim().len().max(new.trim().len());
    if shared * 4 < longest {
        return None;
    }
    Some((old_range, new_range))
}

/// `start..end` of `text` widened to whole words, so a mark never cuts a name in two.
fn whole_words(text: &str, start: usize, end: usize) -> Range<usize> {
    let word = |ch: char| ch.is_alphanumeric() || ch == '_';
    let mut start = start;
    while let Some(before) = text[..start].chars().next_back() {
        let starts_word = text[start..].chars().next().is_some_and(word);
        if !(word(before) && (starts_word || start == end)) {
            break;
        }
        start -= before.len_utf8();
    }
    let mut end = end.max(start);
    while let Some(after) = text[end..].chars().next() {
        let ends_word = text[..end].chars().next_back().is_some_and(word);
        if !(word(after) && ends_word) {
            break;
        }
        end += after.len_utf8();
    }
    start..end
}

/// For each line of `hunk`, its syntax spans, relative to the start of the line. The old side
/// (context and removed lines) and the new side (context and added lines) are each read as one
/// text, so a line is colored with what comes before it in the hunk. A hunk that cannot be read
/// in time has no spans.
#[must_use]
pub fn hunk_spans(hunk: &Hunk, language: Language) -> Vec<Vec<HighlightSpan>> {
    let mut spans = vec![Vec::new(); hunk.lines.len()];
    for new_side in [false, true] {
        let mut text = String::new();
        let mut starts = Vec::new();
        for (index, line) in hunk.lines.iter().enumerate() {
            let on_side = match line.kind {
                LineKind::Context => true,
                LineKind::Added => new_side,
                LineKind::Removed => !new_side,
            };
            if on_side {
                starts.push((index, text.len(), line.text.len()));
                text.push_str(&line.text);
                text.push('\n');
            }
        }
        if starts.is_empty() {
            continue;
        }
        let stop = AtomicBool::new(false);
        let Some(found) = highlight_within(language, &text, &stop, HUNK_BUDGET) else {
            continue;
        };
        let mut next = 0;
        for (index, start, len) in starts {
            // Context lines take the new side's colors.
            if !new_side && hunk.lines[index].kind == LineKind::Context {
                continue;
            }
            let end = start + len;
            while next < found.len() && found[next].end <= start {
                next += 1;
            }
            let mut own = Vec::new();
            let mut at = next;
            while at < found.len() && found[at].start < end {
                let span = found[at];
                own.push(HighlightSpan {
                    start: span.start.max(start) - start,
                    end: span.end.min(end) - start,
                    role: span.role,
                });
                at += 1;
            }
            spans[index] = own;
        }
    }
    spans
}

/// A piece of a drawn diff line: its text, its syntax role, and whether it is in the line's
/// word mark.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinePiece {
    pub text: String,
    pub role: Option<SyntaxRole>,
    pub marked: bool,
}

/// `text` from column `from` on, in pieces of one role and mark each. Tabs become spaces up to
/// the next stop; a wide character cut in two leaves a space for its visible half. The pieces
/// join to the visible text.
#[must_use]
pub fn line_pieces(
    text: &str,
    from: usize,
    spans: &[HighlightSpan],
    mark: Option<&Range<usize>>,
) -> Vec<LinePiece> {
    let mut pieces: Vec<LinePiece> = Vec::new();
    let mut column = 0;
    let mut next = 0;
    for (at, ch) in text.char_indices() {
        let width = if ch == '\t' {
            TAB_STOP - column % TAB_STOP
        } else {
            unicode_width::UnicodeWidthChar::width(ch).unwrap_or(0)
        };
        let end = column + width;
        if end <= from {
            column = end;
            continue;
        }
        while next < spans.len() && spans[next].end <= at {
            next += 1;
        }
        let role = spans
            .get(next)
            .filter(|span| span.start <= at)
            .map(|span| span.role);
        let marked = mark.is_some_and(|range| range.contains(&at));
        let shown: String = if column < from {
            " ".repeat(end - from)
        } else if ch == '\t' {
            " ".repeat(width)
        } else {
            ch.to_string()
        };
        column = end;
        match pieces.last_mut() {
            Some(last) if last.role == role && last.marked == marked => last.text.push_str(&shown),
            _ => pieces.push(LinePiece {
                text: shown,
                role,
                marked,
            }),
        }
    }
    pieces
}

#[cfg(test)]
mod tests {
    use super::*;
    use gm_schema::{DiffLine, HunkId};

    fn line(kind: LineKind, text: &str) -> DiffLine {
        DiffLine {
            kind,
            old_no: None,
            new_no: None,
            text: text.to_owned(),
            no_newline: false,
        }
    }

    fn hunk(lines: Vec<DiffLine>) -> Hunk {
        Hunk {
            id: HunkId("h".to_owned()),
            old_start: 1,
            old_lines: 1,
            new_start: 1,
            new_lines: 1,
            header: String::new(),
            commit: None,
            lines,
        }
    }

    #[test]
    fn a_replaced_word_is_marked_on_both_lines() {
        let h = hunk(vec![
            line(LineKind::Context, "fn main() {"),
            line(LineKind::Removed, "    let x = a * 2;"),
            line(LineKind::Added, "    let x = a.saturating_mul(3);"),
        ]);
        let marks = word_marks(&h);
        assert_eq!(marks[0], None);
        let old = marks[1].clone().unwrap();
        let new = marks[2].clone().unwrap();
        assert_eq!(&h.lines[1].text[old], " * 2");
        assert_eq!(&h.lines[2].text[new], ".saturating_mul(3)");
    }

    #[test]
    fn a_mark_covers_whole_words() {
        let h = hunk(vec![
            line(LineKind::Removed, "filter(|t| !t.done).count()"),
            line(LineKind::Added, "filter(|t| t.status.is_open()).count()"),
        ]);
        let marks = word_marks(&h);
        assert_eq!(&h.lines[0].text[marks[0].clone().unwrap()], "!t.done");
        assert_eq!(
            &h.lines[1].text[marks[1].clone().unwrap()],
            "t.status.is_open()"
        );
    }

    #[test]
    fn lines_pair_in_order_and_an_unpaired_line_has_no_mark() {
        let h = hunk(vec![
            line(LineKind::Removed, "alpha = 1"),
            line(LineKind::Removed, "beta = 2"),
            line(LineKind::Added, "alpha = 10"),
        ]);
        let marks = word_marks(&h);
        assert!(marks[0].is_some());
        assert_eq!(marks[1], None);
        assert!(marks[2].is_some());
    }

    #[test]
    fn a_line_that_changed_everywhere_has_no_mark() {
        let h = hunk(vec![
            line(LineKind::Removed, "println!(\"hi\");"),
            line(LineKind::Added, "return completely_different_value;"),
        ]);
        assert_eq!(word_marks(&h), vec![None, None]);
    }

    #[test]
    fn pieces_join_to_the_visible_text_and_split_on_the_mark() {
        let pieces = line_pieces("let x = 1;", 0, &[], Some(&(4..5)));
        let joined: String = pieces.iter().map(|p| p.text.as_str()).collect();
        assert_eq!(joined, "let x = 1;");
        assert_eq!(pieces.len(), 3);
        assert!(pieces[1].marked);
        assert_eq!(pieces[1].text, "x");
    }

    #[test]
    fn pieces_skip_scrolled_columns_and_expand_tabs() {
        let pieces = line_pieces("\tab", 2, &[], None);
        assert_eq!(pieces[0].text, "  ab");
        let pieces = line_pieces("abcdef", 2, &[], None);
        assert_eq!(pieces[0].text, "cdef");
    }

    #[test]
    fn pieces_take_the_role_of_their_span() {
        let spans = [HighlightSpan {
            start: 0,
            end: 3,
            role: SyntaxRole::Keyword,
        }];
        let pieces = line_pieces("let x", 0, &spans, None);
        assert_eq!(pieces[0].role, Some(SyntaxRole::Keyword));
        assert_eq!(pieces[0].text, "let");
        assert_eq!(pieces[1].role, None);
    }

    #[test]
    fn a_rust_hunk_is_colored_on_both_sides() {
        let Some(rust) = gm_core::syntax::language_for_path("a.rs") else {
            return;
        };
        let h = hunk(vec![
            line(LineKind::Context, "fn main() {"),
            line(LineKind::Removed, "    let x = 1;"),
            line(LineKind::Added, "    let y = 2;"),
        ]);
        let spans = hunk_spans(&h, rust);
        assert_eq!(spans.len(), 3);
        for index in 0..3 {
            assert!(!spans[index].is_empty(), "line {index} has no color");
            for span in &spans[index] {
                assert!(span.end <= h.lines[index].text.len());
            }
        }
    }
}
