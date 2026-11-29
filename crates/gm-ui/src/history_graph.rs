//! The pixel geometry of the history graph (H5, D36, D65): where the lines
//! and the node of a [`GraphRow`] go in a row of the window's list. The lane
//! layout itself is shared with the terminal companion and lives in
//! `gm_view::history_graph`.

pub use gm_view::history_graph::{GraphLayout, GraphRow, MAX_COLUMNS, Tint, overflow_label};

/// The width of one column of the graph, in pixels.
pub const COLUMN_WIDTH: f32 = 14.0;
/// The room for the `+N` label, when some row is wider than `MAX_COLUMNS`.
pub const OVERFLOW_WIDTH: f32 = 26.0;

/// One line of a row, in pixels from the row's top left corner. A line whose
/// ends are in the same column is straight; any other is an S-curve with
/// vertical ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    pub from: (f32, f32),
    pub to: (f32, f32),
    pub tint: Tint,
}

/// What the graph column of one row paints.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawing {
    pub lines: Vec<Line>,
    /// The centre of the node, or `None` when its column is cut off.
    pub node: Option<(f32, f32)>,
}

/// A column count as a float. The graph never has anywhere near 65 thousand.
fn as_f32(count: usize) -> f32 {
    f32::from(u16::try_from(count).unwrap_or(u16::MAX))
}

/// The horizontal centre of `column`.
#[must_use]
pub fn column_x(column: usize) -> f32 {
    as_f32(column) * COLUMN_WIDTH + COLUMN_WIDTH / 2.0
}

/// The width of the graph column for a layout: its columns, and room for the
/// `+N` label when a row is cut off.
#[must_use]
pub fn graph_width(layout: &GraphLayout) -> f32 {
    let overflow = if layout.overflows() {
        OVERFLOW_WIDTH
    } else {
        0.0
    };
    as_f32(layout.width_columns()) * COLUMN_WIDTH + overflow
}

/// The lines and the node of `row`, for a row `height` pixels tall. A line
/// with an end in a column past `MAX_COLUMNS` is left out.
#[must_use]
pub fn drawing(row: &GraphRow, height: f32) -> Drawing {
    let middle = height / 2.0;
    let mut lines = Vec::new();
    let mut add = |from: (usize, f32), to: (usize, f32), tint: Tint| {
        if from.0 < MAX_COLUMNS && to.0 < MAX_COLUMNS {
            lines.push(Line {
                from: (column_x(from.0), from.1),
                to: (column_x(to.0), to.1),
                tint,
            });
        }
    };
    for link in &row.through {
        add((link.column, 0.0), (link.column, height), link.tint);
    }
    if row.incoming {
        add((row.column, 0.0), (row.column, middle), row.tint);
    }
    for link in &row.converging {
        add((link.column, 0.0), (row.column, middle), link.tint);
    }
    for link in &row.outgoing {
        add((row.column, middle), (link.column, height), link.tint);
    }
    for shift in &row.shifts {
        add((shift.from, 0.0), (shift.to, height), shift.tint);
    }
    Drawing {
        lines,
        node: (row.column < MAX_COLUMNS).then(|| (column_x(row.column), middle)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gm_schema::CommitSummary;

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

    #[test]
    fn a_through_lane_is_a_vertical_line_the_height_of_the_row() {
        let layout = GraphLayout::from_commits(&[
            commit("m", &["a", "b"]),
            commit("b", &["c"]),
            commit("a", &["c"]),
            commit("c", &[]),
        ]);

        let drawn = drawing(layout.row(1).unwrap(), 48.0);

        assert!(
            drawn
                .lines
                .iter()
                .any(|line| line.from == (column_x(0), 0.0) && line.to == (column_x(0), 48.0))
        );
        assert_eq!(drawn.node, Some((column_x(1), 24.0)));
    }

    #[test]
    fn a_fork_leaves_the_node_and_reaches_the_bottom_edge_in_its_own_column() {
        let layout = GraphLayout::from_commits(&[commit("m", &["a", "b"])]);

        let drawn = drawing(layout.row(0).unwrap(), 48.0);

        assert_eq!(drawn.lines.len(), 2);
        assert_eq!(drawn.lines[0].from, (column_x(0), 24.0));
        assert_eq!(drawn.lines[0].to, (column_x(0), 48.0));
        assert_eq!(drawn.lines[1].to, (column_x(1), 48.0));
    }

    #[test]
    fn a_line_with_an_end_past_the_visible_columns_is_left_out() {
        let parents: Vec<String> = (0..12).map(|i| format!("p{i}")).collect();
        let refs: Vec<&str> = parents.iter().map(String::as_str).collect();
        let layout = GraphLayout::from_commits(&[commit("o", &refs)]);

        let drawn = drawing(layout.row(0).unwrap(), 48.0);

        assert_eq!(drawn.lines.len(), MAX_COLUMNS);
        assert!(layout.overflows());
        assert_eq!(
            graph_width(&layout),
            as_f32(MAX_COLUMNS) * COLUMN_WIDTH + OVERFLOW_WIDTH
        );
    }

    #[test]
    fn a_node_past_the_visible_columns_is_not_drawn() {
        let parents: Vec<String> = (0..10).map(|i| format!("p{i}")).collect();
        let refs: Vec<&str> = parents.iter().map(String::as_str).collect();
        let mut commits = vec![commit("o", &refs)];
        commits.push(commit("p9", &[]));
        let layout = GraphLayout::from_commits(&commits);

        assert!(layout.row(1).unwrap().column >= MAX_COLUMNS);
        assert_eq!(drawing(layout.row(1).unwrap(), 48.0).node, None);
    }
}
