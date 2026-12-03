//! Draws review comments: the mark in the gutter of the lines a thread is on, a thread's header,
//! the code it is on and its messages, the Review screen's groups, and Status's summary row.
//! A thread's state shows in its icon's shape, not only its color.

use ratatui::style::Color;
use ratatui::text::{Line, Span};

use gm_schema::{PlacedThread, ReviewPlacement};
use gm_view::time::relative_time;

use crate::draw::{BOLD, DIM, NUMBER_WIDTH, color, cut, now_secs, wrap};
use crate::icons;
use crate::nav::sections::Row;
use crate::review::{self, Turn};
use crate::status::Item;
use crate::ui::App;

/// Lines of code a thread's code shows, before "and N more lines".
const CODE_LINES: usize = 8;
/// The rail at the left of a thread's rows under a line of code.
const RAIL: &str = "│ ";

/// A thread's icon and its color, by where it stands.
pub fn badge(placed: &PlacedThread) -> (&'static str, Color) {
    match (review::turn(placed), review::state_word(placed)) {
        (Turn::Resolved, _) => (icons::COMMENT_RESOLVED, Color::DarkGray),
        (Turn::Waiting, "asked") => (icons::COMMENT_ASKED, Color::Magenta),
        (Turn::Waiting, _) => (icons::COMMENT_HANDLED, Color::Blue),
        (Turn::Open, _) => (icons::COMMENT_OPEN, Color::Yellow),
    }
}

/// The mark in the selection column of a line a thread is on: its icon on its first line, a bar
/// on the others. The thread that most needs the person wins when several hold the line.
pub fn gutter(app: &App, row: &Row<'_, Item>) -> Option<Span<'static>> {
    let (path, line, _) = review::worktree_line(&app.repo, &row.section.item)?;
    let placed = review::on_line(&app.repo, path, line, app.review_view.resolved)
        .min_by_key(|placed| (review::turn(placed), placed.thread.id))?;
    let (icon, tone) = badge(placed);
    let first = placed
        .placement
        .lines()
        .is_some_and(|(start, _)| start == line);
    Some(Span::styled(if first { icon } else { "┃" }, color(tone)))
}

/// The lines of a review row, `width` columns wide; `None` for any other row.
pub fn lines(app: &App, row: &Row<'_, Item>, width: usize) -> Option<Vec<Line<'static>>> {
    let repo = &app.repo;
    // A thread's rows hang from its header: its rail stands under the header's corner.
    let depth = match row.section.item {
        Item::Quote { .. } | Item::Message { .. } => row.depth.saturating_sub(1),
        _ => row.depth,
    };
    let indent = " ".repeat(depth * 2);
    let out = match &row.section.item {
        Item::ReviewSummary => vec![summary(app)],
        Item::ReviewGroup { title, count } => vec![Line::from(vec![
            Span::raw(format!("{indent}{} ", fold(row))),
            Span::styled((*title).to_owned(), BOLD),
            Span::styled(format!("  {count}"), DIM),
        ])],
        Item::Thread { thread, listed } => {
            let placed = review::find(repo, *thread)?;
            let text = if *listed {
                listed_header(placed, row)
            } else {
                header(placed, row)
            };
            vec![cut_line(&indent, text, width)]
        }
        Item::Quote { thread } => code(review::find(repo, *thread)?, &indent, width),
        Item::Message { thread, index } => {
            message(review::find(repo, *thread)?, *index, &indent, width)
        }
        _ => return None,
    };
    Some(out)
}

fn fold(row: &Row<'_, Item>) -> &'static str {
    if row.folded {
        icons::FOLDED
    } else {
        icons::UNFOLDED
    }
}

/// Status's row: what waits for the person, what is open, what is resolved.
fn summary(app: &App) -> Line<'static> {
    let (waiting, open, resolved) = review::counts(&app.repo);
    let mut spans = vec![Span::styled("Review: ", BOLD)];
    let mut parts: Vec<Span> = Vec::new();
    if waiting > 0 {
        parts.push(Span::styled(
            format!("{} {waiting} waiting for you", icons::COMMENT_HANDLED),
            color(Color::Blue),
        ));
    }
    if open > 0 {
        parts.push(Span::raw(format!("{open} open")));
    }
    if resolved > 0 {
        parts.push(Span::styled(format!("{resolved} resolved"), DIM));
    }
    for (at, part) in parts.into_iter().enumerate() {
        if at > 0 {
            spans.push(Span::styled(" · ", DIM));
        }
        spans.push(part);
    }
    spans.push(Span::styled("   g r to review", DIM));
    Line::from(spans)
}

/// The words of the last message: the latest reply, else the comment.
fn last_words(placed: &PlacedThread) -> (&str, &str, i64) {
    let thread = &placed.thread;
    thread.replies.last().map_or(
        (
            thread.author.as_str(),
            thread.body.as_str(),
            thread.created_at,
        ),
        |reply| (reply.author.as_str(), reply.body.as_str(), reply.created_at),
    )
}

/// A thread's header under its line: its icon, id, state, who wrote it and when, and what became
/// of its lines; folded, the first line of its last message too.
fn header(placed: &PlacedThread, row: &Row<'_, Item>) -> Vec<Span<'static>> {
    let thread = &placed.thread;
    let (icon, tone) = badge(placed);
    let mut spans = vec![
        Span::styled(format!("╭─ {} ", fold(row)), DIM),
        Span::styled(
            format!("{icon} #{} {}", thread.id, review::state_word(placed)),
            color(tone),
        ),
        Span::styled(
            format!(
                " · {} · {}",
                review::who(&thread.author),
                relative_time(now_secs(), thread.created_at)
            ),
            DIM,
        ),
    ];
    match placed.placement {
        ReviewPlacement::Changed { .. } => spans.push(Span::styled(
            " · its lines changed since",
            color(Color::Blue),
        )),
        ReviewPlacement::Outdated => spans.push(Span::styled(" · outdated", color(Color::Yellow))),
        ReviewPlacement::At { .. } => {}
    }
    if row.folded {
        let (_, words, _) = last_words(placed);
        spans.push(Span::raw(format!(
            "  {}",
            words.lines().next().unwrap_or_default()
        )));
    }
    spans
}

/// A thread as the Review screen lists it: icon, id, where it is, who spoke last and when, and the
/// first line of what they said.
fn listed_header(placed: &PlacedThread, row: &Row<'_, Item>) -> Vec<Span<'static>> {
    let thread = &placed.thread;
    let (icon, tone) = badge(placed);
    let (author, words, at) = last_words(placed);
    let outdated = if placed.placement == ReviewPlacement::Outdated {
        " · outdated"
    } else {
        ""
    };
    vec![
        Span::raw(format!("{} ", fold(row))),
        Span::styled(format!("{icon} #{:<4}", thread.id), color(tone)),
        Span::raw(format!("{}  ", review::place(placed))),
        Span::styled(review::who(author).to_owned(), BOLD),
        Span::styled(
            format!(
                " {} · {}{outdated}   ",
                review::state_word(placed),
                relative_time(now_secs(), at)
            ),
            DIM,
        ),
        Span::raw(words.lines().next().unwrap_or_default().to_owned()),
    ]
}

/// `spans` after `indent`, cut to `width` columns as one line.
fn cut_line(indent: &str, spans: Vec<Span<'static>>, width: usize) -> Line<'static> {
    let mut room = width.saturating_sub(indent.chars().count());
    let mut out = vec![Span::raw(indent.to_owned())];
    for span in spans {
        if room == 0 {
            break;
        }
        let len = span.content.chars().count();
        if len <= room {
            room -= len;
            out.push(span);
        } else {
            out.push(Span::styled(cut(&span.content, room), span.style));
            room = 0;
        }
    }
    Line::from(out)
}

/// The code a thread is on: as it is, numbered; or, when its lines changed, as written (removed)
/// and what is there now (added); or, when outdated, as written.
fn code(placed: &PlacedThread, indent: &str, width: usize) -> Vec<Line<'static>> {
    let rail = format!("{indent}{RAIL}");
    let room = width.saturating_sub(rail.chars().count());
    let shown = |sign: &str, lines: &[String], tone: Option<Color>| -> Vec<Line<'static>> {
        let mut out: Vec<Line> = lines
            .iter()
            .take(CODE_LINES)
            .map(|line| {
                let style = tone.map_or(DIM, color);
                Line::from(vec![
                    Span::styled(rail.clone(), DIM),
                    Span::styled(cut(&format!("{sign}{line}"), room), style),
                ])
            })
            .collect();
        let more = lines.len().saturating_sub(CODE_LINES);
        if more > 0 {
            let word = if more == 1 { "line" } else { "lines" };
            out.push(Line::from(vec![
                Span::styled(rail.clone(), DIM),
                Span::styled(format!("and {more} more {word}"), DIM),
            ]));
        }
        out
    };
    let title = |text: String| {
        Line::from(vec![
            Span::styled(rail.clone(), DIM),
            Span::styled(cut(&text, room), DIM),
        ])
    };
    let anchor = &placed.thread.anchor;
    match placed.placement {
        ReviewPlacement::At { start, .. } => {
            let numbered: Vec<String> = placed
                .now
                .iter()
                .zip(start..)
                .map(|(line, n)| format!("{n:>NUMBER_WIDTH$} │ {line}"))
                .collect();
            shown("", &numbered, None)
        }
        ReviewPlacement::Changed { start, end } => {
            let mut out = vec![title(format!(
                "Lines {}–{} as written, then lines {start}–{end} now:",
                anchor.start_line, anchor.end_line
            ))];
            out.extend(shown("- ", &anchor.lines, Some(Color::Red)));
            if placed.now.is_empty() {
                out.push(title("Nothing is left in their place.".to_owned()));
            } else {
                out.extend(shown("+ ", &placed.now, Some(Color::Green)));
            }
            out
        }
        ReviewPlacement::Outdated => {
            let mut out = vec![title(format!(
                "Lines {}–{} as written; they are no longer in the file:",
                anchor.start_line, anchor.end_line
            ))];
            out.extend(shown("", &anchor.lines, None));
            out
        }
    }
}

/// The comment (`index` 0) or a reply: who and when, then the text, wrapped.
fn message(placed: &PlacedThread, index: usize, indent: &str, width: usize) -> Vec<Line<'static>> {
    let thread = &placed.thread;
    let (author, body, at) = match index {
        0 => (
            thread.author.as_str(),
            thread.body.as_str(),
            thread.created_at,
        ),
        n => match thread.replies.get(n - 1) {
            Some(reply) => (reply.author.as_str(), reply.body.as_str(), reply.created_at),
            None => return Vec::new(),
        },
    };
    let rail = format!("{indent}{RAIL}");
    let room = width.saturating_sub(rail.chars().count()).max(10);
    let who_style = if author.starts_with("agent:") {
        color(Color::Magenta).patch(BOLD)
    } else {
        BOLD
    };
    let mut out = vec![Line::from(vec![
        Span::styled(rail.clone(), DIM),
        Span::styled(review::who(author).to_owned(), who_style),
        Span::styled(format!(" · {}", relative_time(now_secs(), at)), DIM),
    ])];
    out.extend(
        wrap(body, room)
            .into_iter()
            .map(|line| Line::from(vec![Span::styled(rail.clone(), DIM), Span::raw(line)])),
    );
    out
}
