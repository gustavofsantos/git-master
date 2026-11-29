//! GPUI-free view models shared by the front ends (D235): the diff rows and line
//! selection and the relative time of a list. Nothing
//! here depends on GPUI or ratatui, so every rule is tested without a window or a
//! terminal.

pub mod conflict;
pub mod diff_rows;
pub mod history_graph;
pub mod merge_rows;
pub mod time;
