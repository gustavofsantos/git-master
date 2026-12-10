//! Moving a file's change to another branch or worktree. A changed file
//! is dragged onto a sidebar row, or moved from the palette or the file menu,
//! and the move ends here. The answers the rows give, the check Git makes
//! while the pointer rests on a row, the commit popover and the status notice
//! are pure and tested here; the window side is the `impl StatusView` at the
//! bottom. The engine decides everything that touches Git: these rules only
//! decide what the human sees before the engine is asked.

use gm_core::move_changes::{commit_message, describe};
use gm_schema::{
    CommandKind, MoveBlocker, MoveOutcome, MovePreview, MoveTarget, OperationId, OperationState,
    WorktreeEntry,
};
use gpui::{
    Context, Div, Entity, FontWeight, InteractiveElement, KeyDownEvent, MouseButton,
    MouseDownEvent, Stateful, Styled, Subscription, Window, div, prelude::*, px,
};

use crate::action_registry::{Action, Args, Reason};
use crate::text_area::{TextArea, TextAreaEvent};
use crate::theme;
use crate::view::StatusView;
use crate::worktree_create::field_row;
use crate::worktree_list;
use crate::{FocusNext, FocusPrev};

/// The popover's line about hooks: a move makes its commit without running them.
pub(crate) const HOOKS_NOTE: &str = "Git hooks do not run for this commit.";
/// The reason a row refuses the file that is already on the branch of the window.
pub(crate) const SAME_BRANCH: &str = "This is the branch you are on";
/// The reason a row refuses the file that is already in the worktree of the window.
pub(crate) const SAME_WORKTREE: &str = "This is the worktree you are in";
/// The reason a folder is refused: the engine's sentence for `MoveBlocker::IsFolder`.
pub(crate) const FOLDER_REASON: &str =
    "a folder cannot be moved as one; move its files one at a time";
/// The reason a worktree whose folder is gone is refused: `MoveBlocker::WorktreeMissing`.
pub(crate) const MISSING_FOLDER: &str = "the worktree folder is missing";

/// What a sidebar row stands for, as a drop target.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum DropTarget {
    /// A local branch row of the Branches section.
    Branch { name: String },
    /// A linked worktree row of the Worktrees section, by its folder.
    Worktree { path: String },
}

impl DropTarget {}

/// The file being dragged: its path as the Working Copy lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DragSource {
    pub(crate) path: String,
}

/// What a row says about the file under the pointer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum DropAnswer {
    /// The row is highlighted; the hint says what the drop does.
    Accepts { hint: String },
    /// The row is dimmed; the reason is shown in the hint.
    Rejects { reason: String },
    /// Git has not answered the check for this row yet.
    Checking,
}

/// What the window knows without asking Git. Built by the window for each answer.
#[derive(Clone, Copy, Debug)]
pub(crate) struct DropContext<'a> {
    /// The checked-out branch; `None` when HEAD is detached or unborn.
    pub(crate) current_branch: Option<&'a str>,
    /// The folder of the worktree this window shows.
    pub(crate) own_worktree: Option<&'a str>,
    /// Why the repository is busy now, as the other actions give it; `None` when idle.
    pub(crate) busy: Option<Reason>,
    /// The worktrees listed for the repository, main checkout first.
    pub(crate) worktrees: &'a [WorktreeEntry],
}

/// The answer of one row for `source`. The rules that need no Git come first,
/// then the preview the check made, when one exists. A preview with blockers
/// refuses with the first blocker's sentence.
#[must_use]
pub(crate) fn answer(
    source: &DragSource,
    target: &DropTarget,
    ctx: &DropContext<'_>,
    preview: Option<&MovePreview>,
) -> DropAnswer {
    let refuse = |reason: String| DropAnswer::Rejects { reason };
    match target {
        DropTarget::Branch { name } if ctx.current_branch == Some(name.as_str()) => {
            return refuse(SAME_BRANCH.to_owned());
        }
        DropTarget::Worktree { path }
            if ctx.own_worktree.is_some_and(|own| same_folder(own, path)) =>
        {
            return refuse(SAME_WORKTREE.to_owned());
        }
        _ => {}
    }
    if is_folder(&source.path) {
        return refuse(FOLDER_REASON.to_owned());
    }
    if let Some(busy) = ctx.busy {
        return refuse(busy.to_owned());
    }
    match target {
        DropTarget::Branch { name } => {
            if let Some(entry) = ctx
                .worktrees
                .iter()
                .find(|entry| entry.branch.as_deref() == Some(name.as_str()))
            {
                return refuse(describe(&MoveBlocker::BranchCheckedOutElsewhere {
                    path: entry.path.clone(),
                }));
            }
            checked(preview, || DropAnswer::Accepts {
                hint: format!("Commit to {name}"),
            })
        }
        DropTarget::Worktree { path } => {
            if ctx
                .worktrees
                .iter()
                .any(|entry| same_folder(&entry.path, path) && entry.prunable.is_some())
            {
                return refuse(MISSING_FOLDER.to_owned());
            }
            checked(preview, || DropAnswer::Accepts {
                hint: format!("Move to {}", worktree_name(path, ctx.worktrees)),
            })
        }
    }
}

/// The answer once Git has checked the move: its first blocker, or `accepts`
/// when the check found none. Without a check yet, the row is still checking.
fn checked(preview: Option<&MovePreview>, accepts: impl FnOnce() -> DropAnswer) -> DropAnswer {
    match preview {
        None => DropAnswer::Checking,
        Some(preview) => match preview.blockers.first() {
            Some(first) => DropAnswer::Rejects {
                reason: describe(first),
            },
            None => accepts(),
        },
    }
}

/// The name a worktree row shows: the same one the sidebar uses. A folder the
/// list does not have is named by its last path component.
#[must_use]
pub(crate) fn worktree_name(path: &str, worktrees: &[WorktreeEntry]) -> String {
    worktrees
        .iter()
        .find(|entry| same_folder(&entry.path, path))
        .map_or_else(|| file_name(path).to_owned(), worktree_list::display_name)
}

/// A path that names a folder of the Working Copy, as an untracked folder does.
fn is_folder(path: &str) -> bool {
    path.ends_with('/')
}

/// Paths compare without a trailing separator.
fn same_folder(a: &str, b: &str) -> bool {
    a.trim_end_matches('/') == b.trim_end_matches('/')
}

/// The last component of a path, without its folder.
fn file_name(path: &str) -> &str {
    path.trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or(path)
}

/// What the status bar says when a move ends, and the worktree it can open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Notice {
    pub(crate) text: String,
    /// The folder of the worktree the change went to, for **Switch to Worktree**.
    pub(crate) open_worktree: Option<String>,
}

/// The status bar line for a finished move. `worktree` is the name the sidebar
/// shows for a worktree target; the folder is what **Switch to Worktree** opens.
#[must_use]
pub(crate) fn moved_notice(
    outcome: &MoveOutcome,
    target: &DropTarget,
    file: &str,
    worktree: &str,
) -> Notice {
    let (sentence, open_worktree) = match target {
        DropTarget::Branch { name } => (format!("Committed {file} to {name}"), None),
        DropTarget::Worktree { path } => {
            (format!("Moved {file} to {worktree}"), Some(path.clone()))
        }
    };
    let text = match &outcome.kept {
        Some(reason) => format!(
            "{sentence}. The file stays in the Working Copy: {}.",
            reason.trim_end_matches('.')
        ),
        None => format!("{sentence}."),
    };
    Notice {
        text,
        open_worktree,
    }
}

/// The popover's title: the commit it makes, or the branch it creates.
#[must_use]
pub(crate) fn popover_title(popover: &PopoverState) -> String {
    match popover {
        PopoverState::Existing { path, branch, .. } => {
            format!("Commit {} to {branch}", file_name(path))
        }
    }
}

/// The popover's default message: the file name, as the commit's subject.
fn default_message(path: &str) -> String {
    format!("Move {}", file_name(path))
}

/// The branch popover, opened by a drop on a branch row or on a branch group.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PopoverState {
    /// An existing local branch: the commit message is the only field.
    Existing {
        path: String,
        branch: String,
        message: String,
    },
}

impl PopoverState {
    /// The popover of a drop on the branch row `branch`.
    #[must_use]
    pub(crate) fn existing(path: &str, branch: &str) -> Self {
        Self::Existing {
            path: path.to_owned(),
            branch: branch.to_owned(),
            message: default_message(path),
        }
    }

    /// The commit message as typed.
    #[must_use]
    pub(crate) fn message(&self) -> &str {
        match self {
            Self::Existing { message, .. } => message,
        }
    }

    /// Replaces the commit message with the text the field holds.
    pub(crate) fn set_message(&mut self, text: String) {
        match self {
            Self::Existing { message, .. } => *message = text,
        }
    }

    /// The move the popover asks for, when its fields are valid. `existing` is
    /// the branch names the window lists, which a new name must not reuse.
    pub(crate) fn validate(&self, existing: &[String]) -> Result<MoveRequest, String> {
        match self {
            Self::Existing {
                path,
                branch,
                message,
            } => {
                if !existing.contains(branch) {
                    return Err(describe(&MoveBlocker::BranchNotFound));
                }
                Ok(MoveRequest {
                    path: path.clone(),
                    target: MoveTarget::Branch {
                        name: branch.clone(),
                        create: false,
                    },
                    message: commit_message(Some(message))?,
                })
            }
        }
    }
}

/// A validated move from the popover: the file, the target and the trimmed message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MoveRequest {
    pub(crate) path: String,
    pub(crate) target: MoveTarget,
    pub(crate) message: String,
}

impl MoveRequest {}

/// A move sent to the engine, and what the window needs to show when it ends.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Moving {
    pub(crate) id: OperationId,
    /// The file being moved.
    pub(crate) file: String,
    /// The target as it was made: a created branch or the picked worktree.
    pub(crate) target: DropTarget,
    /// The worktree's name for the notice; empty for a branch.
    pub(crate) worktree: String,
    /// The popover that sent the move: it closes on success and stays open on failure.
    pub(crate) from_popover: bool,
}

/// The move state the window keeps: the drag, the hover check, the popover and the
/// move in flight. Pure; the window's methods below drive it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct MoveFile {
    /// The file being dragged, while a drag runs.
    pub(crate) drag: Option<DragSource>,
    /// The branch popover, while it is open, with its target.
    pub(crate) popover: Option<PopoverState>,
    /// Why the popover's last Enter was refused, or why its move failed.
    pub(crate) popover_error: Option<String>,
    /// The move sent and not yet ended.
    pub(crate) moving: Option<Moving>,
    /// The file to move into the worktree a New Worktree dialog creates, once it exists.
    pub(crate) after_create: Option<String>,
}

impl MoveFile {
    /// Whether the move in flight is `id`'s.
    #[must_use]
    pub(crate) fn owns(&self, id: OperationId) -> bool {
        self.moving.as_ref().is_some_and(|moving| moving.id == id)
    }

    /// A move of `path` began, from the palette or the file menu.
    pub(crate) fn begin_drag(&mut self, path: &str) {
        self.drag = Some(DragSource {
            path: path.to_owned(),
        });
    }

    /// The move's target was picked. The popover, if one opened, keeps its own file.
    pub(crate) fn end_drag(&mut self) {
        self.drag = None;
    }

    /// A move was sent: the window waits for its answer.
    pub(crate) fn sent_move(&mut self, moving: Moving) {
        self.moving = Some(moving);
    }

    /// The move `id` made its change. Returns the notice for the status bar and
    /// closes the popover that sent it. `None` when `id` is not the move in flight.
    pub(crate) fn moved(&mut self, id: OperationId, outcome: &MoveOutcome) -> Option<Notice> {
        if !self.owns(id) {
            return None;
        }
        let moving = self.moving.take()?;
        if moving.from_popover {
            self.popover = None;
            self.popover_error = None;
        }
        Some(moved_notice(
            outcome,
            &moving.target,
            &moving.file,
            &moving.worktree,
        ))
    }

    /// The operation `id` ended. A failed move stays in the popover when the
    /// popover sent it; otherwise its message is returned for the status bar.
    pub(crate) fn settle(
        &mut self,
        id: OperationId,
        state: OperationState,
        detail: Option<String>,
    ) -> Option<String> {
        if !self.owns(id) || !state.is_terminal() {
            return None;
        }
        let moving = self.moving.take()?;
        if state == OperationState::Done {
            return None;
        }
        let message = detail.unwrap_or_else(|| "The change was not moved.".to_owned());
        if moving.from_popover {
            self.popover_error = Some(message);
            self.moving = None;
            None
        } else {
            Some(message)
        }
    }

    /// Opens the popover for a drop, with no error.
    pub(crate) fn open_popover(&mut self, popover: PopoverState) {
        self.popover = Some(popover);
        self.popover_error = None;
    }

    /// Closes the popover and forgets its error.
    pub(crate) fn close_popover(&mut self) {
        self.popover = None;
        self.popover_error = None;
    }
}

impl StatusView {
    /// A move of `path` began, from the palette or the file menu.
    pub(crate) fn begin_drag(&mut self, path: &str, cx: &mut Context<Self>) {
        self.model.move_file.begin_drag(path);
        cx.notify();
    }

    /// The drag ended, dropped or not.
    pub(crate) fn end_drag(&mut self, cx: &mut Context<Self>) {
        self.model.move_file.end_drag();
        cx.notify();
    }

    /// Drops the dragged file on `target`. A refused drop says why; the rest run
    /// as the design says: a worktree moves at once, a branch or a branch group
    /// opens the popover, a new worktree opens the create dialog in new-branch mode.
    pub(crate) fn drop_on(
        &mut self,
        target: DropTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(drag) = self.model.move_file.drag.clone() else {
            return;
        };
        let verdict = answer(&drag, &target, &self.drop_context(), None);
        if let DropAnswer::Rejects { reason } = verdict {
            self.notify_user(&reason, cx);
            return;
        }
        match target {
            DropTarget::Worktree { path } => {
                let request = MoveRequest {
                    path: drag.path,
                    target: MoveTarget::Worktree { path },
                    message: String::new(),
                };
                self.send_move(request, false, cx);
            }
            DropTarget::Branch { name } => {
                self.model
                    .move_file
                    .open_popover(PopoverState::existing(&drag.path, &name));
                self.show_move_popover(window, cx);
            }
        }
        cx.notify();
    }

    /// Runs a move the engine's worktree target asked for, from the palette or
    /// the file menu: the same drop as a drag, with the file as the drag source.
    pub(crate) fn move_file_to(
        &mut self,
        path: &str,
        target: DropTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.begin_drag(path, cx);
        self.drop_on(target, window, cx);
        self.end_drag(cx);
    }

    /// Opens the palette on the target step of a move action, with the file
    /// selected, so Tab picks the branch or the worktree.
    pub(crate) fn pick_move_target(
        &mut self,
        action: Action,
        path: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(row) = self
            .model
            .entries()
            .iter()
            .position(|entry| entry.path == path)
        {
            self.model.select_row(row);
        }
        self.open_palette_at_pick(action, window, cx);
    }

    /// Enter on the popover: reads its fields, checks them, then sends the move.
    /// A refused check stays in the popover with its reason.
    pub(crate) fn submit_move_popover(&mut self, typed_message: String, cx: &mut Context<Self>) {
        if self.model.move_file.moving.is_some() {
            return;
        }
        let Some(mut popover) = self.model.move_file.popover.clone() else {
            return;
        };
        popover.set_message(typed_message);
        self.model.move_file.popover = Some(popover.clone());
        let existing: Vec<String> = self
            .model
            .branches
            .known()
            .iter()
            .map(|branch| branch.name.clone())
            .collect();
        match popover.validate(&existing) {
            Err(reason) => self.model.move_file.popover_error = Some(reason),
            Ok(request) => {
                self.model.move_file.popover_error = None;
                self.send_move(request, true, cx);
            }
        }
        cx.notify();
    }

    /// Escape or Cancel on the popover.
    pub(crate) fn close_move_popover(&mut self, cx: &mut Context<Self>) {
        self.model.move_file.close_popover();
        cx.notify();
    }

    /// A New Worktree dialog created the worktree at `path`: the file waiting for
    /// it moves there, at once, like a drop on a worktree row.
    pub(crate) fn move_after_create(&mut self, path: &str, cx: &mut Context<Self>) {
        let Some(file) = self.model.move_file.after_create.take() else {
            return;
        };
        let request = MoveRequest {
            path: file,
            target: MoveTarget::Worktree {
                path: path.to_owned(),
            },
            message: String::new(),
        };
        self.send_move(request, false, cx);
    }

    /// Sends a move to the engine and remembers it for its notice. A worktree
    /// move carries no message; a branch move carries the popover's.
    fn send_move(&mut self, request: MoveRequest, from_popover: bool, cx: &mut Context<Self>) {
        // One move at a time: the answer of the one in flight is still to come.
        if self.model.move_file.moving.is_some() {
            self.notify_user("Wait for the move to finish.", cx);
            return;
        }
        let (shown, worktree) = match &request.target {
            MoveTarget::Branch { name, .. } => {
                (DropTarget::Branch { name: name.clone() }, String::new())
            }
            MoveTarget::Worktree { path } => (
                DropTarget::Worktree { path: path.clone() },
                worktree_name(path, &self.model.worktrees),
            ),
        };
        let message = match &request.target {
            MoveTarget::Branch { .. } => Some(request.message.clone()),
            MoveTarget::Worktree { .. } => None,
        };
        let file = request.path.clone();
        let id = self.engine.dispatch(CommandKind::MoveChanges {
            path: request.path,
            target: request.target,
            message,
        });
        self.model.move_file.sent_move(Moving {
            id,
            file,
            target: shown,
            worktree,
            from_popover,
        });
        cx.notify();
    }

    /// The facts the answers read, from the window's status and worktrees.
    fn drop_context(&self) -> DropContext<'_> {
        let status = self.model.status();
        DropContext {
            current_branch: status.and_then(|status| status.branch.head.as_deref()),
            own_worktree: status.map(|status| status.root.as_str()),
            busy: self.busy_reason(),
            worktrees: &self.model.worktrees,
        }
    }
}

/// The popover's inputs while it is open. The text lives in the inputs until the
/// person submits, and then it is read into the state.
pub(crate) struct MovePopover {
    message: Entity<TextArea>,
    _subscriptions: Vec<Subscription>,
}

/// One single-line input with its text. Esc in it closes the popover.
fn popover_input(
    placeholder: &'static str,
    text: &str,
    window: &mut Window,
    cx: &mut Context<StatusView>,
) -> (Entity<TextArea>, Subscription) {
    let area = cx.new(|cx| TextArea::new(placeholder, cx).with_lines(1, 1));
    area.update(cx, |area, cx| area.set_text(text, cx));
    let subscription = cx.subscribe_in(
        &area,
        window,
        |this, _, event: &TextAreaEvent, window, cx| {
            if *event == TextAreaEvent::Cancel {
                this.close_move_popover_view(window, cx);
            }
        },
    );
    (area, subscription)
}

/// Where the popover sits: below the top of the window, just right of the sidebar.
const POPOVER_TOP: f32 = 120.;
const POPOVER_GAP: f32 = 8.;
const POPOVER_WIDTH: f32 = 340.;

impl StatusView {
    /// **Switch to Worktree** on the notice of a finished move, when the move has a worktree.
    pub(crate) fn open_worktree_offer(&self, cx: &Context<Self>) -> Option<Stateful<Div>> {
        let path = self.model.notice_open.clone()?;
        Some(
            div()
                .id("notice-open-worktree")
                .flex_none()
                .px_2()
                .rounded_sm()
                .cursor_pointer()
                .text_color(theme::accent())
                .font_weight(FontWeight::MEDIUM)
                .child("Switch to Worktree")
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                        this.run_action(
                            Action::OpenWorktree,
                            &Args::Worktree(path.clone()),
                            window,
                            cx,
                        );
                    }),
                ),
        )
    }

    /// Opens the popover's inputs for the state the drop opened, focusing the first.
    pub(crate) fn show_move_popover(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(popover) = self.model.move_file.popover.clone() else {
            return;
        };
        let mut subscriptions = Vec::new();
        let (message, subscription) =
            popover_input("Commit message", popover.message(), window, cx);
        subscriptions.push(subscription);
        message.update(cx, |area, cx| area.focus(window, cx));
        self.move_popover = Some(MovePopover {
            message,
            _subscriptions: subscriptions,
        });
        cx.notify();
    }

    /// Enter in the popover: reads its inputs and sends the move if they are valid.
    pub(crate) fn submit_move_popover_view(&mut self, cx: &mut Context<Self>) {
        let Some(fields) = self.move_popover.as_ref() else {
            return;
        };
        let message = fields.message.read(cx).text().to_owned();
        self.submit_move_popover(message, cx);
    }

    /// Esc, Cancel and a click outside: closes the popover and gives the keys back to the list.
    pub(crate) fn close_move_popover_view(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_move_popover(cx);
        self.move_popover = None;
        self.list_focus.focus(window, cx);
    }

    /// Once the state has closed the popover (a move succeeded), the view lets it go too.
    pub(crate) fn sync_move_popover(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.move_popover.is_some() && self.model.move_file.popover.is_none() {
            self.move_popover = None;
            self.list_focus.focus(window, cx);
        }
    }

    /// The popover's layer, or nothing while it is closed.
    pub(crate) fn move_popover_layer(&self, cx: &Context<Self>) -> Option<Div> {
        let fields = self.move_popover.as_ref()?;
        let popover = self.model.move_file.popover.as_ref()?;
        let outside = div().absolute().size_full().occlude().on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _: &MouseDownEvent, window, cx| {
                this.close_move_popover_view(window, cx);
            }),
        );
        let mut panel = div()
            .absolute()
            .top(px(POPOVER_TOP))
            .left(px(self.sidebar_width + POPOVER_GAP))
            .w(px(POPOVER_WIDTH))
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .bg(theme::panel())
            .border_1()
            .border_color(theme::hairline_strong())
            .rounded_md()
            .shadow_lg()
            .occlude()
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                match event.keystroke.key.as_str() {
                    "escape" => this.close_move_popover_view(window, cx),
                    "enter" => this.submit_move_popover_view(cx),
                    _ => {}
                }
            }))
            // Tab has nothing else to reach while the popover is open.
            .capture_action(|_: &FocusNext, _, cx| cx.stop_propagation())
            .capture_action(|_: &FocusPrev, _, cx| cx.stop_propagation())
            .child(
                div()
                    .text_color(theme::text())
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(popover_title(popover)),
            );
        panel = panel
            .child(field_row("Commit message", fields.message.clone()))
            .child(div().text_sm().text_color(theme::muted()).child(HOOKS_NOTE))
            .children(self.model.move_file.popover_error.as_ref().map(|error| {
                div()
                    .text_sm()
                    .text_color(theme::error())
                    .child(error.clone())
            }))
            .child(popover_buttons(cx));
        Some(div().absolute().inset_0().child(outside).child(panel))
    }
}

/// Cancel, and the button that sends the move (Enter does the same).
fn popover_buttons(cx: &Context<StatusView>) -> Div {
    div()
        .flex()
        .flex_row()
        .justify_end()
        .gap_2()
        .child(
            div()
                .id("move-popover-cancel")
                .px_3()
                .h(px(26.))
                .flex()
                .items_center()
                .rounded_md()
                .bg(theme::selection())
                .text_color(theme::text())
                .cursor_pointer()
                .child("Cancel")
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseDownEvent, window, cx| {
                        this.close_move_popover_view(window, cx);
                    }),
                ),
        )
        .child(
            div()
                .id("move-popover-confirm")
                .px_3()
                .h(px(26.))
                .flex()
                .items_center()
                .rounded_md()
                .bg(theme::accent())
                .text_color(theme::on_accent())
                .font_weight(FontWeight::MEDIUM)
                .cursor_pointer()
                .child("Move")
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseDownEvent, _, cx| {
                        this.submit_move_popover_view(cx);
                    }),
                ),
        )
}

#[cfg(test)]
mod tests {
    use gm_schema::{
        MoveBlocker, MoveOutcome, MovePreview, MoveTarget, OperationId, OperationState,
        WorktreeEntry,
    };

    use super::*;

    fn source(path: &str) -> DragSource {
        DragSource {
            path: path.to_owned(),
        }
    }

    fn worktree(path: &str, branch: Option<&str>) -> WorktreeEntry {
        WorktreeEntry {
            path: path.into(),
            head: Some("abc".into()),
            branch: branch.map(Into::into),
            detached: branch.is_none(),
            bare: false,
            is_main: false,
            locked: None,
            prunable: None,
            changes: None,
            head_time: None,
            head_subject: None,
        }
    }

    fn clean() -> MovePreview {
        MovePreview::default()
    }

    fn blocked(blockers: Vec<MoveBlocker>) -> MovePreview {
        MovePreview { blockers }
    }

    fn ctx(worktrees: &[WorktreeEntry]) -> DropContext<'_> {
        DropContext {
            current_branch: Some("main"),
            own_worktree: Some("/repo"),
            busy: None,
            worktrees,
        }
    }

    fn branch(name: &str) -> DropTarget {
        DropTarget::Branch { name: name.into() }
    }

    fn at(path: &str) -> DropTarget {
        DropTarget::Worktree { path: path.into() }
    }

    fn accepts(hint: &str) -> DropAnswer {
        DropAnswer::Accepts { hint: hint.into() }
    }

    fn rejects(reason: &str) -> DropAnswer {
        DropAnswer::Rejects {
            reason: reason.into(),
        }
    }

    #[test]
    fn the_branch_of_the_window_and_its_worktree_never_accept() {
        let list = [];
        let context = ctx(&list);
        let clean = clean();
        assert_eq!(
            answer(&source("a.rs"), &branch("main"), &context, Some(&clean)),
            rejects(SAME_BRANCH)
        );
        assert_eq!(
            answer(&source("a.rs"), &at("/repo/"), &context, Some(&clean)),
            rejects(SAME_WORKTREE)
        );
    }

    #[test]
    fn a_branch_or_worktree_row_checks_with_git_before_it_accepts() {
        let list = [worktree("/w/ui", Some("ui"))];
        let context = ctx(&list);
        assert_eq!(
            answer(&source("a.rs"), &branch("feature"), &context, None),
            DropAnswer::Checking
        );
        assert_eq!(
            answer(&source("a.rs"), &at("/w/ui"), &context, None),
            DropAnswer::Checking
        );
    }

    #[test]
    fn a_clean_check_accepts_with_the_hint_of_what_the_drop_does() {
        let list = [worktree("/w/ui", Some("ui")), worktree("/w/scratch", None)];
        let context = ctx(&list);
        let clean = clean();
        assert_eq!(
            answer(&source("a.rs"), &branch("feature"), &context, Some(&clean)),
            accepts("Commit to feature")
        );
        assert_eq!(
            answer(&source("a.rs"), &at("/w/ui"), &context, Some(&clean)),
            accepts("Move to ui")
        );
        assert_eq!(
            answer(&source("a.rs"), &at("/w/scratch"), &context, Some(&clean)),
            accepts("Move to scratch")
        );
    }

    #[test]
    fn a_check_with_blockers_refuses_with_the_first_blockers_sentence() {
        let list = [];
        let context = ctx(&list);
        let preview = blocked(vec![
            MoveBlocker::Conflict {
                paths: vec!["a.rs".into()],
            },
            MoveBlocker::BranchExists,
        ]);
        assert_eq!(
            answer(
                &source("a.rs"),
                &branch("feature"),
                &context,
                Some(&preview)
            ),
            rejects(&describe(&MoveBlocker::Conflict {
                paths: vec!["a.rs".into()],
            }))
        );
    }

    #[test]
    fn a_branch_checked_out_elsewhere_and_a_missing_worktree_refuse_before_the_check() {
        let mut missing = worktree("/w/gone", Some("gone"));
        missing.prunable = Some("gitdir file points to non-existent location".into());
        let list = [worktree("/w/ui", Some("feature")), missing];
        let context = ctx(&list);
        assert_eq!(
            answer(&source("a.rs"), &branch("feature"), &context, None),
            rejects(&describe(&MoveBlocker::BranchCheckedOutElsewhere {
                path: "/w/ui".into(),
            }))
        );
        assert_eq!(
            answer(&source("a.rs"), &at("/w/gone"), &context, None),
            rejects(&describe(&MoveBlocker::WorktreeMissing))
        );
    }

    #[test]
    fn the_popover_of_a_branch_is_prefilled_with_the_file_name() {
        let popover = PopoverState::existing("src/a.rs", "feature");
        assert_eq!(popover.message(), "Move a.rs");
        assert!(matches!(popover, PopoverState::Existing { .. }));
        assert_eq!(HOOKS_NOTE, "Git hooks do not run for this commit.");
    }

    #[test]
    fn an_existing_branch_validates_its_message_and_sends_the_move() {
        let existing = ["main".to_owned(), "feature".to_owned()];
        let mut popover = PopoverState::existing("a.rs", "feature");
        popover.set_message("   ".into());
        assert_eq!(
            popover.validate(&existing),
            Err("a commit message is required".to_owned())
        );
        popover.set_message("  Fix the parser  ".into());
        assert_eq!(
            popover.validate(&existing),
            Ok(MoveRequest {
                path: "a.rs".into(),
                target: MoveTarget::Branch {
                    name: "feature".into(),
                    create: false,
                },
                message: "Fix the parser".into(),
            })
        );
    }

    #[test]
    fn an_existing_branch_that_is_gone_is_refused() {
        let popover = PopoverState::existing("a.rs", "gone");
        assert_eq!(
            popover.validate(&["main".to_owned()]),
            Err(describe(&MoveBlocker::BranchNotFound))
        );
    }

    #[test]
    fn a_worktree_move_says_the_file_is_in_the_worktree_and_offers_to_open_it() {
        let outcome = MoveOutcome::default();
        let notice = moved_notice(&outcome, &at("/w/ui"), "a.rs", "ui");
        assert_eq!(
            notice,
            Notice {
                text: "Moved a.rs to ui.".into(),
                open_worktree: Some("/w/ui".into()),
            }
        );
    }

    #[test]
    fn a_branch_move_says_the_commit_went_to_the_branch() {
        let outcome = MoveOutcome {
            commit: Some("abc1234".into()),
            kept: None,
        };
        let notice = moved_notice(&outcome, &branch("feature"), "a.rs", "");
        assert_eq!(
            notice,
            Notice {
                text: "Committed a.rs to feature.".into(),
                open_worktree: None,
            }
        );
    }

    #[test]
    fn a_kept_file_says_why_it_stayed_in_the_working_copy() {
        let outcome = MoveOutcome {
            commit: None,
            kept: Some("the file changed after the move was checked".into()),
        };
        let notice = moved_notice(&outcome, &at("/w/ui"), "a.rs", "ui");
        assert_eq!(
            notice.text,
            "Moved a.rs to ui. The file stays in the Working Copy: the file changed after the move was checked."
        );
        assert_eq!(notice.open_worktree, Some("/w/ui".into()));
        let kept_branch = MoveOutcome {
            commit: Some("abc".into()),
            kept: Some("it is kept.".into()),
        };
        assert_eq!(
            moved_notice(&kept_branch, &branch("feature"), "a.rs", "").text,
            "Committed a.rs to feature. The file stays in the Working Copy: it is kept."
        );
    }

    #[test]
    fn a_worktree_name_is_the_sidebar_name_or_the_folder() {
        let list = [worktree("/w/ui", Some("ui")), worktree("/w/free", None)];
        assert_eq!(worktree_name("/w/ui", &list), "ui");
        assert_eq!(worktree_name("/w/free", &list), "free");
        assert_eq!(worktree_name("/w/other/", &[]), "other");
    }

    #[test]
    fn a_move_that_succeeds_closes_its_popover_and_gives_the_notice() {
        let mut state = MoveFile::default();
        let id = OperationId(11);
        state.open_popover(PopoverState::existing("a.rs", "feature"));
        state.sent_move(Moving {
            id,
            file: "a.rs".into(),
            target: branch("feature"),
            worktree: String::new(),
            from_popover: true,
        });
        let notice = state.moved(id, &MoveOutcome::default());
        assert_eq!(
            notice.map(|notice| notice.text),
            Some("Committed a.rs to feature.".to_owned())
        );
        assert!(state.popover.is_none());
        assert!(state.moving.is_none());
    }

    #[test]
    fn a_move_answer_that_is_not_the_one_in_flight_changes_nothing() {
        let mut state = MoveFile::default();
        state.sent_move(Moving {
            id: OperationId(1),
            file: "a.rs".into(),
            target: at("/w/ui"),
            worktree: "ui".into(),
            from_popover: false,
        });
        assert_eq!(state.moved(OperationId(2), &MoveOutcome::default()), None);
        assert!(state.moving.is_some());
    }

    #[test]
    fn a_failed_branch_move_stays_in_the_popover_with_the_message() {
        let mut state = MoveFile::default();
        let id = OperationId(12);
        state.open_popover(PopoverState::existing("a.rs", "feature"));
        state.sent_move(Moving {
            id,
            file: "a.rs".into(),
            target: branch("feature"),
            worktree: String::new(),
            from_popover: true,
        });
        let status = state.settle(
            id,
            OperationState::Failed,
            Some("update-ref refused".into()),
        );
        assert_eq!(status, None);
        assert!(state.popover.is_some());
        assert_eq!(state.popover_error.as_deref(), Some("update-ref refused"));
        assert!(state.moving.is_none());
    }

    #[test]
    fn a_failed_worktree_move_gives_its_message_to_the_status_bar() {
        let mut state = MoveFile::default();
        let id = OperationId(13);
        state.sent_move(Moving {
            id,
            file: "a.rs".into(),
            target: at("/w/ui"),
            worktree: "ui".into(),
            from_popover: false,
        });
        assert_eq!(
            state.settle(id, OperationState::Failed, None),
            Some("The change was not moved.".to_owned())
        );
        assert!(state.moving.is_none());
    }

    #[test]
    fn a_move_that_is_done_without_an_answer_just_ends() {
        let mut state = MoveFile::default();
        let id = OperationId(14);
        state.sent_move(Moving {
            id,
            file: "a.rs".into(),
            target: at("/w/ui"),
            worktree: "ui".into(),
            from_popover: false,
        });
        assert_eq!(state.settle(id, OperationState::Done, None), None);
        assert!(state.moving.is_none());
    }

    #[test]
    fn the_file_for_a_new_worktree_is_taken_once() {
        let mut state = MoveFile {
            after_create: Some("a.rs".into()),
            ..MoveFile::default()
        };
        assert_eq!(state.after_create.take(), Some("a.rs".into()));
        assert_eq!(state.after_create.take(), None);
    }

    #[test]
    fn the_refusal_sentences_are_the_engines_own() {
        assert_eq!(FOLDER_REASON, describe(&MoveBlocker::IsFolder));
        assert_eq!(MISSING_FOLDER, describe(&MoveBlocker::WorktreeMissing));
    }
}
