//! `gitmaster manual`: the documentation as text, from the copy of `docs/` built into the binary
//! (docs/reference/cli.md, "Read the manual").

use std::fmt::Write as _;
use std::io::{self, Write};

use crate::Page;
use crate::embedded::{Lookup, Manual};
use crate::text::{self, Format, Style, paint, width};

const USAGE: &str =
    "usage: gitmaster manual [<page>] [--list] [--width <columns>] [--color auto|always|never]";

const DEFAULT_WIDTH: usize = 80;

/// Where the output goes: whether it is a terminal, and what `NO_COLOR` says.
#[derive(Clone, Copy, Debug)]
pub struct Terminal {
    pub is_terminal: bool,
    pub no_color: bool,
}

#[derive(Debug, PartialEq, Eq)]
struct Args {
    page: Option<String>,
    list: bool,
    width: usize,
    color: Option<bool>,
}

fn parse(words: &[String]) -> Result<Args, String> {
    let mut args = Args {
        page: None,
        list: false,
        width: DEFAULT_WIDTH,
        color: None,
    };
    let mut words = words.iter();
    while let Some(word) = words.next() {
        let (flag, inline) = match word.split_once('=') {
            Some((flag, value)) if flag.starts_with("--") => (flag, Some(value.to_owned())),
            _ => (word.as_str(), None),
        };
        let mut value = |name: &str| {
            inline
                .clone()
                .or_else(|| words.next().cloned())
                .ok_or_else(|| format!("{name} needs a value"))
        };
        match flag {
            "--list" => args.list = true,
            "--width" => {
                let text = value("--width")?;
                args.width = match text.parse::<usize>() {
                    Ok(n) if (20..=1000).contains(&n) => n,
                    _ => return Err(format!("--width is `{text}`; use a number from 20 to 1000")),
                };
            }
            "--color" => {
                args.color = match value("--color")?.as_str() {
                    "auto" => None,
                    "always" => Some(true),
                    "never" => Some(false),
                    other => {
                        return Err(format!("--color is `{other}`; use auto, always or never"));
                    }
                };
            }
            other if other.starts_with('-') => return Err(format!("unknown option `{other}`")),
            page if args.page.is_none() => args.page = Some(page.to_owned()),
            extra => return Err(format!("unexpected argument `{extra}`")),
        }
    }
    if args.list && args.page.is_some() {
        return Err("--list takes no page".to_owned());
    }
    Ok(args)
}

/// Runs `gitmaster manual` and returns the exit status: `0` after writing the text, `1` when the
/// page is not found, `2` for a wrong command line. A reader that stops reading early, such as a
/// pager that quits, is not an error.
pub fn command(
    words: &[String],
    version: &str,
    terminal: Terminal,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    if words.iter().any(|w| w == "-h" || w == "--help") {
        return finish(writeln!(out, "{USAGE}"));
    }
    let args = match parse(words) {
        Ok(args) => args,
        Err(message) => {
            let _ = writeln!(err, "gitmaster manual: {message}\n{USAGE}");
            return 2;
        }
    };
    let manual = Manual::load();
    let format = Format {
        width: args.width,
        color: args
            .color
            .unwrap_or(terminal.is_terminal && !terminal.no_color),
    };
    if args.list {
        return finish(out.write_all(list(&manual).as_bytes()));
    }
    let text = match args.page.as_deref() {
        None => whole(&manual, version, format),
        Some(name) => match manual.find(name) {
            Ok(page) => one_page(&manual, page, format),
            Err(Lookup::Unknown) => {
                let _ = writeln!(
                    err,
                    "gitmaster manual: no page `{name}`; `gitmaster manual --list` lists them"
                );
                return 1;
            }
            Err(Lookup::Ambiguous(names)) => {
                let _ = writeln!(
                    err,
                    "gitmaster manual: `{name}` is more than one page: {}",
                    names.join(", ")
                );
                return 1;
            }
        },
    };
    finish(out.write_all(text.as_bytes()).and_then(|()| out.flush()))
}

fn finish(result: io::Result<()>) -> i32 {
    match result {
        Ok(()) => 0,
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => 0,
        Err(_) => 1,
    }
}

/// One line per page: its name and its title.
fn list(manual: &Manual) -> String {
    let widest = manual
        .pages
        .iter()
        .map(|p| width(p.id()))
        .max()
        .unwrap_or(0);
    let mut text = String::new();
    for page in &manual.pages {
        let _ = writeln!(text, "{:<widest$}  {}", page.id(), page.title);
    }
    text
}

/// Every page in the website's order, after a table of contents.
fn whole(manual: &Manual, version: &str, format: Format) -> String {
    let headings = text::headings(&manual.pages);
    let mut text = String::new();
    let title = format!("GitMaster manual, version {version}");
    let _ = writeln!(text, "{}", paint(&title, Style::BOLD, format.color));
    text.push('\n');
    text.push_str(&text::markdown(
        "Read one page with `gitmaster manual <page>`. In `less`, type `/` and a page's title or name to jump to it.",
        format,
    ));
    text.push('\n');
    let _ = writeln!(text, "{}", paint("Contents", Style::BOLD, format.color));
    let widest = manual
        .pages
        .iter()
        .map(|p| width(&p.title) + if p.dir().is_empty() { 0 } else { 2 })
        .max()
        .unwrap_or(0);
    let mut section = None;
    for page in &manual.pages {
        let this = manual.section_of(page).map(|s| s.title.as_str());
        if this != section {
            if let Some(title) = this {
                let _ = writeln!(text, "\n  {title}");
            }
            section = this;
        }
        let indent = if this.is_some() { "    " } else { "  " };
        let pad = widest + 2 - width(&page.title) - (indent.len() - 2);
        if indent.len() + width(&page.title) + pad + width(page.id()) <= format.width {
            let _ = writeln!(
                text,
                "{indent}{}{}{}",
                page.title,
                " ".repeat(pad),
                page.id()
            );
        } else {
            // Too narrow for two columns: the name goes under the title.
            let _ = writeln!(text, "{indent}{}\n{indent}  {}", page.title, page.id());
        }
    }
    for page in &manual.pages {
        text.push('\n');
        text.push_str(&page_text(manual, page, &headings, format));
    }
    text
}

fn one_page(manual: &Manual, page: &Page, format: Format) -> String {
    page_text(manual, page, &text::headings(&manual.pages), format)
}

/// A page: a header with its title, name and section, then its text.
fn page_text(manual: &Manual, page: &Page, headings: &text::Headings, format: Format) -> String {
    let mut text = String::new();
    let rule = "═".repeat(format.width);
    let _ = writeln!(text, "{rule}");
    let title = paint(&page.title, Style::BOLD, format.color);
    let used = width(&page.title) + width(page.id());
    if used + 2 <= format.width {
        let _ = writeln!(
            text,
            "{title}{}{}",
            " ".repeat(format.width - used),
            page.id()
        );
    } else {
        let _ = writeln!(text, "{title}\n{}", page.id());
    }
    if let Some(section) = manual.section_of(page) {
        let _ = writeln!(text, "{}", section.title);
    }
    let _ = writeln!(text, "{rule}\n");
    text.push_str(&text::render(page, headings, format));
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_owned).collect()
    }

    fn run(line: &str, is_terminal: bool) -> (i32, String, String) {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let terminal = Terminal {
            is_terminal,
            no_color: false,
        };
        let code = command(&words(line), "1.2.3", terminal, &mut out, &mut err);
        (
            code,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    }

    #[test]
    fn parses_the_options() {
        let args = parse(&words("guide/branches --width=100 --color never")).unwrap();
        assert_eq!(
            args,
            Args {
                page: Some("guide/branches".into()),
                list: false,
                width: 100,
                color: Some(false),
            }
        );
        assert!(parse(&words("--width 5")).is_err());
        assert!(parse(&words("--color sometimes")).is_err());
        assert!(parse(&words("a b")).is_err());
        assert!(parse(&words("--list a")).is_err());
        assert!(parse(&words("--bogus")).is_err());
        assert!(parse(&words("--width")).is_err());
    }

    #[test]
    fn the_whole_manual_holds_every_page_in_order() {
        let (code, out, err) = run("", false);
        assert_eq!(code, 0, "{err}");
        assert!(out.starts_with("GitMaster manual, version 1.2.3\n"));
        assert!(
            !out.contains('\x1b'),
            "no escapes when the output is not a terminal"
        );
        let manual = Manual::load();
        let mut from = 0;
        for page in &manual.pages {
            let header = format!("\n{}", page.title);
            let at = out[from..]
                .find(&format!(
                    "{header}{}",
                    " ".repeat(80 - width(&page.title) - width(page.id()))
                ))
                .unwrap_or_else(|| panic!("{} is missing or out of order", page.id()));
            from += at + header.len();
        }
    }

    #[test]
    fn the_text_fits_the_width_outside_code_blocks() {
        // A line may pass the width only when it is a whole line of a page's source, as the
        // lines of a code block are; wrapped prose never is.
        let manual = Manual::load();
        let source: std::collections::HashSet<&str> = manual
            .pages
            .iter()
            .flat_map(|p| p.body.lines())
            .map(str::trim)
            .collect();
        let (_, out, _) = run("--width 60", false);
        for line in out.lines().filter(|l| width(l) > 60) {
            let content = line.trim_start_matches(['│', '•', ' ']);
            // An ordered list's marker, such as `2. `, may come before the line.
            let unnumbered = content
                .trim_start_matches(|c: char| c.is_ascii_digit())
                .strip_prefix(". ")
                .unwrap_or(content);
            assert!(
                source.contains(content.trim()) || source.contains(unnumbered.trim()),
                "too wide: {line}"
            );
        }
    }

    #[test]
    fn one_page_by_name() {
        let (code, out, _) = run("cli", false);
        assert_eq!(code, 0);
        assert!(out.contains("Command line"));
        assert!(out.contains("reference/cli"));
        assert!(out.contains("Read the manual\n==============="), "{out}");
        assert!(!out.contains("GitMaster manual, version"));
    }

    #[test]
    fn color_follows_the_terminal() {
        let (_, out, _) = run("reference/cli", true);
        assert!(out.contains("\x1b[1m"));
        let (_, out, _) = run("reference/cli --color never", true);
        assert!(!out.contains('\x1b'));
        let (_, out, _) = run("reference/cli --color always", false);
        assert!(out.contains("\x1b[1m"));
    }

    #[test]
    fn list_names_every_page() {
        let (code, out, _) = run("--list", false);
        assert_eq!(code, 0);
        assert_eq!(out.lines().count(), Manual::load().pages.len());
        assert!(
            out.lines()
                .any(|l| l.starts_with("reference/cli ") && l.ends_with("Command line"))
        );
    }

    #[test]
    fn unknown_page_and_bad_usage() {
        let (code, _, err) = run("no-such-page", false);
        assert_eq!(code, 1);
        assert!(err.contains("--list"));
        let (code, _, err) = run("--width x", false);
        assert_eq!(code, 2);
        assert!(err.contains("usage: gitmaster manual"));
        let (code, out, _) = run("--help", false);
        assert_eq!(code, 0);
        assert!(out.starts_with("usage: gitmaster manual"));
    }

    #[test]
    fn a_closed_pipe_is_not_an_error() {
        struct Closed;
        impl Write for Closed {
            fn write(&mut self, _: &[u8]) -> io::Result<usize> {
                Err(io::ErrorKind::BrokenPipe.into())
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        let terminal = Terminal {
            is_terminal: false,
            no_color: false,
        };
        let code = command(&[], "1", terminal, &mut Closed, &mut Vec::new());
        assert_eq!(code, 0);
    }
}
