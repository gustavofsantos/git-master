//! The History screen's graph as terminal cells (D278): the lane layout of `gm-view`, turned
//! into box-drawing glyphs, two cells to a lane.
//!
//! A commit row holds its node and the lanes that go through it. Where lanes split below a
//! commit, or join above the next one, a connector row of lane glyphs sits between the two
//! rows (KTD6). It is built from the two layout rows alone: each cell records which of its
//! four sides a line leaves by, and the glyph follows from that, junctions included.

use gm_view::history_graph::{GraphRow, MAX_COLUMNS, Tint};

/// Terminal cells of one lane: the lane's glyph and the room before the next.
pub const LANE_CELLS: usize = 2;

const UP: u8 = 1;
const DOWN: u8 = 2;
const LEFT: u8 = 4;
const RIGHT: u8 = 8;

/// One cell of the graph: a glyph, and the lane color it takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    pub glyph: char,
    pub tint: Tint,
}

impl Cell {
    const BLANK: Cell = Cell {
        glyph: ' ',
        tint: Tint::Trunk,
    };
}

/// The glyph of a cell whose lines leave by the sides in `sides`.
fn glyph(sides: u8) -> char {
    match sides {
        s if s == UP | DOWN => '│',
        s if s == LEFT | RIGHT => '─',
        s if s == UP | RIGHT => '╰',
        s if s == UP | LEFT => '╯',
        s if s == DOWN | RIGHT => '╭',
        s if s == DOWN | LEFT => '╮',
        s if s == UP | DOWN | RIGHT => '├',
        s if s == UP | DOWN | LEFT => '┤',
        s if s == LEFT | RIGHT | DOWN => '┬',
        s if s == LEFT | RIGHT | UP => '┴',
        s if s == UP | DOWN | LEFT | RIGHT => '┼',
        s if s & (UP | DOWN) != 0 => '│',
        _ => '─',
    }
}

/// A row of cells being drawn: the sides each cell's lines leave by, and its color.
struct Canvas {
    sides: Vec<u8>,
    tints: Vec<Tint>,
}

impl Canvas {
    fn new(columns: usize) -> Self {
        let cells = columns * LANE_CELLS;
        Self {
            sides: vec![0; cells],
            tints: vec![Tint::Trunk; cells],
        }
    }

    /// Adds `sides` to the cell at `at`. The first line to reach a cell gives it its color.
    fn add(&mut self, at: usize, sides: u8, tint: Tint) {
        if at >= self.sides.len() {
            return;
        }
        if self.sides[at] == 0 {
            self.tints[at] = tint;
        }
        self.sides[at] |= sides;
    }

    /// A lane that goes straight through, in `column`.
    fn vertical(&mut self, column: usize, tint: Tint) {
        self.add(column * LANE_CELLS, UP | DOWN, tint);
    }

    /// A line from `from` (leaving by `at_from`) to `to` (leaving by `at_to`), across the
    /// cells between them.
    fn bend(&mut self, from: usize, to: usize, at_from: u8, at_to: u8, tint: Tint) {
        let (low, high) = (from.min(to), from.max(to));
        let toward = if to > from { RIGHT } else { LEFT };
        let back = if to > from { LEFT } else { RIGHT };
        self.add(from * LANE_CELLS, at_from | toward, tint);
        self.add(to * LANE_CELLS, at_to | back, tint);
        for at in low * LANE_CELLS + 1..high * LANE_CELLS {
            self.add(at, LEFT | RIGHT, tint);
        }
    }

    fn cells(&self) -> Vec<Cell> {
        self.sides
            .iter()
            .zip(&self.tints)
            .map(|(&sides, &tint)| {
                if sides == 0 {
                    Cell::BLANK
                } else {
                    Cell {
                        glyph: glyph(sides),
                        tint,
                    }
                }
            })
            .collect()
    }
}

/// The cells of the commit's own row: its node, and the lanes that go through it. `columns`
/// is the width of the whole list; a lane or a node past `MAX_COLUMNS` is not drawn.
#[must_use]
pub fn commit_cells(row: &GraphRow, head: bool, columns: usize) -> Vec<Cell> {
    let mut canvas = Canvas::new(columns);
    for link in row.through.iter().filter(|l| l.column < MAX_COLUMNS) {
        canvas.vertical(link.column, link.tint);
    }
    // A lane that shifts left below the node still runs past it, at its own column.
    for shift in row.shifts.iter().filter(|s| s.from < MAX_COLUMNS) {
        canvas.vertical(shift.from, shift.tint);
    }
    let mut cells = canvas.cells();
    if row.column < MAX_COLUMNS
        && let Some(cell) = cells.get_mut(row.column * LANE_CELLS)
    {
        *cell = Cell {
            glyph: if head { '◉' } else { '●' },
            tint: row.tint,
        };
    }
    cells
}

/// The connector row below the commit `row`, where its parents' lanes split away from the
/// node and where a lane shifts into one on its left; `None` when everything goes straight
/// down.
#[must_use]
pub fn fork_cells(row: &GraphRow, columns: usize) -> Option<Vec<Cell>> {
    let bends = row.outgoing.iter().any(|link| link.column != row.column);
    if !bends && row.shifts.is_empty() {
        return None;
    }
    let mut canvas = Canvas::new(columns);
    for link in row.through.iter().filter(|l| l.column < MAX_COLUMNS) {
        canvas.vertical(link.column, link.tint);
    }
    for link in row.outgoing.iter().filter(|l| l.column < MAX_COLUMNS) {
        if link.column == row.column {
            canvas.vertical(link.column, link.tint);
        } else if row.column < MAX_COLUMNS {
            canvas.bend(row.column, link.column, UP, DOWN, link.tint);
        }
    }
    for shift in row
        .shifts
        .iter()
        .filter(|s| s.from < MAX_COLUMNS && s.to < MAX_COLUMNS)
    {
        canvas.bend(shift.from, shift.to, UP, DOWN, shift.tint);
    }
    Some(canvas.cells())
}

/// The connector row above the commit `row`, where the other lanes that wait for it end at
/// its node; `None` when none does.
#[must_use]
pub fn join_cells(row: &GraphRow, columns: usize) -> Option<Vec<Cell>> {
    if row.converging.is_empty() {
        return None;
    }
    let mut canvas = Canvas::new(columns);
    for link in row.through.iter().filter(|l| l.column < MAX_COLUMNS) {
        canvas.vertical(link.column, link.tint);
    }
    for shift in row.shifts.iter().filter(|s| s.from < MAX_COLUMNS) {
        canvas.vertical(shift.from, shift.tint);
    }
    if row.incoming && row.column < MAX_COLUMNS {
        canvas.vertical(row.column, row.tint);
    }
    for link in row.converging.iter().filter(|l| l.column < MAX_COLUMNS) {
        if row.column < MAX_COLUMNS {
            canvas.bend(link.column, row.column, UP, DOWN, link.tint);
        }
    }
    Some(canvas.cells())
}

/// The text a glyph row spells.
#[cfg(test)]
pub(crate) fn text(cells: &[Cell]) -> String {
    cells.iter().map(|cell| cell.glyph).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use gm_schema::CommitSummary;
    use gm_view::history_graph::GraphLayout;

    fn commit(oid: &str, parents: &[&str]) -> CommitSummary {
        CommitSummary {
            oid: oid.into(),
            parents: parents.iter().map(|&p| p.into()).collect(),
            short: oid.into(),
            subject: oid.into(),
            refs: Vec::new(),
            author_time: 0,
        }
    }

    /// The commit row, then its fork, then the next commit's join, as drawn text.
    fn drawn(layout: &GraphLayout, index: usize) -> Vec<String> {
        let columns = layout.width_columns();
        let row = layout.row(index).unwrap();
        let mut out = vec![text(&commit_cells(row, false, columns))];
        out.extend(fork_cells(row, columns).map(|c| text(&c)));
        if let Some(next) = layout.row(index + 1) {
            out.extend(join_cells(next, columns).map(|c| text(&c)));
        }
        out.iter().map(|line| line.trim_end().to_owned()).collect()
    }

    fn merge_history() -> GraphLayout {
        GraphLayout::from_commits(&[
            commit("m", &["a", "b"]),
            commit("b", &["c"]),
            commit("a", &["c"]),
            commit("c", &[]),
        ])
    }

    #[test]
    fn a_merge_forks_into_a_second_lane_and_the_lanes_join_again() {
        let layout = merge_history();
        assert_eq!(drawn(&layout, 0), ["●", "├─╮"]);
        // The lane of `b` shifts into the lane of `a` below `a`: they wait for the same parent.
        assert_eq!(drawn(&layout, 1), ["│ ●"]);
        assert_eq!(drawn(&layout, 2), ["● │", "├─╯"]);
        assert_eq!(drawn(&layout, 3), ["●"]);
    }

    #[test]
    fn a_run_of_commits_on_one_lane_draws_no_connector_rows() {
        let layout = GraphLayout::from_commits(&[
            commit("c", &["b"]),
            commit("b", &["a"]),
            commit("a", &[]),
        ]);
        for index in 0..3 {
            assert_eq!(drawn(&layout, index), ["●"], "row {index}");
        }
    }

    #[test]
    fn the_head_commit_has_a_node_of_its_own() {
        let layout = GraphLayout::from_commits(&[commit("a", &[])]);
        let row = layout.row(0).unwrap();
        assert_eq!(commit_cells(row, true, 1)[0].glyph, '◉');
        assert_eq!(commit_cells(row, false, 1)[0].glyph, '●');
    }

    #[test]
    fn a_lane_that_crosses_a_fork_makes_a_junction() {
        let link = |column| gm_view::history_graph::Link {
            column,
            tint: Tint::Slot(1),
        };
        let row = GraphRow {
            column: 0,
            tint: Tint::Slot(1),
            incoming: true,
            through: vec![link(1)],
            converging: Vec::new(),
            outgoing: vec![link(0), link(2)],
            shifts: Vec::new(),
            columns: 3,
        };
        let fork = fork_cells(&row, 3).unwrap();
        assert_eq!(text(&fork).trim_end(), "├─┼─╮");
    }

    #[test]
    fn lanes_past_the_eighth_column_are_not_drawn() {
        let parents: Vec<String> = (0..12).map(|i| format!("p{i}")).collect();
        let refs: Vec<&str> = parents.iter().map(String::as_str).collect();
        let layout = GraphLayout::from_commits(&[commit("o", &refs)]);
        let columns = layout.width_columns();
        assert_eq!(columns, MAX_COLUMNS);
        let fork = fork_cells(layout.row(0).unwrap(), columns).unwrap();
        assert_eq!(fork.len(), MAX_COLUMNS * LANE_CELLS);
    }

    #[test]
    fn a_connector_row_takes_the_colors_of_its_lanes() {
        let layout = GraphLayout::from_commits(&[
            commit("m", &["a", "b"]),
            commit("b", &[]),
            commit("a", &[]),
        ]);
        let row = layout.row(0).unwrap();
        let fork = fork_cells(row, layout.width_columns()).unwrap();
        let lane = row.outgoing[1];
        assert_eq!(fork[lane.column * LANE_CELLS].tint, lane.tint);
        assert_eq!(fork[lane.column * LANE_CELLS].glyph, '╮');
    }
}
