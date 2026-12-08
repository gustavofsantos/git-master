//! The window side of Quick Open: the layer that Ctrl/⌘+P opens, drawn with
//! GPUI Kit's `Command`. The kit owns the input, the list, the highlight and
//! the arrows; the state and the status line come from `quick_open.rs`. The
//! engine finds the files (at most `FILE_HIT_LIMIT`); each keystroke sends a
//! search, and an answer to an older one is dropped by its `OperationId`, so
//! typing never waits for a result.

use gm_schema::{CommandKind, FileHit};
use gpui::component::IndexPath;
use gpui::component::command::{Command, CommandItem, CommandState};
use gpui::{App, Context, Div, Entity, FontWeight, Window, div, prelude::*, px};

use crate::name_fit::name_text;
use crate::quick_open::{split_name, split_ranges};
use crate::theme;
use crate::view::StatusView;

const ROW_HEIGHT: f32 = 28.;
const WIDTH: f32 = 640.;
/// Quick Open hangs this far below the top of the window.
const TOP: f32 = 72.;
/// About ten rows are shown; the rest scroll.
const LIST_HEIGHT: f32 = ROW_HEIGHT * 10. + 16.;

/// The window's part of Quick Open: the kit's state, which holds the query and
/// the highlight.
pub(crate) struct QuickOpenView {
    pub(crate) state: Entity<CommandState>,
}

impl QuickOpenView {
    pub(crate) fn new(window: &mut Window, cx: &mut App) -> Self {
        Self {
            state: cx.new(|cx| CommandState::new(window, cx)),
        }
    }
}

impl StatusView {
    /// Opens Quick Open empty, asks the engine to read the file list again, so a
    /// file made a moment ago is found, and counts the files for the hint.
    pub(crate) fn open_quick_open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.project_menu.open = false;
        self.branch_menu.open = false;
        self.context_menu.open = None;
        self.palette.close();
        self.model.quick_open.open();
        self.quick_open_view.state.update(cx, |state, cx| {
            state.set_query("", window, cx);
            state.focus(window, cx);
        });
        self.engine.dispatch(CommandKind::IndexFiles);
        self.search_files();
        cx.notify();
    }

    /// Closes Quick Open and gives the keys back to the list.
    pub(crate) fn close_quick_open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.model.quick_open.close();
        self.list_focus.focus(window, cx);
        cx.notify();
    }

    /// Sends a search for the text typed. A search in flight is superseded by
    /// the engine, and its late answer is dropped here.
    pub(crate) fn search_files(&mut self) {
        let query = self.model.quick_open.query().to_owned();
        let id = self.engine.dispatch(CommandKind::SearchFiles { query });
        self.model.quick_open.requested(id);
    }

    /// The kit's query changed: search again.
    fn on_quick_open_query(&mut self, text: &str, cx: &mut Context<Self>) {
        if !self.model.quick_open.open || !self.model.quick_open.set_query(text) {
            return;
        }
        self.search_files();
        cx.notify();
    }

    /// Enter or a click: opens the file at `path` on the Code page, at the
    /// line the query named.
    fn choose_quick_open(&mut self, path: IndexPath, window: &mut Window, cx: &mut Context<Self>) {
        self.model.quick_open.highlight(path.row);
        let Some(choice) = self.model.quick_open.choice() else {
            return;
        };
        self.close_quick_open(window, cx);
        self.view_file(&choice.path, choice.line, cx);
    }

    /// The layer: the panel, and under it a layer that closes it on a click
    /// outside. Drawn last, so it sits above the whole window.
    pub(crate) fn quick_open_layer(&self, window: &Window, cx: &Context<Self>) -> Div {
        let viewport = window.viewport_size();
        let left = ((f32::from(viewport.width) - WIDTH) / 2.).max(0.);
        let view = cx.entity().downgrade();
        let panel = div()
            .absolute()
            .top(px(TOP))
            .left(px(left))
            .w(px(WIDTH))
            .rounded_md()
            .shadow_lg()
            .occlude()
            // The kit lets Escape go on once it has acted; it ends here.
            .on_action(|_: &gpui::base::actions::Cancel, _, cx| cx.stop_propagation())
            .child(self.quick_open_command(&view));
        crate::components::modal(panel, move |window, cx| {
            let _ = view.update(cx, |this, cx| this.close_quick_open(window, cx));
        })
    }

    /// The kit's palette over the files found, with the status line and the
    /// key hints below.
    fn quick_open_command(&self, view: &gpui::WeakEntity<StatusView>) -> Command {
        let muted = theme::muted();
        let quick = &self.model.quick_open;
        let status = quick.status();
        let (query, select, confirm, cancel) =
            (view.clone(), view.clone(), view.clone(), view.clone());
        Command::new(&self.quick_open_view.state)
            .filterable(false)
            .placeholder("Find a file by name  (name:line opens at a line)")
            .max_h(px(LIST_HEIGHT))
            .items(quick.hits().iter().map(file_item))
            .on_query(move |text, _, cx| {
                let _ = query.update(cx, |this, cx| this.on_quick_open_query(text, cx));
            })
            .on_select(move |path, _, cx| {
                let _ = select.update(cx, |this, _| this.model.quick_open.highlight(path.row));
            })
            .on_confirm(move |path, window, cx| {
                let _ = confirm.update(cx, |this, cx| this.choose_quick_open(path, window, cx));
            })
            // Called while the kit's state is busy; closing moves the focus.
            .on_cancel(move |window, cx| {
                let cancel = cancel.clone();
                window.defer(cx, move |window, cx| {
                    let _ = cancel.update(cx, |this, cx| this.close_quick_open(window, cx));
                });
            })
            .empty(|_, _, _| div())
            .footer(move |_, _, _| {
                div()
                    .px_3()
                    .py_1()
                    .flex()
                    .flex_row()
                    .justify_between()
                    .gap_3()
                    .text_xs()
                    .text_color(muted)
                    .border_t_1()
                    .border_color(theme::hairline())
                    .child(div().child(status.clone()))
                    .child(div().child("↑↓ Navigate   Enter Open   Esc Close"))
            })
    }
}

/// A row: the file name, then its folder fainter, the matched letters in the
/// accent colour.
fn file_item(hit: &FileHit) -> CommandItem {
    let path = hit.path.clone();
    let ranges = hit.ranges.clone();
    CommandItem::new().label(path.clone()).child(move |_, _| {
        let (folder, name) = split_name(&path);
        let (folder_marks, name_marks) = split_ranges(&path, &ranges);
        let folder = folder.trim_end_matches('/');
        div()
            .w_full()
            .h(px(ROW_HEIGHT))
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .child(
                div()
                    .flex_none()
                    .whitespace_nowrap()
                    .font_weight(FontWeight::MEDIUM)
                    .child(name_text(name, &name_marks)),
            )
            .children((!folder.is_empty()).then(|| {
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_xs()
                    .text_color(theme::muted())
                    .child(name_text(folder, &folder_marks))
            }))
    })
}
