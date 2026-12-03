//! Draws the companion: the top screen's rows, the mode line with the trail, the hint
//! line, and the overlays (the which-key menu, the text box, the question, the search line,
//! the keys). Colors are the terminal's own, icons are Nerd Font; with
//! `NO_COLOR` set, nothing is colored. Every clickable thing is recorded in
//! `App::hits` with what a click does.

use std::time::{Instant, SystemTime, UNIX_EPOCH};

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Clear, Paragraph, Wrap};

use gm_schema::{LineKind, RefKind, RefLabel, SyntaxRole};
use gm_view::diff_rows::Row as DiffRow;
use gm_view::history_graph::{GRAPH_SLOTS, Tint, overflow_label};
use gm_view::time::relative_time;

use crate::data::{Group, LineColors};
use crate::graph_cells::{self, Cell};
use crate::icons;
use crate::image_rows;
use crate::nav::keys::show_sequence;
use crate::nav::prompt::Answer;
use crate::nav::sections::Row;
use crate::palette::{self, Tints};
use crate::scrollbar::Bar;
use crate::status::{self, Item, LineChange, Mark};
use crate::ui::{App, Click, Hit, MIN_HEIGHT, MIN_WIDTH, Overlay};

pub(crate) const DIM: Style = Style::new().fg(Color::DarkGray);
pub(crate) const BOLD: Style = Style::new().add_modifier(Modifier::BOLD);
pub(crate) const ON: Style = Style::new().add_modifier(Modifier::REVERSED);
/// The scroll bar's thumb.
const THUMB: Style = Style::new().fg(Color::Gray);
const SCROLL_THUMB: &str = "█";
/// The File screen's change signs, (not staged, staged): a bar for an added or
/// modified line, and an edge for lines removed after or before it. The staged glyph is
/// open, so the background shows through it.
const SIGN_BAR: (&str, &str) = ("▎", "░");
const SIGN_BELOW: (&str, &str) = ("▁", "_");
const SIGN_ABOVE: (&str, &str) = ("▔", "‾");
/// Columns of a diff line's number.
pub(crate) const NUMBER_WIDTH: usize = 5;

pub(crate) fn color(color: Color) -> Style {
    if no_color() {
        Style::new()
    } else {
        Style::new().fg(color)
    }
}

/// `NO_COLOR` set to anything turns colors off, as the convention asks.
fn no_color() -> bool {
    std::env::var_os("NO_COLOR").is_some_and(|value| !value.is_empty())
}

pub(crate) fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|now| i64::try_from(now.as_secs()).ok())
        .unwrap_or(0)
}

/// Lays out one line of text and clickable parts from the left.
struct Strip {
    area: Rect,
    x: u16,
    spans: Vec<Span<'static>>,
    hits: Vec<Hit>,
}

impl Strip {
    fn new(area: Rect) -> Self {
        Self {
            area,
            x: area.x,
            spans: Vec::new(),
            hits: Vec::new(),
        }
    }

    fn text(&mut self, text: impl Into<String>, style: Style) -> &mut Self {
        let span = Span::styled(text.into(), style);
        self.x = self
            .x
            .saturating_add(u16::try_from(span.width()).unwrap_or(u16::MAX));
        self.spans.push(span);
        self
    }

    fn click(&mut self, text: impl Into<String>, style: Style, click: Click) -> &mut Self {
        let start = self.x;
        self.text(text, style);
        let right = self.area.x + self.area.width;
        if start < right {
            self.hits.push(Hit {
                area: Rect::new(start, self.area.y, self.x.min(right) - start, 1),
                click,
            });
        }
        self
    }

    fn render(self, frame: &mut Frame, hits: &mut Vec<Hit>) {
        frame.render_widget(Paragraph::new(Line::from(self.spans)), self.area);
        hits.extend(self.hits);
    }
}

pub fn draw(frame: &mut Frame, app: &mut App) {
    let size = frame.area();
    app.hits.clear();
    if size.width < MIN_WIDTH || size.height < MIN_HEIGHT {
        let text = format!(
            "GitMaster needs a terminal of at least {MIN_WIDTH}x{MIN_HEIGHT}; this one is {}x{}. \
             Make it larger, or press Ctrl+C twice to quit.",
            size.width, size.height
        );
        frame.render_widget(Paragraph::new(text).wrap(Wrap { trim: true }), size);
        return;
    }
    app.fit_layout(size.width);
    // The banner, while there is one, takes the row above the mode line.
    let banner = u16::from(app.banner.is_some());
    let body = Rect {
        height: size.height - 2 - banner,
        ..size
    };
    if banner > 0 {
        draw_banner(
            frame,
            app,
            Rect {
                y: size.y + size.height - 3,
                height: 1,
                ..size
            },
        );
    }
    app.body_rows = usize::from(body.height);
    draw_rows(frame, app, body);
    draw_mode_line(
        frame,
        app,
        Rect {
            y: size.y + size.height - 2,
            height: 1,
            ..size
        },
    );
    draw_hint_line(
        frame,
        app,
        Rect {
            y: size.y + size.height - 1,
            height: 1,
            ..size
        },
    );
    let now = Instant::now();
    match app.overlays.last() {
        Some(Overlay::Text { .. }) => draw_text_box(frame, app, body, now),
        Some(Overlay::Confirm { .. }) => draw_question(frame, app, body, now),
        Some(Overlay::Search { .. }) => draw_search(frame, app, size),
        Some(Overlay::Files { .. }) => draw_files(frame, app, body, now),
        Some(Overlay::Commands { .. }) => draw_commands(frame, app, body),
        None => draw_menu(frame, app, body),
    }
}

// ---- The screen's rows ----

/// Where the screen's rows start, how far they can, and where the cursor has to go.
pub(crate) struct Placement {
    pub scroll: usize,
    /// The furthest start: the last rows fill the screen from it.
    pub max: usize,
    /// The row the cursor is carried to, when the mouse moved the view off it.
    pub carry: Option<usize>,
}

/// How many terminal lines `row` takes, `width` columns wide: a line of code, of a file or a
/// diff, may wrap over several, as a line of the branch's description always does; every other
/// row is one.
fn row_height(app: &App, row: &Row<'_, Item>, width: usize) -> usize {
    let wrap = app.wraps();
    match &row.section.item {
        Item::Description(text) => description_lines(text, width - 1).len(),
        Item::FileLine { index, .. } if wrap => file_line_height(app, *index, width - 1),
        Item::Line { .. } | Item::Pair { .. } if wrap => {
            code_rows(app, row, false, width - 1, wrap).map_or(1, |lines| lines.len())
        }
        Item::Image(_) | Item::ImagePair { .. } => {
            image_rows::lines(app, &row.section.item, width - 1).map_or(1, |(lines, _)| lines.len())
        }
        Item::Quote { .. } | Item::Message { .. } => {
            crate::review_draw::lines(app, row, width - 1).map_or(1, |lines| lines.len().max(1))
        }
        _ => 1,
    }
}

/// Places the top screen's rows in `height` lines of `width` columns. After a cursor move the
/// view follows the cursor, showing its row whole; after the mouse moved the view, the view
/// stays and the cursor is carried onto the nearest row shown whole.
pub(crate) fn place_rows(app: &App, height: usize, width: usize) -> Placement {
    let rows = app.view().tree.rows();
    let cursor = app.view().tree.cursor_index().unwrap_or(0);
    let height_of = |row: &Row<'_, Item>| row_height(app, row, width);
    let mut max = rows.len();
    let mut used = 0;
    while max > 0 {
        let above = height_of(&rows[max - 1]);
        if used + above > height {
            break;
        }
        used += above;
        max -= 1;
    }
    let mut scroll = app.view().scroll.min(max);
    let mut carry = None;
    if app.view().scrolled {
        let mut last = scroll;
        let mut used = 0;
        for (index, row) in rows.iter().enumerate().skip(scroll) {
            used += height_of(row);
            if used > height {
                break;
            }
            last = index;
        }
        let into = cursor.clamp(scroll, last.max(scroll));
        if into != cursor && into < rows.len() {
            carry = Some(into);
        }
    } else if cursor < scroll {
        scroll = cursor;
    } else if let Some(cursor_row) = rows.get(cursor) {
        let mut lowest = cursor;
        let mut used = height_of(cursor_row);
        while lowest > 0 {
            let above = height_of(&rows[lowest - 1]);
            if used + above > height {
                break;
            }
            used += above;
            lowest -= 1;
        }
        scroll = scroll.max(lowest);
    }
    Placement { scroll, max, carry }
}

/// The lines of row `row`, `width` columns wide after the selection mark: a line of the File
/// screen, an image, which it adds to `shown`, a line of code, or any other row.
fn row_lines(
    app: &App,
    row: &Row<'_, Item>,
    on: bool,
    width: usize,
    shown: &mut Vec<image_rows::Placed>,
) -> Vec<Line<'static>> {
    let wrap = app.wraps();
    match &row.section.item {
        Item::FileLine { index, mark } => {
            let gutter = Gutter { on };
            file_line_rows(app, *index, *mark, gutter, width, wrap)
        }
        Item::HistoryCommit { index } => history_commit_lines(app, *index, width),
        Item::Description(text) => description_lines(text, width),
        Item::Image(_) | Item::ImagePair { .. } => {
            let (lines, placed) =
                image_rows::lines(app, &row.section.item, width).unwrap_or_default();
            shown.extend(placed);
            lines
        }
        _ if let Some(lines) = crate::review_draw::lines(app, row, width) => lines,
        _ => {
            code_rows(app, row, on, width, wrap).unwrap_or_else(|| vec![row_line(app, row, width)])
        }
    }
}

fn draw_rows(frame: &mut Frame, app: &mut App, body: Rect) {
    if app.merge().is_some() {
        crate::merge_screen::draw(frame, app, body);
        return;
    }
    // The last column is the scroll bar's.
    let track = Rect {
        x: body.x + body.width.saturating_sub(1),
        width: 1,
        ..body
    };
    let body = Rect {
        width: body.width.saturating_sub(1),
        ..body
    };
    let height = usize::from(body.height);
    let width = usize::from(body.width);
    let place = place_rows(app, height, width);
    if let Some(into) = place.carry {
        app.view_mut().tree.move_to(into);
    }
    let Placement { scroll, max, .. } = place;
    let rows = app.view().tree.rows();
    let cursor = app.view().tree.cursor_index().unwrap_or(0);
    let selection = app.view().tree.selection();
    let rows_len = rows.len();
    let mut lines: Vec<Line> = Vec::with_capacity(height);
    let mut hits = Vec::new();
    // The tinted spans of each row, when the terminal gave tints.
    let mut backgrounds: Vec<(Rect, palette::Rgb)> = Vec::new();
    // The images drawn, to send or place once the rows are laid out.
    let mut shown: Vec<image_rows::Placed> = Vec::new();
    for (index, row) in rows.iter().enumerate().skip(scroll) {
        if lines.len() >= height {
            break;
        }
        let y = body.y + u16::try_from(lines.len()).unwrap_or(u16::MAX);
        let selected = selection.is_some_and(|(a, b)| (a..=b).contains(&index));
        // The selection column also marks the lines a review comment is on.
        let mark = if selected {
            Span::styled(icons::SELECTED, color(Color::Blue))
        } else {
            crate::review_draw::gutter(app, row).unwrap_or_else(|| Span::raw(" "))
        };
        let on = index == cursor;
        let mut drawn = row_lines(app, row, on, width.saturating_sub(1), &mut shown);
        drawn.truncate(height - lines.len());
        let tall = u16::try_from(drawn.len()).unwrap_or(1);
        let area = Rect::new(body.x, y, body.width, tall);
        hits.push(Hit {
            area,
            click: Click::Row(index),
        });
        for (at, line) in drawn.iter_mut().enumerate() {
            let first = if at == 0 {
                mark.clone()
            } else {
                Span::raw(" ")
            };
            line.spans.insert(0, first);
        }
        match palette::tints() {
            Some(tints) => {
                backgrounds.extend(row_backgrounds(tints, app, row, on, selected, area));
            }
            None if on => {
                for line in &mut drawn {
                    *line = std::mem::take(line).patch_style(ON);
                }
            }
            None => {}
        }
        lines.extend(drawn);
    }
    frame.render_widget(Paragraph::new(lines), body);
    let buffer = frame.buffer_mut();
    for (area, tint) in backgrounds {
        buffer.set_style(area.intersection(body), Style::new().bg(tint.color()));
    }
    for placed in shown {
        app.show_image(&placed.key, placed.cols, placed.rows);
    }
    let shown = hits.len();
    app.hits.extend(hits);
    let view = app.view_mut();
    view.scroll = scroll;
    view.scrolled = false;
    let bar = Bar {
        height,
        total: rows_len,
        shown,
        scroll,
        max,
    };
    draw_bar(frame, app, track, bar);
}

/// The scroll bar, when there is something to scroll: the thumb, as long as the share
/// of the rows on screen, on an empty track. It takes clicks over the rows.
pub(crate) fn draw_bar(frame: &mut Frame, app: &mut App, track: Rect, bar: Bar) {
    app.bar = None;
    if !bar.needed() {
        return;
    }
    app.bar = Some((track, bar));
    app.hits.push(Hit {
        area: track,
        click: Click::Bar,
    });
    let (top, len) = (bar.thumb_top(), bar.thumb_len());
    let lines: Vec<Line> = (0..bar.height)
        .map(|at| {
            if (top..top + len).contains(&at) {
                Line::styled(SCROLL_THUMB, THUMB)
            } else {
                Line::raw(" ")
            }
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), track);
}

/// The terminal lines of a diff line row, Unified or Split, wrapped or cut; `None` for any
/// other row.
fn code_rows(
    app: &App,
    row: &Row<'_, Item>,
    on: bool,
    width: usize,
    wrap: bool,
) -> Option<Vec<Line<'static>>> {
    match &row.section.item {
        Item::Line {
            group,
            path,
            row: index,
        } => Some(diff_lines(app, *group, path, *index, on, width, wrap)),
        Item::Pair {
            group,
            path,
            old,
            new,
            ..
        } => Some(pair_lines(app, *group, path, (*old, *new), on, width, wrap)),
        _ => None,
    }
}

/// The terminal color of a lane: the main line is quiet, the other lanes take accents
/// that are no state color (no red, yellow or green).
fn lane_style(tint: Tint) -> Style {
    const SLOTS: [Color; GRAPH_SLOTS] = [
        Color::Blue,
        Color::Magenta,
        Color::Cyan,
        Color::LightBlue,
        Color::LightMagenta,
    ];
    match tint {
        Tint::Trunk => DIM,
        Tint::Slot(slot) => color(SLOTS[slot % GRAPH_SLOTS]),
    }
}

/// Glyph cells as spans, one span for each run of one lane color.
fn cell_spans(cells: &[Cell]) -> Vec<Span<'static>> {
    let mut spans: Vec<(Tint, String)> = Vec::new();
    for cell in cells {
        match spans.last_mut() {
            Some((tint, text)) if *tint == cell.tint => text.push(cell.glyph),
            _ => spans.push((cell.tint, cell.glyph.to_string())),
        }
    }
    spans
        .into_iter()
        .map(|(tint, text)| Span::styled(text, lane_style(tint)))
        .collect()
}

/// `text` cut to `max` characters, with `…` where it was cut.
pub(crate) fn cut(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_owned();
    }
    let kept: String = text.chars().take(max.saturating_sub(1)).collect();
    if max == 0 { kept } else { format!("{kept}…") }
}

/// The refs that point at a commit, as `(HEAD → main, origin/main, v1)`; empty without refs.
fn ref_chips(refs: &[RefLabel]) -> String {
    let mut names: Vec<String> = Vec::new();
    for label in refs {
        match (label.kind, names.last_mut()) {
            (RefKind::Branch, Some(last)) if last == "HEAD" => {
                *last = format!("HEAD → {}", label.name);
            }
            _ => names.push(label.name.clone()),
        }
    }
    if names.is_empty() {
        String::new()
    } else {
        format!("({})", names.join(", "))
    }
}

/// The lines of a commit of the History screen: its own row, then the connector rows where
/// lanes split below it or join above the next commit. The subject is cut first when
/// the line is narrow, then the refs, then the age; the graph and the hash never are.
fn history_commit_lines(app: &App, index: usize, width: usize) -> Vec<Line<'static>> {
    let Some(list) = app.repo.history.as_ref() else {
        return vec![Line::default()];
    };
    let (Some(commit), Some(row)) = (list.commits.get(index), list.layout.row(index)) else {
        return vec![Line::default()];
    };
    let columns = list.layout.width_columns();
    let head = commit.refs.iter().any(|label| label.kind == RefKind::Head);
    // The room for `+N`, when some row of the list has lanes beyond the eighth.
    let reserve = if list.layout.overflows() { 4 } else { 0 };
    let overflow = overflow_label(row).unwrap_or_default();
    let graph = |cells: &[Cell], label: &str| {
        let mut spans = cell_spans(cells);
        spans.push(Span::styled(format!("{label:<reserve$}"), DIM));
        spans
    };
    let mut spans = graph(&graph_cells::commit_cells(row, head, columns), &overflow);
    let graph_width = columns * graph_cells::LANE_CELLS + reserve;
    let hash = format!(" {} ", commit.short);
    let chips = ref_chips(&commit.refs);
    let age = relative_time(now_secs(), commit.author_time);
    let mut room = width.saturating_sub(graph_width + hash.chars().count());
    let age_text = if room > age.chars().count() + 2 {
        room -= age.chars().count() + 2;
        age
    } else {
        String::new()
    };
    let chips_room = if chips.is_empty() {
        0
    } else {
        chips.chars().count() + 1
    };
    let subject_room = room.saturating_sub(chips_room);
    let chips_text = if chips_room > 0 && room > 0 && subject_room == 0 {
        cut(&chips, room)
    } else if chips_room > 0 && subject_room > 0 {
        format!("{chips} ")
    } else {
        String::new()
    };
    spans.push(Span::styled(hash, color(Color::Yellow)));
    if !chips_text.is_empty() {
        spans.push(Span::styled(
            chips_text,
            color(Color::Green).add_modifier(Modifier::BOLD),
        ));
    }
    let subject = cut(&commit.subject, subject_room);
    let pad = subject_room.saturating_sub(subject.chars().count());
    spans.push(Span::raw(subject));
    if !age_text.is_empty() {
        spans.push(Span::raw(" ".repeat(pad + 2)));
        spans.push(Span::styled(age_text, DIM));
    }
    let mut lines = vec![Line::from(spans)];
    let connector = |cells: Vec<Cell>| Line::from(graph(&cells, ""));
    lines.extend(graph_cells::fork_cells(row, columns).map(connector));
    if let Some(next) = list.layout.row(index + 1) {
        lines.extend(graph_cells::join_cells(next, columns).map(connector));
    }
    lines
}

/// What a tinted row shows: an added, a modified or a removed line.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Tone {
    Added,
    Modified,
    Removed,
}

/// The tone of row `index` of a file's diff: by its run, as its gutter sign.
fn line_tone(app: &App, group: Group, path: &str, index: usize) -> Option<Tone> {
    let file = app.repo.files.get(&(group, path.to_owned()))?;
    let DiffRow::Line {
        hunk_index,
        line_index,
        ..
    } = file.rows.get(index).copied()?
    else {
        return None;
    };
    let hunk = file.diff.as_ref()?.hunks.get(hunk_index)?;
    match crate::diff_screen::run_change(hunk, line_index)? {
        LineChange::Added => Some(Tone::Added),
        LineChange::Modified => Some(Tone::Modified),
        LineChange::Removed | LineChange::RemovedBelow | LineChange::RemovedAbove => {
            Some(Tone::Removed)
        }
    }
}

/// Whether a row is a changed line, with its tone and the columns of a gutter tinted
/// stronger (0 for one tone over the whole row: a diff line's gutter and code).
fn row_change(app: &App, row: &Row<'_, Item>) -> Option<(Tone, u16)> {
    match &row.section.item {
        Item::Line {
            group,
            path,
            row: index,
        } => line_tone(app, *group, path, *index).map(|t| (t, 0)),
        _ => None,
    }
}

/// A row's background and its gutter's: the line's change, then the cursor on it, or
/// the selection.
type RowTint = (Option<palette::Rgb>, Option<(u16, palette::Rgb)>);

fn row_tint(tints: &Tints, change: Option<(Tone, u16)>, on: bool, selected: bool) -> RowTint {
    match change {
        Some((tone, gutter)) => {
            let (base, strong, cursor) = match tone {
                Tone::Added => (tints.added, tints.added_gutter, tints.added_cursor),
                Tone::Modified => (tints.modified, tints.modified, tints.modified_cursor),
                Tone::Removed => (tints.removed, tints.removed_gutter, tints.removed_cursor),
            };
            let whole = if on { cursor } else { base };
            (Some(whole), (gutter > 0).then_some((gutter, strong)))
        }
        None if on => (Some(tints.cursor), None),
        None if selected => (Some(tints.selected), None),
        None => (None, None),
    }
}

/// The tinted spans of a row in `area`: the whole row, or in Split each side on its own
///.
pub(crate) fn row_backgrounds(
    tints: &Tints,
    app: &App,
    row: &Row<'_, Item>,
    on: bool,
    selected: bool,
    area: Rect,
) -> Vec<(Rect, palette::Rgb)> {
    let spans = |area: Rect, (whole, gutter): RowTint| {
        let mut out = Vec::new();
        let split = gutter.map_or(0, |(columns, _)| columns.min(area.width));
        if let Some((_, strong)) = gutter {
            out.push((
                Rect {
                    width: split,
                    ..area
                },
                strong,
            ));
        }
        if let Some(whole) = whole {
            let rest = Rect {
                x: area.x + split,
                width: area.width - split,
                ..area
            };
            out.push((rest, whole));
        }
        out
    };
    let Item::Pair {
        group,
        path,
        old,
        new,
        ..
    } = &row.section.item
    else {
        return spans(area, row_tint(tints, row_change(app, row), on, selected));
    };
    let (left, right) = pair_sides(area.width);
    // Each side takes its line's tone over its gutter and its code.
    let side = |index: Option<usize>, x: u16, width: u16| {
        let change = index
            .and_then(|i| line_tone(app, *group, path, i))
            .map(|tone| (tone, 0));
        let area = Rect {
            x: area.x + x,
            width,
            ..area
        };
        spans(area, row_tint(tints, change, on, selected))
    };
    // The mark and the space before the left side take its tint.
    let mut out = side(*old, 0, 2 + left);
    out.extend(side(*new, 3 + left, right));
    out
}

fn fold_icon(row: &Row<'_, Item>) -> &'static str {
    if row.section.children.is_empty() {
        " "
    } else if row.folded {
        icons::FOLDED
    } else {
        icons::UNFOLDED
    }
}

fn file_line(row: &Row<'_, Item>) -> Line<'static> {
    let Item::File {
        group,
        path,
        letter,
        counts,
    } = &row.section.item
    else {
        return Line::default();
    };
    let mut spans = vec![
        Span::raw(format!("  {} ", fold_icon(row))),
        Span::styled(format!("{letter} "), color(letter_color(*letter, *group))),
        Span::raw(format!("{} {path}", icons::file(path))),
    ];
    if let Some((added, deleted)) = counts {
        spans.push(Span::styled(format!("  +{added}"), color(Color::Green)));
        spans.push(Span::styled(format!(" -{deleted}"), color(Color::Red)));
    }
    Line::from(spans)
}

/// A line of a file's diff with the colors of its code.
fn diff_lines(
    app: &App,
    group: Group,
    path: &str,
    index: usize,
    on: bool,
    width: usize,
    wrap: bool,
) -> Vec<Line<'static>> {
    let fit = Fit {
        width,
        wrap,
        pad: false,
    };
    diff_cell(app, group, path, index, false, on, fit).map_or_else(
        || vec![Line::default()],
        |rows| rows.into_iter().map(Line::from).collect(),
    )
}

/// One line of a diff in the shared gutter, as rows of spans: its change, its number
/// (the old one on Split's old side) and its code. `pad` fills each row to
/// `width`, for a Split side. `None` when the row is not a line of the file's diff.
fn diff_cell(
    app: &App,
    group: Group,
    path: &str,
    index: usize,
    old_side: bool,
    on: bool,
    fit: Fit,
) -> Option<Vec<Vec<Span<'static>>>> {
    let file = app.repo.files.get(&(group, path.to_owned()))?;
    let DiffRow::Line {
        hunk_index,
        line_index,
        ..
    } = file.rows.get(index).copied()?
    else {
        return None;
    };
    let line = status::line_of(&app.repo, group, path, index)?;
    let hunk = file.diff.as_ref()?.hunks.get(hunk_index)?;
    let mark =
        crate::diff_screen::run_change(hunk, line_index).map_or(Mark::Same, |kind| Mark::Changed {
            kind,
            staged: group == Group::Staged,
        });
    let number = if old_side { line.old_no } else { line.new_no };
    // Without tints a removed line is red, so it reads as removed.
    let whole =
        (line.kind == LineKind::Removed && palette::tints().is_none()).then(|| color(Color::Red));
    let gutter = Gutter { on };
    let colors = file.colors.get(&(hunk_index, line_index));
    Some(gutter_rows(
        mark, number, gutter, &line.text, colors, whole, fit,
    ))
}

/// The widths of the two sides of a Split row `width` columns wide. The row is the
/// selection mark, a space, the left side, a separator and the right side.
fn pair_sides(width: u16) -> (u16, u16) {
    let room = width.saturating_sub(3);
    let left = room / 2;
    (left, room - left)
}

/// A row of a file's diff in Split: the old line on the left, the new on the right, each
/// with its number, sign and colors.
/// With `wrap`, each side wraps within its half and the row is as tall as its taller side.
fn pair_lines(
    app: &App,
    group: Group,
    path: &str,
    (old, new): (Option<usize>, Option<usize>),
    on: bool,
    width: usize,
    wrap: bool,
) -> Vec<Line<'static>> {
    let (left, right) = pair_sides(u16::try_from(width + 1).unwrap_or(u16::MAX));
    let (left, right) = (usize::from(left), usize::from(right));
    let side = |row: Option<usize>, old_side: bool, width: usize| {
        let fit = Fit {
            width,
            wrap,
            pad: true,
        };
        row.and_then(|row| diff_cell(app, group, path, row, old_side, on, fit))
            .unwrap_or_else(|| vec![vec![Span::raw(" ".repeat(width))]])
    };
    let old_rows = side(old, true, left);
    let new_rows = side(new, false, right);
    let count = old_rows.len().max(new_rows.len());
    let blank = |width: usize| vec![Span::raw(" ".repeat(width))];
    (0..count)
        .map(|at| {
            let mut spans = vec![Span::raw(" ")];
            spans.extend(old_rows.get(at).cloned().unwrap_or_else(|| blank(left)));
            spans.push(Span::styled("│", DIM));
            spans.extend(new_rows.get(at).cloned().unwrap_or_else(|| blank(right)));
            Line::from(spans)
        })
        .collect()
}

/// A row of the Commits and Stashes sections.
fn history_line(app: &App, row: &Row<'_, Item>) -> Line<'static> {
    let repo = &app.repo;
    match &row.section.item {
        Item::Commits { count, more } => Line::from(vec![
            Span::styled(
                format!("{} Commits", fold_icon(row)),
                color(Color::Magenta).add_modifier(Modifier::BOLD),
            ),
            Span::styled(format!(" ({count}{})", if *more { "+" } else { "" }), DIM),
        ]),
        Item::Commit { index } => repo
            .commits
            .as_ref()
            .and_then(|history| history.commits.get(*index))
            .map_or_default(|commit| {
                Line::from(vec![
                    Span::styled(format!("    {} ", commit.short), color(Color::Yellow)),
                    Span::raw(commit.subject.clone()),
                    Span::styled(
                        format!("  {}", relative_time(now_secs(), commit.author_time)),
                        DIM,
                    ),
                ])
            }),
        Item::Stashes { count } => Line::from(vec![
            Span::styled(
                format!("{} Stashes", fold_icon(row)),
                color(Color::Magenta).add_modifier(Modifier::BOLD),
            ),
            Span::styled(format!(" ({count})"), DIM),
        ]),
        Item::Stash { index } => repo.stashes.get(*index).map_or_default(|stash| {
            Line::from(vec![
                Span::styled(
                    format!("    stash@{{{}}} ", stash.index),
                    color(Color::Yellow),
                ),
                Span::raw(stash.message.clone()),
                Span::styled(format!("  {}", relative_time(now_secs(), stash.time)), DIM),
            ])
        }),
        _ => Line::default(),
    }
}

/// A row of the Keys screen.
fn screen_line(row: &Row<'_, Item>) -> Line<'static> {
    match &row.section.item {
        Item::KeyGroup { title, count } => Line::from(vec![
            Span::styled(
                format!("{} {title}", fold_icon(row)),
                color(Color::Magenta).add_modifier(Modifier::BOLD),
            ),
            Span::styled(format!(" ({count})"), DIM),
        ]),
        Item::Binding { keys, description } => Line::from(vec![
            Span::styled(format!("    {keys:<24}"), color(Color::Yellow)),
            Span::raw(*description),
        ]),
        _ => Line::default(),
    }
}

/// How a line of code fits its columns: `width` of them, wrapped or cut, and with `pad` each
/// row filled to `width` (a Split side).
#[derive(Clone, Copy)]
struct Fit {
    width: usize,
    wrap: bool,
    pad: bool,
}

/// What the File screen's gutter shows beside a line's number.
#[derive(Clone, Copy)]
struct Gutter {
    /// The cursor is on the line: its number stands out, as in an editor.
    on: bool,
}

const NO_GUTTER: Gutter = Gutter { on: false };

/// Columns of the File screen's gutter: the change bar and the number with its space.
const FILE_GUTTER: usize = 8;

/// How many terminal lines File line `index` takes when long lines wrap in `width` columns.
fn file_line_height(app: &App, index: usize, width: usize) -> usize {
    let room = width.saturating_sub(FILE_GUTTER).max(1);
    let chars = app
        .repo
        .file
        .as_ref()
        .and_then(|file| file.lines.get(index))
        .map_or_else(Vec::new, |text| {
            text.replace('\t', "    ").chars().collect::<Vec<_>>()
        });
    wrap_rows(&chars, room).len()
}

/// A line of the File screen: the change bar, its number and its colored code;
/// cut at `width`, or wrapped over several lines with the bars carried on.
fn file_line_rows(
    app: &App,
    index: usize,
    mark: Mark,
    gutter: Gutter,
    width: usize,
    wrap: bool,
) -> Vec<Line<'static>> {
    let Some(file) = app.repo.file.as_ref() else {
        return vec![Line::default()];
    };
    let text = file.lines.get(index).map_or("", String::as_str);
    let number = u32::try_from(index + 1).ok();
    let fit = Fit {
        width,
        wrap,
        pad: false,
    };
    gutter_rows(
        mark,
        number,
        gutter,
        text,
        file.colors.get(&index),
        None,
        fit,
    )
    .into_iter()
    .map(Line::from)
    .collect()
}

/// A line of code in the gutter the File screen and the diffs share: the change sign,
/// the number (bold under the cursor) and a space, then the code, cut at `width` or wrapped with the signs carried down. `whole`
/// paints all the code in one style; `pad` fills each row to `width`.
fn gutter_rows(
    mark: Mark,
    number: Option<u32>,
    gutter: Gutter,
    text: &str,
    colors: Option<&LineColors>,
    whole: Option<Style>,
    Fit { width, wrap, pad }: Fit,
) -> Vec<Vec<Span<'static>>> {
    let number_style = if gutter.on { BOLD } else { DIM };
    let room = width.saturating_sub(FILE_GUTTER).max(1);
    let code = code_spans(text, colors, whole, if wrap { usize::MAX } else { room });
    let pieces = if wrap {
        let chars: Vec<char> = code.iter().flat_map(|span| span.content.chars()).collect();
        split_spans(code, &wrap_rows(&chars, room))
    } else {
        vec![code]
    };
    let count = pieces.len();
    pieces
        .into_iter()
        .enumerate()
        .map(|(at, piece)| {
            let change = change_sign(mark, at == 0, at + 1 == count);
            let shown = match number {
                Some(n) if at == 0 => format!("{n:>NUMBER_WIDTH$} "),
                _ => " ".repeat(NUMBER_WIDTH + 1),
            };
            let used: usize = piece.iter().map(|span| span.content.chars().count()).sum();
            let mut spans = vec![change, Span::styled(shown, number_style), Span::raw(" ")];
            spans.extend(piece);
            if pad {
                spans.push(Span::raw(
                    " ".repeat(width.saturating_sub(FILE_GUTTER + used)),
                ));
            }
            spans
        })
        .collect()
}

/// The change column of one row of a File line: the color says what changed (green
/// added, blue modified, red removed) and the glyph whether it is staged: solid while it is
/// not, open once it is, so the background shows through. A bar runs down every row of a
/// wrapped line; a removal sits on the edge it happened at.
fn change_sign(mark: Mark, first: bool, last: bool) -> Span<'static> {
    let Mark::Changed { kind, staged } = mark else {
        return Span::raw(" ");
    };
    let (glyphs, tint) = match kind {
        LineChange::Added => (SIGN_BAR, Color::Green),
        LineChange::Modified => (SIGN_BAR, Color::Blue),
        LineChange::Removed => (SIGN_BAR, Color::Red),
        LineChange::RemovedBelow if last => (SIGN_BELOW, Color::Red),
        LineChange::RemovedAbove if first => (SIGN_ABOVE, Color::Red),
        LineChange::RemovedBelow | LineChange::RemovedAbove => return Span::raw(" "),
    };
    let (solid, open) = glyphs;
    Span::styled(if staged { open } else { solid }, color(tint))
}

/// The rows a line of `chars` wraps to in `room` columns, as `(start, end)` ranges of
/// `chars`. A row ends at the end of a word and the spaces after it are not drawn, so words
/// stay whole; a word longer than `room` fills the row and is cut. A row is never
/// wider than `room`, and there is always one row, empty for an empty line.
pub(crate) fn wrap_rows(chars: &[char], room: usize) -> Vec<(usize, usize)> {
    let room = room.max(1);
    let mut rows = Vec::new();
    let mut start = 0;
    while chars.len() - start > room {
        // The length of the word at or after `at`, past any spaces.
        let word_at = |at: usize| {
            chars[at..]
                .iter()
                .skip_while(|c| c.is_whitespace())
                .take_while(|c| !c.is_whitespace())
                .count()
        };
        let window = start + 1..=start + room;
        // Best, the row ends with a word, and the word after fits a row of its own (else
        // breaking before it would only waste this row). Next, the row is only the spaces
        // before a word that fits (an indentation). Last, the row is cut.
        let end = window
            .clone()
            .rev()
            .find(|&at| {
                !chars[at - 1].is_whitespace() && chars[at].is_whitespace() && word_at(at) <= room
            })
            .or_else(|| {
                window.rev().find(|&at| {
                    chars[at - 1].is_whitespace()
                        && !chars[at].is_whitespace()
                        && word_at(at) <= room
                })
            })
            .unwrap_or(start + room);
        rows.push((start, end));
        start = end;
        if chars[end].is_whitespace() {
            while start < chars.len() && chars[start].is_whitespace() {
                start += 1;
            }
            if start == chars.len() {
                return rows;
            }
        }
    }
    rows.push((start, chars.len()));
    rows
}

/// Cuts `spans` into the `rows` of [`wrap_rows`], keeping each piece's style; the characters
/// between rows (the spaces at a break) are left out. No span is empty.
pub(crate) fn split_spans(
    spans: Vec<Span<'static>>,
    rows: &[(usize, usize)],
) -> Vec<Vec<Span<'static>>> {
    let mut out: Vec<Vec<Span<'static>>> = vec![Vec::new(); rows.len().max(1)];
    let mut row = 0;
    let mut at = 0;
    for span in spans {
        let mut piece = String::new();
        for c in span.content.chars() {
            while rows.get(row).is_some_and(|&(_, end)| at >= end) {
                if !piece.is_empty() {
                    out[row].push(Span::styled(std::mem::take(&mut piece), span.style));
                }
                row += 1;
            }
            if rows.get(row).is_some_and(|&(start, _)| at >= start) {
                piece.push(c);
            }
            at += 1;
        }
        if let Some(line) = out.get_mut(row).filter(|_| !piece.is_empty()) {
            line.push(Span::styled(piece, span.style));
        }
    }
    out
}

/// A row of the Blame and Origin screens.
fn blame_row(app: &App, row: &Row<'_, Item>, width: usize) -> Line<'static> {
    let lines = app.repo.blame.as_ref();
    match &row.section.item {
        Item::BlameRun { first, last } => {
            let Some(line) = lines.and_then(|(_, l)| l.get(*first)) else {
                return Line::default();
            };
            let count = last - first + 1;
            let mut spans = vec![Span::raw(format!("{} ", fold_icon(row)))];
            match &line.commit {
                Some(commit) => {
                    spans.push(Span::styled(
                        format!("{} ", &commit[..commit.len().min(7)]),
                        color(Color::Yellow),
                    ));
                    spans.push(Span::styled(line.subject.clone(), BOLD));
                    spans.push(Span::styled(
                        format!(
                            "  {} · {}",
                            line.author,
                            relative_time(now_secs(), line.author_at / 1000)
                        ),
                        DIM,
                    ));
                }
                None => spans.push(Span::styled("Not committed", color(Color::Green))),
            }
            spans.push(Span::styled(
                format!(" ({count} {})", if count == 1 { "line" } else { "lines" }),
                DIM,
            ));
            Line::from(spans)
        }
        Item::BlameLine { index } => {
            let Some(line) = lines.and_then(|(_, l)| l.get(*index)) else {
                return Line::default();
            };
            let colors = app.repo.blame_colors.get(index);
            let mut spans = vec![Span::styled(format!("    {:>6}  ", line.line), DIM)];
            spans.extend(code_spans(
                &line.text,
                colors,
                None,
                width.saturating_sub(12),
            ));
            Line::from(spans)
        }
        _ => Line::default(),
    }
}

/// The columns a line of the branch's description is indented by: past the labels' column.
const DESCRIPTION_INDENT: usize = 8;

/// A line of the branch's description, `width` columns wide: under the head's text, past the
/// labels' column, in italic. It wraps between words whatever the wrap setting, so the whole
/// description shows: it is prose, and its end is often what matters.
fn description_lines(text: &str, width: usize) -> Vec<Line<'static>> {
    let chars: Vec<char> = text.replace('\t', "    ").chars().collect();
    wrap_rows(&chars, width.saturating_sub(DESCRIPTION_INDENT))
        .into_iter()
        .map(|(start, end)| {
            Line::from(vec![
                Span::raw(" ".repeat(DESCRIPTION_INDENT)),
                Span::styled(
                    chars[start..end].iter().collect::<String>(),
                    Style::new().add_modifier(Modifier::ITALIC),
                ),
            ])
        })
        .collect()
}

fn row_line(app: &App, row: &Row<'_, Item>, width: usize) -> Line<'static> {
    let repo = &app.repo;
    match &row.section.item {
        Item::Header { label, text } => Line::from(vec![
            Span::styled(format!("{label:<8}"), DIM),
            Span::raw(text.clone()),
        ]),
        Item::Description(text) => description_lines(text, width)
            .into_iter()
            .next()
            .unwrap_or_default(),
        Item::Blank
        | Item::Image(_)
        | Item::ImagePair { .. }
        | Item::MergeRow(_)
        | Item::HistoryCommit { .. }
        // Review rows are drawn by `review_draw`, before this.
        | Item::ReviewSummary
        | Item::ReviewGroup { .. }
        | Item::Thread { .. }
        | Item::Quote { .. }
        | Item::Message { .. } => Line::default(),
        Item::Group { group, count } => Line::from(vec![
            Span::styled(
                format!("{} {}", fold_icon(row), group.title()),
                color(Color::Magenta).add_modifier(Modifier::BOLD),
            ),
            Span::styled(format!(" ({count})"), DIM),
        ]),
        Item::File { .. } => file_line(row),
        Item::Note(text) => Line::styled(format!("{}{text}", " ".repeat(row.depth * 2 + 2)), DIM),
        Item::Hunk { group, path, hunk } => {
            let header = repo
                .files
                .get(&(*group, path.clone()))
                .and_then(|f| f.diff.as_ref())
                .and_then(|d| d.hunks.get(*hunk))
                .map_or_default(|h| {
                    if h.header.trim().is_empty() {
                        format!("line {}", h.new_start)
                    } else {
                        h.header.trim().to_owned()
                    }
                });
            Line::from(vec![
                Span::raw(format!("    {} ", fold_icon(row))),
                Span::styled("@@ ", color(Color::Blue)),
                Span::styled(header, BOLD),
            ])
        }
        Item::Line {
            group,
            path,
            row: index,
        } => diff_lines(app, *group, path, *index, false, width, false).swap_remove(0),
        Item::Pair {
            group,
            path,
            old,
            new,
            ..
        } => pair_lines(app, *group, path, (*old, *new), false, width, false).swap_remove(0),
        Item::Commits { .. } | Item::Commit { .. } | Item::Stashes { .. } | Item::Stash { .. } => {
            history_line(app, row)
        }
        Item::FileLine { index, mark } => {
            file_line_rows(app, *index, *mark, NO_GUTTER, width, false).swap_remove(0)
        }
        Item::BlameRun { .. } | Item::BlameLine { .. } => blame_row(app, row, width),
        Item::KeyGroup { .. } | Item::Binding { .. } => screen_line(row),
    }
}

fn letter_color(letter: char, group: Group) -> Color {
    match (letter, group) {
        ('U', _) => Color::Magenta,
        ('?', _) => Color::Cyan,
        ('D', _) => Color::Red,
        (_, Group::Staged) | ('A', _) => Color::Green,
        _ => Color::Yellow,
    }
}

/// The spans of a line's code: its colored ranges in their role's color, the rest plain;
/// tabs as spaces; cut at `room` columns. `whole` colors the whole line instead.
pub(crate) fn code_spans(
    text: &str,
    colors: Option<&LineColors>,
    whole: Option<Style>,
    room: usize,
) -> Vec<Span<'static>> {
    let mut pieces: Vec<(&str, Style)> = Vec::new();
    match (whole, colors) {
        (Some(style), _) => pieces.push((text, style)),
        (None, None) => pieces.push((text, Style::new())),
        (None, Some(colors)) => {
            let mut at = 0;
            for &(start, end, role) in colors {
                let valid = start >= at
                    && end <= text.len()
                    && start < end
                    && text.is_char_boundary(start)
                    && text.is_char_boundary(end);
                if !valid {
                    continue;
                }
                if start > at {
                    pieces.push((&text[at..start], Style::new()));
                }
                pieces.push((&text[start..end], role_style(role)));
                at = end;
            }
            pieces.push((&text[at..], Style::new()));
        }
    }
    let mut left = room;
    let mut spans = Vec::new();
    for (piece, style) in pieces {
        if left == 0 {
            break;
        }
        let expanded: String = piece.replace('\t', "    ").chars().take(left).collect();
        left -= expanded.chars().count();
        if !expanded.is_empty() {
            spans.push(Span::styled(expanded, style));
        }
    }
    spans
}

pub(crate) fn role_style(role: SyntaxRole) -> Style {
    match role {
        SyntaxRole::Comment => color(Color::DarkGray).add_modifier(Modifier::ITALIC),
        SyntaxRole::String => color(Color::Green),
        SyntaxRole::Number | SyntaxRole::Constant | SyntaxRole::Attribute => color(Color::Yellow),
        SyntaxRole::Keyword => color(Color::Magenta),
        SyntaxRole::Function => color(Color::Blue),
        SyntaxRole::Type => color(Color::Cyan),
        SyntaxRole::Variable
        | SyntaxRole::Property
        | SyntaxRole::Operator
        | SyntaxRole::Punctuation => Style::new(),
    }
}

fn chip_style() -> Style {
    match palette::tints() {
        Some(tints) => Style::new()
            .fg(tints.background.color())
            .bg(tints.chip.color())
            .add_modifier(Modifier::BOLD),
        None => ON.add_modifier(Modifier::BOLD),
    }
}

// ---- The bottom lines ----

fn draw_mode_line(frame: &mut Frame, app: &mut App, area: Rect) {
    let mut strip = Strip::new(area);
    strip
        .text(format!(" {} ", app.mode().label()), chip_style())
        .text("  ", Style::new());
    let trail = app.stack.trail();
    let top = trail.len() - 1;
    for (depth, address) in trail.into_iter().enumerate() {
        if depth > 0 {
            strip.text(" › ", DIM);
        }
        let style = if depth == top { BOLD } else { DIM };
        strip.click(address, style, Click::Trail(depth));
    }
    let total = app.view().tree.rows().len();
    let place = app.view().tree.cursor_index().map_or(0, |at| at + 1);
    let position = format!("{place}/{total} ");
    let used = usize::from(strip.x - area.x);
    let gap = usize::from(area.width).saturating_sub(used + position.len());
    strip
        .text(" ".repeat(gap), Style::new())
        .text(position, DIM);
    strip.render(frame, &mut app.hits);
}

/// The banner: its label and text on a soft background, cut to fit, and a close button
/// at the right edge.
fn draw_banner(frame: &mut Frame, app: &mut App, area: Rect) {
    let Some(banner) = app.banner.clone() else {
        return;
    };
    let close = format!(" {} ", icons::CLOSE);
    let room = usize::from(area.width).saturating_sub(close.chars().count() + 1);
    let label = format!(" {} {} ", icons::TIP, banner.label);
    let text: String = format!(" {}", banner.text)
        .chars()
        .take(room.saturating_sub(label.chars().count()))
        .collect();
    let used = label.chars().count() + text.chars().count();
    let mut strip = Strip::new(area);
    strip
        .text(label, color(Color::Yellow).add_modifier(Modifier::BOLD))
        .text(text, Style::new())
        .text(" ".repeat(room.saturating_sub(used) + 1), Style::new())
        .click(close, DIM, Click::CloseBanner);
    strip.render(frame, &mut app.hits);
    if let Some(tints) = palette::tints() {
        frame
            .buffer_mut()
            .set_style(area, Style::new().bg(tints.cursor.color()));
    }
}

fn draw_hint_line(frame: &mut Frame, app: &mut App, area: Rect) {
    let mut strip = Strip::new(area);
    if let Some(spinner) = &app.spinner {
        strip.text(format!(" {}", spinner.glyphs()), color(Color::Yellow));
    }
    if let Some(notice) = app.notice.as_ref().or(app.watch_notice.as_ref()) {
        strip.text(format!(" {notice}"), color(Color::Yellow));
    } else {
        strip.text(" Space menu · ? keys · / search · q back", DIM);
    }
    strip.render(frame, &mut app.hits);
}

// ---- Overlays ----

/// The panel at the bottom of the body, `height` rows high, cleared and framed.
fn panel(frame: &mut Frame, body: Rect, height: u16, title: &str) -> Rect {
    let height = height.min(body.height);
    let area = Rect {
        y: body.y + body.height - height,
        height,
        ..body
    };
    frame.render_widget(Clear, area);
    let block = Block::new()
        .borders(ratatui::widgets::Borders::TOP)
        .title(format!(" {title} "))
        .border_style(DIM);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    inner
}

/// A line of the menu: its keys, its title and what a click on it does.
type MenuEntry = (String, String, Click);

/// The which-key menu of the pending prefix: what may follow, grouped, only what applies.
fn draw_menu(frame: &mut Frame, app: &mut App, body: Rect) {
    let mode = app.mode();
    let Some((prefix, node)) = app.input.pending(mode) else {
        return;
    };
    let prefix = prefix.to_vec();
    let mut groups: Vec<(String, Vec<MenuEntry>)> = Vec::new();
    for (key, child) in &node.children {
        let (group, title) = match child.action {
            Some(name) => {
                if !app.applies(name) {
                    continue;
                }
                let spec = app.registry.get(name);
                (
                    spec.map_or("Other", |s| s.group).to_owned(),
                    spec.map_or(name, |s| s.title).to_owned(),
                )
            }
            None => (
                "More".to_owned(),
                format!("{}…", child.label.clone().unwrap_or_default()),
            ),
        };
        let entry = (key.to_string(), title, Click::Key(*key));
        match groups.iter_mut().find(|(name, _)| *name == group) {
            Some((_, entries)) => entries.push(entry),
            None => groups.push((group, vec![entry])),
        }
    }
    let tallest = groups.iter().map(|(_, e)| e.len()).max().unwrap_or(0);
    let height = u16::try_from(tallest + 2).unwrap_or(u16::MAX);
    let title = format!(
        "{} · {}   Esc close",
        show_sequence(&prefix),
        app.target_title()
    );
    let inner = panel(frame, body, height, &title);
    let columns = u16::try_from(groups.len().max(1)).unwrap_or(1);
    let column_width = (inner.width / columns).max(16);
    for (at, (group, entries)) in groups.into_iter().enumerate() {
        let x = inner.x + column_width * u16::try_from(at).unwrap_or(0);
        if x >= inner.x + inner.width {
            break;
        }
        let column = Rect::new(x, inner.y, column_width.min(inner.x + inner.width - x), 1);
        let mut head = Strip::new(column);
        head.text(group, color(Color::Magenta).add_modifier(Modifier::BOLD));
        head.render(frame, &mut app.hits);
        for (row, (key, title, click)) in entries.into_iter().enumerate() {
            let area = Rect {
                y: inner.y + 1 + u16::try_from(row).unwrap_or(0),
                ..column
            };
            if area.y >= inner.y + inner.height {
                break;
            }
            let mut strip = Strip::new(area);
            // A key longer than one letter, such as `Space`, keeps a gap before its title.
            let key = format!("{key} ");
            strip.click(
                format!("{key:<3}"),
                color(Color::Yellow).add_modifier(Modifier::BOLD),
                click.clone(),
            );
            strip.click(title, Style::new(), click);
            strip.render(frame, &mut app.hits);
        }
    }
}

/// Every key of the screen, by group, with what it does.
/// Keys of a prompt, dimmed until its guard accepts them.
fn guarded(open: bool) -> Style {
    if open {
        color(Color::Yellow).add_modifier(Modifier::BOLD)
    } else {
        DIM
    }
}

fn draw_text_box(frame: &mut Frame, app: &mut App, body: Rect, now: Instant) {
    let Some(Overlay::Text { composer, guard }) = app.overlays.last() else {
        return;
    };
    let width = usize::from(body.width.saturating_sub(2)).max(10);
    let mut text: Vec<Line> = wrap(&composer.text, width)
        .into_iter()
        .map(Line::raw)
        .collect();
    match text.last_mut() {
        Some(last) => last.push_span(Span::styled(" ", ON)),
        None => text.push(Line::from(vec![
            Span::styled(" ", ON),
            Span::styled(" Write here.", DIM),
        ])),
    }
    let shown = text.len().min(6);
    let quote = quote_lines(&composer.purpose, width);
    let extra = usize::from(composer.error.is_some()) + quote.len();
    let height = u16::try_from(shown + extra + 3).unwrap_or(u16::MAX);
    let inner = panel(frame, body, height, &composer.title());
    let mut lines: Vec<Line> = quote;
    let skip = text.len() - shown;
    lines.extend(text.into_iter().skip(skip));
    if let Some(error) = &composer.error {
        lines.push(Line::styled(error.clone(), color(Color::Red)));
    }
    let open = guard.accepts(Answer::Confirm, now);
    let cancel = guard.accepts(Answer::Cancel, now);
    let save = composer.save_label();
    lines.push(Line::from(vec![
        Span::styled("Ctrl+S ", guarded(open)),
        Span::styled(format!("{save}   "), DIM),
        Span::styled("Esc ", guarded(cancel)),
        Span::styled("cancel   Enter new line", DIM),
    ]));
    frame.render_widget(Paragraph::new(lines), inner);
    app.hits.retain(|hit| !inner.intersects(hit.area));
}

/// The lines a comment is written on, over the text box: at most three, cut at the width, then
/// how many more, then a rule. Nothing for another box.
fn quote_lines(purpose: &crate::composer::Purpose, width: usize) -> Vec<Line<'static>> {
    const SHOWN: usize = 3;
    let crate::composer::Purpose::Comment { start, quote, .. } = purpose else {
        return Vec::new();
    };
    let mut out: Vec<Line> = quote
        .iter()
        .take(SHOWN)
        .zip(*start..)
        .map(|(line, number)| {
            let text = format!("{number:>NUMBER_WIDTH$} │ {line}");
            Line::styled(cut(&text, width), DIM)
        })
        .collect();
    let more = quote.len().saturating_sub(SHOWN);
    if more > 0 {
        let lines = if more == 1 { "line" } else { "lines" };
        out.push(Line::styled(format!("and {more} more {lines}"), DIM));
    }
    out.push(Line::styled("─".repeat(width), DIM));
    out
}

/// Splits a body into lines of at most `columns` characters, at spaces where it
/// can. A word longer than a line is cut. Empty lines of the body are kept.
pub(crate) fn wrap(body: &str, columns: usize) -> Vec<String> {
    let columns = columns.max(1);
    let mut out = Vec::new();
    for line in body.lines() {
        let mut current = String::new();
        let mut width = 0;
        for word in line.split(' ') {
            let mut word = word.to_owned();
            // A word wider than a line: fill the current line, then cut the word.
            while word.chars().count() > columns {
                if width > 0 {
                    out.push(std::mem::take(&mut current));
                    width = 0;
                }
                let head: String = word.chars().take(columns).collect();
                word = word.chars().skip(columns).collect();
                out.push(head);
            }
            let len = word.chars().count();
            if width == 0 {
                current = word;
                width = len;
            } else if width + 1 + len <= columns {
                current.push(' ');
                current.push_str(&word);
                width += 1 + len;
            } else {
                out.push(std::mem::take(&mut current));
                current = word;
                width = len;
            }
        }
        out.push(current);
    }
    out
}

fn draw_question(frame: &mut Frame, app: &mut App, body: Rect, now: Instant) {
    let Some(Overlay::Confirm {
        question, guard, ..
    }) = app.overlays.last()
    else {
        return;
    };
    let question = question.clone();
    let yes = guard.accepts(Answer::Confirm, now);
    let no = guard.accepts(Answer::Cancel, now);
    let inner = panel(frame, body, 3, "Confirm");
    let mut strip = Strip::new(Rect { height: 1, ..inner });
    strip
        .text(format!("{question}  "), BOLD)
        .click("y yes", guarded(yes), Click::Answer(Answer::Confirm))
        .text("   ", Style::new())
        .click("n no", guarded(no), Click::Answer(Answer::Cancel));
    app.hits.retain(|hit| !inner.intersects(hit.area));
    strip.render(frame, &mut app.hits);
}

/// The most files the picker lists at once.
const PICKER_ROWS: usize = 12;

/// The file picker: the query with how many files it matched, the files best first with
/// the matched letters bold, the one under the cursor reversed, and its keys.
fn draw_files(frame: &mut Frame, app: &mut App, body: Rect, now: Instant) {
    let Some(Overlay::Files { picker, guard }) = app.overlays.last() else {
        return;
    };
    let rows = usize::from(body.height)
        .saturating_sub(4)
        .clamp(1, PICKER_ROWS);
    let height = u16::try_from(rows + 3).unwrap_or(u16::MAX);
    let cancel = guard.accepts(Answer::Cancel, now);
    let mut lines: Vec<Line> = Vec::new();
    let count = match (&picker.search, &picker.error) {
        (_, Some(error)) => Span::styled(format!("  {error}"), color(Color::Red)),
        (Some(search), None) => Span::styled(
            format!(
                "  {}/{}{}",
                search.matched,
                search.files,
                if search.indexing {
                    " · indexing…"
                } else {
                    ""
                }
            ),
            DIM,
        ),
        (None, None) => Span::styled("  searching…", DIM),
    };
    lines.push(Line::from(vec![
        Span::styled("› ", BOLD),
        Span::raw(picker.query.clone()),
        Span::styled(" ", ON),
        count,
    ]));
    let hits = picker.hits();
    let first = (picker.selected + 1).saturating_sub(rows);
    let mut clicks: Vec<(usize, usize)> = Vec::new();
    for (index, hit) in hits.iter().enumerate().skip(first).take(rows) {
        clicks.push((lines.len(), index));
        lines.push(hit_line(&hit.path, &hit.ranges, index == picker.selected));
    }
    if picker.query.trim().is_empty() {
        lines.push(Line::styled(
            "Type part of a path; :12 after it opens at line 12.",
            DIM,
        ));
    } else if hits.is_empty() && picker.search.is_some() {
        lines.push(Line::styled("No file matches.", DIM));
    }
    while lines.len() < rows + 1 {
        lines.push(Line::raw(""));
    }
    lines.push(Line::from(vec![
        Span::styled("Enter ", color(Color::Yellow).add_modifier(Modifier::BOLD)),
        Span::styled("open   ", DIM),
        Span::styled("↑ ↓ ", BOLD),
        Span::styled("move   ", DIM),
        Span::styled("Esc ", guarded(cancel)),
        Span::styled("close", DIM),
    ]));
    let inner = panel(frame, body, height, "Open a file");
    app.hits.retain(|hit| !inner.intersects(hit.area));
    for (row, index) in clicks {
        let y = inner.y + u16::try_from(row).unwrap_or(u16::MAX);
        if y < inner.y + inner.height {
            app.hits.push(Hit {
                area: Rect::new(inner.x, y, inner.width, 1),
                click: Click::Pick(index),
            });
        }
    }
    frame.render_widget(Paragraph::new(lines), inner);
}

/// The command list on top: its search field with how many rows it keeps, then a row per
/// command, its key in the first column and its description in the rest, the one under the cursor
/// reversed. The title names every list of the stack, first to top.
fn draw_commands(frame: &mut Frame, app: &mut App, body: Rect) {
    let titles: Vec<&str> = app
        .overlays
        .iter()
        .filter_map(|overlay| match overlay {
            Overlay::Commands { list, .. } => Some(list.title()),
            _ => None,
        })
        .collect();
    let title = titles.join(" › ");
    let Some(Overlay::Commands { list, .. }) = app.overlays.last() else {
        return;
    };
    let rows = usize::from(body.height)
        .saturating_sub(4)
        .clamp(1, PICKER_ROWS);
    let height = u16::try_from(rows + 3).unwrap_or(u16::MAX);
    let shown = list.shown();
    let width = list
        .rows
        .iter()
        .map(|row| row.key.chars().count())
        .max()
        .unwrap_or(0)
        .max(7)
        + 2;
    let mut lines: Vec<Line> = vec![Line::from(vec![
        Span::styled("› ", BOLD),
        Span::raw(list.query.clone()),
        Span::styled(" ", ON),
        Span::styled(format!("  {}/{}", shown.len(), list.rows.len()), DIM),
    ])];
    let first = (list.selected + 1).saturating_sub(rows);
    let mut clicks: Vec<(usize, usize)> = Vec::new();
    for (at, &index) in shown.iter().enumerate().skip(first).take(rows) {
        let row = &list.rows[index];
        clicks.push((lines.len(), at));
        let line = Line::from(vec![
            Span::styled(format!("{:<width$}", row.key), BOLD),
            Span::raw(row.description.clone()),
        ]);
        lines.push(if at == list.selected {
            line.patch_style(ON)
        } else {
            line
        });
    }
    if shown.is_empty() {
        lines.push(Line::styled("No command matches.", DIM));
    }
    while lines.len() < rows + 1 {
        lines.push(Line::raw(""));
    }
    lines.push(Line::from(vec![
        Span::styled("Enter ", color(Color::Yellow).add_modifier(Modifier::BOLD)),
        Span::styled("run   ", DIM),
        Span::styled("↑ ↓ ", BOLD),
        Span::styled("move   ", DIM),
        Span::styled("Esc ", BOLD),
        Span::styled(if titles.len() > 1 { "back" } else { "close" }, DIM),
    ]));
    let inner = panel(frame, body, height, &title);
    app.hits.retain(|hit| !inner.intersects(hit.area));
    for (row, at) in clicks {
        let y = inner.y + u16::try_from(row).unwrap_or(u16::MAX);
        if y < inner.y + inner.height {
            app.hits.push(Hit {
                area: Rect::new(inner.x, y, inner.width, 1),
                click: Click::Command(at),
            });
        }
    }
    frame.render_widget(Paragraph::new(lines), inner);
}

/// A file the picker lists: its icon and path, the byte `ranges` the query matched in bold.
fn hit_line(path: &str, ranges: &[(usize, usize)], selected: bool) -> Line<'static> {
    let name = path.rsplit('/').next().unwrap_or(path);
    let mut spans = vec![Span::raw(format!("{} ", icons::file(name)))];
    let matched = color(Color::Yellow).add_modifier(Modifier::BOLD);
    let mut at = 0;
    for &(start, end) in ranges {
        let (Some(before), Some(part)) = (path.get(at..start), path.get(start..end)) else {
            continue;
        };
        spans.push(Span::raw(before.to_owned()));
        spans.push(Span::styled(part.to_owned(), matched));
        at = end;
    }
    spans.push(Span::raw(path.get(at..).unwrap_or_default().to_owned()));
    let line = Line::from(spans);
    if selected { line.patch_style(ON) } else { line }
}

/// The search line, at the bottom, as in less and vim.
fn draw_search(frame: &mut Frame, app: &mut App, size: Rect) {
    let Some(Overlay::Search { text, .. }) = app.overlays.last() else {
        return;
    };
    let area = Rect {
        y: size.y + size.height - 1,
        height: 1,
        ..size
    };
    frame.render_widget(Clear, area);
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::raw(format!("/{text}")),
            Span::styled(" ", ON),
        ])),
        area,
    );
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use gm_schema::{BranchInfo, Change, RepoStatus, StatusEntry};
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    pub(crate) fn screen(app: &mut App) -> String {
        let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();
        terminal.draw(|frame| draw(frame, app)).unwrap();
        let buffer = terminal.backend().buffer();
        (0..buffer.area.height)
            .map(|y| {
                (0..buffer.area.width)
                    .map(|x| buffer[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn app() -> App {
        App::new(RepoStatus {
            root: "/repo".to_owned(),
            branch: BranchInfo {
                head: Some("feature".to_owned()),
                oid: Some("a41f9c2aaaa".to_owned()),
                ..BranchInfo::default()
            },
            entries: vec![StatusEntry {
                path: "src/lib.rs".to_owned(),
                orig_path: None,
                staged: None,
                unstaged: Some(Change::Modified),
                untracked: false,
                conflicted: false,
                submodule: None,
            }],
        })
    }

    fn wrapped(text: &str, room: usize) -> Vec<String> {
        let chars: Vec<char> = text.chars().collect();
        wrap_rows(&chars, room)
            .into_iter()
            .map(|(start, end)| chars[start..end].iter().collect())
            .collect()
    }

    #[test]
    fn wrap_breaks_between_words_and_drops_the_spaces_at_the_break() {
        assert_eq!(wrapped("one two three", 7), ["one two", "three"]);
        assert_eq!(
            wrapped("let value = compute(a, b);", 12),
            ["let value =", "compute(a,", "b);"]
        );
        assert_eq!(wrapped("abc   ", 3), ["abc"]);
        assert_eq!(wrapped("    indented words", 12), ["    indented", "words"]);
        assert_eq!(wrapped("", 5), [""]);
        assert_eq!(wrapped("fits", 5), ["fits"]);
        assert_eq!(wrapped("  ab", 3), ["  ", "ab"]);
    }

    #[test]
    fn wrap_cuts_a_word_longer_than_a_row_without_wasting_the_row_before_it() {
        assert_eq!(wrapped("abcdefghij", 4), ["abcd", "efgh", "ij"]);
        assert_eq!(wrapped("ab cdefghijk", 4), ["ab c", "defg", "hijk"]);
        assert_eq!(wrapped("ab cdef", 4), ["ab", "cdef"]);
    }

    #[test]
    fn split_spans_follows_the_rows_and_keeps_styles() {
        let spans = vec![
            Span::styled("one ", BOLD),
            Span::raw("two"),
            Span::styled(" three", DIM),
        ];
        let rows = wrap_rows(&"one two three".chars().collect::<Vec<_>>(), 7);
        let out = split_spans(spans, &rows);
        assert_eq!(
            out,
            [
                vec![Span::styled("one ", BOLD), Span::raw("two")],
                vec![Span::styled("three", DIM)],
            ]
        );
    }

    proptest::proptest! {
        #[test]
        fn wrapped_rows_fit_and_keep_every_word(text in "[a-z ]{0,80}", room in 1usize..20) {
            let rows = wrapped(&text, room);
            proptest::prop_assert!(!rows.is_empty());
            for row in &rows {
                proptest::prop_assert!(row.chars().count() <= room);
            }
            let joined: String = rows.concat();
            proptest::prop_assert_eq!(
                joined.split_whitespace().collect::<String>(),
                text.split_whitespace().collect::<String>()
            );
            // A word that fits a row is never split.
            for word in text.split_whitespace().filter(|w| w.len() <= room) {
                proptest::prop_assert!(
                    rows.iter().any(|row| row.split_whitespace().any(|w| w == word)),
                    "{} split in {:?}", word, rows
                );
            }
        }
    }

    #[test]
    fn the_spinner_moves_before_the_notice_and_the_notice_stays_in_its_column() {
        let mut app = app();
        let start = std::time::Instant::now();
        app.spinner = Some(crate::spinner::Spinner::new(0, start));
        app.notice = Some("Pushing…".to_owned());
        let hint = |app: &mut App| screen(app).lines().last().unwrap().to_owned();
        let first = hint(&mut app);
        app.tick(start + crate::spinner::INTERVAL);
        let second = hint(&mut app);
        let glyphs = |line: &str| {
            line.chars()
                .skip(1)
                .take(crate::spinner::WIDTH)
                .collect::<String>()
        };
        assert_ne!(glyphs(&first), glyphs(&second), "the animation moved");
        let column = |line: &str| line.chars().position(|c| c == 'P');
        assert_eq!(column(&first), Some(2 + crate::spinner::WIDTH));
        assert_eq!(column(&first), column(&second));
    }

    #[test]
    fn status_shows_its_sections_the_mode_line_and_the_hints() {
        let shown = screen(&mut app());
        assert!(shown.contains("Head:"), "{shown}");
        assert!(shown.contains("feature"), "{shown}");
        assert!(shown.contains("Unstaged changes"), "{shown}");
        assert!(shown.contains("src/lib.rs"), "{shown}");
        assert!(shown.contains("NORMAL"), "{shown}");
        assert!(shown.contains(" status "), "{shown}");
        assert!(!shown.contains("gitmaster://"), "{shown}");
        assert!(shown.contains("Space menu"), "{shown}");
    }

    #[test]
    fn the_branch_description_shows_under_its_head_in_italic_only_when_it_has_one() {
        let mut app = app();
        let lines =
            |app: &mut App| -> Vec<String> { screen(app).lines().map(str::to_owned).collect() };
        // None: the line under Head is the next header, no room is kept.
        let read = |app: &mut App, branch: &str, text: Option<&str>| {
            app.apply(&gm_schema::Event::BranchDescriptionRead {
                id: gm_schema::OperationId(9),
                branch: branch.to_owned(),
                text: text.map(str::to_owned),
            });
        };
        read(&mut app, "feature", None);
        let shown = lines(&mut app);
        assert!(
            shown[0].contains("Head:") && shown[1].contains("Base:"),
            "{shown:?}"
        );
        read(&mut app, "feature", Some("   \n"));
        assert!(
            lines(&mut app)[1].contains("Base:"),
            "a blank description is none"
        );
        // Another branch's description is not this one's.
        read(&mut app, "main", Some("Not this branch"));
        assert!(!lines(&mut app).concat().contains("Not this branch"));
        read(&mut app, "feature", Some("Ledger postings\nin two lines\n"));
        let shown = lines(&mut app);
        assert!(
            shown[1].starts_with("         Ledger postings"),
            "{shown:?}"
        );
        assert!(shown[2].starts_with("         in two lines"), "{shown:?}");
        assert!(shown[3].contains("Base:"), "{shown:?}");
        let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();
        terminal.draw(|frame| draw(frame, &mut app)).unwrap();
        let cell = &terminal.backend().buffer()[(9, 1)];
        assert_eq!(cell.symbol(), "L");
        assert!(cell.modifier.contains(Modifier::ITALIC));
    }

    #[test]
    fn a_branch_description_longer_than_the_screen_wraps_and_shows_whole() {
        let mut app = app();
        let words: Vec<String> = (0..40).map(|n| format!("word{n:02}")).collect();
        let text = format!("{}\nlast line", words.join(" "));
        app.apply(&gm_schema::Event::BranchDescriptionRead {
            id: gm_schema::OperationId(9),
            branch: "feature".to_owned(),
            text: Some(text),
        });
        let shown: Vec<String> = screen(&mut app).lines().map(str::to_owned).collect();
        let base = shown.iter().position(|l| l.contains("Base:")).unwrap();
        let description = &shown[1..base];
        // 40 words of 7 columns take 319 columns: four rows of the 90 left past the indent.
        assert_eq!(description.len(), 5, "{shown:?}");
        for line in description {
            assert!(line.starts_with("         word") || line.starts_with("         last"));
        }
        let joined = description.join(" ");
        for word in &words {
            assert!(
                joined.contains(word.as_str()),
                "{word} is missing: {shown:?}"
            );
        }
        assert!(description[4].contains("last line"), "{shown:?}");
    }

    #[test]
    fn a_tip_shows_in_a_banner_above_the_mode_line_until_it_is_closed() {
        let mut app = app();
        let plain = screen(&mut app);
        let rows = app.body_rows;
        app.show_tip(0);
        let shown = screen(&mut app);
        let lines: Vec<&str> = shown.lines().collect();
        assert!(
            lines[27].contains("Tip") && lines[27].contains("g b on a line"),
            "{shown}"
        );
        assert!(lines[27].trim_end().ends_with(icons::CLOSE), "{shown}");
        assert!(lines[28].contains("NORMAL"), "{shown}");
        assert_eq!(
            app.body_rows,
            rows - 1,
            "the banner takes a row of the body"
        );
        // Esc on Status, with nothing to go back from, closes it; the row comes back.
        crate::ui::tests::key(&mut app, "<esc>", std::time::Instant::now());
        assert_eq!(app.banner, None);
        assert_eq!(screen(&mut app), plain);
        assert_eq!(app.body_rows, rows);
        // A click on its close button closes it too.
        app.show_tip(1);
        screen(&mut app);
        let close = app
            .hits
            .iter()
            .find(|hit| hit.click == Click::CloseBanner)
            .map(|hit| hit.area)
            .expect("the close button is clickable");
        app.on_mouse_at(
            ratatui::crossterm::event::MouseEvent {
                kind: ratatui::crossterm::event::MouseEventKind::Down(
                    ratatui::crossterm::event::MouseButton::Left,
                ),
                column: close.x + 1,
                row: close.y,
                modifiers: KeyModifiers::NONE,
            },
            std::time::Instant::now(),
        );
        assert_eq!(app.banner, None);
    }

    #[test]
    fn space_opens_the_menu_with_what_applies_here() {
        let mut app = app();
        let down = KeyEvent::new(KeyCode::Char('j'), KeyModifiers::NONE);
        for _ in 0..3 {
            app.on_key(down);
        }
        app.on_key(KeyEvent::new(KeyCode::Char(' '), KeyModifiers::NONE));
        let shown = screen(&mut app);
        assert!(!shown.contains("clean"), "files are listed: {shown}");
        assert!(
            shown.contains("View…") && !shown.contains("View……"),
            "{shown}"
        );
        assert!(shown.contains("s  stage"), "{shown}");
        assert!(
            shown.contains("Space commands"),
            "the leader twice opens the command list: {shown}"
        );
        assert!(
            !shown.contains("u  unstage"),
            "an unstaged file cannot be unstaged: {shown}"
        );
    }

    // ---- The History screen ----

    fn hc(oid: &str, parents: &[&str], subject: &str) -> gm_schema::CommitSummary {
        gm_schema::CommitSummary {
            oid: oid.to_owned(),
            parents: parents.iter().map(|&p| p.to_owned()).collect(),
            short: oid.to_owned(),
            subject: subject.to_owned(),
            refs: Vec::new(),
            author_time: 0,
        }
    }

    /// An app on the History screen, with `commits` read.
    fn history_app(commits: Vec<gm_schema::CommitSummary>) -> App {
        use gm_schema::{Event, History, OperationId};
        let mut app = app();
        app.take_commands();
        app.open_history();
        let asked = app.take_commands();
        app.sent(OperationId(10), &asked[0]);
        app.apply(&Event::HistoryLoaded {
            id: OperationId(10),
            history: History {
                commits,
                unborn: false,
                more: false,
            },
        });
        app
    }

    /// The History screen of `commits`, drawn on the smallest terminal the companion takes.
    fn history_screen(commits: Vec<gm_schema::CommitSummary>) -> String {
        let mut app = history_app(commits);
        let mut terminal = Terminal::new(TestBackend::new(MIN_WIDTH, 24)).unwrap();
        terminal.draw(|frame| draw(frame, &mut app)).unwrap();
        let buffer = terminal.backend().buffer();
        (0..buffer.area.height)
            .map(|y| {
                (0..buffer.area.width)
                    .map(|x| buffer[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn the_history_screen_draws_a_merge_with_its_connector_rows() {
        let mut head = hc("m", &["a", "b"], "merge feat");
        head.refs = vec![
            gm_schema::RefLabel {
                name: "HEAD".to_owned(),
                kind: RefKind::Head,
            },
            gm_schema::RefLabel {
                name: "main".to_owned(),
                kind: RefKind::Branch,
            },
        ];
        let screen = history_screen(vec![
            head,
            hc("b", &["c"], "feature work"),
            hc("a", &["c"], "main work"),
            hc("c", &[], "start"),
        ]);
        let rows: Vec<&str> = screen.lines().map(str::trim_end).collect();
        let at = rows.iter().position(|r| r.contains("merge feat")).unwrap();
        assert!(rows[at].contains("◉"), "HEAD's node: {}", rows[at]);
        assert!(rows[at].contains("(HEAD → main)"), "{}", rows[at]);
        assert!(
            rows[at + 1].trim_start().starts_with("├─╮"),
            "{}",
            rows[at + 1]
        );
        assert!(rows[at + 2].contains("│ ●") && rows[at + 2].contains("feature work"));
        assert!(rows[at + 3].contains("● │") && rows[at + 3].contains("main work"));
        assert!(
            rows[at + 4].trim_start().starts_with("├─╯"),
            "{}",
            rows[at + 4]
        );
    }

    #[test]
    fn a_narrow_history_line_cuts_the_subject_first_and_keeps_the_graph_and_the_hash() {
        let long = "a very long subject that cannot fit beside the graph in this narrow terminal";
        let app = history_app(vec![hc("abc1234", &["p"], long), hc("p", &[], "root")]);
        let line: String = history_commit_lines(&app, 0, 30)[0]
            .spans
            .iter()
            .map(|span| span.content.as_ref())
            .collect();
        assert!(line.contains('●') && line.contains("abc1234"), "{line}");
        assert!(line.contains('…') && !line.contains("terminal"), "{line}");
        assert!(line.chars().count() <= 30, "{line}");
    }

    #[test]
    fn lanes_use_no_state_color() {
        for slot in 0..GRAPH_SLOTS {
            let fg = lane_style(Tint::Slot(slot)).fg;
            assert!(
                !matches!(
                    fg,
                    Some(
                        Color::Red
                            | Color::LightRed
                            | Color::Yellow
                            | Color::LightYellow
                            | Color::Green
                            | Color::LightGreen
                    )
                ),
                "{fg:?}"
            );
        }
    }

    #[test]
    fn more_lanes_than_the_graph_draws_say_how_many_are_cut() {
        let parents: Vec<String> = (0..12).map(|i| format!("p{i}")).collect();
        let refs: Vec<&str> = parents.iter().map(String::as_str).collect();
        let screen = history_screen(vec![hc("octo", &refs, "octopus")]);
        assert!(screen.contains("+4"), "{screen}");
    }
}
