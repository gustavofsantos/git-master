//! The command palette's window side: the layer that Ctrl+K opens, drawn with
//! GPUI Kit's `Command`. The kit owns the input, the list, the highlight and
//! the arrows; the rows, the ranking and the sections come from `palette.rs`,
//! which ranks on the background executor so typing never waits for it. Ours
//! on top: the reason a row cannot run, the line that lists hidden disabled
//! rows, Tab to choose a target and Escape stepping back out of a target step.
//! A choice runs through `run_action`, like a key, a button or a menu item.

use gpui::base::actions::Cancel;
use gpui::component::IndexPath;
use gpui::component::command::{Command, CommandGroup, CommandItem, CommandState};
use gpui::{App, Context, Div, Entity, Window, div, prelude::*, px};

use crate::FocusNext;
use crate::action_registry::{Action, ArgKind, Args};
use crate::components::Disableable as _;
use crate::name_fit::name_label;
use crate::palette::{self, Candidate, Choice, Line, Palette, Stage};
use crate::theme;
use crate::view::StatusView;

const ROW_HEIGHT: f32 = 24.;
const WIDTH: f32 = 560.;
/// The palette hangs this far below the top of the window.
const TOP: f32 = 72.;
/// About twelve rows are shown; a longer list scrolls.
const LIST_HEIGHT: f32 = 320.;

/// The window's part of the palette: the kit's state, which holds the query
/// and the highlight.
pub(crate) struct PaletteView {
    pub(crate) state: Entity<CommandState>,
}

impl PaletteView {
    pub(crate) fn new(window: &mut Window, cx: &mut App) -> Self {
        Self {
            state: cx.new(|cx| CommandState::new(window, cx)),
        }
    }
}

/// The choosable position of each row the kit shows, by the kit's group and
/// row: the list's headers start the groups, every other line is a row.
fn positions(lines: &[Line]) -> Vec<Vec<usize>> {
    let mut groups: Vec<Vec<usize>> = Vec::new();
    let mut choice = 0;
    for line in lines {
        if matches!(line, Line::Header(_)) {
            groups.push(Vec::new());
        } else {
            if groups.is_empty() {
                groups.push(Vec::new());
            }
            if let Some(group) = groups.last_mut() {
                group.push(choice);
            }
            choice += 1;
        }
    }
    groups
}

impl StatusView {
    /// Ctrl+K: opens the palette, or closes it when it is open.
    pub(crate) fn toggle_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.open {
            self.close_palette(window, cx);
        } else {
            self.open_palette(window, cx);
        }
    }

    /// Opens the top level, with the other menus closed and the branches asked for.
    fn open_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.show_palette(Palette::open, window, cx);
    }

    /// Opens the palette over `items` only, titled `title`, as `open_palette` opens it.
    #[allow(dead_code)]
    pub(crate) fn open_palette_scoped(
        &mut self,
        title: String,
        items: Vec<(Action, Args)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_palette(move |palette| palette.open_scoped(title, items), window, cx);
    }

    /// Closes the other menus, starts the palette with `start` and focuses its input.
    fn show_palette(
        &mut self,
        start: impl FnOnce(&mut Palette),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.project_menu.open = false;
        self.branch_menu.open = false;
        self.context_menu.open = None;
        start(&mut self.palette);
        self.palette_view.state.update(cx, |state, cx| {
            state.set_query("", window, cx);
            state.focus(window, cx);
        });
        self.request_branch_list();
        self.refresh_palette(cx);
        cx.notify();
    }

    /// Closes the palette and gives the keys back to the change list.
    pub(crate) fn close_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.palette.close();
        self.list_focus.focus(window, cx);
        cx.notify();
    }

    /// Builds the candidates from the window's state now, then ranks them on the
    /// background executor. The list keeps the last ranking that arrived until
    /// this one lands.
    pub(crate) fn refresh_palette(&mut self, cx: &mut Context<Self>) {
        let message = self.composer.read(cx).text(cx);
        let candidates = {
            let ctx = self.action_context(&message);
            match (self.palette.stage(), self.palette.scope()) {
                (Stage::Actions, Some(items)) => palette::build_scoped(items, &ctx),
                (stage, _) => palette::build(
                    stage,
                    self.palette.query(),
                    &ctx,
                    self.model.branches.known(),
                ),
            }
        };
        let job = self.palette.begin(candidates);
        cx.spawn(async move |this, cx| {
            let ranked = cx
                .background_executor()
                .spawn(async move { job.run() })
                .await;
            let _ = this.update(cx, |view, cx| {
                if view.palette.apply(ranked) {
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// The input and the list start over: used when the step changes.
    fn reset_palette_input(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.palette_view
            .state
            .update(cx, |state, cx| state.set_query("", window, cx));
        self.refresh_palette(cx);
        cx.notify();
    }

    /// Opens the argument step of `action`, where the target is chosen.
    fn enter_palette_pick(&mut self, action: Action, window: &mut Window, cx: &mut Context<Self>) {
        self.palette.enter_pick(action);
        self.reset_palette_input(window, cx);
    }

    /// Opens the palette straight on the target step of `action`, as a move
    /// from the file menu does.
    pub(crate) fn open_palette_at_pick(
        &mut self,
        action: Action,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_palette(window, cx);
        self.enter_palette_pick(action, window, cx);
    }

    /// Makes the row the kit highlights, at `path`, the palette's highlight.
    fn follow_palette_highlight(&mut self, path: IndexPath) {
        let position = positions(&self.palette.lines())
            .get(path.section)
            .and_then(|group| group.get(path.row))
            .copied();
        if let Some(position) = position {
            self.palette.select(position);
        }
    }

    /// Takes the kit's highlight, which it can move without telling us.
    fn sync_palette_highlight(&mut self, cx: &App) {
        if let Some(path) = self.palette_view.state.read(cx).selected_index() {
            self.follow_palette_highlight(path);
        }
    }

    /// Enter or a click on the row at `path`. On the line that hides disabled
    /// rows, it lists them.
    fn choose_palette_row(&mut self, path: IndexPath, window: &mut Window, cx: &mut Context<Self>) {
        self.follow_palette_highlight(path);
        if self.palette.highlighted_more() {
            self.palette.expand_disabled();
            cx.notify();
            return;
        }
        let Some(candidate) = self.palette.highlighted().cloned() else {
            return;
        };
        self.choose_candidate(candidate, window, cx);
    }

    fn choose_candidate(
        &mut self,
        candidate: Candidate,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match (candidate.choice, candidate.state) {
            // An action that takes a target opens the step where the target is chosen.
            (Choice::Pick(action), Ok(())) => self.enter_palette_pick(action, window, cx),
            (Choice::Run { action, args }, Ok(())) => {
                self.close_palette(window, cx);
                self.run_action(action, &args, window, cx);
            }
            // A refused row closes the palette and says why, as the menus do.
            (_, Err(reason)) => {
                self.close_palette(window, cx);
                self.notify_user(reason, cx);
            }
        }
    }

    /// Tab picks the argument of the highlighted action. On any other row it does nothing.
    fn palette_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sync_palette_highlight(cx);
        let Some(candidate) = self.palette.highlighted().cloned() else {
            return;
        };
        if matches!(candidate.choice, Choice::Pick(_)) {
            self.choose_candidate(candidate, window, cx);
        }
    }

    /// Escape on an empty query (the kit clears a query first): leaves an
    /// argument step, or closes the palette from the top level.
    fn palette_escape(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.leave_pick() {
            self.reset_palette_input(window, cx);
        } else {
            self.close_palette(window, cx);
        }
    }

    /// The kit's query changed: rank again.
    fn on_palette_query(&mut self, text: &str, cx: &mut Context<Self>) {
        if !self.palette.open || text == self.palette.query() {
            return;
        }
        self.palette.set_query(text);
        self.refresh_palette(cx);
        cx.notify();
    }

    /// The palette and the layer under it that closes it on a click outside.
    /// Drawn last, so it sits above the whole window. Tab is taken here,
    /// before the input sees it.
    pub(crate) fn palette_layer(&self, window: &Window, cx: &Context<Self>) -> Div {
        let viewport = window.viewport_size();
        let left = ((f32::from(viewport.width) - WIDTH) / 2.).max(0.);
        let view = cx.entity().downgrade();
        let tab = view.clone();
        let panel = div()
            .absolute()
            .top(px(TOP))
            .left(px(left))
            .w(px(WIDTH))
            .rounded_md()
            .shadow_lg()
            .occlude()
            .capture_action(move |_: &FocusNext, window, cx| {
                let _ = tab.update(cx, |this, cx| this.palette_tab(window, cx));
                cx.stop_propagation();
            })
            // The kit lets Escape go on once it has acted; it ends here.
            .on_action(|_: &Cancel, _, cx| cx.stop_propagation())
            .child(self.palette_command(&view));
        let view = view.clone();
        crate::components::modal(panel, move |window, cx| {
            let _ = view.update(cx, |this, cx| this.close_palette(window, cx));
        })
    }

    /// The kit's palette over the palette's lines, with the step's prompt and
    /// the result count above and the key hints below.
    fn palette_command(&self, view: &gpui::WeakEntity<StatusView>) -> Command {
        let muted = theme::muted();
        let lines = self.palette.lines();
        let (prompt, hints) = self.palette_step();
        let summary = match self.palette.count() {
            1 => "1 result".to_owned(),
            n => format!("{n} results"),
        };
        let mut groups: Vec<CommandGroup> = Vec::new();
        for line in &lines {
            match *line {
                Line::Header(section) => groups.push(CommandGroup::new().label(section.title())),
                Line::Row { hit, .. } => {
                    if let Some((candidate, found)) = self.palette.row(hit) {
                        let item = row_item(candidate, found.ranges.clone());
                        push_item(&mut groups, item);
                    }
                }
                Line::MoreDisabled { count, .. } => push_item(&mut groups, more_item(count)),
            }
        }
        let (query, select, confirm, cancel) =
            (view.clone(), view.clone(), view.clone(), view.clone());
        let mut command = Command::new(&self.palette_view.state)
            .filterable(false)
            .placeholder(palette::filter_placeholder(self.palette.scope_title()))
            .max_h(px(LIST_HEIGHT))
            .on_query(move |text, _, cx| {
                let _ = query.update(cx, |this, cx| this.on_palette_query(text, cx));
            })
            .on_select(move |path, _, cx| {
                let _ = select.update(cx, |this, cx| {
                    this.follow_palette_highlight(path);
                    cx.notify();
                });
            })
            .on_confirm(move |path, window, cx| {
                let _ = confirm.update(cx, |this, cx| this.choose_palette_row(path, window, cx));
            })
            // Called while the kit's state is busy, which a step back writes to.
            .on_cancel(move |window, cx| {
                let cancel = cancel.clone();
                window.defer(cx, move |window, cx| {
                    let _ = cancel.update(cx, |this, cx| this.palette_escape(window, cx));
                });
            })
            .empty(move |_, _, _| div().px_3().py_2().text_color(muted).child("No matches."))
            .header(move |_, _, _| {
                div()
                    .px_3()
                    .pt_2()
                    .flex()
                    .flex_row()
                    .justify_between()
                    .gap_3()
                    .text_xs()
                    .text_color(muted)
                    .child(prompt.clone().unwrap_or_default())
                    .child(summary.clone())
            })
            .footer(move |_, _, _| {
                div()
                    .px_3()
                    .py_1()
                    .flex()
                    .flex_row()
                    .gap_3()
                    .text_xs()
                    .text_color(muted)
                    .border_t_1()
                    .border_color(theme::hairline())
                    .children(hints.iter().map(|hint| div().child(*hint)))
            });
        for group in groups {
            command = command.group(group);
        }
        command
    }

    /// The prompt of the current step, if it has one, and the key hints of the
    /// step.
    fn palette_step(&self) -> (Option<String>, &'static [&'static str]) {
        match self.palette.stage() {
            Stage::Actions => (
                self.palette.scope_title().map(str::to_owned),
                if self.palette.highlight_picks_argument() {
                    &[
                        "↑↓ Navigate",
                        "Enter Run",
                        "Tab Choose argument",
                        "Esc Close",
                    ]
                } else {
                    &["↑↓ Navigate", "Enter Run", "Esc Close"]
                },
            ),
            Stage::Pick(action) => {
                let what = match action.spec().args {
                    ArgKind::File => "a file",
                    ArgKind::Worktree => "a worktree",
                    ArgKind::Stash => "a stash",
                    _ => "a branch",
                };
                let title = action.spec().title;
                (
                    Some(format!("{title}: choose {what}")),
                    &["↑↓ Navigate", "Enter Run", "Esc Back"],
                )
            }
        }
    }
}

/// Adds `item` to the last group, opening one when the list has no header yet.
fn push_item(groups: &mut Vec<CommandGroup>, item: CommandItem) {
    let group = groups.pop().unwrap_or_else(CommandGroup::new);
    groups.push(group.item(item));
}

/// The line that stands for `count` hidden disabled rows. Enter on it, or a
/// click, lists them.
fn more_item(count: usize) -> CommandItem {
    CommandItem::new().child(move |_, _| {
        div()
            .h(px(ROW_HEIGHT))
            .flex()
            .items_center()
            .text_xs()
            .text_color(theme::muted())
            .child(format!("{count} unavailable — show"))
    })
}

/// A row: its label with the matched parts in the accent colour, then its
/// shortcut or, when it cannot run, its reason. A row that cannot run is
/// disabled, so the highlight passes over it.
fn row_item(candidate: &Candidate, ranges: Vec<std::ops::Range<usize>>) -> CommandItem {
    let enabled = candidate.state.is_ok();
    let colour = if enabled {
        theme::text()
    } else {
        theme::faint()
    };
    let note = match candidate.state {
        Err(reason) => Some(reason.to_owned()),
        Ok(()) => candidate.shortcut.clone(),
    };
    let label = candidate.label.clone();
    CommandItem::new()
        .label(label.clone())
        .disabled(!enabled)
        .child(move |_, _| {
            div()
                .w_full()
                .h(px(ROW_HEIGHT))
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_4()
                .text_color(colour)
                .child(name_label(&label, &ranges))
                .children(note.clone().map(|text| {
                    div()
                        .flex_none()
                        .text_xs()
                        .whitespace_nowrap()
                        .text_color(theme::muted())
                        .child(text)
                }))
        })
}
