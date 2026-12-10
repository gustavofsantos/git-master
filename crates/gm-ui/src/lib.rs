//! The `GitMaster` window. Slice 0: the status of one repository, read through
//! the engine. The engine runs on its own thread; this crate only renders what
//! the engine reports.

mod action_registry;
mod app_settings;
mod assets;
mod avatar;
mod branch_delete;
mod branch_filter;
mod branch_menu;
mod branches;
mod change_tree;
mod code_page;
mod command_panel;
mod compare;
mod components;
mod composer;
mod context_menu;
mod diff_pane;
mod file_discard;
mod font_choice;
mod fuzzy;
mod history_graph;
mod history_scope;
mod icon;
mod kept_views;
mod key_binding;
mod kit_theme;
mod member_branch;
mod member_changes;
mod members_page;
mod merged_branches;
mod message_dialog;
mod model;
mod move_file;
mod name_fit;
mod new_branch;
mod new_stash;
mod open_window;
mod palette;
mod palette_view;
mod project_menu;
mod shell_settings;

mod branch_page;
mod quick_open;
mod quick_open_view;
mod recent;
mod reflog;
mod remote_op;
mod resize;
mod resize_handle;
mod review;
mod shell_changes;
mod shell_code;
mod shell_commit;
mod shell_compare;
mod shell_conflicts;
mod shell_history;
mod shell_list;
mod shell_members;
mod shell_pages;
mod shell_reflog;
mod shell_review;
mod shell_review_notes;
mod shell_review_panel;
mod shell_search;
mod shell_sidebar;
mod shell_stashes;
mod shell_submodule;
mod sidebar_nav;
mod stash_apply;
mod stash_drop;
mod stashes;
mod submodule;
mod sync_state;
mod text_area;
mod text_search;
mod theme;
mod title_bar;
mod view;
mod welcome;
mod window_chrome;
mod workspace_branch;
mod workspace_clone;
mod workspace_create;
mod workspace_list;
mod workspace_remove;
mod worktree_create;
mod worktree_list;
mod worktree_prune;
mod worktree_remove;

// diff_rows lives in gm-view; this import keeps the `crate::diff_rows` path of the
// front end.
use gm_core::EngineHandle;
use gm_core::command_log::CommandLog;
use gm_view::diff_rows;
use gpui::{
    App, AppContext, Bounds, Menu, MenuItem, TitlebarOptions, WindowBackgroundAppearance,
    WindowBounds, WindowDecorations, WindowOptions, actions, px, size,
};

use crate::theme::ThemeMode;
use crate::view::{KEY_CONTEXT, StatusView};

actions!(
    gitmaster,
    [
        Quit,
        SelectNext,
        SelectPrev,
        Refresh,
        ToggleStage,
        OpenContextMenu,
        CloseContextMenu,
        FocusNext,
        FocusPrev,
        OpenPalette,
        OpenQuickOpen,
        OpenSearch,
        OpenSettings,
        CopyCurrentBranch,
    ]
);

/// Where the window starts: the path given on the command line, or the
/// working directory when none was given.
pub struct StartPath {
    pub path: String,
    /// Whether the path came from the command line.
    pub from_argument: bool,
}

/// Opens the window on the repository at the start path, or on the welcome
/// screen when that is not a repository, and runs until it closes.
pub fn run(
    engine: EngineHandle,
    command_log: CommandLog,
    watch: (gm_core::watch::WatchHandle, gm_core::watch::Notices),
    start: StartPath,
) {
    gpui::application()
        .with_assets(assets::Assets)
        .run(move |cx: &mut App| {
            theme::choose_fonts(&cx.text_system().all_font_names());
            // `GITMASTER_THEME=light|dark|system`; anything else means system.
            let mode = std::env::var("GITMASTER_THEME")
                .ok()
                .as_deref()
                .and_then(ThemeMode::from_name)
                .unwrap_or(ThemeMode::System);
            theme::set_mode(mode);
            bind_keys(cx);
            quit_with_the_window(cx);
            let bounds = Bounds::centered(None, size(px(1280.), px(800.)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("GitMaster".into()),
                    ..TitlebarOptions::default()
                }),
                // The compositor draws the frame when it can. Where it cannot, the
                // app draws its own header controls (see `window_chrome`).
                // On Linux, ask for Client: GPUI then negotiates with the compositor
                // (Server is reported as granted even where nothing draws a frame,
                // as on GNOME/Wayland) and the app draws its own title bar when it
                // is not given one. macOS keeps its native bar.
                window_decorations: Some(if cfg!(target_os = "linux") {
                    WindowDecorations::Client
                } else {
                    WindowDecorations::Server
                }),
                // With client decorations the app draws a margin around its frame
                // and the shadow falls into it, so the window must be transparent
                // there (X11 needs an alpha visual; Wayland already is). macOS
                // keeps an opaque window.
                window_background: if cfg!(target_os = "linux") {
                    WindowBackgroundAppearance::Transparent
                } else {
                    WindowBackgroundAppearance::Opaque
                },
                // Matches the window class a desktop entry would use.
                app_id: Some("gitmaster".into()),
                ..WindowOptions::default()
            };
            gpui::init(cx);
            // The kit's `open_window` wraps the view in its `Root`, which hosts the kit's
            // overlays (menus, dialogs, tooltips, notices).
            let opened = gpui::open_window(options, cx, move |window, cx| {
                cx.new(|cx| StatusView::new(engine, command_log, watch, start, window, cx))
            });
            cx.spawn(async move |_| {
                if let Err(error) = opened.await {
                    eprintln!("gitmaster: {error}");
                    std::process::exit(1);
                }
            })
            .detach();
            cx.activate(true);
        });
}

/// The list keys are scoped to the list's context, so they never fire while
/// typing into the message or the diff pane. Tab and the quit key
/// work everywhere.
fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        crate::key_binding::bind("j", SelectNext, Some(KEY_CONTEXT)),
        crate::key_binding::bind("down", SelectNext, Some(KEY_CONTEXT)),
        crate::key_binding::bind("k", SelectPrev, Some(KEY_CONTEXT)),
        crate::key_binding::bind("up", SelectPrev, Some(KEY_CONTEXT)),
        crate::key_binding::bind("space", ToggleStage, Some(KEY_CONTEXT)),
        crate::key_binding::bind("shift-f10", OpenContextMenu, Some(KEY_CONTEXT)),
        crate::key_binding::bind("escape", CloseContextMenu, Some(KEY_CONTEXT)),
        crate::key_binding::bind("r", Refresh, Some(KEY_CONTEXT)),
        crate::key_binding::bind("tab", FocusNext, None),
        crate::key_binding::bind("shift-tab", FocusPrev, None),
        crate::key_binding::bind("secondary-q", Quit, None),
        crate::key_binding::bind("secondary-k", OpenPalette, None),
        crate::key_binding::bind("secondary-p", OpenQuickOpen, None),
        crate::key_binding::bind("secondary-shift-f", OpenSearch, None),
        crate::key_binding::bind("secondary-,", OpenSettings, None),
        crate::key_binding::bind("alt-secondary-c", CopyCurrentBranch, None),
    ]);
    composer::bind_keys(cx);
    diff_pane::bind_keys(cx);
    shell_review::bind_keys(cx);
    shell_review_notes::bind_keys(cx);
}

/// The window is the app: closing it quits, and so does ⌘Q from the app menu.
fn quit_with_the_window(cx: &mut App) {
    cx.on_window_closed(|cx, _| {
        if cx.windows().is_empty() {
            cx.quit();
        }
    })
    .detach();
    cx.on_action(|_: &Quit, cx| cx.quit());
    cx.set_menus(vec![Menu {
        name: "GitMaster".into(),
        items: vec![MenuItem::action("Quit GitMaster", Quit)],
        disabled: false,
    }]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_binding_string_is_valid() {
        // A malformed keystroke panics when bound at startup; these catch it in tests.
        for keys in [
            "j",
            "down",
            "k",
            "up",
            "space",
            "shift-f10",
            "escape",
            "r",
            "tab",
            "shift-tab",
            "secondary-q",
            "secondary-k",
            "secondary-p",
            "secondary-shift-f",
            "secondary-,",
            "alt-secondary-c",
        ] {
            let binding = crate::key_binding::bind(keys, Refresh, Some(KEY_CONTEXT));
            assert_eq!(binding.keystrokes().len(), 1, "{keys}");
        }
    }
}
