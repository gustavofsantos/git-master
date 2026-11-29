//! The terminal companion, `gitmaster tui [PATH]` (D235): `GitMaster` in a terminal pane. A
//! second front end of the engine: it dispatches the same commands as the
//! app, as the person, and reads the same store. It opens no window and starts no GPUI code.

mod blame_screens;
mod color;
mod commands;
mod composer;
mod data;
mod diff_screen;
mod draw;
mod graph_cells;
mod help;
mod history_screens;
mod icons;
mod image_rows;
mod images;
mod kitty;
mod merge_screen;
mod nav;
mod palette;
mod picker;
mod scrollbar;
mod spinner;
mod status;
mod terminal;
mod tips;
mod ui;

use std::io::{self, IsTerminal};
use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

use async_channel::Receiver;
use gm_core::EngineHandle;
use gm_core::git::SubprocessGit;
use gm_core::watch::{self, Notice, WatchHandle};
use gm_schema::{CommandKind, Event, OperationState, RepoStatus};
use ratatui::crossterm::event::{self, Event as Input};

use crate::color::Colorer;
use crate::terminal::Screen;
use crate::ui::{App, Request};

/// How long the loop waits for a key or a click before it looks at the engine again.
const TICK: Duration = Duration::from_millis(50);

/// Runs `gitmaster tui` with the words after `tui` and returns the exit status: 0 after the
/// person quits, 1 when the repository cannot be opened or the terminal cannot be used, 2 for
/// a wrong command line.
pub fn command(words: &[String], features: gm_schema::FeatureSet) -> i32 {
    let path = match words {
        [] => std::env::current_dir(),
        [path] => std::path::absolute(path),
        _ => {
            eprintln!("usage: gitmaster tui [PATH]");
            return 2;
        }
    };
    let path = match path {
        Ok(path) => path,
        Err(error) => {
            eprintln!("gitmaster tui: {error}");
            return 1;
        }
    };
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        eprintln!("gitmaster tui: standard input and output must be a terminal");
        return 1;
    }
    let opened = match open(&path) {
        Ok(opened) => opened,
        Err(error) => {
            eprintln!("gitmaster tui: {error}");
            return 1;
        }
    };
    match run(opened, features) {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("gitmaster tui: {error}");
            1
        }
    }
}

/// The repository open in an engine of its own, with the watcher started.
pub struct Opened {
    pub engine: EngineHandle,
    /// Every event of the engine since before the open.
    pub events: Receiver<Event>,
    pub status: RepoStatus,
    pub watch: WatchHandle,
    /// The watcher's notices, forwarded so the loop can read them without waiting.
    pub notices: mpsc::Receiver<Notice>,
}

/// Opens the repository that contains `path` and waits for its first status.
pub fn open(path: &Path) -> Result<Opened, String> {
    let git = SubprocessGit::default();
    let login_path = git.login_path.clone();
    let engine = gm_core::spawn(Box::new(git));
    let events = engine.subscribe();
    // Started before the open, so the watcher sees the repository open.
    let (watch, notices) = watch::spawn(engine.clone(), login_path);
    let id = engine.dispatch(CommandKind::OpenRepo {
        path: path.to_string_lossy().into_owned(),
    });
    let status = loop {
        match events.recv_blocking() {
            Ok(Event::StatusLoaded { id: of, status }) if of == id => break status,
            Ok(Event::OperationChanged {
                id: of,
                state: OperationState::Failed | OperationState::Cancelled,
                detail,
                ..
            }) if of == id => {
                return Err(detail.unwrap_or_else(|| "the repository could not be opened".into()));
            }
            Ok(_) => {}
            Err(_) => return Err("the engine stopped".to_owned()),
        }
    };
    let (forward, notices_rx) = mpsc::channel();
    std::thread::Builder::new()
        .name("gm-tui-notices".into())
        .spawn(move || {
            while let Some(notice) = notices.next_blocking() {
                if forward.send(notice).is_err() {
                    break;
                }
            }
        })
        .map_err(|error| error.to_string())?;
    Ok(Opened {
        engine,
        events,
        status,
        watch,
        notices: notices_rx,
    })
}

/// The preferences the companion reads at start (configuration.md): the diff layout, line
/// wrap and the tip (D252 (2), D258 (10), D267).
fn apply_settings(app: &mut App, root: &std::path::Path) {
    // The layout the app uses, for this session only (D252 (2)).
    let settings = gm_core::settings::Settings::load(root, &gm_core::settings::Source::default());
    if settings.diff_layout == gm_core::settings::DiffLayout::Split {
        app.layout = gm_view::diff_rows::Layout::Split;
    }
    if settings.line_wrap == Some(false) {
        app.wrap = crate::ui::LineWrap::Cut;
    }
    app.openers = settings.openers;
    // Images where the terminal draws them, unless turned off (D268).
    let wanted = match settings.images {
        gm_core::settings::TerminalImages::Auto => kitty::Wanted::Auto,
        gm_core::settings::TerminalImages::Kitty => kitty::Wanted::Kitty,
        gm_core::settings::TerminalImages::Off => kitty::Wanted::Off,
    };
    app.graphics = kitty::detect(wanted, |name| std::env::var(name).ok());
    // Update Workspace applies in a workspace's own repository (D269): a read of its config.
    if gm_core::workspace::Workspaces::new(&gm_core::git::SubprocessGit::default(), None)
        .is_workspace(root)
    {
        app.workspace = Some(root.to_string_lossy().into_owned());
    }
    app.cell_px = cell_pixels();
    // A tip at each start, unless turned off (D267); the time picks which.
    if settings.tips != Some(false) {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.as_secs());
        app.show_tip(seed);
    }
}

/// Takes back what the colorer and the image decoder finished, and hands them their new jobs.
fn pump(app: &mut App, colorer: &mut Colorer, decoder: &images::Decoder) {
    while let Ok((job, spans)) = colorer.done.try_recv() {
        app.colored(&job, &spans);
    }
    for job in app.take_color_jobs() {
        colorer.color(job);
    }
    for job in app.take_decode_jobs() {
        decoder.decode(job);
    }
    while let Ok((key, hash, result)) = decoder.done.try_recv() {
        app.decoded(key, hash, result);
    }
}

fn run(opened: Opened, features: gm_schema::FeatureSet) -> io::Result<()> {
    let Opened {
        engine,
        events,
        status,
        watch,
        notices,
    } = opened;
    let mut colorer = Colorer::start()?;
    let decoder = images::Decoder::start()?;
    let mut screen = Screen::take()?;
    let root = std::path::PathBuf::from(&status.root);
    let mut app = App::new(status);
    app.features = features;
    apply_settings(&mut app, &root);
    loop {
        // A prompt's keys light up when its guard opens (D242 (5)).
        if app.guard_closed(std::time::Instant::now()) {
            app.redraw();
        }
        app.tick(std::time::Instant::now());
        if app.dirty {
            screen.terminal.draw(|frame| draw::draw(frame, &mut app))?;
            app.dirty = false;
        }
        if event::poll(TICK)? {
            loop {
                match event::read()? {
                    Input::Key(key) => app.on_key(key),
                    Input::Mouse(mouse) => app.on_mouse(mouse),
                    Input::FocusGained => {
                        // As the app does on focus: covers a repository the watcher cannot watch.
                        watch.request();
                        app.redraw();
                    }
                    Input::Resize(..) => {
                        app.cell_px = cell_pixels();
                        app.redraw();
                    }
                    Input::Paste(text) => app.on_paste(&text),
                    Input::FocusLost => {}
                }
                if !event::poll(Duration::ZERO)? {
                    break;
                }
            }
        }
        while let Ok(event) = events.try_recv() {
            app.apply(&event);
        }
        while let Ok(notice) = notices.try_recv() {
            match notice {
                Notice::Degraded { reason } => {
                    app.set_watch_notice(Some(format!("Not watching: {reason}")));
                }
                Notice::Watching { .. } => app.set_watch_notice(None),
                Notice::Refreshing(_) => {}
            }
        }
        pump(&mut app, &mut colorer, &decoder);
        for kind in app.take_commands() {
            let id = engine.dispatch(kind.clone());
            app.sent(id, &kind);
        }
        for request in app.take_requests() {
            match request {
                Request::Suspend => {
                    // Give the terminal back, stop as a shell job does, and take it again on `fg`.
                    drop(screen);
                    let _ = std::process::Command::new("kill")
                        .args(["-TSTP", &std::process::id().to_string()])
                        .status();
                    screen = Screen::take()?;
                    screen.terminal.clear()?;
                    app.redraw();
                }
                Request::Redraw => {
                    screen.terminal.clear()?;
                    app.redraw();
                }
                Request::Graphics(text) => graphics(&text)?,
                // The editor takes the terminal; the companion takes it back after.
                request @ (Request::Edit { .. } | Request::EditConflict { .. }) => {
                    drop(screen);
                    in_editor(&mut app, request);
                    screen = Screen::take()?;
                    screen.terminal.clear()?;
                    app.redraw();
                }
            }
        }
        if app.quit {
            // The terminal frees the images this companion sent (D268).
            if let Some(support) = app.graphics {
                for id in &app.image_ids {
                    graphics(&kitty::delete(support, *id))?;
                }
            }
            return Ok(());
        }
    }
}

/// Runs the program that opens `path` (`edit_argv`) and waits for it.
fn edit(
    path: &str,
    line: u32,
    openers: &std::collections::BTreeMap<String, String>,
) -> io::Result<()> {
    let editor = std::env::var("VISUAL")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .or_else(|| {
            std::env::var("EDITOR")
                .ok()
                .filter(|v| !v.trim().is_empty())
        });
    let words = edit_argv(path, line, openers, editor.as_deref()).map_err(io::Error::other)?;
    let (program, rest) = words
        .split_first()
        .ok_or_else(|| io::Error::other("no program"))?;
    std::process::Command::new(program)
        .args(rest)
        .status()
        .map(|_| ())
}

/// Runs the editor a request asks for.
fn in_editor(app: &mut App, request: Request) {
    match request {
        Request::Edit { path, line } => {
            if let Err(error) = edit(&path, line, &app.openers) {
                app.notify(format!("The editor did not start: {error}"));
            }
        }
        Request::EditConflict { path, index, text } => {
            conflict_in_editor(app, &path, index, &text);
        }
        _ => {}
    }
}

/// Writes conflict `index` of `path` in the editor and hands what it saved to the merge screen.
fn conflict_in_editor(app: &mut App, path: &str, index: usize, text: &str) {
    let name = Path::new(path).file_name().map_or_else(
        || path.to_owned(),
        |name| name.to_string_lossy().into_owned(),
    );
    match edit_conflict(&name, text) {
        Ok(saved) => app.conflict_edited(path, index, &saved),
        Err(error) => app.notify(format!("The editor did not start: {error}")),
    }
}

/// Writes `text` in the editor and gives back what it saved (D277). The text goes in a
/// temporary file named `name`, so the editor knows its language, in a folder of its own
/// outside the repository; the folder is removed afterwards. `$VISUAL`, else `$EDITOR`, else
/// `vi`; the openers of D272 do not apply, since a fragment must go to an editor.
fn edit_conflict(name: &str, text: &str) -> io::Result<String> {
    let editor = std::env::var("VISUAL")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .or_else(|| {
            std::env::var("EDITOR")
                .ok()
                .filter(|v| !v.trim().is_empty())
        });
    edit_text_with(editor.as_deref(), name, text)
}

/// `edit_conflict` with the editor chosen by the caller.
fn edit_text_with(editor: Option<&str>, name: &str, text: &str) -> io::Result<String> {
    let dir = tempfile::tempdir()?;
    let file = dir.path().join(name);
    std::fs::write(&file, text)?;
    let words = conflict_argv(editor, &file.to_string_lossy());
    let (program, rest) = words
        .split_first()
        .ok_or_else(|| io::Error::other("no program"))?;
    std::process::Command::new(program).args(rest).status()?;
    std::fs::read_to_string(&file)
}

/// The editor and its arguments, then `file`: the editor variable may hold arguments
/// (`code -w`), split on spaces.
fn conflict_argv(editor: Option<&str>, file: &str) -> Vec<String> {
    let mut words: Vec<String> = editor
        .unwrap_or("vi")
        .split_whitespace()
        .map(str::to_owned)
        .collect();
    if words.is_empty() {
        words.push("vi".to_owned());
    }
    words.push(file.to_owned());
    words
}

/// What opens `path` at `line`: the command configured for its extension (D272), with the
/// file as its last argument and no line, since that program may not read one; else `editor`
/// (`$VISUAL` or `$EDITOR`), else `vi`, with `+line` before the file. The editor variable may
/// hold arguments (`code -w`), split on spaces as a shell would for words.
fn edit_argv(
    path: &str,
    line: u32,
    openers: &std::collections::BTreeMap<String, String>,
    editor: Option<&str>,
) -> Result<Vec<String>, String> {
    let file = Path::new(path);
    if let Some(command) = gm_core::external_editor::opener_for(openers, file) {
        return gm_core::external_editor::opener_argv(command, file);
    }
    let mut words: Vec<String> = editor
        .unwrap_or("vi")
        .split_whitespace()
        .map(str::to_owned)
        .collect();
    if words.is_empty() {
        words.push("vi".to_owned());
    }
    words.push(format!("+{line}"));
    words.push(path.to_owned());
    Ok(words)
}

/// Writes graphics commands to the terminal, between two draws (D268).
fn graphics(text: &str) -> io::Result<()> {
    use std::io::Write as _;
    let mut out = io::stdout().lock();
    out.write_all(text.as_bytes())?;
    out.flush()
}

/// The size of a terminal cell in pixels, as the terminal reports it; 8 by 16 when it does not
/// (tmux may not), the usual shape.
fn cell_pixels() -> (u16, u16) {
    ratatui::crossterm::terminal::window_size()
        .ok()
        .filter(|size| size.width > 0 && size.height > 0 && size.columns > 0 && size.rows > 0)
        .map_or((8, 16), |size| {
            (
                (size.width / size.columns).max(1),
                (size.height / size.rows).max(1),
            )
        })
}

#[cfg(test)]
mod conflict_editor_tests {
    use super::*;

    #[test]
    fn the_editor_command_names_the_editor_and_the_file_never_an_opener() {
        assert_eq!(
            conflict_argv(Some("code -w"), "/tmp/x/a.csv"),
            ["code", "-w", "/tmp/x/a.csv"]
        );
        assert_eq!(conflict_argv(None, "/tmp/x/a.rs"), ["vi", "/tmp/x/a.rs"]);
        assert_eq!(
            conflict_argv(Some("  "), "/tmp/x/a.rs"),
            ["vi", "/tmp/x/a.rs"]
        );
    }

    #[cfg(unix)]
    #[test]
    fn the_editor_round_trip_uses_a_temporary_file_outside_the_repository_and_removes_it() {
        use std::os::unix::fs::PermissionsExt as _;
        let tools = tempfile::tempdir().unwrap();
        let script = tools.path().join("editor.sh");
        let seen = tools.path().join("seen");
        std::fs::write(
            &script,
            format!(
                "#!/bin/sh\necho \"$1\" > {}\nprintf 'merged\\n' > \"$1\"\n",
                seen.display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        let saved =
            edit_text_with(Some(&script.to_string_lossy()), "lib.rs", "<<<<<<< a\n").unwrap();
        assert_eq!(saved, "merged\n");
        let used = std::fs::read_to_string(&seen).unwrap();
        let used = std::path::Path::new(used.trim());
        assert_eq!(used.file_name().unwrap(), "lib.rs");
        assert!(!used.exists(), "the temporary folder is gone");
        assert!(used.starts_with(std::env::temp_dir()), "{}", used.display());
    }
}

#[cfg(test)]
mod edit_tests {
    use std::collections::BTreeMap;

    use super::edit_argv;

    #[test]
    fn a_configured_extension_opens_in_its_program_without_the_line() {
        let openers = BTreeMap::from([("csv".to_owned(), "pln -w 40".to_owned())]);
        assert_eq!(
            edit_argv("/r/data/Sales.CSV", 12, &openers, Some("nvim")).unwrap(),
            ["pln", "-w", "40", "/r/data/Sales.CSV"]
        );
    }

    #[test]
    fn other_files_open_in_the_editor_at_the_line() {
        let openers = BTreeMap::from([("csv".to_owned(), "pln".to_owned())]);
        assert_eq!(
            edit_argv("/r/src/a.rs", 7, &openers, Some("code -w")).unwrap(),
            ["code", "-w", "+7", "/r/src/a.rs"]
        );
        assert_eq!(
            edit_argv("/r/notes", 1, &openers, None).unwrap(),
            ["vi", "+1", "/r/notes"]
        );
    }

    #[test]
    fn a_broken_opener_is_an_error_not_the_editor() {
        let openers = BTreeMap::from([("csv".to_owned(), "pln 'x".to_owned())]);
        assert!(edit_argv("/r/a.csv", 1, &openers, Some("nvim")).is_err());
    }
}

/// The companion's commit and push against the real engine and real Git: the actions send
/// the commands, the engine runs them, and the answers reach the hint line.
#[cfg(test)]
mod remote_real_git {
    use std::path::Path;
    use std::process::Command;
    use std::time::{Duration, Instant};

    use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    use crate::ui::App;

    pub(super) fn git(dir: &Path, args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(dir)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}");
        String::from_utf8(out.stdout).unwrap().trim().to_owned()
    }

    /// Sends what the app asked for and takes the engine's answers until `done` holds.
    pub(super) fn pump(app: &mut App, opened: &super::Opened, done: impl Fn(&App) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(20);
        while !done(app) {
            assert!(Instant::now() < deadline, "timed out: {:?}", app.notice);
            for kind in app.take_commands() {
                let id = opened.engine.dispatch(kind.clone());
                app.sent(id, &kind);
            }
            while let Ok(event) = opened.events.try_recv() {
                app.apply(&event);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn press(app: &mut App, code: KeyCode, modifiers: KeyModifiers, now: Instant) {
        app.on_key_at(KeyEvent::new(code, modifiers), now);
    }

    /// The files the open picker lists.
    fn picked(app: &App) -> Vec<String> {
        match app.overlays.last() {
            Some(crate::ui::Overlay::Files { picker, .. }) => {
                picker.hits().iter().map(|hit| hit.path.clone()).collect()
            }
            _ => Vec::new(),
        }
    }

    #[test]
    fn finds_a_file_and_opens_it_at_the_line() {
        let dir = tempfile::tempdir().unwrap();
        git(dir.path(), &["init", "-q", "-b", "main"]);
        git(dir.path(), &["config", "user.email", "test@example.com"]);
        git(dir.path(), &["config", "user.name", "Test"]);
        std::fs::create_dir_all(dir.path().join("src")).unwrap();
        let text = (1..=10)
            .map(|n| format!("let line_{n} = {n};"))
            .collect::<Vec<_>>()
            .join("\n");
        std::fs::write(dir.path().join("src/parser.rs"), text).unwrap();
        std::fs::write(dir.path().join("README.md"), "read me\n").unwrap();
        git(dir.path(), &["add", "."]);
        git(dir.path(), &["commit", "-q", "-m", "first"]);
        // A file never committed is found too.
        std::fs::write(dir.path().join("src/lexer.rs"), "fn lex() {}\n").unwrap();

        let opened = super::open(dir.path()).unwrap();
        let mut app = App::new(opened.status.clone());
        let later = || Instant::now() + Duration::from_secs(2);

        press(&mut app, KeyCode::Char(' '), KeyModifiers::NONE, later());
        press(&mut app, KeyCode::Char('o'), KeyModifiers::NONE, later());
        app.on_paste("lexer");
        pump(&mut app, &opened, |app| picked(app) == ["src/lexer.rs"]);
        for _ in 0.."lexer".len() {
            press(&mut app, KeyCode::Backspace, KeyModifiers::NONE, later());
        }
        app.on_paste("parser:3");
        pump(&mut app, &opened, |app| picked(app) == ["src/parser.rs"]);
        press(&mut app, KeyCode::Enter, KeyModifiers::NONE, later());
        assert_eq!(app.stack.trail(), ["status", "file/src/parser.rs"]);
        pump(&mut app, &opened, |app| {
            app.view().tree.current().is_some_and(|section| {
                matches!(section.item, crate::status::Item::FileLine { index: 2, .. })
            })
        });
    }

    #[test]
    fn commits_the_staged_change_and_pushes_it_to_the_upstream() {
        let remote = tempfile::tempdir().unwrap();
        git(remote.path(), &["init", "-q", "--bare", "-b", "main"]);
        let dir = tempfile::tempdir().unwrap();
        git(dir.path(), &["init", "-q", "-b", "main"]);
        git(dir.path(), &["config", "user.email", "test@example.com"]);
        git(dir.path(), &["config", "user.name", "Test"]);
        std::fs::write(dir.path().join("a.txt"), "one\n").unwrap();
        git(dir.path(), &["add", "a.txt"]);
        git(dir.path(), &["commit", "-q", "-m", "first"]);
        let url = remote.path().to_string_lossy().into_owned();
        git(dir.path(), &["remote", "add", "origin", &url]);
        git(dir.path(), &["push", "-q", "-u", "origin", "main"]);
        std::fs::write(dir.path().join("a.txt"), "two\n").unwrap();
        git(dir.path(), &["add", "a.txt"]);

        let opened = super::open(dir.path()).unwrap();
        let mut app = App::new(opened.status.clone());
        let later = || Instant::now() + Duration::from_secs(2);

        press(&mut app, KeyCode::Char(' '), KeyModifiers::NONE, later());
        press(&mut app, KeyCode::Char('C'), KeyModifiers::SHIFT, later());
        app.on_paste("second");
        press(
            &mut app,
            KeyCode::Char('s'),
            KeyModifiers::CONTROL,
            later() + Duration::from_secs(2),
        );
        pump(&mut app, &opened, |app| {
            app.notice
                .as_deref()
                .is_some_and(|n| n.starts_with("Committed"))
                && app.overlays.is_empty()
        });
        assert_eq!(git(dir.path(), &["log", "-1", "--format=%s"]), "second");
        let head = git(dir.path(), &["rev-parse", "HEAD"]);
        // The status that followed the commit reaches the app: one ahead of origin/main.
        pump(&mut app, &opened, |app| app.repo.status.branch.ahead == 1);

        press(&mut app, KeyCode::Char(' '), KeyModifiers::NONE, later());
        press(&mut app, KeyCode::Char('P'), KeyModifiers::SHIFT, later());
        press(
            &mut app,
            KeyCode::Char('y'),
            KeyModifiers::NONE,
            later() + Duration::from_secs(2),
        );
        pump(&mut app, &opened, |app| {
            app.notice.as_deref() == Some("Pushed.")
        });
        assert_eq!(git(remote.path(), &["rev-parse", "main"]), head);
    }
}

#[cfg(test)]
mod merge_real_git {
    use crate::remote_real_git::{git, pump};
    use crate::ui::App;
    use crate::ui::merge::tests::{goto, pick};
    use std::path::Path;
    use std::process::Command;

    /// A repository whose merge of `feature` into `main` conflicts in `a.txt` and `b.txt`,
    /// two conflicts each. With `rebase`, `feature` is rebased onto `main` instead.
    fn conflicted(dir: &Path, rebase: bool) {
        // Each file's conflicts differ, so a recorded resolution (rerere) of one never fits the
        // other.
        let file = |name: &str, side: &str| {
            format!("head\n{name} {side} one\nmid\n{name} {side} two\ntail\n")
        };
        git(dir, &["init", "-q", "-b", "main"]);
        git(dir, &["config", "user.email", "test@example.com"]);
        git(dir, &["config", "user.name", "Test"]);
        for name in ["a.txt", "b.txt"] {
            std::fs::write(dir.join(name), file(name, "base")).unwrap();
        }
        git(dir, &["add", "."]);
        git(dir, &["commit", "-q", "-m", "base"]);
        git(dir, &["checkout", "-q", "-b", "feature"]);
        for name in ["a.txt", "b.txt"] {
            std::fs::write(dir.join(name), file(name, "feature")).unwrap();
        }
        git(dir, &["commit", "-q", "-am", "Feature wording"]);
        git(dir, &["checkout", "-q", "main"]);
        for name in ["a.txt", "b.txt"] {
            std::fs::write(dir.join(name), file(name, "main")).unwrap();
        }
        git(dir, &["commit", "-q", "-am", "Main wording"]);
        let (branch, args): (&str, &[&str]) = if rebase {
            ("feature", &["rebase", "main"])
        } else {
            ("main", &["merge", "feature"])
        };
        git(dir, &["checkout", "-q", branch]);
        let out = Command::new("git")
            .args(args)
            .current_dir(dir)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .output()
            .unwrap();
        assert!(!out.status.success(), "the operation stops on conflicts");
    }

    fn open_app(dir: &Path) -> (App, crate::Opened) {
        let opened = crate::open(dir).unwrap();
        let mut app = App::new(opened.status.clone());
        app.features = gm_schema::FeatureSet::all();
        (app, opened)
    }

    /// Opens the merge screen on `path` and waits for it.
    fn open_merge(app: &mut App, opened: &crate::Opened, path: &str) {
        goto(app, path);
        app.on_key(ratatui::crossterm::event::KeyEvent::from(
            ratatui::crossterm::event::KeyCode::Enter,
        ));
        pump(app, opened, |app| {
            app.merge().is_some_and(|m| m.state.path() == path)
        });
    }

    /// Picks `keys` on both conflicts of the open file and applies it.
    fn resolve_all(app: &mut App, keys: &str) {
        pick(app, "] c");
        pick(app, keys);
        pick(app, "] c");
        pick(app, keys);
        pick(app, "<space> m a");
    }

    #[test]
    fn picking_applying_writes_stages_and_moves_on_until_status() {
        let dir = tempfile::tempdir().unwrap();
        conflicted(dir.path(), false);
        let (mut app, opened) = open_app(dir.path());
        open_merge(&mut app, &opened, "a.txt");
        resolve_all(&mut app, "<space> m r");
        // The next conflicted file opens by itself.
        pump(&mut app, &opened, |app| {
            app.merge().is_some_and(|m| m.state.path() == "b.txt")
        });
        let a = std::fs::read_to_string(dir.path().join("a.txt")).unwrap();
        assert_eq!(a, "head\na.txt feature one\nmid\na.txt feature two\ntail\n");
        let staged = git(dir.path(), &["diff", "--cached", "--name-only"]);
        assert!(staged.contains("a.txt"), "{staged}");
        assert!(!git(dir.path(), &["diff", "--name-only", "--diff-filter=U"]).contains("a.txt"));

        resolve_all(&mut app, "<space> m l");
        pump(&mut app, &opened, |app| app.merge().is_none());
        let b = std::fs::read_to_string(dir.path().join("b.txt")).unwrap();
        assert_eq!(b, "head\nb.txt main one\nmid\nb.txt main two\ntail\n");
        assert!(
            git(dir.path(), &["diff", "--name-only", "--diff-filter=U"]).is_empty(),
            "no conflicted entry is left"
        );
        assert_eq!(app.stack.depth(), 1, "back on Status");
    }

    #[test]
    fn a_rebase_labels_the_sides_by_role() {
        let dir = tempfile::tempdir().unwrap();
        conflicted(dir.path(), true);
        let (mut app, opened) = open_app(dir.path());
        open_merge(&mut app, &opened, "a.txt");
        let state = &app.merge().unwrap().state;
        let left = state.side_title(gm_view::conflict::Side::Left);
        let right = state.side_title(gm_view::conflict::Side::Right);
        assert!(left.contains("new parent"), "{left}");
        assert!(right.contains("commit being replayed"), "{right}");
    }
}

/// The History screen against a real repository: the graph of a merge, the pages of a long
/// history, the list read again after a rebase, and nothing written (D278).
#[cfg(test)]
mod history_real_git {
    use std::fmt::Write as _;
    use std::io::Write as _;
    use std::path::Path;
    use std::process::{Command, Stdio};

    use crate::graph_cells;
    use crate::remote_real_git::{git, pump};
    use crate::status::Item;
    use crate::ui::App;
    use crate::ui::merge::tests::pick;

    /// A linear history of `count` commits on `main`, made in one `git fast-import` so it
    /// takes no time.
    fn long_history(dir: &Path, count: usize) {
        git(dir, &["init", "-q", "-b", "main"]);
        git(dir, &["config", "user.email", "test@example.com"]);
        git(dir, &["config", "user.name", "Test"]);
        let mut stream = String::new();
        for n in 1..=count {
            let message = format!("commit {n}");
            let content = format!("version {n}");
            write!(
                stream,
                "commit refs/heads/main\nmark :{n}\ncommitter Test <test@example.com> {} +0000\ndata {}\n{message}\n",
                1_700_000_000 + n,
                message.len()
            )
            .unwrap();
            if n > 1 {
                writeln!(stream, "from :{}", n - 1).unwrap();
            }
            write!(
                stream,
                "M 100644 inline f.txt\ndata {}\n{content}\n\n",
                content.len()
            )
            .unwrap();
        }
        let mut child = Command::new("git")
            .args(["fast-import", "--quiet"])
            .current_dir(dir)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(stream.as_bytes())
            .unwrap();
        assert!(child.wait().unwrap().success());
        git(dir, &["checkout", "-q", "-f", "main"]);
    }

    /// `feat` with two commits, merged into `main` without a fast-forward.
    fn merged(dir: &Path) {
        git(dir, &["checkout", "-q", "-b", "feat"]);
        for name in ["one", "two"] {
            std::fs::write(dir.join(format!("{name}.txt")), name).unwrap();
            git(dir, &["add", "."]);
            git(dir, &["commit", "-q", "-m", &format!("feat {name}")]);
        }
        git(dir, &["checkout", "-q", "main"]);
        std::fs::write(dir.join("main.txt"), "main").unwrap();
        git(dir, &["add", "."]);
        git(dir, &["commit", "-q", "-m", "main work"]);
        git(dir, &["merge", "-q", "--no-ff", "-m", "Merge feat", "feat"]);
    }

    fn open_history(app: &mut App, opened: &crate::Opened) {
        pick(app, "g h");
        pump(app, opened, |app| {
            app.repo
                .history
                .as_ref()
                .is_some_and(|list| list.walk == crate::history_screens::Walk::Open)
        });
    }

    fn cursor_oid(app: &App) -> Option<String> {
        let list = app.repo.history.as_ref()?;
        match &app.view().tree.current()?.item {
            Item::HistoryCommit { index } => list.commits.get(*index).map(|c| c.oid.clone()),
            _ => None,
        }
    }

    fn refs(dir: &Path) -> String {
        git(dir, &["for-each-ref"])
    }

    #[test]
    fn a_real_merge_draws_its_fork_and_its_join_and_the_pages_do_not_move_it() {
        let dir = tempfile::tempdir().unwrap();
        long_history(dir.path(), 450);
        merged(dir.path());
        let before = refs(dir.path());
        let opened = crate::open(dir.path()).unwrap();
        let mut app = App::new(opened.status.clone());
        open_history(&mut app, &opened);

        let list = app.repo.history.as_ref().unwrap();
        assert_eq!(list.commits.len(), 200, "the first page");
        assert_eq!(list.commits[0].subject, "Merge feat");
        let columns = list.layout.width_columns();
        let fork = graph_cells::fork_cells(list.layout.row(0).unwrap(), columns).unwrap();
        assert!(graph_cells::text(&fork).starts_with("├─╮"), "{fork:?}");
        let top = list.layout.row(0).unwrap().clone();

        // The cursor at the end asks for the next pages; the rows above never change.
        pick(&mut app, "G");
        pump(&mut app, &opened, |app| {
            app.repo
                .history
                .as_ref()
                .is_some_and(|list| list.commits.len() > 200)
        });
        let list = app.repo.history.as_ref().unwrap();
        assert_eq!(list.layout.row(0), Some(&top));
        assert_eq!(list.layout.len(), list.commits.len());

        // Reading wrote no ref.
        assert_eq!(refs(dir.path()), before);
    }

    #[test]
    fn a_rebase_from_another_pane_reads_the_list_again_and_keeps_the_cursor() {
        let dir = tempfile::tempdir().unwrap();
        long_history(dir.path(), 60);
        git(dir.path(), &["checkout", "-q", "-b", "topic"]);
        std::fs::write(dir.path().join("topic.txt"), "topic").unwrap();
        git(dir.path(), &["add", "."]);
        git(dir.path(), &["commit", "-q", "-m", "topic work"]);
        git(dir.path(), &["checkout", "-q", "main"]);
        std::fs::write(dir.path().join("later.txt"), "later").unwrap();
        git(dir.path(), &["add", "."]);
        git(dir.path(), &["commit", "-q", "-m", "later on main"]);
        git(dir.path(), &["checkout", "-q", "topic"]);
        let opened = crate::open(dir.path()).unwrap();
        let mut app = App::new(opened.status.clone());
        open_history(&mut app, &opened);

        // The cursor on a commit the rebase leaves alone.
        let wanted = app
            .repo
            .history
            .as_ref()
            .unwrap()
            .commits
            .iter()
            .position(|c| c.subject == "commit 30")
            .unwrap();
        let id = format!("commit/{wanted}");
        assert!(app.view_mut().tree.move_to_id(&id));
        let wanted_oid = cursor_oid(&app).unwrap();
        let old_tip = git(dir.path(), &["rev-parse", "topic"]);

        git(dir.path(), &["rebase", "-q", "main"]);
        let new_tip = git(dir.path(), &["rev-parse", "topic"]);
        assert_ne!(old_tip, new_tip);
        opened.watch.request();
        pump(&mut app, &opened, |app| {
            app.repo.history.as_ref().is_some_and(|list| {
                list.index_of(&new_tip).is_some() && list.index_of(&old_tip).is_none()
            })
        });
        assert_eq!(cursor_oid(&app), Some(wanted_oid));
    }
}
