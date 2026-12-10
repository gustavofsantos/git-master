//! The Branches, Worktrees and Workspaces pages (v2): the List + Inspector archetype. Each page
//! has a header with its count and a quiet New… button, a list, and an inspector for the
//! selected item whose one filled button is the page's primary action. The item's other actions
//! are quiet links, and its whole menu (destructive items last) is behind ⋯.

use std::ops::Range;

use gm_schema::{BranchEntry, HistoryScope};
use gpui::{
    ClickEvent, Context, Div, FontWeight, MouseButton, MouseDownEvent, SharedString, Window, div,
    prelude::*, px, uniform_list,
};

use crate::action_registry::{Action, Args};
use crate::branch_page::{self, PageRow};
use crate::components;
use crate::diff_pane::unix_now;
use crate::icon::{self, Icon};
use crate::sidebar_nav::Repo;
use crate::theme;
use crate::view::{Screen, StatusView};
use crate::workspace_list;
use crate::worktree_list;

/// The height of a branch row and of a prefix heading.
const BRANCH_ROW: f32 = 24.;
/// The height of a worktree or workspace row: a name over a detail.
const TWO_LINE_ROW: f32 = 24.;
/// The height of a table row of the Worktrees page.
const ROW: f32 = 24.;

/// What each page has selected, and which branches the Branches page lists.
#[derive(Debug, Default)]
pub(crate) struct PageState {
    pub(crate) branch: Option<String>,
    pub(crate) remote: bool,
    pub(crate) worktree: Option<String>,
    pub(crate) workspace: Option<String>,
}

impl StatusView {
    /// Opens one of the REPOSITORY pages and reads its list again.
    pub(crate) fn show_page(&mut self, repo: Repo, cx: &mut Context<Self>) {
        self.screen = repo.screen();
        match repo {
            Repo::Branches => self.request_branch_list(),
            Repo::Worktrees => {}
            Repo::Workspaces => self.request_workspaces(),
        }
        cx.notify();
    }

    /// The page the screen shows, when it is one of these.
    pub(crate) fn repo_page(&self, cx: &mut Context<Self>) -> Option<Div> {
        Some(match Repo::of(self.screen)? {
            Repo::Branches => self.branches_page(cx),
            Repo::Worktrees => self.worktrees_page(cx),
            Repo::Workspaces => self.workspaces_page(cx),
        })
    }

    // Branches

    fn branches_page(&self, cx: &mut Context<Self>) -> Div {
        let local = self
            .model
            .branches
            .known()
            .iter()
            .filter(|branch| !branch.is_remote)
            .count();
        let filter = div()
            .w(px(280.))
            .h(px(36.))
            .ml_3()
            .px_3()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .rounded(px(3.))
            .bg(theme::ground())
            .child(icon::view(Icon::MagnifyingGlass, icon::SMALL, theme::muted()).flex_none())
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .child(self.sidebar_input.clone()),
            );
        let view = cx.entity().downgrade();
        let header = components::page_header("Branches", Some(local.to_string()))
            .child(filter)
            .child(components::segmented(
                "branches-scope",
                &["Local", "Remote"],
                usize::from(self.pages.remote),
                move |index, _, cx| {
                    let _ = view.update(cx, |this, cx| {
                        this.pages.remote = index == 1;
                        cx.notify();
                    });
                },
            ))
            .child(div().flex_1())
            .child(components::quiet_button(
                "branches-new",
                "New Branch…",
                cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.run_action(Action::NewBranch, &Args::None, window, cx);
                }),
            ));
        let selected = self.selected_branch().cloned();
        page_body(
            header,
            self.branch_list(cx),
            selected.map(|branch| self.branch_inspector(&branch, cx)),
        )
    }

    /// The branch the inspector shows: the one picked, else the one checked out, else the first.
    fn selected_branch(&self) -> Option<&BranchEntry> {
        let rows = branch_page::rows(
            self.model.branches.known(),
            self.pages.remote,
            self.sidebar_filter.query(),
        );
        let listed = || {
            rows.iter().filter_map(|row| match row {
                PageRow::Branch(branch) => Some(*branch),
                PageRow::Group { .. } => None,
            })
        };
        let picked = self.pages.branch.as_deref();
        listed()
            .find(|branch| Some(branch.name.as_str()) == picked)
            .or_else(|| listed().next())
    }

    fn branch_list(&self, cx: &mut Context<Self>) -> Div {
        let count = branch_page::rows(
            self.model.branches.known(),
            self.pages.remote,
            self.sidebar_filter.query(),
        )
        .len();
        let list = div().flex_1().min_w(px(0.)).px_3().py_2().flex().flex_col();
        if count == 0 {
            let text = if self.sidebar_filter.query().is_empty() {
                "No branches here."
            } else {
                "No branch matches the filter."
            };
            return list.child(div().px_4().py_3().text_color(theme::muted()).child(text));
        }
        list.child(
            uniform_list(
                "branch-page-rows",
                count,
                cx.processor(
                    |this: &mut StatusView,
                     range: Range<usize>,
                     _window: &mut Window,
                     cx: &mut Context<StatusView>| {
                        let selected = this.selected_branch().map(|branch| branch.name.clone());
                        let rows = branch_page::rows(
                            this.model.branches.known(),
                            this.pages.remote,
                            this.sidebar_filter.query(),
                        );
                        let now = unix_now();
                        // A branch checked out in another worktree says so on its row.
                        let elsewhere: Vec<String> = this
                            .model
                            .worktrees
                            .iter()
                            .filter_map(|worktree| worktree.branch.clone())
                            .collect();
                        rows.get(range.clone())
                            .unwrap_or_default()
                            .iter()
                            .zip(range)
                            .map(|(row, index)| match row {
                                PageRow::Group { prefix, count } => div()
                                    .h(px(BRANCH_ROW))
                                    .px_3()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap_2()
                                    .text_xs()
                                    .text_color(theme::muted())
                                    .child(prefix.clone())
                                    .child(
                                        div().text_color(theme::faint()).child(count.to_string()),
                                    )
                                    .into_any_element(),
                                PageRow::Branch(branch) => branch_row(
                                    branch,
                                    index,
                                    Marks {
                                        selected: selected.as_deref() == Some(branch.name.as_str()),
                                        worktree: !branch.is_current
                                            && elsewhere.contains(&branch.name),
                                    },
                                    now,
                                    cx,
                                )
                                .into_any_element(),
                            })
                            .collect()
                    },
                ),
            )
            .flex_1()
            .min_h(px(0.)),
        )
    }

    fn branch_inspector(&self, branch: &BranchEntry, cx: &mut Context<Self>) -> Div {
        let name = branch.name.clone();
        let detail = match (&branch.upstream, branch.is_remote) {
            (Some(upstream), _) => format!("Tracks {upstream}"),
            (None, true) => "Remote branch".to_owned(),
            (None, false) => "No upstream".to_owned(),
        };
        let menu_name = name.clone();
        let more = components::more_button("branch-more").on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                this.open_branch_menu(&menu_name, event.position, cx);
            }),
        );
        let against = branch.compared_with.as_deref().unwrap_or("its upstream");
        let chips =
            div()
                .flex()
                .flex_row()
                .gap_2()
                .children((branch.ahead > 0).then(|| {
                    components::chip(format!("{} ahead of {against}", branch.ahead), false)
                }))
                .children((branch.behind > 0).then(|| {
                    components::chip(format!("{} behind {against}", branch.behind), true)
                }));
        let (consequence, blocked) =
            branch_page::checkout_consequence(branch, self.model.entry_count());
        let checkout_name = name.clone();
        let primary = components::primary_action(
            "branch-checkout",
            "Checkout Branch",
            !branch.is_current,
            cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.run_action(
                    Action::CheckoutBranch,
                    &Args::Branch(checkout_name.clone()),
                    window,
                    cx,
                );
            }),
        );
        let compare_name = name.clone();
        let history_name = name.clone();
        let links = div()
            .flex()
            .flex_row()
            .flex_wrap()
            .gap_1p5()
            .children((!branch.is_current).then(|| {
                components::detail_link(
                    "branch-compare",
                    "Compare with Current Branch",
                    cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.screen = Screen::WorkingCopy;
                        this.pick_base(Some(compare_name.clone()), cx);
                    }),
                )
            }))
            .child(components::detail_link(
                "branch-history",
                "Show History",
                cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.show_history(cx);
                    let scope = HistoryScope::Ref {
                        name: history_name.clone(),
                    };
                    this.choose_history_scope(scope, cx);
                }),
            ));
        components::inspector()
            .child(components::inspector_title(name, detail, more))
            .child(chips)
            .child(primary_block(primary, consequence, blocked))
            .child(links)
            .children(latest_commits(branch))
    }

    // Worktrees

    #[allow(clippy::too_many_lines)] // the table and its header
    fn worktrees_page(&self, cx: &mut Context<Self>) -> Div {
        let here = self.model.status().map(|status| status.root.clone());
        let rows = worktree_list::rows(&self.model.worktrees, here.as_deref(), theme::LANE_COUNT);
        let with_changes = rows
            .iter()
            .filter(|row| row.entry.changes.is_some_and(|count| count > 0))
            .count();
        let header = components::page_header(
            "Worktrees",
            Some(format!("{} · {with_changes} with changes", rows.len())),
        )
        .child(div().flex_1())
        .child(components::icon_link(
            "worktrees-new",
            "New worktree…",
            Icon::Plus,
            theme::text(),
            true,
            cx.listener(|this, _: &ClickEvent, window, cx| {
                this.run_action(Action::NewWorktree, &Args::None, window, cx);
            }),
        ));
        let picked = self.pages.worktree.as_deref();
        // Until one is picked, the worktree this window shows, wherever its last commit sorts it.
        let selected = rows
            .iter()
            .position(|row| Some(row.entry.path.as_str()) == picked)
            .or_else(|| rows.iter().position(|row| row.here))
            .unwrap_or_default();
        let now = unix_now();
        let home = std::env::var("HOME").ok();
        let columns = div()
            .flex_none()
            .h(px(22.))
            .px_3()
            .flex()
            .flex_row()
            .items_center()
            .gap_3()
            .bg(theme::ground())
            .border_t_1()
            .border_b_1()
            .border_color(theme::hairline())
            .text_color(theme::muted())
            .text_size(px(11.))
            .font_weight(FontWeight::MEDIUM)
            .child(div().w(px(12.)).flex_none())
            .child(column(180., "WORKTREE"))
            .child(column(170., "BRANCH"))
            .child(column(64., "CHANGES"))
            .child(div().flex_1().child("HEAD"))
            .child(div().w(px(56.)).flex().justify_end().child("AGE"));
        let list = scrolling_list("worktree-list").children(rows.iter().enumerate().map(
            |(index, row)| {
                let path = row.entry.path.clone();
                let menu_path = path.clone();
                let open_path = path.clone();
                let (changes, changes_colour) = match worktree_changes_text(row) {
                    (text, true) => (text, theme::warn_fg()),
                    (text, false) => (text, theme::muted()),
                };
                components::list_row(
                    ("worktree-row", index),
                    ROW,
                    index == selected,
                    index % 2 == 1,
                )
                // A check mark for the worktree this window shows, so the paths line up.
                .child(
                    div().w(px(12.)).flex_none().children(
                        row.here
                            .then(|| icon::view(Icon::Check, px(12.), theme::accent())),
                    ),
                )
                .child(
                    cell(180.)
                        .font_family(theme::code_font())
                        .child(branch_page::home_relative(&row.entry.path, home.as_deref())),
                )
                .child(
                    cell(170.)
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_1p5()
                        .text_color(theme::muted())
                        .child(
                            div()
                                .min_w(px(0.))
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .font_family(theme::code_font())
                                .child(
                                    row.entry
                                        .branch
                                        .clone()
                                        .unwrap_or_else(|| "detached HEAD".to_owned()),
                                ),
                        )
                        .children(
                            row.entry
                                .locked
                                .as_ref()
                                .map(|_| icon::view(Icon::Lock, px(11.), theme::warn_fg())),
                        ),
                )
                .child(cell(64.).text_color(changes_colour).child(changes))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_color(theme::muted())
                        .child(row.entry.head_subject.clone().unwrap_or_default()),
                )
                // How old the last commit is: what the list is sorted by.
                .child(
                    div()
                        .w(px(56.))
                        .flex_none()
                        .flex()
                        .justify_end()
                        .text_color(theme::muted())
                        .child(
                            row.entry
                                .head_time
                                .map_or_default(|time| branch_page::short_age(now, time)),
                        ),
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                        this.pages.worktree = Some(path.clone());
                        if event.click_count == 2 {
                            this.run_action(
                                Action::OpenWorktree,
                                &Args::Worktree(open_path.clone()),
                                window,
                                cx,
                            );
                        }
                        cx.notify();
                    }),
                )
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                        this.open_worktree_menu(&menu_path, event.position, cx);
                    }),
                )
            },
        ));
        let inspector = rows
            .get(selected)
            .map(|row| self.worktree_inspector(row, now, cx));
        page_body(header, list_frame(columns, list), inspector)
    }

    /// The status bar's line on this page: the branch, the counts and, when the selected
    /// worktree's primary action cannot run, why.
    pub(crate) fn worktrees_status(&self) -> String {
        let here = self.model.status().map(|status| status.root.clone());
        let rows = worktree_list::rows(&self.model.worktrees, here.as_deref(), theme::LANE_COUNT);
        let changed = rows
            .iter()
            .filter(|row| row.entry.changes.is_some_and(|count| count > 0))
            .count();
        let locked = rows.iter().filter(|row| row.entry.locked.is_some()).count();
        let mut line = format!(
            "{} worktrees · {changed} with changes · {locked} locked",
            rows.len()
        );
        let picked = self.pages.worktree.as_deref();
        let selected = rows
            .iter()
            .find(|row| Some(row.entry.path.as_str()) == picked)
            .or_else(|| rows.iter().find(|row| row.here));
        if let Some(row) = selected {
            let ctx = self.action_context("");
            let args = Args::Worktree(row.entry.path.clone());
            if let Err(reason) = Action::OpenWorktree.enabled(&args, &ctx) {
                line = format!("{line} · {reason}");
            }
        }
        line
    }

    #[allow(clippy::too_many_lines)] // one row per inspector field
    fn worktree_inspector(
        &self,
        row: &worktree_list::Row<'_>,
        now: i64,
        cx: &mut Context<Self>,
    ) -> Div {
        let path = row.entry.path.clone();
        let branch = row.entry.branch.clone();
        let home = std::env::var("HOME").ok();
        let ctx = self.action_context("");
        let args = Args::Worktree(path.clone());
        let open_ok = Action::OpenWorktree.enabled(&args, &ctx).is_ok();
        let switch_args = args.clone();
        let primary = components::primary_action(
            "worktree-switch",
            "Switch to worktree",
            open_ok,
            cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.run_action(Action::OpenWorktree, &switch_args, window, cx);
            }),
        );
        let (changes, _) = worktree_changes_text(row);
        let compared = branch.as_deref().and_then(|name| {
            self.model
                .branches
                .known()
                .iter()
                .find(|entry| !entry.is_remote && entry.name == name)
        });
        let head = match (&row.entry.head, row.entry.head_time) {
            (Some(head), Some(time)) => format!(
                "{} · {} ago",
                head.chars().take(7).collect::<String>(),
                branch_page::short_age(now, time)
            ),
            (Some(head), None) => head.chars().take(7).collect(),
            _ => "none".to_owned(),
        };
        let table = div()
            .flex()
            .flex_col()
            .child(kv(
                "Branch",
                branch.clone().unwrap_or_else(|| "detached HEAD".to_owned()),
                true,
            ))
            .child(kv("HEAD", head, true))
            .child(kv("Changes", changes, true))
            .children(compared.and_then(|entry| {
                let base = entry.compared_with.clone()?;
                Some(kv(
                    "Compared",
                    format!("{} ahead · {} behind {base}", entry.ahead, entry.behind),
                    false,
                ))
            }))
            .child(kv(
                "Locked",
                match &row.entry.locked {
                    None => "no".to_owned(),
                    Some(reason) if reason.is_empty() => "yes".to_owned(),
                    Some(reason) => format!("yes · {reason}"),
                },
                false,
            ));

        // Every action stays on the surface, with its icon; one that cannot run is dimmed.
        let secondary = |id: &'static str,
                         label: &'static str,
                         glyph: Icon,
                         action: Action,
                         action_args: Args,
                         danger: bool,
                         cx: &mut Context<Self>| {
            let ok = action.enabled(&action_args, &ctx).is_ok();
            let colour = if danger {
                theme::error()
            } else {
                theme::text()
            };
            components::icon_link(
                id,
                label,
                glyph,
                colour,
                ok,
                cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.run_action(action, &action_args, window, cx);
                }),
            )
        };
        let locked = row.entry.locked.is_some();
        let mut actions = div()
            .flex()
            .flex_row()
            .flex_wrap()
            .gap_1p5()
            .child(secondary(
                "worktree-reveal",
                "Reveal",
                Icon::Folder,
                Action::RevealWorktree,
                args.clone(),
                false,
                cx,
            ))
            .child(secondary(
                "worktree-new-window",
                "New window",
                Icon::SquaresFour,
                Action::OpenWorktreeNewWindow,
                args.clone(),
                false,
                cx,
            ));
        if let Some(branch) = branch {
            actions = actions.child(components::icon_link(
                "worktree-branch",
                "Branch",
                Icon::GitBranch,
                theme::text(),
                true,
                cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.pages.branch = Some(branch.clone());
                    this.pages.remote = false;
                    this.show_page(Repo::Branches, cx);
                }),
            ));
        }
        actions = actions
            .child(secondary(
                "worktree-new",
                "New worktree",
                Icon::Plus,
                Action::NewWorktree,
                Args::None,
                false,
                cx,
            ))
            .child(if locked {
                secondary(
                    "worktree-lock",
                    "Unlock",
                    Icon::LockOpen,
                    Action::UnlockWorktree,
                    args.clone(),
                    false,
                    cx,
                )
            } else {
                secondary(
                    "worktree-lock",
                    "Lock",
                    Icon::Lock,
                    Action::LockWorktree,
                    args.clone(),
                    false,
                    cx,
                )
            })
            .child(secondary(
                "worktree-prune",
                "Prune",
                Icon::Broom,
                Action::PruneWorktrees,
                Args::None,
                false,
                cx,
            ))
            .child(secondary(
                "worktree-remove",
                "Remove",
                Icon::Trash,
                Action::RemoveWorktree,
                args,
                true,
                cx,
            ));
        div()
            .w(px(340.))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .border_l_1()
            .border_color(theme::hairline())
            .child(
                div()
                    .px_3()
                    .pt(px(10.))
                    .pb_2()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .font_family(theme::code_font())
                            .font_weight(FontWeight::MEDIUM)
                            .child(row.name.clone()),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme::muted())
                            .child(branch_page::home_relative(&path, home.as_deref())),
                    ),
            )
            .child(table)
            .child(
                div()
                    .p_3()
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(primary_block(
                        primary,
                        if open_ok {
                            "Opens this worktree in the window.".to_owned()
                        } else {
                            String::new()
                        },
                        false,
                    ))
                    .child(actions),
            )
    }

    // Workspaces

    fn workspaces_page(&self, cx: &mut Context<Self>) -> Div {
        let here = self.model.status().map(|status| status.root.clone());
        let rows = workspace_list::rows(self.model.workspaces.workspaces(), here.as_deref());
        let header = components::page_header("Workspaces", Some(rows.len().to_string()))
            .child(div().flex_1())
            .child(components::quiet_button(
                "workspaces-new",
                "New Workspace…",
                cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.run_action(Action::NewWorkspace, &Args::None, window, cx);
                }),
            ));
        let picked = self.pages.workspace.as_deref();
        let selected = rows
            .iter()
            .position(|row| Some(row.workspace.path.as_str()) == picked)
            .unwrap_or_default();
        let list = scrolling_list("workspace-list")
            .when(rows.is_empty(), |list| {
                list.child(div().px_4().py_3().text_color(theme::muted()).child(
                    "No workspaces yet. A workspace groups repositories that change together.",
                ))
            })
            .children(rows.iter().enumerate().map(|(index, row)| {
                let path = row.workspace.path.clone();
                let menu_path = path.clone();
                let open_path = path.clone();
                components::list_row(
                    ("workspace-row", index),
                    TWO_LINE_ROW,
                    index == selected,
                    index % 2 == 1,
                )
                .child(two_lines(
                    row.workspace.name.clone(),
                    row.workspace.path.clone(),
                    row.here
                        .then(|| components::tag("Open here", theme::accent(), theme::selection())),
                ))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                        this.pages.workspace = Some(path.clone());
                        if event.click_count == 2 {
                            this.run_action(
                                Action::OpenWorkspace,
                                &Args::Workspace(open_path.clone()),
                                window,
                                cx,
                            );
                        }
                        cx.notify();
                    }),
                )
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                        this.open_workspace_menu(&menu_path, event.position, cx);
                    }),
                )
            }));
        let inspector = rows
            .get(selected)
            .map(|row| self.workspace_inspector(row, cx));
        page_body(header, list_frame(div(), list), inspector)
    }

    fn workspace_inspector(&self, row: &workspace_list::Row<'_>, cx: &mut Context<Self>) -> Div {
        let path = row.workspace.path.clone();
        let menu_path = path.clone();
        let more = components::more_button("workspace-more").on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                this.open_workspace_menu(&menu_path, event.position, cx);
            }),
        );
        let ctx = self.action_context("");
        let args = Args::Workspace(path.clone());
        let (consequence, blocked) = if row.here {
            ("This window shows it.".to_owned(), true)
        } else {
            match Action::OpenWorkspace.enabled(&args, &ctx) {
                Ok(()) => ("Opens it in this window.".to_owned(), false),
                Err(reason) => (reason.to_owned(), true),
            }
        };
        let open_args = args.clone();
        let primary = components::primary_action(
            "workspace-open",
            "Open Workspace",
            !blocked,
            cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.run_action(Action::OpenWorkspace, &open_args, window, cx);
            }),
        );
        let window_args = args.clone();
        let reveal_args = args;
        let links = div()
            .flex()
            .flex_row()
            .flex_wrap()
            .gap_1p5()
            .child(components::detail_link(
                "workspace-new-window",
                "Open in New Window",
                cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.run_action(Action::OpenWorkspaceNewWindow, &window_args, window, cx);
                }),
            ))
            .child(components::detail_link(
                "workspace-reveal",
                "Open Folder",
                cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.run_action(Action::RevealWorkspace, &reveal_args, window, cx);
                }),
            ));
        components::inspector()
            .child(components::inspector_title(
                row.workspace.name.clone(),
                "Workspace",
                more,
            ))
            .child(path_box(&path))
            .child(primary_block(primary, consequence, blocked))
            .child(links)
    }
}

/// How a branch row is marked.
#[derive(Clone, Copy)]
struct Marks {
    selected: bool,
    /// Checked out in another worktree.
    worktree: bool,
}

/// One branch: its name with its tags, the tip's subject, how far it is from its upstream and
/// how old its tip is. A click selects it; a double click checks it out.
fn branch_row(
    branch: &BranchEntry,
    index: usize,
    marks: Marks,
    now: i64,
    cx: &mut Context<StatusView>,
) -> gpui::Stateful<Div> {
    let name = branch.name.clone();
    let menu_name = name.clone();
    let checkout = (!branch.is_current).then(|| name.clone());
    components::list_row(
        ("branch-page-row", index),
        BRANCH_ROW,
        marks.selected,
        index % 2 == 1,
    )
    .child(
        div()
            .w(px(240.))
            .flex_none()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .overflow_hidden()
            .whitespace_nowrap()
            .child(
                div()
                    .min_w(px(0.))
                    .overflow_hidden()
                    .text_ellipsis()
                    .child(name.clone()),
            )
            .children(
                branch
                    .is_current
                    .then(|| components::tag("Current", theme::accent(), theme::selection())),
            )
            .children(
                marks
                    .worktree
                    .then(|| components::tag("worktree", theme::muted(), theme::ground())),
            ),
    )
    .child(
        div()
            .flex_1()
            .min_w(px(0.))
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis()
            .text_color(theme::muted())
            .child(SharedString::from(
                branch.tip_subject.clone().unwrap_or_default(),
            )),
    )
    .child(
        div()
            .w(px(64.))
            .flex_none()
            .flex()
            .justify_end()
            .text_xs()
            .text_color(theme::muted())
            .child(branch_page::distance(branch.ahead, branch.behind)),
    )
    .child(
        div()
            .w(px(40.))
            .flex_none()
            .flex()
            .justify_end()
            .text_xs()
            .text_color(theme::muted())
            .child(
                branch
                    .tip_time
                    .map_or_default(|time| branch_page::short_age(now, time)),
            ),
    )
    .on_mouse_down(
        MouseButton::Left,
        cx.listener(move |this, event: &MouseDownEvent, window, cx| {
            this.pages.branch = Some(name.clone());
            if event.click_count == 2
                && let Some(name) = checkout.clone()
            {
                this.run_action(Action::CheckoutBranch, &Args::Branch(name), window, cx);
            }
            cx.notify();
        }),
    )
    .on_mouse_down(
        MouseButton::Right,
        cx.listener(move |this, event: &MouseDownEvent, _, cx| {
            this.open_branch_menu(&menu_name, event.position, cx);
        }),
    )
}

/// LATEST COMMITS: the newest commits of the branch, each with its short id and age.
fn latest_commits(branch: &BranchEntry) -> Option<Div> {
    if branch.recent.is_empty() {
        return None;
    }
    let now = unix_now();
    Some(
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .pb_1()
                    .text_xs()
                    .text_color(theme::muted())
                    .child("LATEST COMMITS"),
            )
            .children(branch.recent.iter().map(|commit| {
                div()
                    .h(px(32.))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .flex_none()
                            .font_family(theme::code_font())
                            .text_xs()
                            .text_color(theme::muted())
                            .child(commit.short_id.clone()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(commit.subject.clone()),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_xs()
                            .text_color(theme::muted())
                            .child(branch_page::short_age(now, commit.time)),
                    )
            })),
    )
}

/// The rows of a short list (worktrees, workspaces): a column that scrolls once its rows are
/// taller than the page, so each row keeps its height however small the window is.
fn scrolling_list(id: &'static str) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .flex_1()
        .min_h(px(0.))
        .overflow_y_scroll()
        .flex()
        .flex_col()
}

/// The list's place beside the inspector: it takes the width left and the page's height.
fn list_frame(columns: impl IntoElement, list: gpui::Stateful<Div>) -> Div {
    div()
        .flex_1()
        .min_w(px(0.))
        .min_h(px(0.))
        .flex()
        .flex_col()
        .child(columns)
        .child(list)
}

/// A fixed-width table cell that cuts long text with an ellipsis.
fn cell(width: f32) -> Div {
    div()
        .w(px(width))
        .flex_none()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_ellipsis()
}

/// A column title of a table header.
fn column(width: f32, title: &'static str) -> Div {
    div().w(px(width)).flex_none().child(title)
}

/// One row of an inspector's key-value table: 22 px, a hairline under it.
fn kv(label: &'static str, value: String, code: bool) -> Div {
    div()
        .h(px(22.))
        .flex_none()
        .px_3()
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .border_b_1()
        .border_color(theme::hairline())
        .text_xs()
        .child(
            div()
                .w(px(76.))
                .flex_none()
                .text_color(theme::muted())
                .child(label),
        )
        .child(
            div()
                .min_w(px(0.))
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .when(code, |value| value.font_family(theme::code_font()))
                .child(value),
        )
}

/// What the worktree's Changes cell says, and whether it warns: `clean`, `3 files`, or that
/// the folder is gone.
fn worktree_changes_text(row: &worktree_list::Row<'_>) -> (String, bool) {
    if row.missing {
        return ("missing".to_owned(), true);
    }
    branch_page::worktree_changes(row.entry.changes).unwrap_or_default()
}

/// A page: its header over the list and the inspector beside it.
fn page_body(header: Div, list: Div, inspector: Option<Div>) -> Div {
    div()
        .flex_1()
        .min_w(px(0.))
        .min_h(px(0.))
        .flex()
        .flex_col()
        .child(header)
        .child(
            div()
                .flex_1()
                .min_h(px(0.))
                .flex()
                .flex_row()
                .child(list)
                .children(inspector),
        )
}

/// The primary action with its consequence line beside it.
fn primary_block(
    primary: gpui::component::button::Button,
    consequence: String,
    blocked: bool,
) -> Div {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .child(primary)
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .child(components::consequence(consequence, blocked).text_left()),
        )
}

/// A name, with an optional tag, then a muted detail: one dense line.
fn two_lines(name: String, detail: String, tag: Option<Div>) -> Div {
    div()
        .flex_1()
        .min_w(px(0.))
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .child(
            div()
                .w(px(220.))
                .flex_none()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .min_w(px(0.))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(name),
                )
                .children(tag),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .text_color(theme::muted())
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .child(detail),
        )
}

/// A folder path in the code font, on a panel.
fn path_box(path: &str) -> Div {
    div()
        .px_3()
        .py_2p5()
        .rounded(px(3.))
        .bg(theme::ground())
        .font_family(theme::code_font())
        .text_xs()
        .text_color(theme::muted())
        .child(branch_page::home_relative(
            path,
            std::env::var("HOME").ok().as_deref(),
        ))
}
