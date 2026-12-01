//! Runs the built `gitmaster` binary for what it does before any subcommand (docs/reference/cli.md):
//! with no argument, with an unknown word or a path, and that `review` reaches its commands. None of
//! these opens a window; only `gitmaster gui` does, and it is not run here.

use std::path::Path;
use std::process::{Command, Output};

const BINARY: &str = env!("CARGO_BIN_EXE_gitmaster");

fn gitmaster(args: &[&str], dir: &Path) -> Output {
    Command::new(BINARY)
        .args(args)
        .current_dir(dir)
        .env_remove("GITMASTER_APP")
        .env_remove("GITMASTER_AGENT")
        .output()
        .expect("run gitmaster")
}

#[test]
fn a_bare_gitmaster_prints_its_commands_and_opens_nothing() {
    let base = tempfile::tempdir().expect("scratch dir");
    for args in [&[][..], &["--help"][..]] {
        let output = gitmaster(args, base.path());
        assert_eq!(output.status.code(), Some(0));
        let text = String::from_utf8_lossy(&output.stdout);
        assert!(text.contains("usage: gitmaster <command>"), "{text}");
        assert!(text.contains("gui [PATH]"), "{text}");
        assert!(text.contains("review"), "{text}");
    }
}

#[test]
fn a_path_is_not_a_command_and_names_gui() {
    let base = tempfile::tempdir().expect("scratch dir");
    let output = gitmaster(&["."], base.path());
    assert_eq!(output.status.code(), Some(2));
    let text = String::from_utf8_lossy(&output.stderr);
    assert!(text.contains("run: gitmaster gui ."), "{text}");
    let output = gitmaster(&["nope"], base.path());
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("'nope' is not a command"));
}

#[test]
fn gui_takes_at_most_one_path() {
    let base = tempfile::tempdir().expect("scratch dir");
    let output = gitmaster(&["gui", "a", "b"], base.path());
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("usage: gitmaster gui [PATH]"));
}

#[test]
fn the_binary_routes_review() {
    let base = tempfile::tempdir().expect("scratch dir");
    let output = gitmaster(&["review"], base.path());
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("usage: gitmaster review"));
    let output = gitmaster(&["review", "list"], base.path());
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("not inside a git repository"));
}
