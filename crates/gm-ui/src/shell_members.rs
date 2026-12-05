//! The Members page of a workspace: a header with the count, then one row per member with its
//! branch button, its upstream, its changed files and what the workspace records. The branch
//! button opens a filterable list under the row; a pick switches that member at once, through
//! `SwitchMemberBranch`. While Git runs the button reads "Switching to <branch>…"; a refusal stays
//! under the row, in Git's words, until it is closed or the member switches again.

use gm_schema::CommandKind;
use gpui::{
    Context, Div, Entity, FontWeight, MouseButton, MouseDownEvent, SharedString, Stateful, Window,
    div, prelude::*, px,
};

use crate::icon::{self, Icon};
use crate::member_branch::{self, Line, Mode};
use crate::members_page::{self, BranchCell, Outcome, Row, Target};
use crate::text_area::{Down, Newline, TextArea, Up};
use crate::theme;
use crate::view::{Screen, StatusView};
use crate::workspace_branch::Known;

const ROW_HEIGHT: f32 = 52.;
const BRANCH_WIDTH: f32 = 240.;
const PICKER_WIDTH: f32 = 480.;
const EMPTY_TEXT: &str = "This window does not show a workspace.";

/// The branch list open under one member's row: whose it is, what it lists, its filter and the
/// highlighted line.
pub(crate) struct MemberPicker {
    pub(crate) member: Option<String>,
    pub(crate) mode: Mode,
    pub(crate) filter: Entity<TextArea>,
    pub(crate) pick: usize,
}

impl MemberPicker {
    pub(crate) fn new(filter: Entity<TextArea>) -> Self {
        Self {
            member: None,
            mode: Mode::Branches,
            filter,
            pick: 0,
        }
    }
}

impl StatusView {
    /// Opens the Members page. The rows come with every status of the workspace.
    pub(crate) fn show_members(&mut self, cx: &mut Context<Self>) {
        self.set_screen(Screen::Members, cx);
        cx.notify();
    }

    /// The folder of `member` in the workspace the window shows.
    fn member_dir(&self, member: &str) -> Option<String> {
        let root = &self.model.status()?.root;
        Some(format!("{}/{member}", root.trim_end_matches('/')))
    }

    /// The branch button of `member`, or the palette's Switch Member Branch…: shows the page and
    /// opens the list under the member's row, or closes it when it is open there. The member's
    /// branches are always read again, so a branch made since shows.
    pub(crate) fn open_member_branch_picker(
        &mut self,
        member: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.set_screen(Screen::Members, cx);
        if self.member_picker.member.as_deref() == Some(member) {
            self.close_member_picker(window, cx);
            return;
        }
        let Some(dir) = self.member_dir(member) else {
            return;
        };
        self.member_picker.member = Some(member.to_owned());
        self.member_picker.mode = Mode::Branches;
        self.member_picker.pick = 0;
        let filter = self.member_picker.filter.clone();
        filter.update(cx, |area, cx| area.set_text("", cx));
        let id = self
            .engine
            .dispatch(CommandKind::ListRepoBranches { repo: dir.clone() });
        self.model.workspace_branches.request(&dir, id);
        filter.update(cx, |area, cx| area.focus(window, cx));
        cx.notify();
    }

    pub(crate) fn close_member_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.member_picker.member = None;
        self.list_focus.focus(window);
        cx.notify();
    }

    /// The filter changed: the highlight goes back to the first line.
    pub(crate) fn on_member_filter_changed(&mut self, cx: &mut Context<Self>) {
        let text = self.member_picker.filter.read(cx).text().to_owned();
        if text.contains('\n') {
            // One line: Enter picks, it does not break the line.
            let first = text.lines().next().unwrap_or("").to_owned();
            self.member_picker
                .filter
                .update(cx, |area, cx| area.set_text(&first, cx));
            return;
        }
        self.member_picker.pick = 0;
        cx.notify();
    }

    /// Escape clears a typed filter first; with nothing typed it goes back from the mirror list
    /// to the branches, then closes the list.
    pub(crate) fn on_member_filter_cancel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.member_picker.filter.read(cx).text().is_empty() {
            self.member_picker.filter.update(cx, TextArea::clear);
        } else if self.member_picker.mode == Mode::Mirror {
            self.member_picker.mode = Mode::Branches;
            self.member_picker.pick = 0;
            cx.notify();
        } else {
            self.close_member_picker(window, cx);
        }
    }

    /// The lines the open list offers, and why there may be none yet.
    fn member_choices(&self, cx: &Context<Self>) -> (Vec<Line>, Option<&'static str>) {
        let Some(dir) = self
            .member_picker
            .member
            .as_deref()
            .and_then(|member| self.member_dir(member))
        else {
            return (Vec::new(), None);
        };
        let known = self.model.workspace_branches.known(&dir);
        let notice = match known {
            Known::Loading => Some("Loading branches…"),
            Known::Failed => Some("Could not read this member's branches. A new name still works."),
            Known::Listed(_) => None,
        };
        let filter = self.member_picker.filter.read(cx).text().to_owned();
        let worktrees = self.model.workspace_branches.worktrees(&dir);
        let lines = member_branch::lines(&filter, known, worktrees, &dir, self.member_picker.mode);
        (lines, notice)
    }

    fn move_member_pick(&mut self, down: bool, cx: &mut Context<Self>) {
        let count = self.member_choices(cx).0.len();
        if count == 0 {
            return;
        }
        let pick = self.member_picker.pick.min(count - 1);
        self.member_picker.pick = if down {
            (pick + 1).min(count - 1)
        } else {
            pick.saturating_sub(1)
        };
        cx.notify();
    }

    fn enter_member_pick(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (list, _) = self.member_choices(cx);
        let Some(line) = list
            .get(self.member_picker.pick.min(list.len().saturating_sub(1)))
            .cloned()
        else {
            return;
        };
        self.choose_member_line(&line, window, cx);
    }

    /// Acts on `line` for the member whose list is open, at once: switches it to a branch (a new
    /// one starts at the member's HEAD), makes it mirror a remote branch, or opens the mirror
    /// list. One switch runs at a time; a pick while one runs does nothing.
    fn choose_member_line(&mut self, line: &Line, window: &mut Window, cx: &mut Context<Self>) {
        let Some(member) = self.member_picker.member.clone() else {
            return;
        };
        if !line.pickable() || self.model.member_switch.is_running() {
            return;
        }
        let (command, target) = match line {
            Line::MirrorMode => {
                self.member_picker.mode = Mode::Mirror;
                self.member_picker.pick = 0;
                self.member_picker.filter.update(cx, TextArea::clear);
                cx.notify();
                return;
            }
            Line::Held { .. } => return,
            Line::Switch { name, .. } => (
                CommandKind::SwitchMemberBranch {
                    member: member.clone(),
                    branch: name.clone(),
                    base: None,
                },
                Target::Branch(name.clone()),
            ),
            Line::Create(name) => (
                CommandKind::SwitchMemberBranch {
                    member: member.clone(),
                    branch: name.clone(),
                    base: Some("HEAD".to_owned()),
                },
                Target::Branch(name.clone()),
            ),
            Line::MirrorHeld { remote, .. } | Line::Mirror(remote) => (
                CommandKind::MirrorMember {
                    member: member.clone(),
                    remote_branch: remote.clone(),
                },
                Target::Mirror(remote.clone()),
            ),
        };
        self.close_member_picker(window, cx);
        let id = self.engine.dispatch(command);
        self.model.member_switch.start(id, &member, target);
        cx.notify();
    }

    /// A switch that worked is said on the status line; a refusal stays under its row.
    pub(crate) fn on_member_switch_settled(&mut self, outcome: Outcome, cx: &mut Context<Self>) {
        if let Outcome::Done { member, target } = outcome {
            self.notify_user(&target.done_notice(&member), cx);
        }
        cx.notify();
    }

    /// The page for the main area.
    pub(crate) fn members_page(&self, cx: &mut Context<Self>) -> Div {
        let members = self.model.member_statuses();
        let header = div()
            .h(px(44.))
            .px_4()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap_3()
            .border_b_1()
            .border_color(theme::hairline())
            .child(div().font_weight(FontWeight::MEDIUM).child("Members"))
            .child(
                div()
                    .text_xs()
                    .text_color(theme::muted())
                    .child(members_page::summary(members)),
            );
        let body = if members.is_empty() {
            div().p_4().text_color(theme::muted()).child(EMPTY_TEXT)
        } else {
            div().flex().flex_col().children(
                members_page::rows(members)
                    .into_iter()
                    .map(|row| self.member_block(&row, cx)),
            )
        };
        div()
            .flex_1()
            .min_w(px(0.))
            .min_h(px(0.))
            .flex()
            .flex_col()
            .child(header)
            .child(
                div()
                    .id("member-rows")
                    .flex_1()
                    .min_h(px(0.))
                    .overflow_y_scroll()
                    .child(body),
            )
    }

    /// One member: its row, then the open list or Git's refusal under it.
    fn member_block(&self, row: &Row, cx: &mut Context<Self>) -> Div {
        let open = self.member_picker.member.as_deref() == Some(row.member.as_str());
        let refusal = self
            .model
            .member_switch
            .refusal(&row.member)
            .map(str::to_owned);
        let picker = open.then(|| self.member_picker_view(cx));
        let refusal = refusal.map(|text| refusal_view(&row.member, text, cx));
        let unreadable = row.error.clone().map(|text| {
            div()
                .px_4()
                .pb_2()
                .text_xs()
                .text_color(theme::error())
                .child(text)
        });
        div()
            .flex()
            .flex_col()
            .border_b_1()
            .border_color(theme::hairline())
            .child(self.member_row(row, cx))
            .children(unreadable)
            .children(picker)
            .children(refusal)
    }

    fn member_row(&self, row: &Row, cx: &mut Context<Self>) -> Div {
        let muted = theme::muted();
        let name = div()
            .flex_1()
            .min_w(px(0.))
            .flex()
            .flex_col()
            .child(
                div()
                    .font_weight(FontWeight::MEDIUM)
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(row.member.clone()),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(muted)
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(row.repo.clone()),
            );
        let changed = match row.changed {
            0 => "Clean".to_owned(),
            1 => "1 changed file".to_owned(),
            count => format!("{count} changed files"),
        };
        div()
            .h(px(ROW_HEIGHT))
            .px_4()
            .flex()
            .flex_row()
            .items_center()
            .gap_4()
            .child(name)
            .child(self.member_branch_button(row, cx))
            .child(cell(row.upstream.clone(), 110.))
            .child(cell(changed, 120.))
            .child(cell(row.records.clone(), 120.))
    }

    /// The member's branch, a button that opens the list; "Switching to <branch>…" while Git runs.
    fn member_branch_button(&self, row: &Row, cx: &mut Context<Self>) -> Stateful<Div> {
        let running = self.model.member_switch.running(&row.member);
        let label = match running {
            Some(target) => target.running_label(),
            None => row.branch.label(),
        };
        let enabled = running.is_none() && row.branch.opens_picker();
        let tone = match row.branch {
            BranchCell::On(_) => theme::text(),
            BranchCell::Mirrors(_) | BranchCell::Detached(_) => theme::muted(),
            BranchCell::Missing | BranchCell::Unreadable => theme::error(),
        };
        let member = row.member.clone();
        div()
            .id(SharedString::from(format!("member-branch-{}", row.member)))
            .flex_none()
            .w(px(BRANCH_WIDTH))
            .h(px(26.))
            .px_2()
            .flex()
            .flex_row()
            .items_center()
            .gap_1()
            .rounded_sm()
            .border_1()
            .border_color(theme::hairline())
            .text_sm()
            .text_color(tone)
            .child(icon::view(Icon::GitBranch, icon::SMALL, theme::muted()).flex_none())
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(label),
            )
            .when(enabled, |this| {
                this.cursor_pointer()
                    .hover(|style| style.bg(theme::selected_row()))
                    .child(icon::view(Icon::CaretDown, icon::SMALL, theme::muted()).flex_none())
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                            this.open_member_branch_picker(&member, window, cx);
                        }),
                    )
            })
    }

    /// The list under a row: the filter, the notice while it loads or fails, then the lines.
    fn member_picker_view(&self, cx: &mut Context<Self>) -> Div {
        let (list, notice) = self.member_choices(cx);
        let highlighted = self.member_picker.pick.min(list.len().saturating_sub(1));
        let target = self.member_picker.filter.clone();
        let up = cx.entity().downgrade();
        let down = up.clone();
        let enter = up.clone();
        div().px_4().pb_3().child(
            div()
                .w(px(PICKER_WIDTH))
                .flex()
                .flex_col()
                .gap_1()
                .p_2()
                .bg(theme::panel())
                .border_1()
                .border_color(theme::hairline_strong())
                .rounded_md()
                .capture_action(move |_: &Up, _, cx| {
                    let _ = up.update(cx, |this, cx| this.move_member_pick(false, cx));
                    cx.stop_propagation();
                })
                .capture_action(move |_: &Down, _, cx| {
                    let _ = down.update(cx, |this, cx| this.move_member_pick(true, cx));
                    cx.stop_propagation();
                })
                .capture_action(move |_: &Newline, window, cx| {
                    let _ = enter.update(cx, |this, cx| this.enter_member_pick(window, cx));
                    cx.stop_propagation();
                })
                .child(
                    div()
                        .px_2()
                        .py_1()
                        .rounded_md()
                        .border_1()
                        .border_color(theme::hairline())
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |_, _: &MouseDownEvent, window, cx| {
                                target.update(cx, |area, cx| area.focus(window, cx));
                            }),
                        )
                        .child(self.member_picker.filter.clone()),
                )
                .children(
                    notice.map(|notice| div().text_xs().text_color(theme::muted()).child(notice)),
                )
                .children(
                    list.into_iter()
                        .enumerate()
                        .map(|(at, line)| member_line(at, line, at == highlighted, cx)),
                ),
        )
    }
}

/// A fixed-width text cell of a row.
fn cell(text: String, width: f32) -> Div {
    div()
        .flex_none()
        .w(px(width))
        .text_xs()
        .text_color(theme::muted())
        .overflow_hidden()
        .whitespace_nowrap()
        .text_ellipsis()
        .child(text)
}

/// One line of the list. A branch another worktree holds with no remote branch is dimmed and
/// does nothing.
fn member_line(
    at: usize,
    line: Line,
    highlighted: bool,
    cx: &mut Context<StatusView>,
) -> Stateful<Div> {
    let label = line.label();
    let note = line.note();
    let pickable = line.pickable();
    let tone = if pickable {
        theme::text()
    } else {
        theme::faint()
    };
    div()
        .id(SharedString::from(format!("member-line-{at}")))
        .h(px(24.))
        .px_2()
        .flex()
        .items_center()
        .gap_2()
        .text_sm()
        .rounded_sm()
        .text_color(tone)
        .when(pickable, gpui::Styled::cursor_pointer)
        .when(highlighted && pickable, |this| {
            this.bg(theme::selection()).text_color(theme::accent())
        })
        .child(
            div()
                .flex_none()
                .max_w(px(220.))
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .child(label),
        )
        .children(note.map(|note| {
            div()
                .flex_1()
                .min_w(px(0.))
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_xs()
                .text_color(theme::muted())
                .child(note)
        }))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                this.choose_member_line(&line, window, cx);
            }),
        )
}

/// Git's refusal under a row, as Git wrote it, with Show in Changes and a close button.
fn refusal_view(member: &str, text: String, cx: &mut Context<StatusView>) -> Div {
    let member = member.to_owned();
    div().px_4().pb_3().child(
        div()
            .p_2()
            .flex()
            .flex_row()
            .items_start()
            .gap_2()
            .rounded_md()
            .border_1()
            .border_color(theme::error())
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .text_xs()
                    .font_family(theme::code_font())
                    .text_color(theme::error())
                    .child(text),
            )
            .child(
                div()
                    .id(SharedString::from(format!(
                        "member-refusal-changes-{member}"
                    )))
                    .flex_none()
                    .px_2()
                    .text_xs()
                    .rounded_sm()
                    .cursor_pointer()
                    .hover(|style| style.bg(theme::selected_row()))
                    .child("Show in Changes")
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _: &MouseDownEvent, _, cx| this.show_working_copy(cx)),
                    ),
            )
            .child(
                div()
                    .id(SharedString::from(format!("member-refusal-close-{member}")))
                    .flex_none()
                    .cursor_pointer()
                    .child(icon::view(Icon::Close, icon::SMALL, theme::muted()))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                            this.model.member_switch.dismiss(&member);
                            cx.notify();
                        }),
                    ),
            ),
    )
}
