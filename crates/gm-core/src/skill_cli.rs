//! `gitmaster skill …` (docs/reference/cli.md, "Skills").
//!
//! Installs the agent skills built into the binary (`crates/gm-core/skills/`), each a folder with a
//! `SKILL.md`, into the folders where coding agents look for them: `~/.claude/skills` and
//! `~/.agents/skills`. Installing again replaces the files, so a new gitmaster brings its skills up
//! to date. An installed `SKILL.md` carries a marker line; a file without it was written by
//! someone else and is replaced only with `--force`.

use std::io::Write;
use std::path::{Path, PathBuf};

use crate::worktree_cli::{Args, Failure};

const USAGE: &str = "usage: gitmaster skill list
       gitmaster skill show [<name>]
       gitmaster skill install [<name>] [--to claude|agents|<dir>]... [--force]

Without --to, install writes to ~/.claude/skills and ~/.agents/skills, each one whose tool folder
(~/.claude, ~/.agents) exists. Installing again replaces what an earlier install wrote.
";

/// A skill built into the binary.
pub struct Skill {
    pub name: &'static str,
    /// The text of its `SKILL.md`.
    pub text: &'static str,
}

/// Every skill the binary carries.
pub const SKILLS: &[Skill] = &[
    Skill {
        name: "gitmaster",
        text: include_str!("../skills/gitmaster/SKILL.md"),
    },
    Skill {
        name: "create-reviewer",
        text: include_str!("../skills/create-reviewer/SKILL.md"),
    },
    Skill {
        name: "run-reviewers",
        text: include_str!("../skills/run-reviewers/SKILL.md"),
    },
];

/// The start of the line that marks a `SKILL.md` as written by `gitmaster skill install`.
const MARKER: &str = "<!-- Installed by gitmaster";

/// The folders the skills go to by name: the folder under the home directory, and the tool
/// folder that must exist for a plain `install` to use it.
const KNOWN: [(&str, &str); 2] = [("claude", ".claude"), ("agents", ".agents")];

/// What the commands need from the process.
#[derive(Clone, Debug)]
pub struct Env {
    pub cwd: PathBuf,
    pub home: Option<PathBuf>,
    /// The version written into the marker line.
    pub version: String,
}

impl Env {
    #[must_use]
    pub fn from_process(version: &str) -> Self {
        Self {
            cwd: std::env::current_dir().unwrap_or_default(),
            home: std::env::var_os("HOME")
                .filter(|h| !h.is_empty())
                .map(PathBuf::from),
            version: version.to_owned(),
        }
    }
}

/// Runs `gitmaster skill <words…>` and returns its exit status.
pub fn command(words: &[String], version: &str, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    run(words, &Env::from_process(version), out, err)
}

/// `command` with the environment passed in.
pub fn run(words: &[String], env: &Env, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let Some((name, rest)) = words.split_first() else {
        let _ = write!(err, "{USAGE}");
        return 2;
    };
    let result = match name.as_str() {
        "list" => list(rest, out),
        "show" => show(rest, out),
        "install" => install(rest, env, out, err),
        "--help" | "-h" | "help" => {
            let _ = write!(out, "{USAGE}");
            Ok(())
        }
        _ => Err(Failure::Usage(format!("unknown subcommand '{name}'"))),
    };
    match result {
        Ok(()) => 0,
        Err(Failure::Usage(message)) => {
            let _ = writeln!(err, "gitmaster: {message}");
            let _ = write!(err, "{USAGE}");
            2
        }
        Err(Failure::Run(message)) => {
            let _ = writeln!(err, "gitmaster: {message}");
            1
        }
    }
}

/// The skills a command names: one by name, or all of them.
fn chosen(name: Option<&String>) -> Result<Vec<&'static Skill>, Failure> {
    match name {
        None => Ok(SKILLS.iter().collect()),
        Some(name) => SKILLS
            .iter()
            .find(|s| s.name == name)
            .map(|s| vec![s])
            .ok_or_else(|| Failure::Run(format!("no skill named '{name}'"))),
    }
}

/// The `description` of a skill's front matter.
fn description(skill: &Skill) -> &str {
    skill
        .text
        .lines()
        .find_map(|line| line.strip_prefix("description:"))
        .map_or("", str::trim)
}

fn list(words: &[String], out: &mut dyn Write) -> Result<(), Failure> {
    let args = Args::parse(words, &[], &[])?;
    args.exactly(0, "no argument")?;
    for skill in SKILLS {
        writeln!(out, "{}\t{}", skill.name, description(skill))?;
    }
    Ok(())
}

fn show(words: &[String], out: &mut dyn Write) -> Result<(), Failure> {
    let args = Args::parse(words, &[], &[])?;
    if args.positional.len() > 1 {
        return Err(Failure::Usage("expected at most one skill name".into()));
    }
    for skill in chosen(args.positional.first())? {
        write!(out, "{}", skill.text)?;
    }
    Ok(())
}

/// The `SKILL.md` as installed: the skill with the marker line after its front matter, where an
/// agent does not read it as an instruction.
#[must_use]
pub fn installed_text(skill: &Skill, version: &str) -> String {
    let marker = format!(
        "{MARKER} {version} (`gitmaster skill install`); installing again replaces this file. -->\n"
    );
    match skill.text.strip_prefix("---\n").and_then(|rest| {
        let end = rest.find("\n---\n")? + "\n---\n".len();
        Some((&rest[..end], &rest[end..]))
    }) {
        Some((front, body)) => format!("---\n{front}{marker}{body}"),
        None => format!("{marker}{}", skill.text),
    }
}

/// The skills folders to install into.
fn targets(args: &Args, env: &Env, err: &mut dyn Write) -> Result<Vec<PathBuf>, Failure> {
    let home = || {
        env.home
            .clone()
            .ok_or_else(|| Failure::Run("there is no home directory (HOME is not set)".into()))
    };
    let named = args.values("to");
    if named.is_empty() {
        let home = home()?;
        let found: Vec<PathBuf> = KNOWN
            .iter()
            .filter(|(_, tool)| home.join(tool).is_dir())
            .map(|(_, tool)| home.join(tool).join("skills"))
            .collect();
        if found.is_empty() {
            return Err(Failure::Run(
                "neither ~/.claude nor ~/.agents exists: name where to install with --to claude, --to agents or --to <dir>".into(),
            ));
        }
        for (_, tool) in KNOWN.iter().filter(|(_, t)| !home.join(t).is_dir()) {
            let _ = writeln!(err, "skipped ~/{tool}/skills: ~/{tool} does not exist");
        }
        return Ok(found);
    }
    named
        .into_iter()
        .map(|spec| {
            if let Some((_, tool)) = KNOWN.iter().find(|(name, _)| *name == spec) {
                return Ok(home()?.join(tool).join("skills"));
            }
            Ok(match spec.strip_prefix("~/") {
                Some(rest) => home()?.join(rest),
                None => env.cwd.join(spec),
            })
        })
        .collect()
}

fn install(
    words: &[String],
    env: &Env,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<(), Failure> {
    let args = Args::parse(words, &["to"], &["force"])?;
    if args.positional.len() > 1 {
        return Err(Failure::Usage("expected at most one skill name".into()));
    }
    let skills = chosen(args.positional.first())?;
    let force = args.switch("force");
    let mut failed = Vec::new();
    for dir in targets(&args, env, err)? {
        for skill in &skills {
            match write_skill(&dir, skill, &env.version, force) {
                Ok(path) => writeln!(out, "{}", path.display())?,
                Err(reason) => {
                    let _ = writeln!(err, "gitmaster: {reason}");
                    failed.push(reason);
                }
            }
        }
    }
    if failed.is_empty() {
        Ok(())
    } else {
        Err(Failure::Run(format!(
            "{} skill(s) not installed",
            failed.len()
        )))
    }
}

/// Writes `skill` into `<dir>/<name>/SKILL.md` and returns that path. A `SKILL.md` there without
/// the marker is someone else's, replaced only with `force`.
fn write_skill(dir: &Path, skill: &Skill, version: &str, force: bool) -> Result<PathBuf, String> {
    let folder = dir.join(skill.name);
    let path = folder.join("SKILL.md");
    if !force
        && let Ok(existing) = std::fs::read_to_string(&path)
        && !existing.lines().any(|line| line.starts_with(MARKER))
    {
        return Err(format!(
            "{} was not installed by gitmaster: kept it (pass --force to replace it)",
            path.display()
        ));
    }
    std::fs::create_dir_all(&folder)
        .map_err(|e| format!("cannot create {}: {e}", folder.display()))?;
    let temp = folder.join(".SKILL.md.tmp");
    std::fs::write(&temp, installed_text(skill, version))
        .and_then(|()| std::fs::rename(&temp, &path))
        .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(home: &Path) -> Env {
        Env {
            cwd: home.to_path_buf(),
            home: Some(home.to_path_buf()),
            version: "1.2.3".into(),
        }
    }

    fn run_in(home: &Path, words: &[&str]) -> (i32, String, String) {
        let words: Vec<String> = words.iter().map(|w| (*w).to_owned()).collect();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = run(&words, &env(home), &mut out, &mut err);
        (
            code,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    }

    #[test]
    fn every_skill_has_front_matter_with_its_name_and_a_description() {
        for skill in SKILLS {
            assert!(skill.text.starts_with("---\n"), "{}", skill.name);
            assert!(skill.text.contains(&format!("\nname: {}\n", skill.name)));
            assert!(!description(skill).is_empty());
        }
    }

    #[test]
    fn the_marker_goes_after_the_front_matter() {
        let text = installed_text(&SKILLS[0], "1.2.3");
        assert!(text.starts_with("---\nname: gitmaster\n"));
        let marker = text.lines().position(|l| l.starts_with(MARKER)).unwrap();
        let closing = text.lines().skip(1).position(|l| l == "---").unwrap() + 1;
        assert_eq!(marker, closing + 1);
        assert!(text.contains("gitmaster 1.2.3"));
    }

    #[test]
    fn install_goes_where_the_tools_are_and_again_replaces_it() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        let (code, _, err) = run_in(home, &["install"]);
        assert_eq!(code, 1);
        assert!(err.contains("--to"), "{err}");

        std::fs::create_dir(home.join(".claude")).unwrap();
        let (code, out, err) = run_in(home, &["install"]);
        assert_eq!(code, 0, "{err}");
        let path = home.join(".claude/skills/gitmaster/SKILL.md");
        let written: Vec<String> = SKILLS
            .iter()
            .map(|s| {
                format!(
                    "{}\n",
                    home.join(".claude/skills")
                        .join(s.name)
                        .join("SKILL.md")
                        .display()
                )
            })
            .collect();
        assert_eq!(out, written.concat());
        assert!(err.contains("skipped ~/.agents/skills"), "{err}");
        assert!(!home.join(".agents").exists());

        std::fs::write(&path, "old").unwrap();
        // A file without the marker is someone else's.
        let (code, _, err) = run_in(home, &["install"]);
        assert_eq!(code, 1);
        assert!(err.contains("--force"), "{err}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "old");
        let (code, _, _) = run_in(home, &["install", "--force"]);
        assert_eq!(code, 0);
        let (code, _, _) = run_in(home, &["install"]);
        assert_eq!(code, 0);
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            installed_text(&SKILLS[0], "1.2.3")
        );
    }

    #[test]
    fn to_names_a_known_place_or_a_folder() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        let (code, out, _) = run_in(
            home,
            &["install", "gitmaster", "--to", "agents", "--to", "x"],
        );
        assert_eq!(code, 0);
        assert_eq!(
            out,
            format!(
                "{}\n{}\n",
                home.join(".agents/skills/gitmaster/SKILL.md").display(),
                home.join("x/gitmaster/SKILL.md").display()
            )
        );
        assert_eq!(run_in(home, &["install", "nope", "--to", "x"]).0, 1);
    }

    #[test]
    fn list_and_show_print_the_skills() {
        let home = tempfile::tempdir().unwrap();
        let (code, out, _) = run_in(home.path(), &["list"]);
        assert_eq!(code, 0);
        assert!(
            out.starts_with("gitmaster\tWork through local code review"),
            "{out}"
        );
        let (_, out, _) = run_in(home.path(), &["show", "gitmaster"]);
        assert_eq!(out, SKILLS[0].text);
        assert_eq!(run_in(home.path(), &[]).0, 2);
    }
}
