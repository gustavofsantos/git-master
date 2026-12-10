//! The app's preferences, kept in Git's configuration (docs/reference/configuration.md).
//!
//! Every preference is a `gitmaster.*` key, so the base values live in `~/.gitconfig`, can be
//! tracked with the rest of the user's dotfiles, and a repository overrides them in its own
//! `.git/config` the way Git's own options are overridden. Reads go through `git config`, so Git's
//! layers and `include` rules apply: system, global, repository, worktree.
//!
//! | Key | Meaning |
//! |---|---|
//! | `gitmaster.diffLayout` | `unified` (default) or `split` |
//! | `gitmaster.authorPictures` | boolean, default off |
//! | `gitmaster.lineWrap` | boolean, default on: the terminal companion's File screen wraps long lines |
//! | `gitmaster.images` | `auto` (default), `kitty` or `off`: images in the terminal companion |
//! | `gitmaster.tips` | boolean, default on: the terminal companion shows a tip when it starts |
//! | `gitmaster-open.<extension>.command` | the program the terminal companion opens such files with |
//!
//! An empty `gitmaster-open.<extension>.command` clears what the layers below it set, so a
//! repository can remove a global entry.
//!
//! The preferences used to live in `settings.json`. `migrate_legacy` moves them into the global
//! configuration once and sets the file aside.

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

/// The layout of the commit diff.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DiffLayout {
    #[default]
    Unified,
    Split,
}

/// What `gitmaster.images` asks of the terminal companion.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TerminalImages {
    /// Images where the terminal is known to draw them.
    #[default]
    Auto,
    /// Images whatever the terminal seems to be.
    Kitty,
    /// No images: a line of text names them.
    Off,
}

/// The preferences the app keeps. Each field has its default when no layer sets it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    pub diff_layout: DiffLayout,
    /// Whether author pictures are looked up on Gravatar. Off until chosen, because a lookup
    /// sends a hash of the author's email to a third party.
    pub author_pictures: bool,
    /// Whether the terminal companion's File screen wraps long lines; `None` when no layer
    /// sets it, which wraps. Read only: the app has no control that writes it.
    pub line_wrap: Option<bool>,
    /// Whether the terminal companion shows a tip when it starts; `None` when no layer sets
    /// it, which shows them. Read only, like `line_wrap`.
    pub tips: Option<bool>,
    /// Whether the terminal companion draws images. Read only, like `line_wrap`.
    pub images: TerminalImages,
    /// The command that opens a file by its extension (lower case, without the dot) instead of
    /// the editor, from `gitmaster-open.<extension>.command`. Read only, like `line_wrap`.
    pub openers: BTreeMap<String, String>,
    /// The family of the monospaced font the window draws code with, from `gitmaster.codeFont`;
    /// `None` keeps the built-in list.
    pub code_font: Option<String>,
}

/// Which Git configuration the commands read and write.
#[derive(Clone, Debug, Default)]
pub struct Source {
    /// Read and write this file as the global configuration, and ignore the system one. For the
    /// tests, which must not see the user's own settings. `None` is the real configuration.
    pub global: Option<PathBuf>,
}

impl Source {
    fn git(&self, dir: Option<&Path>) -> Command {
        let mut command = Command::new("git");
        if let Some(dir) = dir.filter(|dir| dir.is_dir()) {
            command.current_dir(dir);
        }
        if let Some(global) = &self.global {
            command
                .env("GIT_CONFIG_GLOBAL", global)
                .env("GIT_CONFIG_NOSYSTEM", "1");
        }
        command
    }
}

impl Settings {
    /// The settings that apply in `dir`: Git's layers read from there, so a repository's own
    /// values override the global ones. A `dir` that is not a repository, or a Git that cannot
    /// run, reads as the global values, or the defaults.
    #[must_use]
    pub fn load(dir: &Path, source: &Source) -> Self {
        Self::from_entries(&list(source, Some(dir), &["--includes"]))
    }

    /// The settings of the global configuration alone.
    #[must_use]
    pub fn load_global(source: &Source) -> Self {
        Self::from_entries(&list(source, None, &["--global"]))
    }

    /// The settings the entries of `git config --list` give, in order: a later entry overrides
    /// an earlier one. Keys are as Git prints them, with the section and the variable in lower
    /// case.
    #[must_use]
    pub fn from_entries(entries: &[Entry]) -> Self {
        let mut settings = Self::default();
        for entry in entries {
            let value = entry.value.as_deref();
            match entry.key.as_str() {
                "gitmaster.difflayout" => {
                    settings.diff_layout = match value {
                        Some(v) if v.eq_ignore_ascii_case("split") => DiffLayout::Split,
                        _ => DiffLayout::Unified,
                    };
                }
                "gitmaster.authorpictures" => {
                    settings.author_pictures = boolean(value, settings.author_pictures);
                }
                "gitmaster.linewrap" => {
                    settings.line_wrap = Some(boolean(value, settings.line_wrap.unwrap_or(true)));
                }
                "gitmaster.images" => {
                    settings.images = match value.map(str::to_ascii_lowercase).as_deref() {
                        Some("kitty" | "on" | "true" | "yes") => TerminalImages::Kitty,
                        Some("off" | "false" | "no" | "none") => TerminalImages::Off,
                        _ => TerminalImages::Auto,
                    };
                }
                "gitmaster.codefont" => {
                    // An empty value clears what a lower layer set.
                    settings.code_font = value
                        .map(str::trim)
                        .filter(|v| !v.is_empty())
                        .map(str::to_owned);
                }
                "gitmaster.tips" => {
                    settings.tips = Some(boolean(value, settings.tips.unwrap_or(true)));
                }
                key => {
                    if let Some(extension) = key
                        .strip_prefix("gitmaster-open.")
                        .and_then(|rest| rest.strip_suffix(".command"))
                    {
                        let extension = extension.trim_start_matches('.').to_lowercase();
                        match value.map(str::trim).filter(|v| !v.is_empty()) {
                            // An empty value clears what a lower layer set.
                            None => {
                                settings.openers.remove(&extension);
                            }
                            Some(command) if !extension.is_empty() => {
                                settings.openers.insert(extension, command.to_owned());
                            }
                            Some(_) => {}
                        }
                    }
                }
            }
        }
        settings
    }

    /// The settings of a legacy `settings.json` document. Anything of the wrong shape takes its
    /// default.
    #[must_use]
    pub fn from_legacy_json(text: &str) -> Self {
        let Ok(document @ Value::Object(_)) = serde_json::from_str::<Value>(text) else {
            return Self::default();
        };
        Self {
            diff_layout: match document.get("diff_layout").and_then(Value::as_str) {
                Some("split") => DiffLayout::Split,
                _ => DiffLayout::Unified,
            },
            author_pictures: document
                .get("author_pictures")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            line_wrap: None,
            tips: None,
            images: TerminalImages::Auto,
            openers: BTreeMap::new(),
            code_font: None,
        }
    }

    /// Writes into the global configuration whatever differs from what it holds now, and
    /// removes the keys that are back at their default, so `~/.gitconfig` stays small. A
    /// repository's own overrides are not touched.
    pub fn save_global(&self, source: &Source) -> io::Result<()> {
        let current = Self::load_global(source);
        let defaults = Self::default();

        if self.diff_layout != current.diff_layout {
            let value = (self.diff_layout != defaults.diff_layout).then_some("split");
            set(source, "gitmaster.diffLayout", value)?;
        }
        if self.author_pictures != current.author_pictures {
            let value = (self.author_pictures != defaults.author_pictures).then(|| flag(true));
            set(source, "gitmaster.authorPictures", value)?;
        }
        if self.code_font != current.code_font {
            set(source, "gitmaster.codeFont", self.code_font.as_deref())?;
        }
        Ok(())
    }
}

/// One line of `git config --list`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub key: String,
    /// `None` for a key written without `=`, which Git reads as true.
    pub value: Option<String>,
}

/// Git's configuration as entries, in the order Git applies them. Empty when Git fails: a
/// missing file, a directory that is not a repository and a missing `git` all read as "nothing
/// set".
fn list(source: &Source, dir: Option<&Path>, scope: &[&str]) -> Vec<Entry> {
    let output = source
        .git(dir)
        .arg("config")
        .args(scope)
        .args(["--null", "--list"])
        .output();
    let Ok(output) = output else {
        return Vec::new();
    };
    if !output.status.success() {
        return Vec::new();
    }
    parse_list(&output.stdout)
}

/// The entries of the `--null --list` output: `key\nvalue\0`, or `key\0` without a value.
fn parse_list(raw: &[u8]) -> Vec<Entry> {
    raw.split(|&byte| byte == 0)
        .filter(|chunk| !chunk.is_empty())
        .map(|chunk| {
            let text = String::from_utf8_lossy(chunk);
            match text.split_once('\n') {
                Some((key, value)) => Entry {
                    key: key.to_owned(),
                    value: Some(value.to_owned()),
                },
                None => Entry {
                    key: text.into_owned(),
                    value: None,
                },
            }
        })
        .collect()
}

/// Git's boolean: `true`, `yes`, `on`, a non-zero number or no value; `false`, `no`, `off`, `0`.
/// Anything else keeps `current`.
fn boolean(value: Option<&str>, current: bool) -> bool {
    let Some(value) = value else {
        return true;
    };
    match value.trim().to_ascii_lowercase().as_str() {
        "true" | "yes" | "on" | "" => true,
        "false" | "no" | "off" | "0" => false,
        other => other.parse::<i64>().map_or(current, |n| n != 0),
    }
}

fn flag(on: bool) -> &'static str {
    if on { "true" } else { "false" }
}

/// Sets `key` in the global configuration, or removes it when `value` is `None`.
fn set(source: &Source, key: &str, value: Option<&str>) -> io::Result<()> {
    let mut command = source.git(None);
    command.args(["config", "--global"]);
    match value {
        Some(value) => command.args(["--replace-all", key, value]),
        None => command.args(["--unset-all", key]),
    };
    run(&mut command, &[0, 5])
}

fn run(command: &mut Command, accepted: &[i32]) -> io::Result<()> {
    let output = command.output()?;
    if output
        .status
        .code()
        .is_some_and(|code| accepted.contains(&code))
    {
        return Ok(());
    }
    Err(io::Error::other(format!(
        "git config: {}",
        String::from_utf8_lossy(&output.stderr).trim()
    )))
}

/// What `migrate_legacy` did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Migration {
    /// There was no `settings.json`.
    NothingToDo,
    /// The values were written to the global configuration and the file was set aside.
    Moved { file: PathBuf },
}

/// Moves the preferences of the legacy `settings.json` at `path` into the global configuration,
/// then renames the file to `settings.json.migrated`, so it is no longer read. A key the global
/// configuration already sets is left as it is, and a value equal to the default is not written.
/// Safe to run again, and by two processes at once: the second finds no file.
pub fn migrate_legacy(path: &Path, source: &Source) -> io::Result<Migration> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Ok(Migration::NothingToDo);
    };
    let legacy = Settings::from_legacy_json(&text);
    let global = list(source, None, &["--global"]);
    let has = |key: &str| global.iter().any(|entry| entry.key == key);
    let mut merged = Settings::from_entries(&global);
    if !has("gitmaster.difflayout") {
        merged.diff_layout = legacy.diff_layout;
    }
    if !has("gitmaster.authorpictures") {
        merged.author_pictures = legacy.author_pictures;
    }
    merged.save_global(source)?;
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".migrated");
    let file = path.with_file_name(name);
    std::fs::rename(path, &file)?;
    Ok(Migration::Moved { file })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entries(text: &str) -> Vec<Entry> {
        text.lines()
            .map(|line| match line.split_once('=') {
                Some((key, value)) => Entry {
                    key: key.to_owned(),
                    value: Some(value.to_owned()),
                },
                None => Entry {
                    key: line.to_owned(),
                    value: None,
                },
            })
            .collect()
    }

    #[test]
    fn nothing_set_reads_as_the_defaults() {
        assert_eq!(Settings::from_entries(&[]), Settings::default());
        assert_eq!(
            Settings::from_entries(&entries("user.name=x\ncore.editor=vi")),
            Settings::default()
        );
    }

    #[test]
    fn scalars_are_read_and_the_last_layer_wins() {
        let s = Settings::from_entries(&entries(
            "gitmaster.difflayout=split\ngitmaster.authorpictures=yes\n\
             gitmaster.difflayout=unified",
        ));
        assert_eq!(s.diff_layout, DiffLayout::Unified);
        assert!(s.author_pictures);
    }

    #[test]
    fn line_wrap_is_unset_until_a_layer_sets_it_and_the_last_one_wins() {
        assert_eq!(Settings::default().line_wrap, None);
        let off = Settings::from_entries(&entries("gitmaster.linewrap=false"));
        assert_eq!(off.line_wrap, Some(false));
        let on = Settings::from_entries(&entries(
            "gitmaster.linewrap=false\ngitmaster.linewrap=true",
        ));
        assert_eq!(on.line_wrap, Some(true));
    }

    #[test]
    fn openers_are_keyed_by_extension_and_a_later_layer_wins() {
        assert!(Settings::default().openers.is_empty());
        let settings = Settings::from_entries(&entries(
            "gitmaster-open.CSV.command=pln\n\
             gitmaster-open.tsv.command=vd\n\
             gitmaster-open..json.command=  jless  \n\
             gitmaster-open.tsv.command=pln -d tab\n\
             gitmaster-open.md.command=glow\n\
             gitmaster-open.md.command=\n\
             gitmaster-open.txt.editor=less",
        ));
        let openers: Vec<(&str, &str)> = settings
            .openers
            .iter()
            .map(|(e, c)| (e.as_str(), c.as_str()))
            .collect();
        assert_eq!(
            openers,
            [("csv", "pln"), ("json", "jless"), ("tsv", "pln -d tab")]
        );
    }

    #[test]
    fn images_are_auto_until_a_layer_asks_for_kitty_or_off() {
        assert_eq!(Settings::default().images, TerminalImages::Auto);
        let read = |text| Settings::from_entries(&entries(text)).images;
        assert_eq!(read("gitmaster.images=kitty"), TerminalImages::Kitty);
        assert_eq!(read("gitmaster.images=OFF"), TerminalImages::Off);
        assert_eq!(
            read("gitmaster.images=off\ngitmaster.images=auto"),
            TerminalImages::Auto
        );
    }

    #[test]
    fn tips_are_on_until_a_layer_turns_them_off() {
        assert_eq!(Settings::default().tips, None);
        let off = Settings::from_entries(&entries("gitmaster.tips=false"));
        assert_eq!(off.tips, Some(false));
    }

    #[test]
    fn the_code_font_is_unset_until_a_layer_names_one() {
        assert_eq!(Settings::default().code_font, None);
        let read = |text| Settings::from_entries(&entries(text)).code_font;
        assert_eq!(
            read("gitmaster.codefont=Fira Code").as_deref(),
            Some("Fira Code")
        );
        assert_eq!(
            read("gitmaster.codefont=Fira Code\ngitmaster.codefont="),
            None
        );
    }

    #[test]
    fn a_key_without_a_value_is_true() {
        let s = Settings::from_entries(&entries("gitmaster.authorpictures"));
        assert!(s.author_pictures);
    }

    #[test]
    fn the_null_list_output_is_split_into_entries() {
        let parsed = parse_list(b"a.b\nc\nd\0e.f\0g.h\n\0");
        assert_eq!(
            parsed,
            [
                Entry {
                    key: "a.b".into(),
                    value: Some("c\nd".into())
                },
                Entry {
                    key: "e.f".into(),
                    value: None
                },
                Entry {
                    key: "g.h".into(),
                    value: Some(String::new())
                },
            ]
        );
    }

    #[test]
    fn a_legacy_document_is_read_with_defaults_for_the_wrong_shape() {
        let s = Settings::from_legacy_json(r#"{"diff_layout":"split","author_pictures":true}"#);
        assert_eq!(s.diff_layout, DiffLayout::Split);
        assert!(s.author_pictures);
        assert_eq!(Settings::from_legacy_json("[1]"), Settings::default());
        assert_eq!(Settings::from_legacy_json("{ no"), Settings::default());
    }
}
