//! The project button at the left of the top bar and the floating list it
//! opens: the recent repositories and an "Open folder…" row. Picking one
//! dispatches `OpenRepo`; the view changes only when the engine says it
//! succeeded (see `Model::apply`). A folder that is not a repository leaves
//! the current one on screen and git's reason on the status line.

use std::path::{Path, PathBuf};

use gm_schema::CommandKind;
use gpui::component::menu::{PopupMenu, PopupMenuItem};
use gpui::{
    Context, DismissEvent, Div, Entity, Focusable as _, FontWeight, MouseButton, MouseDownEvent,
    PathPromptOptions, Stateful, Subscription, WeakEntity, Window, div, prelude::*, px,
};

use crate::components;
use crate::icon::{self, Icon};
use crate::theme;
use crate::view::StatusView;

const TOP_BAR_HEIGHT: f32 = 36.;
const MENU_WIDTH: f32 = 360.;

#[derive(Default)]
pub(crate) struct ProjectMenu {
    pub(crate) open: bool,
    /// Recent paths that are no longer directories, found when the list opened.
    pub(crate) unavailable: Vec<PathBuf>,
    /// The kit's menu while the list is open, and the missing paths it was built with.
    kit: Option<(Entity<PopupMenu>, Vec<PathBuf>, Subscription)>,
}

/// The last component of a repository root, or the root itself.
pub(crate) fn folder_name(root: &Path) -> String {
    root.file_name().map_or_else(
        || root.to_string_lossy().into_owned(),
        |name| name.to_string_lossy().into_owned(),
    )
}

impl StatusView {
    /// The button at the left of the top bar, labelled with the folder name.
    pub(crate) fn project_button(&self, cx: &Context<Self>) -> Stateful<Div> {
        let muted = theme::muted();
        let label = self.model.status().map_or_else(
            || "Open repository".to_owned(),
            |status| folder_name(Path::new(&status.root)),
        );
        div()
            .id("project-button")
            .h(px(26.))
            .px_2()
            .flex()
            .flex_row()
            .items_center()
            .gap_1()
            .rounded_sm()
            .cursor_pointer()
            .font_weight(FontWeight::SEMIBOLD)
            .hover(|style| style.bg(theme::selected_row()))
            .child(icon::view(Icon::Folder, icon::SMALL, muted))
            .child(label)
            .child(icon::view(Icon::CaretDown, icon::SMALL, muted))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _: &MouseDownEvent, window, cx| {
                    this.toggle_project_menu(window, cx);
                }),
            )
    }

    pub(crate) fn toggle_project_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.project_menu.open {
            self.close_project_menu(window, cx);
            return;
        }
        self.branch_menu.open = false;
        self.project_menu.open = true;
        self.project_menu.unavailable.clear();
        // The directory checks run off the UI thread; the rows say "missing"
        // once they are known.
        let paths = self.recents.paths().to_vec();
        cx.spawn(async move |this, cx| {
            let unavailable = cx
                .background_spawn(async move {
                    paths
                        .into_iter()
                        .filter(|path| !path.is_dir())
                        .collect::<Vec<PathBuf>>()
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.project_menu.unavailable = unavailable;
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(crate) fn close_project_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.project_menu.open = false;
        self.list_focus.focus(window, cx);
        cx.notify();
    }

    /// Dispatches the open. The current repository stays until it succeeds.
    pub(crate) fn open_repo(&mut self, path: &Path, cx: &mut Context<Self>) {
        self.project_menu.open = false;
        if self.model.is_opening() {
            self.notify_user("Already opening a repository.", cx);
            return;
        }
        if self.model.branches.checkout_in_flight() {
            self.notify_user("Wait for the branch checkout to finish.", cx);
            return;
        }
        let id = self.engine.dispatch(CommandKind::OpenRepo {
            path: path.to_string_lossy().into_owned(),
        });
        self.model.request_open(id);
        cx.notify();
    }

    /// Shows the native folder prompt. Its outcome is handled in a task, so
    /// the UI never waits for the dialog.
    pub(crate) fn pick_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_project_menu(window, cx);
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: None,
        });
        cx.spawn(async move |this, cx| match picked.await {
            Ok(Ok(Some(paths))) => {
                if let Some(path) = paths.into_iter().next() {
                    let _ = this.update(cx, |view, cx| view.open_repo(&path, cx));
                }
            }
            // Cancelled: nothing to do.
            Ok(Ok(None)) | Err(_) => {}
            Ok(Err(error)) => {
                let text = format!("Could not open the folder prompt: {error}");
                let _ = this.update(cx, |view, cx| view.notify_user(&text, cx));
            }
        })
        .detach();
    }

    /// Makes or drops the kit's menu so it matches the open list and what is
    /// known to be missing. Called at every frame before the layer is drawn; a
    /// new menu takes the keyboard.
    pub(crate) fn sync_project_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.project_menu.open {
            self.project_menu.kit = None;
            return;
        }
        let missing = &self.project_menu.unavailable;
        if self
            .project_menu
            .kit
            .as_ref()
            .is_some_and(|(_, built, _)| built == missing)
        {
            return;
        }
        let missing = missing.clone();
        let current = self
            .model
            .status()
            .map(|status| PathBuf::from(&status.root));
        let recents = self.recents.paths().to_vec();
        let view = cx.entity().downgrade();
        let back = self.list_focus.clone();
        let gone = missing.clone();
        let menu = PopupMenu::build(window, cx, move |mut menu, _, _| {
            menu = menu
                .action_context(back)
                .min_w(px(MENU_WIDTH))
                .max_w(px(MENU_WIDTH));
            if recents.is_empty() {
                menu = menu.item(
                    PopupMenuItem::element(|_, _| {
                        div()
                            .text_color(theme::muted())
                            .child("No recent repositories yet.")
                    })
                    .disabled(true),
                );
            }
            for path in &recents {
                let is_current = current.as_deref() == Some(path.as_path());
                let missing = gone.iter().any(|gone| gone == path);
                menu = menu.item(recent_item(path, is_current, missing, view.clone()));
            }
            let open = view.clone();
            menu.separator().item(
                PopupMenuItem::element(|_, _| {
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(icon::view(Icon::Folder, icon::SMALL, theme::muted()))
                        .child("Open folder…")
                })
                .on_click(move |_, window, cx| {
                    let _ = open.update(cx, |this, cx| this.pick_folder(window, cx));
                }),
            )
        });
        let subscription =
            cx.subscribe_in(&menu, window, |this, _, _: &DismissEvent, window, cx| {
                if this.project_menu.open {
                    this.close_project_menu(window, cx);
                }
            });
        window.focus(&menu.focus_handle(cx), cx);
        self.project_menu.kit = Some((menu, missing, subscription));
    }

    /// The list and the layer under it that closes it on a click outside.
    /// Drawn last, so it sits above the whole window.
    pub(crate) fn project_menu_layer(&self, cx: &Context<Self>) -> Div {
        let Some((menu, _, _)) = &self.project_menu.kit else {
            return div();
        };
        let view = cx.entity().downgrade();
        components::modal(
            div()
                .absolute()
                .top(px(TOP_BAR_HEIGHT + 4.))
                .left(px(12.))
                .child(menu.clone()),
            move |window, cx| {
                let _ = view.update(cx, |this, cx| this.close_project_menu(window, cx));
            },
        )
    }
}

/// One recent repository: name, then its path. A missing one is greyed and
/// cannot be chosen; the current one carries a mark and only closes the list.
fn recent_item(
    path: &Path,
    is_current: bool,
    missing: bool,
    view: WeakEntity<StatusView>,
) -> PopupMenuItem {
    let name = folder_name(path);
    let full = path.to_string_lossy().into_owned();
    let owned = path.to_path_buf();
    PopupMenuItem::element(move |_, _| {
        let muted = theme::muted();
        div()
            .w_full()
            .py_1()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if missing { muted } else { theme::text() })
                            .child(name.clone()),
                    )
                    .child(
                        div()
                            .font_family(theme::code_font())
                            .text_xs()
                            .text_color(muted)
                            .overflow_hidden()
                            .text_ellipsis()
                            .whitespace_nowrap()
                            .child(full.clone()),
                    ),
            )
            .when(missing, |row| {
                row.child(div().text_xs().text_color(muted).child("Missing"))
            })
            .when(is_current, |row| {
                row.child(icon::view(Icon::CheckCircle, icon::SMALL, muted))
            })
    })
    .disabled(missing)
    .on_click(move |_, window, cx| {
        let path = owned.clone();
        let _ = view.update(cx, |this, cx| {
            if is_current {
                this.close_project_menu(window, cx);
            } else {
                this.open_repo(&path, cx);
            }
        });
    })
}
