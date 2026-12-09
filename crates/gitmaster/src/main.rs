//! `gitmaster` is a command line first: with no argument it prints what it can do, and only
//! `gitmaster gui [PATH]` opens the window, so an agent that runs `gitmaster` in a shell never
//! opens a window by accident. `gitmaster --version` prints the version. `gitmaster worktree …`,
//! `gitmaster workspace …` and `gitmaster review …` are one-shot: they open no window and keep no
//! process (docs/reference/cli.md). `gitmaster manual` prints the documentation built into the
//! binary from `docs/`. `gitmaster tui` runs the terminal companion until the person quits.
//!
//! The desktop entry runs `gitmaster gui`. The macOS app bundle cannot pass an argument, so its
//! `Info.plist` sets `GITMASTER_APP` and a bare `gitmaster` with that variable opens the window.

mod shell_env;

use std::time::Duration;

use gm_core::command_log::CommandLog;
use gm_core::git::SubprocessGit;

/// Set by the macOS app bundle (`packaging/macos/Info.plist`), which starts the binary with no
/// argument: it asks for the window.
const APP_VAR: &str = "GITMASTER_APP";

/// What `gitmaster plugins` prints: where the agent skills live and how to install them. The
/// skills are in their own repository (docs/reference/cli.md, "Skills").
const PLUGINS_HEADER: &str =
    "The skills that teach coding agents to use this command line are a plugin in
https://github.com/gustavofsantos/git-master-ai:

  gitmaster        work through your review comments
  create-reviewer  write an agent reviewer with one narrow point of view
  run-reviewers    run every reviewer on the branch's change and record verdicts
";

const PLUGINS_CLAUDE: &str = "
Claude Code:
  claude plugin marketplace add gustavofsantos/git-master-ai
  claude plugin install gitmaster@gitmaster
  Update: claude plugin marketplace update gitmaster && claude plugin update gitmaster@gitmaster
";

const PLUGINS_CURSOR: &str = "
Cursor:
  Add https://github.com/gustavofsantos/git-master-ai as a plugin marketplace (dashboard:
  Settings > Plugins > Import from Repo, or
  cursor-agent plugin marketplace add https://github.com/gustavofsantos/git-master-ai)
  and install the gitmaster plugin from it.
";

const PLUGINS_OTHER: &str = "
Other agents that read skills: copy the folders of gitmaster/skills/ from that repository into
~/.agents/skills (or ~/.claude/skills).
";

/// The text of `gitmaster plugins [claude|cursor]`, or `None` for a wrong command line.
fn plugins_text(words: &[String]) -> Option<String> {
    let body = match words {
        [] => format!("{PLUGINS_CLAUDE}{PLUGINS_CURSOR}{PLUGINS_OTHER}"),
        [tool] if tool == "claude" => PLUGINS_CLAUDE.to_owned(),
        [tool] if tool == "cursor" => PLUGINS_CURSOR.to_owned(),
        _ => return None,
    };
    Some(format!("{PLUGINS_HEADER}{body}"))
}

const HELP: &str = "gitmaster: a Git client for the desktop, the terminal and the command line.

usage: gitmaster <command> [<args>]

Commands:
  gui [PATH]     Open the window on the repository at PATH or around the current directory.
  tui [PATH]     Run the terminal companion in this terminal until you quit it.
  review         Read and write local review comments on the code.
  worktree       List, find, create and remove worktrees.
  workspace      Create and look after workspaces of several repositories.
  plugins        Show how to install the skills for coding agents (Claude Code, Cursor).
  manual [PAGE]  Print the manual.

  --version      Print the version.
  --help         Print this help.

Run 'gitmaster <command>' with no argument for its usage, and 'gitmaster manual reference/cli'
for the whole command line. Only 'gitmaster gui' opens a window.
";

fn main() {
    let mut args = std::env::args().skip(1);
    let first = args.next();
    let words: Vec<String> = args.collect();
    let Some(first) = first else {
        if std::env::var_os(APP_VAR).is_some_and(|v| !v.is_empty()) {
            gui(None);
        }
        print!("{HELP}");
        return;
    };
    let code = match first.as_str() {
        "--version" => {
            println!("gitmaster {}", version());
            0
        }
        "--help" | "-h" | "help" => {
            print!("{HELP}");
            0
        }
        "gui" => match words.as_slice() {
            [] => gui(None),
            [path] if !path.starts_with('-') => gui(Some(path)),
            _ => {
                eprintln!("usage: gitmaster gui [PATH]");
                2
            }
        },
        "manual" => manual_command(&words),
        "plugins" => match plugins_text(&words) {
            Some(text) => {
                print!("{text}");
                0
            }
            None => {
                eprintln!("usage: gitmaster plugins [claude|cursor]");
                2
            }
        },
        // The terminal companion: no window, no GPUI.
        "tui" => gm_tui::command(&words),
        name => engine_command(name, &words).unwrap_or_else(|| unknown(name)),
    };
    std::process::exit(code);
}

/// A first word that is no command: never a window, even when it names a folder.
fn unknown(name: &str) -> i32 {
    if std::path::Path::new(name).exists() {
        eprintln!(
            "gitmaster: '{name}' is not a command; to open it in the window, run: gitmaster gui {name}"
        );
    } else {
        eprintln!("gitmaster: '{name}' is not a command");
    }
    eprint!("{HELP}");
    2
}

/// Opens the window on `path`, or on the current directory, and runs until it closes.
fn gui(path: Option<&str>) -> ! {
    let from_argument = path.is_some();
    let path = match path {
        Some(path) => std::path::absolute(path),
        None => std::env::current_dir(),
    };
    let path = match path {
        Ok(path) => path,
        Err(error) => {
            eprintln!("gitmaster: {error}");
            std::process::exit(1);
        }
    };
    let command_log = CommandLog::default();
    let git = SubprocessGit {
        log: Some(command_log.clone()),
        ..SubprocessGit::default()
    };
    if let Ok(shell) = std::env::var("SHELL") {
        // The window does not wait for the shell; a failure only means git
        // keeps the PATH this process was started with.
        let slot = git.login_path.clone();
        std::thread::spawn(move || {
            if let Ok(path) = shell_env::login_path(&shell, Duration::from_secs(10)) {
                let _ = slot.set(path);
            }
        });
    }
    let login_path = git.login_path.clone();
    let engine = gm_core::spawn(Box::new(git));
    // Started before the window dispatches its open, so the watcher sees the repository open.
    let watch = gm_core::watch::spawn(engine.clone(), login_path);
    let start = gm_ui::StartPath {
        path: path.to_string_lossy().into_owned(),
        from_argument,
    };
    gm_ui::run(engine, command_log, watch, start);
    std::process::exit(0);
}

/// `gitmaster manual` (docs/reference/cli.md): the documentation as text, for a pager.
fn manual_command(words: &[String]) -> i32 {
    use std::io::IsTerminal;
    let stdout = std::io::stdout();
    let terminal = gm_docs::manual::Terminal {
        is_terminal: stdout.is_terminal(),
        no_color: std::env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty()),
    };
    gm_docs::manual::command(
        words,
        version(),
        terminal,
        &mut stdout.lock(),
        &mut std::io::stderr().lock(),
    )
}

/// Runs the one-shot subcommand `name` that lives in `gm-core` (`worktree`, `workspace`,
/// `review`) and returns its exit status, or `None` when `name` is not one of them.
fn engine_command(name: &str, words: &[String]) -> Option<i32> {
    let mut out = std::io::stdout().lock();
    let mut err = std::io::stderr().lock();
    match name {
        "worktree" => Some(gm_core::worktree_cli::command(
            words,
            &mut std::io::stdin().lock(),
            &mut out,
            &mut err,
        )),
        "workspace" => Some(gm_core::workspace_cli::command(
            words,
            &mut std::io::stdin().lock(),
            &mut out,
            &mut err,
        )),
        "review" => Some(gm_core::review_cli::command(
            words,
            &mut std::io::stdin().lock(),
            &mut out,
            &mut err,
        )),
        _ => None,
    }
}

/// The version `--version` prints: the release tag the binary was built for, or the package version.
fn version() -> &'static str {
    display_version(option_env!("GITMASTER_VERSION"), env!("CARGO_PKG_VERSION"))
}

/// `tag` without its leading `v`, or `fallback` when there is no tag.
fn display_version<'a>(tag: Option<&'a str>, fallback: &'a str) -> &'a str {
    match tag.map(|tag| tag.strip_prefix('v').unwrap_or(tag)) {
        Some(version) if !version.is_empty() => version,
        _ => fallback,
    }
}

#[cfg(test)]
mod tests {
    use super::{display_version, plugins_text};

    fn words(list: &[&str]) -> Vec<String> {
        list.iter().map(|w| (*w).to_owned()).collect()
    }

    #[test]
    fn plugins_shows_every_tool_or_the_one_named() {
        let all = plugins_text(&[]).unwrap();
        assert!(all.contains("claude plugin install gitmaster@gitmaster"));
        assert!(all.contains("Cursor:"));
        assert!(all.contains("~/.agents/skills"));
        let claude = plugins_text(&words(&["claude"])).unwrap();
        assert!(claude.contains("claude plugin marketplace add") && !claude.contains("Cursor:"));
        let cursor = plugins_text(&words(&["cursor"])).unwrap();
        assert!(cursor.contains("Cursor:") && !cursor.contains("claude plugin"));
        assert!(plugins_text(&words(&["nope"])).is_none());
        assert!(plugins_text(&words(&["claude", "cursor"])).is_none());
    }

    #[test]
    fn version_comes_from_the_package() {
        assert!(!env!("CARGO_PKG_VERSION").is_empty());
    }

    #[test]
    fn the_leading_v_of_a_tag_is_dropped() {
        assert_eq!(
            display_version(Some("v0.1.0-beta.1"), "0.0.0"),
            "0.1.0-beta.1"
        );
        assert_eq!(display_version(Some("0.2.0"), "0.0.0"), "0.2.0");
    }

    #[test]
    fn without_a_tag_the_package_version_is_used() {
        assert_eq!(display_version(None, "0.3.0"), "0.3.0");
        assert_eq!(display_version(Some("v"), "0.3.0"), "0.3.0");
        assert_eq!(display_version(Some(""), "0.3.0"), "0.3.0");
    }
}
