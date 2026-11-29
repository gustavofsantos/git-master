//! Draws the Merge screen (D277): the two sides of a conflicted file side by side on top, the
//! Result across the full width below, every pane on the same rows of `gm_view::merge_rows`
//! so one scroll moves all three.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use gm_view::conflict::Side;
use gm_view::merge_rows::Cell;

use crate::data::MergePane;
use crate::draw::{BOLD, DIM, ON, code_spans, color, draw_bar, place_rows, split_spans, wrap_rows};
use crate::nav::Mode;
use crate::nav::keys::show_sequence;
use crate::palette;
use crate::scrollbar::Bar;
use crate::ui::{App, Click, Columns, Hit, Merge};

/// The share of the rows the two sides take, in percent, and the least rows they get.
const SIDES_PERCENT: usize = 40;
const SIDES_LEAST: usize = 4;

/// The rows the panes get: a banner for a recorded resolution, the sides with their titles,
/// the Result with its title. With no conflict left to compare, the Result has them all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Geometry {
    pub banner: u16,
    /// Rows of each side's text; 0 when the sides are hidden.
    pub sides: u16,
    pub result: u16,
}

impl Geometry {
    /// The geometry for a body `height` rows high.
    pub fn of(height: u16, banner: bool, sides_shown: bool) -> Self {
        let banner = u16::from(banner);
        let titles = if sides_shown { 2 } else { 1 };
        let content = usize::from(height.saturating_sub(banner + titles));
        let sides = if sides_shown {
            (content * SIDES_PERCENT / 100)
                .max(SIDES_LEAST)
                .min(content.saturating_sub(1))
        } else {
            0
        };
        Self {
            banner,
            sides: u16::try_from(sides).unwrap_or(u16::MAX),
            result: u16::try_from(content - sides).unwrap_or(u16::MAX),
        }
    }
}

/// `text` cut to `cols` characters.
fn cut(text: &str, cols: usize) -> String {
    text.chars().take(cols).collect()
}

/// A title line: `title` in bold and `detail` dim after it, cut to `cols`.
fn title_line(title: &str, detail: &str, cols: usize) -> Line<'static> {
    let title = cut(&format!(" {title}"), cols);
    let room = cols.saturating_sub(title.chars().count());
    let detail = if detail.is_empty() {
        String::new()
    } else {
        cut(&format!(" · {detail}"), room)
    };
    Line::from(vec![Span::styled(title, BOLD), Span::styled(detail, DIM)])
}

/// What a row of one pane shows.
struct Pane<'a> {
    merge: &'a Merge,
    which: MergePane,
    /// The columns of the pane, the mark's included.
    cols: usize,
    wrap: bool,
}

impl Pane<'_> {
    /// The terminal line of `cell` on row `row`, belonging to conflict `conflict`.
    fn line(&self, cell: Cell, row: usize, conflict: Option<usize>, marked: bool) -> Line<'static> {
        let room = self.cols.saturating_sub(1).max(1);
        let mark = if marked {
            Span::styled("▌", color(Color::Blue))
        } else {
            Span::raw(" ")
        };
        let mut spans = vec![mark];
        match cell {
            Cell::Line { line, part } => {
                let lines = match self.which {
                    MergePane::Left => &self.merge.layout.lines.left,
                    MergePane::Right => &self.merge.layout.lines.right,
                    MergePane::Result => &self.merge.layout.lines.result,
                };
                let text = lines.get(line).map_or("", String::as_str);
                let colors = self.merge.colors(self.which, line);
                if self.wrap {
                    let code = code_spans(text, colors, None, usize::MAX);
                    let chars: Vec<char> = code.iter().flat_map(|s| s.content.chars()).collect();
                    let mut pieces = split_spans(code, &wrap_rows(&chars, room));
                    if part < pieces.len() {
                        spans.extend(pieces.swap_remove(part));
                    }
                } else {
                    spans.extend(code_spans(text, colors, None, room));
                }
            }
            Cell::Filler => spans.push(Span::styled("╱".repeat(room), DIM)),
            Cell::Placeholder => {
                let first = conflict
                    .and_then(|c| self.merge.layout.first_row_of(c))
                    .is_some_and(|first| first == row);
                let label = match conflict {
                    Some(c) if first => format!(" Conflict {} · unresolved ", c + 1),
                    _ => String::new(),
                };
                let fill = "▒".repeat(room.saturating_sub(label.chars().count()));
                let style = color(Color::Yellow).add_modifier(Modifier::DIM);
                spans.push(Span::styled(format!("{label}{fill}"), style));
            }
        }
        Line::from(spans)
    }
}

/// The key of `action` as the menu shows it, or its name.
fn key_of(app: &App, action: &str) -> String {
    app.input
        .map(Mode::Normal)
        .and_then(|map| {
            map.keys_of(action)
                .iter()
                .map(|keys| show_sequence(keys))
                .min_by_key(|shown| (shown.chars().count(), shown.clone()))
        })
        .unwrap_or_else(|| action.to_owned())
}

/// What one draw of the screen knows, so each pane draws from the same facts.
struct Sheet<'a> {
    merge: &'a Merge,
    area: Rect,
    columns: Columns,
    geometry: Geometry,
    scroll: usize,
    cursor: usize,
    wrap: bool,
    /// The conflict under the cursor.
    selected: Option<usize>,
}

/// What the panes leave behind: the rows that take clicks, and the rows to tint.
#[derive(Default)]
struct Left {
    hits: Vec<Hit>,
    tinted: Vec<(Rect, usize)>,
}

impl Sheet<'_> {
    /// Draws `rows` rows of `pane` from the scroll offset, `cols` columns wide at column `x`
    /// and row `y` of the area.
    fn pane(&self, frame: &mut Frame, left: &mut Left, pane: MergePane, at: (u16, u16), rows: u16) {
        let (x, y) = at;
        let cols = match pane {
            MergePane::Left => self.columns.left,
            MergePane::Right => self.columns.right,
            MergePane::Result => self.columns.result,
        };
        let drawing = Pane {
            merge: self.merge,
            which: pane,
            cols,
            wrap: self.wrap,
        };
        let total = self.merge.layout.rows.len();
        let lines: Vec<Line<'static>> = (self.scroll..total.min(self.scroll + usize::from(rows)))
            .map(|row| {
                let layout_row = self.merge.layout.rows[row];
                let cell = match pane {
                    MergePane::Left => layout_row.left,
                    MergePane::Right => layout_row.right,
                    MergePane::Result => layout_row.result,
                };
                let marked = layout_row.conflict.is_some() && layout_row.conflict == self.selected;
                let mut line = drawing.line(cell, row, layout_row.conflict, marked);
                if row == self.cursor && palette::tints().is_none() {
                    line.spans[0] = std::mem::take(&mut line.spans[0]).patch_style(ON);
                }
                line
            })
            .collect();
        let shown = u16::try_from(lines.len()).unwrap_or(rows);
        let rect = Rect::new(self.area.x + x, y, u16::try_from(cols).unwrap_or(0), shown);
        for at in 0..shown {
            let line = Rect {
                y: y + at,
                height: 1,
                ..rect
            };
            left.tinted.push((line, self.scroll + usize::from(at)));
            left.hits.push(Hit {
                area: line,
                click: Click::Row(self.scroll + usize::from(at)),
            });
        }
        frame.render_widget(Paragraph::new(lines), rect);
    }

    /// The titles of the sides, and the separator between them, at row `y`.
    fn side_titles(&self, frame: &mut Frame, y: u16) {
        let state = &self.merge.state;
        let left = u16::try_from(self.columns.left).unwrap_or(0);
        for (side, x, cols) in [
            (Side::Left, 0, self.columns.left),
            (Side::Right, left + 1, self.columns.right),
        ] {
            let line = title_line(&state.side_title(side), &state.side_subtitle(side), cols);
            let rect = Rect::new(self.area.x + x, y, u16::try_from(cols).unwrap_or(0), 1);
            frame.render_widget(Paragraph::new(line), rect);
        }
        let bars: Vec<Line> = (0..=self.geometry.sides)
            .map(|_| Line::styled("│", DIM))
            .collect();
        let rect = Rect::new(self.area.x + left, y, 1, self.geometry.sides + 1);
        frame.render_widget(Paragraph::new(bars), rect);
    }

    /// Tints the selected conflict's rows, and over them the cursor's row.
    fn tint(&self, frame: &mut Frame, left: &Left) {
        let Some(tints) = palette::tints() else {
            return;
        };
        let selected = self.selected.and_then(|c| self.merge.layout.rows_of(c));
        let buffer = frame.buffer_mut();
        for (rect, row) in &left.tinted {
            if *row == self.cursor {
                buffer.set_style(*rect, Style::new().bg(tints.cursor.color()));
            } else if selected.as_ref().is_some_and(|rows| rows.contains(row)) {
                buffer.set_style(*rect, Style::new().bg(tints.selected.color()));
            }
        }
    }
}

/// The banner of a recorded resolution, with the keys of its two actions.
fn banner_line(app: &App, text: &str) -> Line<'static> {
    let (review, forget) = (key_of(app, "merge.review"), key_of(app, "merge.forget"));
    Line::from(vec![
        Span::styled(format!(" {text}"), color(Color::Yellow)),
        Span::styled(format!(" · Review ({review}) · Forget ({forget})"), DIM),
    ])
}

/// Draws the Merge screen of the stack's top in `body`.
pub fn draw(frame: &mut Frame, app: &mut App, body: Rect) {
    let track = Rect {
        x: body.x + body.width.saturating_sub(1),
        width: 1,
        ..body
    };
    let area = Rect {
        width: body.width.saturating_sub(1),
        ..body
    };
    app.merge_fit(usize::from(body.width));
    let (banner, sides_shown) = match app.merge() {
        Some(merge) => (
            merge.state.recorded_banner().map(str::to_owned),
            merge.layout.conflict_count() > 0,
        ),
        None => return,
    };
    let geometry = Geometry::of(body.height, banner.is_some(), sides_shown);
    let visible = usize::from(if sides_shown {
        geometry.sides
    } else {
        geometry.result
    })
    .max(1);
    let place = place_rows(app, visible, usize::from(area.width));
    if let Some(into) = place.carry {
        app.view_mut().tree.move_to(into);
    }
    let cursor = app.view().tree.cursor_index().unwrap_or(0);
    let banner = banner.map(|text| banner_line(app, &text));
    let wrap = app.wraps();
    let Some(merge) = app.merge() else { return };
    let sheet = Sheet {
        merge,
        area,
        columns: Columns::of(usize::from(body.width)),
        geometry,
        scroll: place.scroll,
        cursor,
        wrap,
        selected: merge.conflict_at(cursor),
    };
    let mut left = Left::default();
    let mut y = area.y;
    if let Some(line) = banner {
        frame.render_widget(
            Paragraph::new(line),
            Rect {
                height: 1,
                y,
                ..area
            },
        );
        y += 1;
    }
    if sides_shown {
        sheet.side_titles(frame, y);
        y += 1;
        let right = u16::try_from(sheet.columns.left).unwrap_or(0) + 1;
        sheet.pane(frame, &mut left, MergePane::Left, (0, y), geometry.sides);
        sheet.pane(
            frame,
            &mut left,
            MergePane::Right,
            (right, y),
            geometry.sides,
        );
        y += geometry.sides;
    }
    let title = format!(" Result · {}", merge.state.counter_label());
    frame.render_widget(
        Paragraph::new(Line::styled(title, BOLD)),
        Rect {
            height: 1,
            y,
            ..area
        },
    );
    sheet.pane(
        frame,
        &mut left,
        MergePane::Result,
        (0, y + 1),
        geometry.result,
    );
    sheet.tint(frame, &left);
    let bar = Bar {
        height: usize::from(body.height),
        total: merge.layout.rows.len(),
        shown: visible.min(merge.layout.rows.len()),
        scroll: place.scroll,
        max: place.max,
    };
    app.hits.extend(left.hits);
    let view = app.view_mut();
    view.scroll = place.scroll;
    view.scrolled = false;
    draw_bar(frame, app, track, bar);
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use ratatui::crossterm::event::{KeyModifiers, MouseEvent, MouseEventKind};

    use gm_schema::RecordedResolution;

    use super::*;
    use crate::ui::merge::tests::{
        TWO, answer_read, app_with, goto, open, pick, read, read_commands,
    };

    fn render(app: &mut App, width: u16, height: u16) -> (Vec<String>, ratatui::buffer::Buffer) {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal
            .draw(|frame| crate::draw::draw(frame, app))
            .unwrap();
        let buffer = terminal.backend().buffer().clone();
        let rows = (0..height)
            .map(|y| {
                (0..width)
                    .map(|x| buffer[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect();
        (rows, buffer)
    }

    fn merge_app(text: &str) -> App {
        let mut app = app_with(&["a.rs"], true);
        open(&mut app, "a.rs", text);
        app
    }

    /// A file of `lines` shared lines with one conflict in the middle.
    fn long(lines: usize, left: &str, right: &str) -> String {
        let shared = |from: usize, to: usize| {
            (from..to).fold(String::new(), |text, i| text + &format!("line {i}\n"))
        };
        format!(
            "{}<<<<<<< main\n{left}=======\n{right}>>>>>>> x\n{}",
            shared(0, lines),
            shared(lines, lines * 2)
        )
    }

    #[test]
    fn at_80_columns_the_sides_take_39_and_the_result_the_whole_body() {
        let columns = Columns::of(80);
        assert_eq!((columns.left, columns.right, columns.result), (39, 39, 79));
        // One separator column between the sides, and the scroll bar's column.
        assert_eq!(columns.left + 1 + columns.right + 1, 80);
    }

    #[test]
    fn at_80_by_24_the_sides_take_40_percent_of_the_content_rows() {
        let geometry = Geometry::of(22, false, true);
        assert_eq!((geometry.sides, geometry.result), (8, 12));
        let with_banner = Geometry::of(22, true, true);
        assert_eq!(
            (with_banner.banner, with_banner.sides, with_banner.result),
            (1, 7, 12)
        );
        let whole = Geometry::of(22, false, false);
        assert_eq!((whole.sides, whole.result), (0, 21));
    }

    #[test]
    fn the_side_titles_name_the_branch_and_the_role() {
        let mut app = merge_app(TWO);
        let (rows, _) = render(&mut app, 80, 24);
        assert!(rows[0].contains("main · current branch"), "{}", rows[0]);
        assert!(rows[0].contains("feature/x · merged branch"), "{}", rows[0]);
        assert!(rows[0].contains("Add the parser"), "{}", rows[0]);
        assert!(!rows[0].contains("ours") && !rows[0].contains("theirs"));
    }

    #[test]
    fn a_shared_line_is_on_the_same_row_in_every_pane() {
        let mut app = merge_app(TWO);
        let (rows, _) = render(&mut app, 80, 24);
        // Row 1 holds the first line of the sides; the Result's first row is under its title.
        assert_eq!(rows[1].matches("top").count(), 2, "{}", rows[1]);
        let result_title = rows.iter().position(|r| r.contains("Result ·")).unwrap();
        assert!(
            rows[result_title + 1].contains("top"),
            "{}",
            rows[result_title + 1]
        );
        assert!(rows[result_title].contains("0 of 2 conflicts resolved"));
    }

    #[test]
    fn fillers_are_hatched_and_the_result_shows_a_band_until_a_pick() {
        let mut app = merge_app(&long(1, "l1\nl2\n", "r1\nr2\nr3\nr4\n"));
        pick(&mut app, "] c");
        let (rows, buffer) = render(&mut app, 80, 24);
        // The conflict starts at layout row 1: l1 l2 + 2 fillers on the left, 4 lines right.
        assert!(
            rows[2].contains("l1") && rows[2].contains("r1"),
            "{}",
            rows[2]
        );
        assert!(rows[4].contains('╱'), "{}", rows[4]);
        assert!(
            !rows[4].contains("l2") && rows[4].contains("r3"),
            "{}",
            rows[4]
        );
        let filler = (0..80)
            .find(|&x| buffer[(x, 4)].symbol() == "╱")
            .map(|x| buffer[(x, 4)].style())
            .unwrap();
        assert_eq!(filler.fg, Some(Color::DarkGray));
        let result_title = rows.iter().position(|r| r.contains("Result ·")).unwrap();
        assert!(
            rows[result_title + 2].contains("Conflict 1 · unresolved"),
            "{}",
            rows[result_title + 2]
        );
        assert!(rows[result_title + 3].contains('▒'));
        pick(&mut app, "<space> m l");
        let (rows, _) = render(&mut app, 80, 24);
        let result_title = rows.iter().position(|r| r.contains("Result ·")).unwrap();
        assert!(
            rows[result_title + 2].contains("l1"),
            "{}",
            rows[result_title + 2]
        );
        assert!(
            rows[result_title + 4].contains('╱'),
            "{}",
            rows[result_title + 4]
        );
    }

    #[test]
    fn a_recorded_resolution_shows_the_banner_and_review_leaves_only_the_result() {
        let mut app = app_with(&["a.rs"], true);
        goto(&mut app, "a.rs");
        crate::ui::tests::key(&mut app, "<cr>", Instant::now());
        read_commands(&mut app);
        let mut answer = read("a.rs", TWO);
        answer.recorded = Some(RecordedResolution {
            text: "top\nrecorded\nend\n".to_owned(),
        });
        answer_read(&mut app, 1, answer);
        let (rows, _) = render(&mut app, 80, 24);
        assert!(
            rows[0].contains("Resolved by recorded resolution"),
            "{}",
            rows[0]
        );
        assert!(rows[0].contains("Review") && rows[0].contains("Forget"));
        assert!(rows[1].contains("main · current branch"), "{}", rows[1]);
        pick(&mut app, "<space> m R");
        let (rows, _) = render(&mut app, 80, 24);
        assert!(rows.iter().all(|r| !r.contains("main · current branch")));
        assert!(rows[1].contains("Result ·"), "{}", rows[1]);
        assert!(
            rows[2].contains("top") && rows[3].contains("recorded"),
            "{:?}",
            &rows[..4]
        );
    }

    #[test]
    fn the_wheel_moves_all_three_panes_by_three_rows() {
        let mut app = merge_app(&long(30, "l\n", "r\n"));
        let (rows, _) = render(&mut app, 80, 24);
        assert_eq!(rows[1].matches("line 0").count(), 2);
        app.on_mouse(MouseEvent {
            kind: MouseEventKind::ScrollDown,
            column: 5,
            row: 5,
            modifiers: KeyModifiers::NONE,
        });
        let (rows, _) = render(&mut app, 80, 24);
        assert_eq!(rows[1].matches("line 3").count(), 2, "{}", rows[1]);
        let result_title = rows.iter().position(|r| r.contains("Result ·")).unwrap();
        assert!(
            rows[result_title + 1].contains("line 3"),
            "{}",
            rows[result_title + 1]
        );
    }

    #[test]
    fn long_lines_wrap_in_each_pane_and_keep_the_rows_aligned() {
        let long_line = "word ".repeat(30);
        let mut app = merge_app(&format!(
            "{long_line}\nafter\n<<<<<<< main\nl\n=======\nr\n>>>>>>> x\n"
        ));
        let (rows, _) = render(&mut app, 80, 24);
        let after = rows.iter().position(|r| r.contains("after")).unwrap();
        assert_eq!(rows[after].matches("after").count(), 2, "{}", rows[after]);
        let result_title = rows.iter().position(|r| r.contains("Result ·")).unwrap();
        // The line takes more rows in the sides than in the Result, which pads with fillers.
        let result_after = rows
            .iter()
            .skip(result_title)
            .position(|r| r.contains("after"))
            .unwrap();
        assert!(result_after >= 2, "{result_after}");
    }
}
