//! The branch button in the top bar and the floating list it opens: a filter,
//! then the local and remote branches. Enter or a click dispatches `Checkout`;
//! the view changes only when the engine reports the new status. A refused
//! checkout keeps the branch, and git's first line goes on the status line.

use std::cell::Cell;
use std::rc::Rc;

use gm_schema::{BranchEntry, CommandKind};
use gpui::component::IndexPath;
use gpui::component::command::{Command, CommandGroup, CommandItem, CommandState};
use gpui::{
    App, Context, Div, Entity, FontWeight, MouseButton, MouseDownEvent, Pixels, Stateful,
    WeakEntity, Window, canvas, div, prelude::*, px,
};

use crate::action_registry::{Action, Args};
use crate::branches::Line;
use crate::components::Disableable as _;
use crate::icon::{self, Icon};
use crate::name_fit::{self, name_label};
use crate::theme;
use crate::view::StatusView;

const ROW_HEIGHT: f32 = 24.;
const MENU_WIDTH: f32 = 360.;
/// The widest the top bar's branch button gets; a longer name is cut in the middle.
const BUTTON_MAX_WIDTH: f32 = 240.;
/// The widest an upstream name in a menu row gets before it is cut at the end.
const UPSTREAM_MAX_WIDTH: f32 = 150.;
/// Twelve rows are shown; a longer list scrolls.
const MAX_LIST_HEIGHT: f32 = ROW_HEIGHT * 12.;

pub(crate) struct BranchMenu {
    pub(crate) open: bool,
    /// The kit's state: the filter typed and the highlight.
    state: Entity<CommandState>,
    /// The button's left and bottom edges in window coordinates, as it was last
    /// painted. The list hangs below it.
    anchor: Rc<Cell<(Pixels, Pixels)>>,
}

impl BranchMenu {
    pub(crate) fn new(window: &mut Window, cx: &mut App) -> Self {
        Self {
            open: false,
            state: cx.new(|cx| CommandState::new(window, cx)),
            anchor: Rc::new(Cell::new((px(0.), px(0.)))),
        }
    }
}

impl StatusView {
    /// The button at the top bar's left after the project button: the branch
    /// icon and name, or "(detached)" when HEAD has no branch.
    pub(crate) fn branch_button(&self, cx: &Context<Self>) -> Stateful<Div> {
        let name = self.model.status().map_or_else(String::new, |status| {
            status
                .branch
                .head
                .clone()
                .unwrap_or_else(|| "(detached)".to_owned())
        });
        let full = name.clone();
        let anchor = Rc::clone(&self.branch_menu.anchor);
        // The canvas only measures the button; it paints nothing.
        let measure = canvas(
            move |bounds, _, _| {
                anchor.set((bounds.origin.x, bounds.origin.y + bounds.size.height));
            },
            |_, (), _, _| {},
        )
        .absolute()
        .size_full();
        div()
            .id("branch-button")
            .relative()
            .h(px(26.))
            .min_w(px(0.))
            .max_w(px(BUTTON_MAX_WIDTH))
            .px_2()
            .flex()
            .flex_row()
            .items_center()
            .gap_1()
            .rounded_sm()
            .cursor_pointer()
            .hover(|style| style.bg(theme::selected_row()))
            .when(name_fit::needs_hover(&full), |this| {
                this.tooltip(crate::components::hint(full))
            })
            .child(measure)
            .child(icon::view(Icon::GitBranch, icon::SIZE, theme::text()).flex_none())
            .child(name_label(&name, &[]).font_weight(FontWeight::SEMIBOLD))
            .child(icon::view(Icon::CaretDown, icon::SMALL, theme::muted()).flex_none())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _: &MouseDownEvent, window, cx| {
                    this.toggle_branch_menu(window, cx);
                }),
            )
    }

    pub(crate) fn toggle_branch_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.branch_menu.open {
            self.close_branch_menu(window, cx);
            return;
        }
        self.project_menu.open = false;
        self.branch_menu.open = true;
        self.model.branches.set_filter("");
        self.branch_menu.state.update(cx, |state, cx| {
            state.set_query("", window, cx);
            state.focus(window, cx);
        });
        // Always a fresh listing: the picker never shows an old one.
        let id = self.engine.dispatch(CommandKind::ListBranches);
        self.model.branches.request(id);
        cx.notify();
    }

    /// Closes the list and gives the keys back to the change list.
    pub(crate) fn close_branch_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.branch_menu.open = false;
        self.list_focus.focus(window, cx);
        cx.notify();
    }

    /// Closes the list, then checks out `name` through the registry.
    fn choose_branch(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.close_branch_menu(window, cx);
        self.run_action(
            Action::CheckoutBranch,
            &Args::Branch(name.to_owned()),
            window,
            cx,
        );
    }

    /// The branch the kit's row at `path` stands for: its group is a section,
    /// its row a line after the section's header.
    fn branch_at(&self, path: IndexPath) -> Option<String> {
        let lines = self.model.branches.lines();
        let mut section = None::<usize>;
        let mut row = 0;
        for line in &lines {
            if matches!(line, Line::Header(_)) {
                section = Some(section.map_or(0, |s| s + 1));
                row = 0;
                continue;
            }
            if section == Some(path.section) && row == path.row {
                return match line {
                    Line::Branch { branch, .. } => Some(branch.name.clone()),
                    _ => None,
                };
            }
            row += 1;
        }
        None
    }

    /// The kit's filter changed: the list starts over.
    fn on_branch_query(&mut self, text: &str, cx: &mut Context<Self>) {
        if !self.branch_menu.open || text == self.model.branches.filter() {
            return;
        }
        self.model.branches.set_filter(text);
        cx.notify();
    }

    /// The list and the layer under it that closes it on a click outside.
    /// Drawn last, so it sits above the whole window.
    pub(crate) fn branch_menu_layer(&self, cx: &Context<Self>) -> Div {
        let (left, bottom) = self.branch_menu.anchor.get();
        let view = cx.entity().downgrade();
        let panel = div()
            .absolute()
            .left(left)
            .top(bottom + px(4.))
            .w(px(MENU_WIDTH))
            .rounded(px(4.))
            .overflow_hidden()
            .shadow_lg()
            .occlude()
            // The kit lets Escape go on once it has acted; it ends here.
            .on_action(|_: &gpui::base::actions::Cancel, _, cx| cx.stop_propagation())
            .child(self.branch_command(&view))
            .child(
                div()
                    .h(px(22.))
                    .px_3()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_3()
                    .text_xs()
                    .border_t_1()
                    .border_color(theme::window_border())
                    .bg(theme::panel())
                    .text_color(theme::muted())
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_1()
                            .child(icon::view(Icon::ArrowUp, px(11.), theme::muted()))
                            .child(icon::view(Icon::ArrowDown, px(11.), theme::muted()))
                            .child("Navigate"),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_1()
                            .child(crate::components::keys("↵"))
                            .child("Switch"),
                    )
                    .child("Esc Close"),
            );
        crate::components::modal(panel, move |window, cx| {
            let _ = view.update(cx, |this, cx| this.close_branch_menu(window, cx));
        })
    }

    /// The kit's list over the branches, one group per section. Escape clears
    /// a typed filter first; with nothing typed it closes the list.
    fn branch_command(&self, view: &WeakEntity<StatusView>) -> Command {
        let muted = theme::muted();
        let mut groups: Vec<CommandGroup> = Vec::new();
        for line in self.model.branches.lines() {
            match line {
                Line::Header(section) => groups.push(CommandGroup::new().label(section.title())),
                Line::Empty(_) => push(&mut groups, none_item()),
                Line::Branch { branch, .. } => push(&mut groups, branch_item(branch)),
            }
        }
        let note = if self.model.branches.is_failed() {
            "Could not list the branches."
        } else {
            "Loading…"
        };
        let (query, confirm, cancel) = (view.clone(), view.clone(), view.clone());
        let mut command = Command::new(&self.branch_menu.state)
            .filterable(false)
            .placeholder("Filter branches")
            .max_h(px(MAX_LIST_HEIGHT))
            .on_query(move |text, _, cx| {
                let _ = query.update(cx, |this, cx| this.on_branch_query(text, cx));
            })
            .on_confirm(move |path, window, cx| {
                let _ = confirm.update(cx, |this, cx| {
                    if let Some(name) = this.branch_at(path) {
                        this.choose_branch(&name, window, cx);
                    }
                });
            })
            // Called while the kit's state is busy; closing moves the focus.
            .on_cancel(move |window, cx| {
                let cancel = cancel.clone();
                window.defer(cx, move |window, cx| {
                    let _ = cancel.update(cx, |this, cx| this.close_branch_menu(window, cx));
                });
            })
            .empty(move |_, _, _| div().px_3().py_2().text_color(muted).child(note));
        for group in groups {
            command = command.group(group);
        }
        command
    }
}

/// Adds `item` to the last section.
fn push(groups: &mut Vec<CommandGroup>, item: CommandItem) {
    let group = groups.pop().unwrap_or_else(CommandGroup::new);
    groups.push(group.item(item));
}

/// The inert row of a section with no branch.
fn none_item() -> CommandItem {
    CommandItem::new().disabled(true).child(|_, _| {
        div()
            .h(px(ROW_HEIGHT))
            .flex()
            .items_center()
            .pl(px(22.))
            .text_color(theme::muted())
            .child("None")
    })
}

/// The name as git lists it, the check on the current branch, and the upstream
/// in muted text when there is one. The highlighted row has the selection tint.
fn branch_item(branch: &BranchEntry) -> CommandItem {
    let name = branch.name.clone();
    let upstream = branch.upstream.clone();
    let current = branch.is_current;
    CommandItem::new().label(name.clone()).child(move |_, _| {
        let muted = theme::muted();
        div()
            .id(gpui::ElementId::Name(format!("branch-{name}").into()))
            .w_full()
            .h(px(ROW_HEIGHT))
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .when(name_fit::needs_hover(&name), |row| {
                row.tooltip(crate::components::hint(name.clone()))
            })
            .child(
                div()
                    .w(px(14.))
                    .flex_none()
                    .children(current.then(|| icon::view(Icon::CheckCircle, icon::SMALL, muted))),
            )
            .child(name_label(&name, &[]))
            .children(upstream.clone().map(|upstream| {
                div()
                    .flex_none()
                    .max_w(px(UPSTREAM_MAX_WIDTH))
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_xs()
                    .text_color(muted)
                    .child(upstream)
            }))
    })
}
