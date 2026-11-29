//! The row layout behind the terminal companion's merge screen (D277): the two
//! sides of a conflicted file over its Result, kept on the same rows. Every
//! region of the file takes the same number of rows in all three panes, so one
//! scroll offset moves them together. A pane that has less to show in a region
//! gets filler rows. Wrapping stays with the caller, which passes a row counter,
//! so nothing here knows about a terminal.

use std::ops::Range;

use gm_core::conflict::{Hunk, Resolution, Segment};

/// What one pane shows on one row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cell {
    /// Row `part` of the line `line` of the pane's own text (see [`PaneLines`]).
    Line { line: usize, part: usize },
    /// Nothing to show: the pane is shorter than the region.
    Filler,
    /// The Result of a conflict nobody has resolved yet.
    Placeholder,
}

/// One row of the merge screen: what each pane shows and where it belongs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MergeRow {
    /// Which region of the file this row belongs to, in file order.
    pub region: usize,
    /// The conflict the region is, by its index among the conflicts.
    pub conflict: Option<usize>,
    pub left: Cell,
    pub right: Cell,
    pub result: Cell,
}

/// The text of each pane, line by line, without line endings. [`Cell::Line`]
/// indexes into the pane's own list: a shared line is in all three, a conflict
/// adds its left lines to the left pane, its right lines to the right pane and
/// its chosen lines (when it has a choice) to the Result.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PaneLines {
    pub left: Vec<String>,
    pub right: Vec<String>,
    pub result: Vec<String>,
}

/// The columns each pane has for text, which decide where its lines wrap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PaneWidths {
    pub left: usize,
    pub right: usize,
    pub result: usize,
}

/// The rows of a file and the text they point at.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MergeLayout {
    pub rows: Vec<MergeRow>,
    pub lines: PaneLines,
    conflict_rows: Vec<Range<usize>>,
}

impl MergeLayout {
    /// How many conflicts the layout holds.
    #[must_use]
    pub fn conflict_count(&self) -> usize {
        self.conflict_rows.len()
    }

    /// The conflict the row `row` belongs to; `None` on a shared row or past the end.
    #[must_use]
    pub fn conflict_at_row(&self, row: usize) -> Option<usize> {
        self.rows.get(row).and_then(|r| r.conflict)
    }

    /// The first row of conflict `index`.
    #[must_use]
    pub fn first_row_of(&self, index: usize) -> Option<usize> {
        self.conflict_rows.get(index).map(|r| r.start)
    }

    /// Every row of conflict `index`.
    #[must_use]
    pub fn rows_of(&self, index: usize) -> Option<Range<usize>> {
        self.conflict_rows.get(index).cloned()
    }
}

/// The text a hunk's choice puts in the Result; `None` while it has no choice.
#[must_use]
pub fn chosen_text(hunk: &Hunk) -> Option<String> {
    match hunk.resolution.as_ref()? {
        Resolution::Left => Some(hunk.left.clone()),
        Resolution::Right => Some(hunk.right.clone()),
        Resolution::Both => Some(format!("{}{}", hunk.left, hunk.right)),
        Resolution::Custom(text) => Some(text.clone()),
    }
}

/// The lines of `text`, without line endings. A text that ends with a newline
/// has no empty last line; an empty text has no lines.
fn split_lines(text: &str) -> Vec<&str> {
    let mut lines: Vec<&str> = text
        .split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line))
        .collect();
    if text.is_empty() || text.ends_with('\n') {
        lines.pop();
    }
    lines
}

/// The rows of one pane's lines in a conflict region: a cell for each wrapped row.
fn pane_cells(
    texts: &[&str],
    first_line: usize,
    width: usize,
    rows_of: &dyn Fn(&str, usize) -> usize,
) -> Vec<Cell> {
    let mut cells = Vec::new();
    for (offset, text) in texts.iter().enumerate() {
        for part in 0..rows_of(text, width).max(1) {
            cells.push(Cell::Line {
                line: first_line + offset,
                part,
            });
        }
    }
    cells
}

/// Lays `segments` out in rows. `rows_of(text, width)` is how many rows a line
/// takes at a width; a counter that always answers 1 turns wrapping off.
///
/// A shared line is its own unit, as tall as its largest wrapped count across
/// the panes. A conflict is one unit, as tall as its tallest pane; an
/// unresolved conflict shows a placeholder band in the Result as tall as the
/// region.
#[must_use]
pub fn layout(
    segments: &[Segment],
    widths: PaneWidths,
    rows_of: &dyn Fn(&str, usize) -> usize,
) -> MergeLayout {
    let mut out = MergeLayout::default();
    let mut conflict = 0;
    for (region, segment) in segments.iter().enumerate() {
        match segment {
            Segment::Text(text) => {
                for line in split_lines(text) {
                    let at = [
                        out.lines.left.len(),
                        out.lines.right.len(),
                        out.lines.result.len(),
                    ];
                    let height = rows_of(line, widths.left)
                        .max(rows_of(line, widths.right))
                        .max(rows_of(line, widths.result))
                        .max(1);
                    let cell = |pane: usize, width: usize, part: usize| {
                        if part < rows_of(line, width).max(1) {
                            Cell::Line {
                                line: at[pane],
                                part,
                            }
                        } else {
                            Cell::Filler
                        }
                    };
                    for part in 0..height {
                        out.rows.push(MergeRow {
                            region,
                            conflict: None,
                            left: cell(0, widths.left, part),
                            right: cell(1, widths.right, part),
                            result: cell(2, widths.result, part),
                        });
                    }
                    for pane in [
                        &mut out.lines.left,
                        &mut out.lines.right,
                        &mut out.lines.result,
                    ] {
                        pane.push(line.to_string());
                    }
                }
            }
            Segment::Conflict(hunk) => {
                let chosen = chosen_text(hunk);
                let left = split_lines(&hunk.left);
                let right = split_lines(&hunk.right);
                let picked = chosen.as_deref().map(split_lines);
                let left_cells = pane_cells(&left, out.lines.left.len(), widths.left, rows_of);
                let right_cells = pane_cells(&right, out.lines.right.len(), widths.right, rows_of);
                let result_cells = picked
                    .as_ref()
                    .map(|lines| pane_cells(lines, out.lines.result.len(), widths.result, rows_of));
                let height = left_cells
                    .len()
                    .max(right_cells.len())
                    .max(result_cells.as_ref().map_or(0, Vec::len))
                    .max(1);
                let start = out.rows.len();
                for row in 0..height {
                    out.rows.push(MergeRow {
                        region,
                        conflict: Some(conflict),
                        left: left_cells.get(row).copied().unwrap_or(Cell::Filler),
                        right: right_cells.get(row).copied().unwrap_or(Cell::Filler),
                        result: match &result_cells {
                            Some(cells) => cells.get(row).copied().unwrap_or(Cell::Filler),
                            None => Cell::Placeholder,
                        },
                    });
                }
                out.conflict_rows.push(start..out.rows.len());
                out.lines.left.extend(left.iter().map(ToString::to_string));
                out.lines
                    .right
                    .extend(right.iter().map(ToString::to_string));
                if let Some(lines) = picked {
                    out.lines
                        .result
                        .extend(lines.iter().map(ToString::to_string));
                }
                conflict += 1;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hunk(left: &str, right: &str, resolution: Option<Resolution>) -> Hunk {
        Hunk {
            left: left.into(),
            base: None,
            right: right.into(),
            left_label: String::new(),
            base_label: String::new(),
            right_label: String::new(),
            resolution,
            eol: "\n".into(),
            close_eol: "\n".into(),
        }
    }

    fn conflict(left: &str, right: &str, resolution: Option<Resolution>) -> Segment {
        Segment::Conflict(hunk(left, right, resolution))
    }

    fn text(s: &str) -> Segment {
        Segment::Text(s.into())
    }

    const WIDE: PaneWidths = PaneWidths {
        left: 39,
        right: 40,
        result: 80,
    };

    fn one(_: &str, _: usize) -> usize {
        1
    }

    /// The conflict used by the acceptance examples: 2 left lines, 4 right lines.
    const L2: &str = "l1\nl2\n";
    const R4: &str = "r1\nr2\nr3\nr4\n";

    fn count(cells: impl Iterator<Item = Cell>, want: Cell) -> usize {
        cells
            .filter(|c| std::mem::discriminant(c) == std::mem::discriminant(&want))
            .count()
    }

    #[test]
    fn an_unresolved_conflict_pads_the_shorter_side_and_puts_a_band_in_the_result() {
        let layout = layout(&[conflict(L2, R4, None)], WIDE, &one);
        assert_eq!(layout.rows.len(), 4);
        let rows = &layout.rows;
        assert_eq!(count(rows.iter().map(|r| r.left), Cell::Filler), 2);
        assert_eq!(
            count(rows.iter().map(|r| r.left), Cell::Line { line: 0, part: 0 }),
            2
        );
        assert_eq!(
            count(
                rows.iter().map(|r| r.right),
                Cell::Line { line: 0, part: 0 }
            ),
            4
        );
        assert_eq!(count(rows.iter().map(|r| r.result), Cell::Placeholder), 4);
        assert_eq!(layout.lines.left, ["l1", "l2"]);
        assert_eq!(layout.lines.right, ["r1", "r2", "r3", "r4"]);
        assert!(layout.lines.result.is_empty());
    }

    #[test]
    fn picking_left_shows_its_lines_and_fillers_in_the_result() {
        let layout = layout(&[conflict(L2, R4, Some(Resolution::Left))], WIDE, &one);
        assert_eq!(layout.rows.len(), 4);
        let result: Vec<Cell> = layout.rows.iter().map(|r| r.result).collect();
        assert_eq!(result[0], Cell::Line { line: 0, part: 0 });
        assert_eq!(result[1], Cell::Line { line: 1, part: 0 });
        assert_eq!(&result[2..], [Cell::Filler, Cell::Filler]);
        assert_eq!(layout.lines.result, ["l1", "l2"]);
    }

    #[test]
    fn picking_both_makes_six_rows_and_pads_both_sides() {
        let layout = layout(&[conflict(L2, R4, Some(Resolution::Both))], WIDE, &one);
        assert_eq!(layout.rows.len(), 6);
        assert_eq!(count(layout.rows.iter().map(|r| r.left), Cell::Filler), 4);
        assert_eq!(count(layout.rows.iter().map(|r| r.right), Cell::Filler), 2);
        assert_eq!(layout.lines.result, ["l1", "l2", "r1", "r2", "r3", "r4"]);
    }

    #[test]
    fn an_empty_side_is_all_filler() {
        let layout = layout(&[conflict("", "x\ny\n", None)], WIDE, &one);
        assert_eq!(layout.rows.len(), 2);
        assert!(layout.rows.iter().all(|r| r.left == Cell::Filler));
    }

    #[test]
    fn a_custom_text_taller_than_both_sides_grows_the_region() {
        let custom = Resolution::Custom("a\nb\nc\nd\ne\n".into());
        let layout = layout(&[conflict("l\n", "r\n", Some(custom))], WIDE, &one);
        assert_eq!(layout.rows.len(), 5);
        assert_eq!(count(layout.rows.iter().map(|r| r.left), Cell::Filler), 4);
        assert_eq!(count(layout.rows.iter().map(|r| r.right), Cell::Filler), 4);
    }

    #[test]
    fn a_wrapped_line_counts_its_rows_in_the_region_height() {
        let three = |line: &str, _: usize| if line == "long" { 3 } else { 1 };
        let layout = layout(&[conflict("long\n", "short\n", None)], WIDE, &three);
        assert_eq!(layout.rows.len(), 3);
        let left: Vec<Cell> = layout.rows.iter().map(|r| r.left).collect();
        assert_eq!(left[2], Cell::Line { line: 0, part: 2 });
        let right: Vec<Cell> = layout.rows.iter().map(|r| r.right).collect();
        assert_eq!(right[1], Cell::Filler);
    }

    #[test]
    fn without_wrapping_heights_are_line_counts() {
        let layout = layout(
            &[text("a\nb\n"), conflict(L2, R4, None), text("z\n")],
            WIDE,
            &one,
        );
        assert_eq!(layout.rows.len(), 2 + 4 + 1);
    }

    #[test]
    fn shared_lines_after_a_conflict_index_each_pane_by_its_own_text() {
        for resolution in [None, Some(Resolution::Right), Some(Resolution::Both)] {
            let layout = layout(
                &[
                    text("top\n"),
                    conflict("l1\nl2\n", "r1\n", resolution),
                    text("end\n"),
                ],
                WIDE,
                &one,
            );
            let last = layout.rows.last().unwrap();
            for (cell, lines) in [
                (last.left, &layout.lines.left),
                (last.right, &layout.lines.right),
                (last.result, &layout.lines.result),
            ] {
                let Cell::Line { line, .. } = cell else {
                    panic!("a shared line");
                };
                assert_eq!(lines[line], "end");
            }
        }
    }

    #[test]
    fn a_file_with_no_conflict_shows_the_result_text_in_all_three_panes() {
        let layout = layout(&[text("a\nb\n")], WIDE, &one);
        assert_eq!(layout.conflict_count(), 0);
        assert_eq!(layout.lines.left, layout.lines.result);
        assert_eq!(layout.lines.right, layout.lines.result);
        for (i, row) in layout.rows.iter().enumerate() {
            let cell = Cell::Line { line: i, part: 0 };
            assert_eq!((row.left, row.right, row.result), (cell, cell, cell));
        }
    }

    #[test]
    fn rows_map_back_to_their_conflict_and_shared_rows_map_to_none() {
        let layout = layout(
            &[
                text("a\n"),
                conflict(L2, R4, None),
                text("b\n"),
                conflict("x\n", "y\n", None),
            ],
            WIDE,
            &one,
        );
        assert_eq!(layout.conflict_at_row(0), None);
        assert_eq!(layout.conflict_at_row(1), Some(0));
        assert_eq!(layout.conflict_at_row(4), Some(0));
        assert_eq!(layout.conflict_at_row(5), None);
        assert_eq!(layout.conflict_at_row(6), Some(1));
        assert_eq!(layout.conflict_at_row(99), None);
        assert_eq!(layout.first_row_of(0), Some(1));
        assert_eq!(layout.first_row_of(1), Some(6));
        assert_eq!(layout.first_row_of(2), None);
        assert_eq!(layout.rows_of(0), Some(1..5));
    }

    #[test]
    fn a_shared_line_keeps_its_next_line_on_the_same_row_in_every_pane() {
        // The first line wraps to 2 rows at the side width and 1 at the Result's.
        let by_width = |line: &str, width: usize| if line == "first" && width < 50 { 2 } else { 1 };
        let layout = layout(&[text("first\nsecond\n")], WIDE, &by_width);
        assert_eq!(layout.rows.len(), 3);
        let last = layout.rows[2];
        let second = Cell::Line { line: 1, part: 0 };
        assert_eq!(
            (last.left, last.right, last.result),
            (second, second, second)
        );
        assert_eq!(layout.rows[1].result, Cell::Filler);
        assert_eq!(layout.rows[1].left, Cell::Line { line: 0, part: 1 });
    }
}
