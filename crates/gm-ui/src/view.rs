//! The Working Copy window: the top bar, the left column (file list, commit
//! box), the diff pane on the right and the status bar. It sends commands to
//! the engine and renders the model; it never waits for git. Every action the
//! window runs goes through `run_action`, which checks the action registry.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use gm_core::EngineHandle;
use gm_core::command_log::CommandLog;
use gm_core::watch::{Notice, Notices, WatchHandle};
use gm_schema::{CommandKind, DiffSide, Event, FileDiff, HistoryScope, OperationId};
use gpui::{
    ClipboardItem, Context, Div, Entity, FocusHandle, Render, ScrollHandle, Subscription,
    UniformListScrollHandle, Window, div, prelude::*, px,
};

use crate::action_registry::{self, Action, Args, Context as ActionContext, Effect, Reason};
use crate::app_settings::{self, AppSettings};
use crate::avatar::Avatars;
use crate::branch_delete::DeleteDialog;
use crate::branch_filter::BranchFilter;
use crate::branch_menu::BranchMenu;
use crate::compare::ChangesTab;
use crate::composer::{Composer, ComposerEvent};
use crate::context_menu::ContextMenu;
use crate::diff_pane::{DiffPane, DiffPaneEvent};
use crate::diff_rows::{Layout, gone_from_disk};
use crate::file_discard::DiscardDialog;
use crate::icon::{self, Icon};
use crate::kept_views::{KeptView, KeptViews};
use crate::merged_branches::MergedDialog;
use crate::message_dialog::MessageDialog;
use crate::model::{CommitPage, Model, Switched};
use crate::move_file::MovePopover;
use crate::new_branch::NewBranchDialog;
use crate::new_stash::NewStashDialog;
use crate::palette::Palette;
use crate::palette_view::PaletteView;
use crate::project_menu::ProjectMenu;
use crate::quick_open_view::QuickOpenView;
use crate::recent::{self, Recents};
use crate::reflog;
use crate::resize;
use crate::shell_code::CodeView;
use crate::shell_compare;
use crate::shell_history::CommitTexts;
use crate::shell_members::MemberPicker;
use crate::shell_search::{self, SearchView};
use crate::shell_settings::FontPicker;
use crate::shell_sidebar;
use crate::stash_apply;
use crate::stash_drop::DropStashDialog;
use crate::stashes;
use crate::sync_state;
use crate::text_area::{TextArea, TextAreaEvent, TextStyle};
use crate::theme;
use crate::title_bar;
use crate::welcome::{self, Startup, Welcome};
use crate::window_chrome;
use crate::workspace_create::WorkspaceDialog;
use crate::workspace_remove::RemoveWorkspaceDialog;
use crate::worktree_create::WorktreeDialog;
use crate::worktree_prune::PruneDialog;
use crate::worktree_remove::RemoveDialog;
use crate::{
    CopyCurrentBranch, FocusNext, FocusPrev, OpenPalette, OpenQuickOpen, OpenSearch, OpenSettings,
    StartPath,
};

/// The key context of the change list. Its keys work only while the list has
/// focus, so typing into the message is never taken as a key.
pub const KEY_CONTEXT: &str = "GitMaster";

/// How long a notice stays on the status bar.
const NOTICE_TIME: Duration = Duration::from_secs(4);

/// The widest the status bar's notice may be; a longer one is cut at its end.
const NOTICE_WIDTH: f32 = 480.;

/// How long a refresh runs before "Updating…" shows. Quicker ones never show it.
const UPDATING_DELAY: Duration = Duration::from_millis(300);

const WATCH_LIMITED: &str = "Watching is limited; refreshing when the window gains focus.";

/// What the main area shows: the Working Copy, the history page (H1), the Code page (N2),
/// the text search (N3), the Stashes page (B2), the Reflog page (B3), the conflict resolver or
/// the Members page of a workspace.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Screen {
    #[default]
    WorkingCopy,
    History,
    /// The folder tree and the file viewer (N2).
    Code,
    /// The text search (N3).
    Search,
    /// The stashes of the repository, with the selected stash's files and diffs (B2).
    Stashes,
    /// The entries of HEAD's reflog, with the selected entry's files and diffs (B3).
    Reflog,
    /// The conflict resolver of one conflicted file: the two sides, the result and Apply (C3b).
    Conflicts,
    /// The members of the workspace the window shows, each with its branch.
    Members,
    /// The branches, with the selected one's details and Checkout.
    Branches,
    /// The worktrees, with the selected one's details and Switch.
    Worktrees,
    /// The workspaces, with the selected one's details and Open.
    Workspaces,
    /// The preferences, with the font code is drawn in.
    Settings,
}

pub struct StatusView {
    /// The branch list open under a member's row on the Members page.
    pub(crate) member_picker: MemberPicker,
    /// The family list of the Settings page, and the families the system has once measured.
    pub(crate) font_picker: FontPicker,
    pub(crate) font_entries: Option<Vec<crate::font_choice::FontEntry>>,
    pub(crate) engine: EngineHandle,
    /// Every git command that changed the repository, for the log panel.
    pub(crate) command_log: CommandLog,
    pub(crate) log_open: bool,
    pub(crate) log_scroll: ScrollHandle,
    pub(crate) model: Model,
    /// The view of each repository root the window left, in memory only.
    pub(crate) kept_views: KeptViews,
    pub(crate) list_focus: FocusHandle,
    /// The Code page's focus: a click in the page holds it, so the window's keys reach the app.
    pub(crate) code_focus: FocusHandle,
    pub(crate) scroll: UniformListScrollHandle,
    pub(crate) composer: Entity<Composer>,
    pub(crate) diff_pane: Entity<DiffPane>,
    /// The read-only pane that shows one file of the open commit (H4).
    pub(crate) commit_diff_pane: Entity<DiffPane>,
    /// The read-only pane of the Branch and Compare tabs: one file of the shown range.
    pub(crate) compare_diff_pane: Entity<DiffPane>,
    /// The sidebar's width, in logical pixels, as the user dragged it.
    pub(crate) sidebar_width: f32,
    /// The selectable fields of the commit detail panel (H3).
    pub(crate) commit_texts: CommitTexts,
    /// The left column's width, in logical pixels, as the user dragged it.
    pub(crate) left_width: f32,
    /// The width of the Code file tree.
    pub(crate) code_tree_width: f32,
    /// The commit message box's height, in logical pixels, as dragged.
    pub(crate) commit_height: f32,
    /// What the Branches, Worktrees and Workspaces pages have selected.
    pub(crate) pages: crate::shell_pages::PageState,
    /// The sidebar's branch filter: the typed query.
    pub(crate) sidebar_filter: BranchFilter,
    /// The input the sidebar's query is typed into.
    pub(crate) sidebar_input: Entity<TextArea>,
    /// The **From** and **To** revisions of the Compare tab, one line each.
    pub(crate) compare_from: Entity<TextArea>,
    pub(crate) compare_to: Entity<TextArea>,
    /// The preferences as last read or saved. A save writes all of them, so a
    /// save for one preference keeps the others.
    pub(crate) settings: AppSettings,
    /// The main area's screen; the Working Copy unless the history is open.
    pub(crate) screen: Screen,
    pub(crate) project_menu: ProjectMenu,
    /// The branch button's list: filter, scroll and the button's place.
    pub(crate) branch_menu: BranchMenu,
    /// The right-click menu of a branch or a file row, when one is open.
    pub(crate) context_menu: ContextMenu,
    /// The command palette's state: its query, its step and its ranked rows.
    pub(crate) palette: Palette,
    pub(crate) palette_view: PaletteView,
    /// Quick Open's input and list scroll; its state is `model.quick_open`.
    pub(crate) quick_open_view: QuickOpenView,
    /// The Code page's scrolls; its state is `model.code`.
    pub(crate) code_view: CodeView,
    /// The text search page's boxes and scroll; its state is `model.text_search`.
    pub(crate) search_view: SearchView,
    /// The create-worktree dialog, while it is open.
    pub(crate) worktree_dialog: Option<WorktreeDialog>,
    /// The remove-worktree dialog, while it is open.
    pub(crate) removal_dialog: Option<RemoveDialog>,
    /// The New Workspace dialog while it is open.
    pub(crate) workspace_dialog: Option<WorkspaceDialog>,
    /// The Remove Workspace dialog while it is open.
    pub(crate) workspace_removal_dialog: Option<RemoveWorkspaceDialog>,
    /// The prune dialog, while it is open.
    pub(crate) prune_dialog: Option<PruneDialog>,
    /// The new-branch dialog, while it is open.
    pub(crate) new_branch_dialog: Option<NewBranchDialog>,
    /// The History scope pill's menu is open.
    pub(crate) history_scope_menu: bool,
    /// The stash dialog, while it is open (B2).
    pub(crate) new_stash_dialog: Option<NewStashDialog>,
    /// The comment box under the diff, while it is open.
    pub(crate) review_box: Option<crate::shell_review::ReviewBox>,
    /// The Review tab's filter and Review message box.
    pub(crate) review_notes: crate::shell_review_notes::ReviewNotes,
    /// The Result pane of the conflict resolver; its text is the resolver's result (C3b).
    pub(crate) conflict_result: Entity<TextArea>,
    /// The delete-branch dialog, while it is open.
    pub(crate) delete_dialog: Option<DeleteDialog>,
    /// The discard dialog, while it is open.
    pub(crate) discard_dialog: Option<DiscardDialog>,
    /// The branch popover of a move, while it is open: its inputs.
    pub(crate) move_popover: Option<MovePopover>,
    /// The drop dialog of a stash, while it is open (B2).
    pub(crate) drop_stash_dialog: Option<DropStashDialog>,
    /// The message shown when a stash apply or pop, or a detached checkout, was not done.
    pub(crate) message_dialog: Option<MessageDialog>,
    /// The delete-merged-branches dialog, while it is open.
    pub(crate) merged_dialog: Option<MergedDialog>,
    /// The recent repositories, newest first, as last saved or loaded.
    pub(crate) recents: Recents,
    /// Where the list is kept; `None` when there is no home directory.
    recent_store: Option<Arc<recent::Store>>,
    /// Numbers the saves so an older one never lands after a newer one.
    recent_generation: u64,
    /// The app's preferences file; `None` when there is no home directory.
    settings_store: Option<Arc<app_settings::Store>>,
    settings_generation: u64,
    /// The open that starts the window, until it succeeds or fails.
    pub(crate) startup: Option<Startup>,
    /// Set while the window shows the welcome screen instead of a repository.
    pub(crate) welcome: Option<Welcome>,
    /// Asks the watcher for a refresh when the window gains focus.
    watch: WatchHandle,
    _subscriptions: Vec<Subscription>,
}

/// Whether the event ends a remote operation (a fetch, a pull or a push) that the model owns.
fn is_remote_end(event: &Event, model: &Model) -> bool {
    matches!(
        event,
        Event::OperationChanged { id, state, .. }
            if state.is_terminal() && model.remote.owns(*id)
    )
}

impl StatusView {
    /// Opens `path` in the engine. Events are streamed into the view from a
    /// task on the UI thread; the subscription is made before the command so
    /// no event is missed.
    #[allow(clippy::too_many_lines)] // the window's whole initial state
    pub fn new(
        engine: EngineHandle,
        command_log: CommandLog,
        watch: (WatchHandle, Notices),
        start: StartPath,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (watch, notices) = watch;
        let events = engine.subscribe();
        cx.spawn_in(window, async move |this, cx| {
            while let Ok(event) = events.recv().await {
                if this
                    .update_in(cx, |view, window, cx| view.on_event(event, window, cx))
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        Self::follow_command_log(&command_log, cx);
        Self::follow_watch(notices, cx);
        Self::follow_background_fetch(cx);
        let may_fall_back = !start.from_argument;
        // The preferences are read where the window starts, so a repository's own `gitmaster.*`
        // keys override the global ones for it.
        let start_dir = std::path::PathBuf::from(&start.path);
        let open = engine.dispatch(CommandKind::OpenRepo { path: start.path });
        theme::follow(window.appearance());
        crate::kit_theme::apply(cx);
        let list_focus = cx.focus_handle();
        list_focus.focus(window, cx);
        let code_focus = cx.focus_handle();
        let recent_store = recent::default_file().map(|file| Arc::new(recent::Store::new(file)));
        let recents = recent_store.as_ref().map_or_default(|store| store.load());
        let project_menu = ProjectMenu::default();
        let branch_menu = BranchMenu::new(window, cx);
        let member_filter = cx.new(|cx| TextArea::new("Filter branches", cx).with_lines(1, 1));
        let font_filter = cx.new(|cx| TextArea::new("Search fonts", cx).with_lines(1, 1));
        let search_query =
            cx.new(|cx| TextArea::new("Search the text of the files", cx).with_lines(1, 1));
        let search_paths = cx.new(|cx| {
            TextArea::new("Files to search: src crates/ui !docs  (empty: all)", cx).with_lines(1, 1)
        });
        let sidebar_input = cx.new(|cx| TextArea::new("Filter", cx).with_lines(1, 1).in_field());
        let compare_from =
            cx.new(|cx| TextArea::new("Older revision, such as v1.4.0", cx).with_lines(1, 1));
        let compare_to =
            cx.new(|cx| TextArea::new("Newer revision, such as HEAD", cx).with_lines(1, 1));
        let composer = cx.new(Composer::new);
        let review_notes = crate::shell_review_notes::ReviewNotes::new(cx);
        let diff_pane = cx.new(|cx| {
            let mut pane = DiffPane::new(cx);
            pane.hide_layout_switch();
            pane
        });
        let commit_diff_pane = cx.new(DiffPane::read_only);
        let compare_diff_pane = cx.new(|cx| {
            let mut pane = DiffPane::read_only(cx);
            pane.hide_layout_switch();
            pane
        });
        let conflict_result = cx.new(|cx| {
            TextArea::new("Result", cx)
                .with_lines(24, usize::MAX)
                .with_style(TextStyle {
                    mono: true,
                    ..TextStyle::default()
                })
        });
        // The saved preferences are read here, before the first frame, so the
        // commit diff opens in the layout the user last chose.
        let settings_store =
            app_settings::default_file().map(|file| Arc::new(app_settings::Store::new(file)));
        let settings = settings_store
            .as_ref()
            .map_or_default(|store| store.load(&start_dir));
        theme::set_code_font_choice(settings.code_font.clone());
        let avatars = Avatars::new(
            settings_store
                .as_ref()
                .and_then(|store| store.dir())
                .map(|dir| dir.join("avatars")),
            settings.author_pictures,
        );
        let commit_texts = CommitTexts::new(avatars, cx);
        // Both diffs open in the saved layout.
        diff_pane.update(cx, |pane, cx| pane.set_layout(settings.diff_layout, cx));
        commit_diff_pane.update(cx, |pane, cx| pane.set_layout(settings.diff_layout, cx));
        compare_diff_pane.update(cx, |pane, cx| pane.set_layout(settings.diff_layout, cx));
        let mut subscriptions = vec![
            cx.observe(&member_filter, |this, _, cx| {
                this.on_member_filter_changed(cx);
            }),
            cx.subscribe_in(
                &member_filter,
                window,
                |this, _, event: &TextAreaEvent, window, cx| {
                    if *event == TextAreaEvent::Cancel {
                        this.on_member_filter_cancel(window, cx);
                    }
                },
            ),
            cx.observe(&font_filter, |this, _, cx| {
                this.on_font_filter_changed(cx);
            }),
            cx.subscribe_in(
                &font_filter,
                window,
                |this, _, event: &TextAreaEvent, window, cx| {
                    if *event == TextAreaEvent::Cancel {
                        this.on_font_filter_cancel(window, cx);
                    }
                },
            ),
            cx.observe(&conflict_result, |this, _, cx| {
                this.on_conflict_result_changed(cx);
            }),
            cx.subscribe_in(
                &composer,
                window,
                |this, _, event: &ComposerEvent, window, cx| {
                    this.on_composer_event(*event, window, cx);
                },
            ),
            cx.subscribe_in(
                &diff_pane,
                window,
                |this, _, event: &DiffPaneEvent, window, cx| {
                    this.on_diff_pane_event(event, window, cx);
                },
            ),
            cx.subscribe_in(
                &commit_diff_pane,
                window,
                |this, _, event: &DiffPaneEvent, window, cx| {
                    this.on_diff_pane_event(event, window, cx);
                },
            ),
            // Escape in the compare diff closes its file; the history's close is for its own pane.
            cx.subscribe_in(
                &compare_diff_pane,
                window,
                |this, _, event: &DiffPaneEvent, window, cx| match event {
                    DiffPaneEvent::LeaveCommit => this.close_compare_file(cx),
                    other => this.on_diff_pane_event(other, window, cx),
                },
            ),
            // Coming back to the window is a reason to refresh; the watcher debounces it.
            cx.observe_window_activation(window, |this, window, _cx| {
                if window.is_window_active() {
                    this.watch.request();
                }
            }),
            // Also fires when the compositor answers the decoration request, so
            // the title bar appears or goes as soon as the grant is known.
            cx.observe_window_appearance(window, |_, window, cx| {
                theme::follow(window.appearance());
                crate::kit_theme::apply(cx);
                cx.notify();
            }),
        ];
        subscriptions.extend(shell_search::subscriptions(
            &search_query,
            &search_paths,
            cx,
        ));
        subscriptions.extend(shell_sidebar::subscriptions(&sidebar_input, window, cx));
        subscriptions.extend(shell_compare::subscriptions(
            &compare_from,
            &compare_to,
            window,
            cx,
        ));
        let mut model = Model::default();
        model.request_open(open);
        // The workspaces under the root are listed when the window starts.
        let listing = engine.dispatch(CommandKind::ListWorkspaces { root: None });
        model.workspaces.request(listing);
        Self {
            engine,
            command_log,
            log_open: false,
            log_scroll: ScrollHandle::new(),
            model,
            kept_views: KeptViews::default(),
            list_focus,
            code_focus,
            scroll: UniformListScrollHandle::new(),
            composer,
            diff_pane,
            commit_diff_pane,
            compare_diff_pane,
            sidebar_width: resize::SIDEBAR_DEFAULT,
            commit_texts,
            left_width: resize::LEFT_DEFAULT,
            code_tree_width: resize::CODE_TREE_DEFAULT,
            commit_height: resize::COMMIT_DEFAULT,
            pages: crate::shell_pages::PageState::default(),
            sidebar_filter: BranchFilter::default(),
            sidebar_input,
            compare_from,
            compare_to,
            settings,
            screen: Screen::default(),
            project_menu,
            branch_menu,
            member_picker: MemberPicker::new(member_filter),
            font_picker: FontPicker::new(font_filter),
            font_entries: None,
            context_menu: ContextMenu::default(),
            palette: Palette::default(),
            palette_view: PaletteView::new(window, cx),
            quick_open_view: QuickOpenView::new(window, cx),
            code_view: CodeView::new(),
            search_view: SearchView::new(search_query, search_paths),
            worktree_dialog: None,
            removal_dialog: None,
            workspace_dialog: None,
            workspace_removal_dialog: None,
            prune_dialog: None,
            new_branch_dialog: None,
            history_scope_menu: false,
            new_stash_dialog: None,
            review_box: None,
            review_notes,
            conflict_result,
            delete_dialog: None,
            discard_dialog: None,
            move_popover: None,
            drop_stash_dialog: None,
            message_dialog: None,
            merged_dialog: None,
            recents,
            recent_store,
            recent_generation: 0,
            settings_store,
            settings_generation: 0,
            startup: Some(Startup {
                id: open,
                may_fall_back,
            }),
            welcome: None,
            watch,
            _subscriptions: subscriptions,
        }
    }

    /// Fetches in the background every `BACKGROUND_FETCH` while a branch with an upstream is
    /// open and nothing remote runs (UI redesign, slice 1). Its end is not shown; a failure is
    /// in the Git log.
    fn follow_background_fetch(cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(sync_state::BACKGROUND_FETCH)
                    .await;
                if this.update(cx, StatusView::background_fetch).is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    fn background_fetch(&mut self, cx: &mut Context<Self>) {
        let due = sync_state::background_fetch_due(self.standing(), self.model.status().is_some());
        if !due || self.busy_reason().is_some() {
            return;
        }
        let id = self.engine.dispatch(CommandKind::Fetch);
        self.model.remote.begin_quiet(id);
        cx.notify();
    }

    /// Applies the watcher's notices on the UI thread: the refresh indicator
    /// and, once, the notice that watching is limited.
    fn follow_watch(notices: Notices, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            while let Some(notice) = notices.next().await {
                if this
                    .update(cx, |view, cx| view.on_watch_notice(&notice, cx))
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
    }

    fn on_watch_notice(&mut self, notice: &Notice, cx: &mut Context<Self>) {
        match notice {
            Notice::Refreshing(id) => self.start_refresh_indicator(*id, cx),
            Notice::Degraded { .. } => self.notify_user(WATCH_LIMITED, cx),
            Notice::Watching { .. } => {}
        }
    }

    /// Tracks a refresh and shows "Updating…" only if it outlasts `UPDATING_DELAY`.
    fn start_refresh_indicator(&mut self, id: OperationId, cx: &mut Context<Self>) {
        if !self.model.begin_refresh(id) {
            return;
        }
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(UPDATING_DELAY).await;
            let _ = this.update(cx, |view, cx| {
                if view.model.refresh_is_slow(id) {
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Repaints when the adapter records a command, and keeps an open panel
    /// scrolled to the newest one.
    fn follow_command_log(log: &CommandLog, cx: &mut Context<Self>) {
        let changes = log.changes();
        cx.spawn(async move |this, cx| {
            while changes.recv().await.is_ok() {
                if this.update(cx, Self::on_command_logged).is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    fn on_event(&mut self, event: Event, window: &mut Window, cx: &mut Context<Self>) {
        let reload = matches!(event, Event::StatusLoaded { .. });
        let listed = matches!(event, Event::BranchesLoaded { .. });
        let stashes_listed = matches!(event, Event::StashesListed { .. });
        let stash_stale = stashes::is_stale_refusal(&event);
        let committed = matches!(event, Event::Committed { .. });
        let detail_loaded = matches!(event, Event::CommitDetailLoaded { .. });
        let file_event = is_file_event(&event);
        let remote_ended = is_remote_end(&event, &self.model);
        let head_before = self.head_name();
        let failed_start = self.take_settled_startup(&event);
        // A member's files come after the workspace's status; a selection they move is shown.
        let members_loaded = matches!(event, Event::MemberStatusesLoaded { .. });
        self.settle_review_box(&event, window, cx);
        let selected_before = self.model.selected_path().map(str::to_owned);
        let shown = self.model.apply(event);
        if members_loaded && self.model.selected_path() != selected_before.as_deref() {
            self.load_selected(cx);
        }
        // A read that opened the resolver shows its page.
        if self.model.take_conflict_opened().is_some() {
            self.show_conflicts(cx);
        }
        self.reread_forgotten_conflict();
        if stash_stale {
            self.request_stash_list();
        }
        if detail_loaded {
            self.show_commit_texts(cx);
        }
        if file_event {
            self.after_file_event(cx);
        }
        self.show_fresh_commit_stacks(window, cx);
        self.follow_review_jump(window, cx);
        self.show_fresh_compare_stack(window, cx);
        self.settle_dialogs(window, cx);
        // On the welcome screen the error belongs to the screen, not the status bar.
        if let Some(welcome) = self.welcome.as_mut()
            && let Some(error) = self.model.error.take()
        {
            welcome.error = Some(error);
        }
        if committed {
            self.composer.update(cx, |composer, cx| composer.clear(cx));
            Self::expire_notice_later(self.model.notice_generation(), cx);
        }
        if remote_ended {
            Self::expire_notice_later(self.model.notice_generation(), cx);
        }
        if let Some(switched) = self.model.take_switched() {
            self.welcome = None;
            self.on_switched(switched, window, cx);
        }
        if let Some(startup) = failed_start {
            self.on_start_failed(startup, cx);
        }
        if let Some(diffs) = shown {
            self.show_diffs(diffs.unstaged, diffs.staged, cx);
        }
        self.sync_review(cx);
        // The palette's offers come from the status and the branch listings.
        if self.palette.open && (reload || listed || stashes_listed) {
            self.refresh_palette(cx);
        }
        if reload {
            self.after_status(head_before.as_deref(), cx);
        }
        // The watcher refreshes the status when HEAD or a ref moves; the open
        // history re-reads its top then, so an outside commit shows up.
        self.follow_history(reload);
        // The Stashes page reads its list again after every status refresh (B2). A
        // repository open ends with a status too, so it reads the list then.
        if reload && self.screen == Screen::Stashes {
            self.request_stash_list();
        }
        // The Reflog page reads its first page again after every status refresh too (B3).
        if reload && self.screen == Screen::Reflog {
            self.request_reflog_top();
        }
        cx.notify();
    }

    /// Shows the commit stack each page's read has just filled, in the commit diff pane.
    fn show_fresh_commit_stacks(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for page in [CommitPage::History, CommitPage::Stashes, CommitPage::Reflog] {
            if let Some(fresh) = self.model.commit_stack_mut(page).take_fresh() {
                self.commit_diff_pane.update(cx, |pane, cx| {
                    pane.show_stack(
                        fresh.files,
                        fresh.more,
                        fresh.diffs,
                        fresh.focus,
                        window,
                        cx,
                    );
                });
            }
        }
    }

    /// The Branch and Compare tabs' stacked diff: the request a range read asked for is sent, and
    /// the diffs that arrived are shown in the compare pane.
    fn show_fresh_compare_stack(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(request) = self.model.compare.take_stack_request() {
            let id = self.engine.dispatch(CommandKind::LoadRevisionStack {
                base: request.base,
                tip: request.tip,
                files: request.files.clone(),
            });
            self.model
                .compare_stack
                .request(id, 0, request.files, request.more);
        }
        if let Some(fresh) = self.model.compare_stack.take_fresh() {
            self.compare_diff_pane.update(cx, |pane, cx| {
                pane.show_stack(
                    fresh.files,
                    fresh.more,
                    fresh.diffs,
                    fresh.focus,
                    window,
                    cx,
                );
            });
        }
    }

    /// Opens the worktree or workspace dialog an action asked for.
    fn open_folder_effect(&mut self, effect: Effect, window: &mut Window, cx: &mut Context<Self>) {
        match effect {
            Effect::OpenWorktreeDialog { branch } => {
                self.open_worktree_dialog(branch.as_deref(), window, cx);
            }
            Effect::OpenRemoveDialog(path) => self.open_remove_dialog(&path, window, cx),
            Effect::OpenPruneDialog => self.open_prune_dialog(cx),
            Effect::OpenWorkspaceDialog => self.open_workspace_dialog(window, cx),
            Effect::OpenRemoveWorkspaceDialog(path) => {
                self.open_remove_workspace_dialog(&path, window, cx);
            }
            Effect::OpenRemoveMemberDialog(member) => {
                self.open_remove_member_dialog(&member, window, cx);
            }
            Effect::OpenAddMembersDialog(path) => self.open_add_members_dialog(&path, window, cx),
            _ => {}
        }
    }

    /// Shows the outcome of each dialog's operation that the model settled.
    fn settle_dialogs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(outcome) = self.model.creating.take() {
            self.on_worktree_created(outcome, window, cx);
        }
        if let Some(outcome) = self.model.removal.take_outcome() {
            self.on_worktree_removal_settled(outcome, window, cx);
        }
        if let Some(outcome) = self.model.workspace_making.take() {
            self.on_workspace_created(outcome, window, cx);
        }
        if let Some(outcome) = self.model.workspace_removal.take_outcome() {
            self.on_workspace_removal_settled(outcome, window, cx);
        }
        self.request_members();
        if let Some(suggestion) = self.model.workspace_clone.take_suggestion() {
            self.on_clone_suggested(suggestion, cx);
        }
        if let Some(outcome) = self.model.workspace_clone.take_outcome() {
            self.on_repository_cloned(outcome, window, cx);
        }
        if let Some(outcome) = self.model.pruning.take_outcome() {
            self.on_worktrees_pruned(outcome, window, cx);
        }
        if let Some(outcome) = self.model.branch_create.take() {
            self.on_branch_created(outcome, window, cx);
        }
        if let Some(outcome) = self.model.branch_delete.take() {
            self.on_branch_delete_settled(outcome, window, cx);
        }
        self.sync_move_popover(window, cx);
        if let Some(outcome) = self.model.discarding.take() {
            self.on_file_discard_settled(outcome, window, cx);
        }
        if let Some(outcome) = self.model.merging.take_outcome() {
            self.on_merged_settled(outcome, window, cx);
        }
        if let Some(outcome) = self.model.stash_create.take() {
            self.on_stash_created(outcome, window, cx);
        }
        if let Some(outcome) = self.model.stash_apply.take() {
            self.on_stash_applied(outcome, window, cx);
        }
        if let Some(outcome) = self.model.stash_drop.take() {
            self.on_stash_dropped(outcome, window, cx);
        }
        if let Some(outcome) = self.model.reflog_checkout.take() {
            self.on_reflog_checkout_settled(outcome, window, cx);
        }
        if let Some(outcome) = self.model.member_switch.take() {
            self.on_member_switch_settled(outcome, cx);
        }
    }

    /// The row under the top bar: the sidebar and the page the screen names.
    fn main_area(
        &self,
        sidebar_width: f32,
        left_width: f32,
        commit_height: f32,
        cx: &mut Context<Self>,
    ) -> Div {
        div()
            .flex_1()
            .min_h(px(0.))
            .flex()
            .flex_row()
            .child(self.sidebar(sidebar_width, cx))
            .child(self.page_frame(left_width, commit_height, cx))
    }

    /// The page beside the sidebar: on `panel`, its top-left corner rounded, so the
    /// sidebar reads as the ground the page sits on, as the layout board has it.
    fn page_frame(&self, left_width: f32, commit_height: f32, cx: &mut Context<Self>) -> Div {
        div()
            .flex_1()
            .min_w(px(0.))
            .min_h(px(0.))
            .flex()
            .flex_row()
            .bg(theme::panel())
            .border_l_1()
            .border_color(theme::hairline())
            .children(
                (self.screen == Screen::WorkingCopy)
                    .then(|| self.changes_page(left_width, commit_height, cx)),
            )
            .children((self.screen == Screen::History).then(|| self.history_page(cx)))
            .children((self.screen == Screen::Code).then(|| self.code_page(cx)))
            .children((self.screen == Screen::Search).then(|| self.search_page(cx)))
            .children((self.screen == Screen::Stashes).then(|| self.stashes_page(cx)))
            .children((self.screen == Screen::Reflog).then(|| self.reflog_page(cx)))
            .children((self.screen == Screen::Conflicts).then(|| self.conflicts_page(cx)))
            .children((self.screen == Screen::Members).then(|| self.members_page(cx)))
            .children((self.screen == Screen::Settings).then(|| self.settings_page(cx)))
            .children(self.repo_page(cx))
    }

    pub(crate) fn head_name(&self) -> Option<String> {
        self.model
            .status()
            .and_then(|status| status.branch.head.clone())
    }

    /// Asks for the branch list the sidebar draws. Not while the picker waits
    /// for its own: a newer request would make that reply stale.
    pub(crate) fn request_branch_list(&mut self) {
        if self.branch_menu.open {
            return;
        }
        let id = self.engine.dispatch(CommandKind::ListBranches);
        self.model.branches.request(id);
    }

    /// What every status refresh asks for again: the submodules, the branch list when HEAD moved
    /// (the tree marks the new branch), and the diff.
    fn after_status(&mut self, head_before: Option<&str>, cx: &mut Context<Self>) {
        self.request_submodules();
        // Review comments are placed in the working tree, and an agent writes them from its
        // shell: the watcher's refresh after either brings them here.
        self.engine.dispatch(CommandKind::ListReviewComments);
        if !self.model.is_opening() {
            self.engine.dispatch(CommandKind::LoadChangeStats);
        }
        if self.head_name().as_deref() != head_before {
            self.request_branch_list();
        }
        self.load_selected(cx);
        // The Branch and Compare tabs follow the repository: a commit, a fetch or a checkout.
        self.read_changes_tab(cx);
    }

    /// A successful open replaced the repository: the view state of the old
    /// one goes, and the new root joins the recent list. The view of the root left is
    /// kept, and the view kept for the root opened comes back.
    fn on_switched(&mut self, switched: Switched, window: &mut Window, cx: &mut Context<Self>) {
        self.model.commit_stack.close();
        self.model.stash_stack.close();
        self.model.reflog_stack.close();
        // Read before the composer is cleared. A folder that is gone is not kept.
        if let Some((left_root, selected_path)) = switched.left.clone()
            && Path::new(&left_root).is_dir()
        {
            let view = KeptView {
                screen: self.screen,
                selected_path,
                commit_draft: self.composer.read(cx).text(cx),
            };
            self.kept_views.leave(left_root, view);
        }
        let kept = if switched.same_root {
            None
        } else {
            self.composer.update(cx, |composer, cx| composer.clear(cx));
            self.kept_views.take(&switched.root)
        };
        self.show_diffs(None, None, cx);
        self.scroll.scroll_to_item(0, gpui::ScrollStrategy::Top);
        self.model.branches.clear();
        self.request_branch_list();
        if let Some(view) = kept {
            self.restore_view(view, window, cx);
        } else {
            if self.screen == Screen::History {
                self.refresh_history();
            }
            if self.screen == Screen::Code {
                self.show_code(cx);
            }
        }
        // The boxes of the search belong to the repository left behind.
        for area in [&self.search_view.query, &self.search_view.paths] {
            area.update(cx, |area, cx| area.set_text("", cx));
        }
        self.remember(PathBuf::from(switched.root), cx);
    }

    /// Brings back the view kept for the root just opened: its page, the commit message
    /// draft, and the selected file when the status still lists it. The switch happens
    /// when the status arrives, so the status is already the new one here; a file it
    /// does not list stays unselected.
    fn restore_view(&mut self, view: KeptView, window: &mut Window, cx: &mut Context<Self>) {
        self.show_screen(view.screen, window, cx);
        self.composer
            .update(cx, |composer, cx| composer.set_text(&view.commit_draft, cx));
        if let Some(path) = view.selected_path
            && self.model.select_path(&path)
        {
            self.load_selected(cx);
        }
    }

    /// Shows `screen` with the same method its sidebar entry or palette action uses, so
    /// the page loads its data.
    fn show_screen(&mut self, screen: Screen, window: &mut Window, cx: &mut Context<Self>) {
        match screen {
            Screen::History => self.show_history(cx),
            Screen::Code => self.show_code(cx),
            Screen::Search => self.show_search(window, cx),
            Screen::Stashes => self.show_stashes(cx),
            Screen::Reflog => self.show_reflog(cx),
            Screen::Members => self.show_members(cx),
            Screen::Settings => self.show_settings(cx),
            Screen::Branches => self.show_page(crate::sidebar_nav::Repo::Branches, cx),
            Screen::Worktrees => self.show_page(crate::sidebar_nav::Repo::Worktrees, cx),
            Screen::Workspaces => self.show_page(crate::sidebar_nav::Repo::Workspaces, cx),
            // The resolver belongs to the repository left, so its page is not brought back.
            Screen::WorkingCopy | Screen::Conflicts => self.show_working_copy(cx),
        }
    }

    /// Opens the history page and asks for the commits of HEAD. The Stashes
    /// page's stacked diff closes, since the diff pane is shared.
    pub(crate) fn show_history(&mut self, cx: &mut Context<Self>) {
        self.screen = Screen::History;
        self.model.stash_stack.close();
        self.model.reflog_stack.close();
        self.show_commit_texts(cx);
        self.refresh_history();
        cx.notify();
    }

    /// Shows the Working Copy again; the history listing is kept for the next visit.
    pub(crate) fn show_working_copy(&mut self, cx: &mut Context<Self>) {
        self.screen = Screen::WorkingCopy;
        cx.notify();
    }

    /// Shows the Changes page on `tab` and reads what the tab shows. A change of tab
    /// drops the stacked diff of the old one and closes the Base picker.
    pub(crate) fn show_changes_tab(&mut self, tab: ChangesTab, cx: &mut Context<Self>) {
        let previous = self.model.compare.tab;
        if tab != previous {
            self.model.compare.forget_stack();
            self.model.compare_stack.close();
        }
        self.model.compare.set_tab(tab);
        self.screen = Screen::WorkingCopy;
        if tab == ChangesTab::Compare {
            self.prepare_compare_fields(cx);
            if previous != ChangesTab::Compare {
                // The tags are listed once per opening of the tab, for the suggestions.
                let id = self.engine.dispatch(CommandKind::ListTags);
                self.model.request_tags(id);
            }
        }
        self.read_changes_tab(cx);
        cx.notify();
    }

    /// Asks the engine for the read the shown tab needs: the Branch tab's range, or the
    /// Compare tab's once both fields are filled. Uncommitted reads nothing here. A read already in
    /// flight is superseded by the engine, so a new one is sent without checking.
    pub(crate) fn read_changes_tab(&mut self, cx: &mut Context<Self>) {
        let Some(kind) = self.model.compare.active_command() else {
            return;
        };
        let id = self.engine.dispatch(kind);
        match self.model.compare.tab {
            ChangesTab::Branch => self.model.request_branch_view(id),
            ChangesTab::Compare => self.model.request_compare_view(id),
            ChangesTab::Uncommitted | ChangesTab::Review => {}
        }
        cx.notify();
    }

    /// Asks for the first page of the scope to read now. A list already
    /// shown stays until the answer comes.
    pub(crate) fn refresh_history(&mut self) {
        let scope = self.model.history_scope.effective();
        let id = self.engine.dispatch(CommandKind::LoadHistory { scope });
        self.model.history.request_top(id);
    }

    /// Reads the History list again when it is open and a status refresh came.
    fn follow_history(&mut self, reload: bool) {
        if reload && self.screen == Screen::History && self.model.history.can_refresh() {
            self.refresh_history();
        }
    }

    /// Shows the history of `scope`, chosen in the pill's menu or by a click on a
    /// sidebar branch on the History page.
    pub(crate) fn choose_history_scope(&mut self, scope: HistoryScope, cx: &mut Context<Self>) {
        self.history_scope_menu = false;
        self.model.history_scope.choose(scope);
        self.refresh_history();
        cx.notify();
    }

    /// Asks for the page after the last commit listed, when there is one to ask for.
    pub(crate) fn request_history_page(&mut self) {
        if !self.model.history.can_page() {
            return;
        }
        let Some(after) = self.model.history.last_oid().map(str::to_owned) else {
            return;
        };
        let id = self.engine.dispatch(CommandKind::LoadHistoryPage { after });
        self.model.history.request_page(id);
    }

    /// Saves the commit diff's layout in the background. The choice takes
    /// effect on screen before `~/.gitconfig` is written.
    pub(crate) fn save_layout(&mut self, layout: Layout, cx: &mut Context<Self>) {
        self.settings.diff_layout = layout;
        self.save_settings(cx);
    }

    /// Writes the preferences in the background, as the generation after the last save.
    pub(crate) fn save_settings(&mut self, cx: &mut Context<Self>) {
        let Some(store) = self.settings_store.clone() else {
            return;
        };
        self.settings_generation += 1;
        let generation = self.settings_generation;
        let settings = self.settings.clone();
        cx.background_spawn(async move {
            if let Err(error) = store.save(&settings, generation) {
                eprintln!("gitmaster: could not save the settings: {error}");
            }
        })
        .detach();
    }

    /// Puts `root` first in the recent list and saves the list in the background.
    fn remember(&mut self, root: PathBuf, cx: &mut Context<Self>) {
        self.recents.push(root);
        let Some(store) = self.recent_store.clone() else {
            return;
        };
        self.recent_generation += 1;
        let generation = self.recent_generation;
        let recents = self.recents.clone();
        cx.background_spawn(async move {
            if let Err(error) = store.save(&recents, generation) {
                eprintln!("gitmaster: could not save the recent repositories: {error}");
            }
        })
        .detach();
    }

    fn on_composer_event(
        &mut self,
        event: ComposerEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            ComposerEvent::CommitRequested => {
                self.run_action(Action::Commit, &Args::None, window, cx);
            }
        }
    }

    fn on_diff_pane_event(
        &mut self,
        event: &DiffPaneEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            DiffPaneEvent::Chunk { action, args } | DiffPaneEvent::Run { action, args } => {
                self.run_action(*action, args, window, cx);
            }
            DiffPaneEvent::LeaveCommit => self.close_commit_file(cx),
            DiffPaneEvent::OpenFile { path, line } => self.view_file(path, *line, cx),
            // One layout for both diffs: the other pane follows, and the choice is saved.
            DiffPaneEvent::LayoutChosen(layout) => {
                self.diff_pane
                    .update(cx, |pane, cx| pane.set_layout(*layout, cx));
                self.commit_diff_pane
                    .update(cx, |pane, cx| pane.set_layout(*layout, cx));
                self.compare_diff_pane
                    .update(cx, |pane, cx| pane.set_layout(*layout, cx));
                self.save_layout(*layout, cx);
            }
        }
    }

    /// Reloads the staged and unstaged diffs of the selected file. The pane is
    /// cleared first only when the file changed.
    pub(crate) fn load_selected(&mut self, cx: &mut Context<Self>) {
        if self.model.is_opening() {
            return;
        }
        // A submodule row shows its commits, not a diff, so no diff is read for it.
        let Some(path) = self.model.diff_path().map(str::to_owned) else {
            self.model.forget_diffs();
            self.show_diffs(None, None, cx);
            return;
        };
        if !self.model.diffs_are_for(&path) {
            self.show_diffs(None, None, cx);
        }
        let load = |side| CommandKind::LoadDiff {
            path: path.clone(),
            side,
        };
        let unstaged = self.engine.dispatch(load(DiffSide::Unstaged));
        let staged = self.engine.dispatch(load(DiffSide::Staged));
        self.model.expect_diffs(path, unstaged, staged);
    }

    fn show_diffs(
        &self,
        unstaged: Option<FileDiff>,
        staged: Option<FileDiff>,
        cx: &mut Context<Self>,
    ) {
        let deleted = self
            .model
            .selected_entry()
            .is_some_and(|entry| gone_from_disk(entry.unstaged, entry.staged));
        self.diff_pane
            .update(cx, |pane, cx| pane.set_diffs(unstaged, staged, deleted, cx));
    }

    pub(crate) fn step_file(&mut self, down: bool, cx: &mut Context<Self>) {
        if self.model.select_file_step(down) {
            self.load_selected(cx);
        }
        self.show_uncommitted_diff();
        if let Some(row) = self.model.selected_row().and_then(|index| {
            crate::change_tree::row_of(&crate::change_tree::rows(self.model.entries()), index)
        }) {
            self.scroll.scroll_to_item(row, gpui::ScrollStrategy::Top);
        }
        cx.notify();
    }

    pub(crate) fn select_row(&mut self, row: usize, cx: &mut Context<Self>) {
        if self.model.select_row(row) {
            self.load_selected(cx);
        }
        self.show_uncommitted_diff();
        cx.notify();
    }

    /// An uncommitted file picked on the Branch scope: its diff replaces the committed one.
    fn show_uncommitted_diff(&mut self) {
        if self.model.compare.tab == ChangesTab::Branch {
            self.model.compare_stack.close();
        }
    }

    /// Space: stages the selected file, or unstages it when nothing is left unstaged.
    pub(crate) fn toggle_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self.model.selected_path().map(str::to_owned) else {
            return;
        };
        let action = self
            .model
            .entries()
            .iter()
            .find(|entry| entry.path == path)
            .map(action_registry::toggle_file_action);
        if let Some(action) = action {
            self.run_action(action, &Args::File(path), window, cx);
        }
    }

    pub(crate) fn focus_commit_message(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.composer
            .update(cx, |composer, cx| composer.focus(window, cx));
    }

    /// The one path from a run to the engine: checks the action's rule, then
    /// does what it says,. A refused run says why.
    pub(crate) fn run_action(
        &mut self,
        action: Action,
        args: &Args,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let message = self.composer.read(cx).text(cx);
        let planned = action.plan(args, &self.action_context(&message));
        match planned {
            Err(reason) => self.notify_user(reason, cx),
            Ok(Effect::Send(kinds)) => self.send_commands(action, kinds, cx),
            Ok(Effect::Copy(text)) => self.copy_text(text.clone(), &format!("Copied {text}"), cx),
            Ok(Effect::CopyMessage(text)) => self.copy_text(text, "Copied commit message", cx),
            Ok(Effect::Reveal(path)) => Self::reveal(&path, cx),
            Ok(Effect::FocusCommitMessage) => self.focus_commit_message(window, cx),
            Ok(Effect::OpenReviewComposer(purpose)) => {
                self.open_review_composer(purpose, window, cx);
            }
            Ok(Effect::OpenWorktree(path)) => self.open_worktree(&path, cx),
            Ok(Effect::OpenInNewWindow(path)) => self.open_in_new_window(&path, cx),
            Ok(
                effect @ (Effect::OpenWorktreeDialog { .. }
                | Effect::OpenRemoveDialog(_)
                | Effect::OpenPruneDialog
                | Effect::OpenWorkspaceDialog
                | Effect::OpenRemoveWorkspaceDialog(_)
                | Effect::OpenRemoveMemberDialog(_)
                | Effect::OpenAddMembersDialog(_)),
            ) => self.open_folder_effect(effect, window, cx),
            Ok(Effect::OpenNewBranchDialog { start }) => {
                self.open_new_branch_dialog(start.as_deref(), window, cx);
            }
            Ok(Effect::OpenDeleteBranchDialog(branch)) => {
                self.open_delete_branch_dialog(&branch, window, cx);
            }
            Ok(Effect::OpenMergedBranchesDialog) => self.open_merged_dialog(window, cx),
            Ok(Effect::OpenDiscardFileDialog {
                path,
                include_staged,
            }) => self.open_discard_file_dialog(&path, include_staged, window, cx),
            Ok(Effect::ShowHistory) => self.show_history(cx),
            Ok(Effect::ShowChangesTab(tab)) => self.show_changes_tab(tab, cx),
            Ok(Effect::ShowStashes) => self.show_stashes(cx),
            Ok(Effect::ShowReflog) => self.show_reflog(cx),
            Ok(Effect::OpenNewStashDialog) => self.open_new_stash_dialog(window, cx),
            Ok(Effect::OpenDropStashDialog { index, oid, label }) => {
                self.open_drop_stash_dialog(index, &oid, &label, window, cx);
            }
            Ok(Effect::OpenQuickOpen) => self.open_quick_open(window, cx),
            Ok(Effect::ShowCode) => self.show_code(cx),
            Ok(Effect::ShowSearch) => self.show_search(window, cx),
            Ok(Effect::ViewFile { path, line }) => self.view_file(&path, line, cx),
            Ok(Effect::SetAuthorPictures(on)) => self.set_author_pictures(on, cx),
            Ok(Effect::PickMoveTarget {
                action: target,
                path,
            }) => self.pick_move_target(target, &path, window, cx),
            Ok(Effect::MoveFileTo { path, target }) => {
                self.move_file_to(&path, target, window, cx);
            }
            Ok(Effect::ShowMembers) => self.show_members(cx),
            Ok(Effect::ShowSettings) => self.show_settings(cx),
            Ok(Effect::ShowPage(repo)) => self.show_page(repo, cx),
            Ok(Effect::CopyReview) => self.copy_review(cx),
            Ok(Effect::OpenMemberBranchPicker(member)) => {
                self.open_member_branch_picker(&member, window, cx);
            }
        }
        cx.notify();
    }

    /// Sends the engine commands of a run, in order, all as the human, and tracks
    /// the ones whose outcome the window shows: an apply or a pop, a checkout, a
    /// remote operation, a detached checkout and a refresh.
    fn send_commands(&mut self, action: Action, kinds: Vec<CommandKind>, cx: &mut Context<Self>) {
        if action == Action::Refresh {
            self.request_branch_list();
        }
        for kind in kinds {
            let applying = stash_apply::tracked(&kind);
            let detached = reflog::checkout_target(&kind).map(str::to_owned);
            let checkout = matches!(kind, CommandKind::Checkout { .. });
            let refresh = matches!(kind, CommandKind::RefreshStatus);
            let review = matches!(kind, CommandKind::ResolveReviewComment { .. });
            let remote = matches!(
                kind,
                CommandKind::Fetch | CommandKind::Pull | CommandKind::PushWithLease
            );
            let id = self.engine.dispatch(kind);
            if let Some((apply, index)) = applying {
                self.model.stash_apply.start(id, apply, index);
            }
            if let Some(oid) = detached {
                self.model.reflog_checkout.start(id, &oid);
            }
            if checkout {
                self.model.branches.begin_checkout(id);
            }
            if remote {
                self.model.remote.begin(id, action);
            }
            if refresh {
                self.start_refresh_indicator(id, cx);
            }
            if review {
                self.model.review.wrote(id);
            }
        }
    }

    /// Opens `path` in the file manager.
    fn reveal(path: &std::path::Path, cx: &mut Context<Self>) {
        cx.reveal_path(path);
    }

    /// Copy Branch Name on the checked-out branch: the `⌥⌘C` shortcut.
    pub(crate) fn copy_current_branch(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let head = self
            .model
            .status()
            .and_then(|status| status.branch.head.clone());
        match head {
            Some(name) => self.run_action(Action::CopyBranchName, &Args::Branch(name), window, cx),
            None => self.notify_user("HEAD is detached: there is no branch name to copy.", cx),
        }
    }

    /// What the registry's rules read, for a run made now.
    pub(crate) fn action_context<'a>(&'a self, message: &'a str) -> ActionContext<'a> {
        ActionContext {
            repo_open: self.model.status().is_some(),
            members: self.model.members.listed(),
            review: self.model.review.threads(),
            selected_file: self.model.selected_path(),
            submodules: Some(&self.model.submodules),
            busy: self.busy_reason(),
            remote_running: self.model.remote.in_flight().is_some(),
            entries: self.model.entries(),
            staged_count: self.model.commit_staged_count(),
            commit_member: self.model.commit_member(),
            message,
            current_branch: self
                .model
                .status()
                .and_then(|status| status.branch.head.as_deref()),
            root: self.model.status().map(|status| status.root.as_str()),
            worktrees: &self.model.worktrees,
            workspaces: self.model.workspaces.workspaces(),
            author_pictures: crate::action_registry::AuthorPictures::from_on(
                self.settings.author_pictures,
            ),
            stashes: self
                .model
                .stashes
                .is_loaded()
                .then(|| self.model.stashes.entries()),
        }
    }

    /// Puts `text` on the clipboard and says `notice`.
    fn copy_text(&mut self, text: String, notice: &str, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.notify_user(notice, cx);
    }

    pub(crate) fn notify_user(&mut self, text: &str, cx: &mut Context<Self>) {
        let generation = self.model.set_notice(text.to_owned());
        Self::expire_notice_later(generation, cx);
        cx.notify();
    }

    /// Why a repository change must wait: an open or a checkout is in flight.
    /// Changes would run against the repository being left, the one being
    /// opened, or a branch that is about to change.
    pub(crate) fn busy_reason(&self) -> Option<Reason> {
        if self.model.is_opening() {
            Some("Wait for the repository to open.")
        } else if self.model.branches.checkout_in_flight() {
            Some("Wait for the branch checkout to finish.")
        } else {
            None
        }
    }

    fn expire_notice_later(generation: u64, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(NOTICE_TIME).await;
            let _ = this.update(cx, |view, cx| {
                view.model.expire_notice(generation);
                cx.notify();
            });
        })
        .detach();
    }

    /// Tab and shift-Tab: list, then diff pane, then composer.
    fn cycle_focus(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        // The Branch and Compare tabs have no composer: the list and the diff take turns.
        if self.screen == Screen::WorkingCopy
            && matches!(
                self.model.compare.tab,
                ChangesTab::Branch | ChangesTab::Compare
            )
        {
            if self.list_focus.is_focused(window) {
                let handle = self.compare_diff_pane.read(cx).focus_handle();
                window.focus(&handle, cx);
            } else {
                self.list_focus.focus(window, cx);
            }
            cx.notify();
            return;
        }
        let in_list = self.list_focus.is_focused(window);
        let in_composer = self.composer.read(cx).focus_handle(cx).is_focused(window);
        let current = if in_list {
            0
        } else if in_composer {
            2
        } else {
            1
        };
        let next = if forward {
            (current + 1) % 3
        } else {
            (current + 2) % 3
        };
        match next {
            0 => self.list_focus.focus(window, cx),
            1 => {
                let handle = self.diff_pane.read(cx).focus_handle();
                window.focus(&handle, cx);
            }
            _ => self
                .composer
                .update(cx, |composer, cx| composer.focus(window, cx)),
        }
        cx.notify();
    }

    fn top_bar(&self, window: &Window, cx: &Context<Self>) -> Div {
        window_chrome::header_bar(window)
            .h(title_bar::HEIGHT)
            .child(window_chrome::no_drag_shrinking(self.title_block(cx)))
            .child(window_chrome::no_drag(Self::search_pill(cx)).flex_1())
            .child(Self::title_end(""))
            .children(
                window_chrome::draws_frame(window).then(|| window_chrome::window_controls(window)),
            )
    }

    #[allow(clippy::too_many_lines)] // the status bar items
    fn status_bar(&self, window: &Window, cx: &Context<Self>) -> Div {
        let muted = theme::muted();
        let corners = window_chrome::inner_radii(window);
        let (message, colour, tint) = match (&self.model.error, &self.model.notice) {
            (Some(error), _) => (error.clone(), theme::removed_fg(), theme::removed_bg()),
            (None, Some(notice)) => (notice.clone(), theme::warn_fg(), theme::warn_bg()),
            (None, None) => (String::new(), muted, theme::panel()),
        };
        let offer = if self.model.error.is_none() {
            self.open_worktree_offer(cx)
        } else {
            None
        };
        let notice_icon = match &self.model.error {
            None => self.model.notice_icon,
            Some(_) => None,
        };
        let (head, ahead, behind) = self.model.status().map_or((None, 0, 0), |status| {
            (
                status.branch.head.clone(),
                status.branch.ahead,
                status.branch.behind,
            )
        });
        let progress = match self.model.remote.in_flight() {
            Some(Action::Fetch) => "Fetching…",
            Some(Action::Pull) => "Pulling…",
            Some(_) => "Pushing…",
            None if self.model.loading => "Loading…",
            None if self.model.updating() => "Updating…",
            None => "",
        };
        let changed = self.model.entry_count();
        let fetched = self.model.remote.fetched_ago().map(|ago| {
            let minutes = ago.as_secs() / 60;
            if minutes == 0 {
                "· fetched just now".to_owned()
            } else {
                format!("· fetched {minutes} min ago")
            }
        });
        let worktrees_line = (self.screen == Screen::Worktrees).then(|| self.worktrees_status());
        let state = div()
            .flex_none()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(6.))
            .children(head)
            .child(match worktrees_line {
                Some(line) => format!("· {line}"),
                None => format!("· {changed} uncommitted"),
            })
            .children((ahead > 0 || behind > 0).then(|| {
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(2.))
                    .child(icon::view(Icon::ArrowUp, px(11.), muted))
                    .child(ahead.to_string())
                    .child(icon::view(Icon::ArrowDown, px(11.), muted))
                    .child(behind.to_string())
            }))
            .children(fetched.filter(|_| progress.is_empty()))
            .children((!progress.is_empty()).then(|| format!("· {progress}")));
        div()
            .h(px(22.))
            .px_3()
            .flex()
            .flex_row()
            .items_center()
            .gap_4()
            .rounded_bl(corners.bottom_left)
            .rounded_br(corners.bottom_right)
            .text_xs()
            .text_color(muted)
            // A long message is cut at the end, so the log button stays on the bar.
            .when(!message.is_empty() || offer.is_some(), |bar| {
                bar.child(
                    div()
                        .flex_none()
                        .max_w(px(NOTICE_WIDTH))
                        .px_2()
                        .rounded_sm()
                        .bg(tint)
                        .text_color(colour)
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_1()
                        .children(notice_icon.map(|icon| icon::view(icon, icon::SMALL, colour)))
                        .child(
                            div()
                                .min_w(px(0.))
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .child(message),
                        )
                        .children(offer),
                )
            })
            .child(state)
            .child(div().flex_1())
            .child(Self::key_legend(self.screen))
            .child(self.command_log_button(cx))
    }

    /// The keys that work on the page, at the right of the status bar.
    fn key_legend(screen: Screen) -> Div {
        let entries: &[(&str, &str)] = match screen {
            Screen::WorkingCopy => &[("⌘K", "palette"), ("⌘↵", "commit")],
            _ => &[("⌘K", "palette")],
        };
        div()
            .flex_none()
            .flex()
            .flex_row()
            .items_center()
            .gap_3()
            .children(entries.iter().map(|(keys, what)| {
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_1()
                    .child(crate::components::keys(keys))
                    .child(*what)
            }))
    }
}

impl StatusView {
    /// The stored sizes of the sidebar, the left column and the commit area,
    /// clamped again at each frame: a window resized after a drag may have moved
    /// the limits. The left column is fitted beside the sidebar's clamped width,
    /// so the main area keeps its room.
    fn fitted_sizes(&self, window: &Window) -> (f32, f32, f32) {
        let viewport = window.viewport_size();
        let sidebar_width = resize::SIDEBAR.clamp(self.sidebar_width, f32::from(viewport.width));
        let left_width =
            resize::left_beside_sidebar(self.left_width, sidebar_width, f32::from(viewport.width));
        let commit_height = resize::COMMIT.clamp(self.commit_height, f32::from(viewport.height));
        (sidebar_width, left_width, commit_height)
    }
}

impl Render for StatusView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync_context_menu(window, cx);
        self.sync_project_menu(window, cx);
        let (sidebar_width, left_width, commit_height) = self.fitted_sizes(window);
        window_chrome::sync_client_inset(window);
        let app = div()
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .bg(theme::ground())
            .text_color(theme::text())
            .font_family(theme::ui_font())
            .text_sm()
            .on_action(cx.listener(|this, _: &FocusNext, window, cx| {
                this.cycle_focus(true, window, cx);
            }))
            .on_action(cx.listener(|this, _: &FocusPrev, window, cx| {
                this.cycle_focus(false, window, cx);
            }))
            .on_action(cx.listener(|this, _: &OpenPalette, window, cx| {
                this.toggle_palette(window, cx);
            }))
            .on_action(cx.listener(|this, _: &OpenSearch, window, cx| {
                this.run_action(Action::SearchText, &Args::None, window, cx);
            }))
            .on_action(cx.listener(|this, _: &OpenSettings, window, cx| {
                this.run_action(Action::ShowSettings, &Args::None, window, cx);
            }))
            .on_action(cx.listener(|this, _: &OpenQuickOpen, window, cx| {
                if this.model.quick_open.open {
                    this.close_quick_open(window, cx);
                } else {
                    this.run_action(Action::QuickOpen, &Args::None, window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &CopyCurrentBranch, window, cx| {
                this.copy_current_branch(window, cx);
            }))
            // With no repository, the welcome screen replaces every part below.
            .children(self.welcome.is_none().then(|| self.top_bar(window, cx)))
            .children(
                (self.welcome.is_some())
                    .then(|| welcome::header(window))
                    .flatten(),
            )
            .children(
                self.welcome
                    .is_none()
                    .then(|| self.main_area(sidebar_width, left_width, commit_height, cx)),
            )
            .children(self.welcome.is_none().then(|| self.status_bar(window, cx)))
            .children(
                self.welcome
                    .as_ref()
                    .map(|welcome| self.welcome_body(welcome, cx)),
            )
            .children(self.log_open.then(|| self.command_log_panel(cx)))
            .children(self.project_menu.open.then(|| self.project_menu_layer(cx)))
            .children(self.branch_menu.open.then(|| self.branch_menu_layer(cx)))
            .children(
                self.context_menu
                    .open
                    .is_some()
                    .then(|| self.context_menu_layer(cx)),
            )
            .children(self.palette.open.then(|| self.palette_layer(window, cx)))
            .children(
                self.model
                    .quick_open
                    .open
                    .then(|| self.quick_open_layer(window, cx)),
            )
            .children(self.dialog_layers(window, cx));
        window_chrome::framed(window, app)
    }
}

impl StatusView {
    /// The dialogs that open over the window, in the order they stack: the last is on top.
    fn dialog_layers(&self, window: &Window, cx: &Context<Self>) -> Vec<Div> {
        let mut layers = Vec::new();
        if self.worktree_dialog.is_some() {
            layers.push(self.worktree_layer(window, cx));
        }
        if self.removal_dialog.is_some() {
            layers.push(self.removal_layer(window, cx));
        }
        if self.workspace_dialog.is_some() {
            layers.push(self.workspace_layer(window, cx));
        }
        if self.workspace_removal_dialog.is_some() {
            layers.push(self.workspace_removal_layer(window, cx));
        }
        if self.prune_dialog.is_some() {
            layers.push(self.prune_layer(window, cx));
        }
        layers.extend(self.new_branch_layer(window, cx));
        layers.extend(self.stash_layers(window, cx));
        if self.delete_dialog.is_some() {
            layers.push(self.delete_branch_layer(window, cx));
        }
        layers.extend(self.discard_file_layer(window, cx));
        layers.extend(self.move_popover_layer(cx));
        if self.merged_dialog.is_some() {
            layers.push(self.merged_layer(window, cx));
        }
        layers
    }
}

/// Whether the event is one of the file list, folder or viewer: those change the Code page.
fn is_file_event(event: &Event) -> bool {
    matches!(
        event,
        Event::FilesFound { .. }
            | Event::DirectoryListed { .. }
            | Event::FileRead { .. }
            | Event::FileHighlighted { .. }
            | Event::FilesIndexed { .. }
    )
}
