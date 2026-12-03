//! The companion's icons: Nerd Font glyphs only, with no fallback; the terminal must
//! use a Nerd Font. Each is named by its Nerd Fonts class, so a wrong one is easy to check.
//! Box-drawing lines (`│`, `┌─┐`) are not icons and stay as they are.

/// `nf-dev-git_branch`
pub const BRANCH: &str = "\u{e725}";
/// `nf-fa-arrow_up`
pub const AHEAD: &str = "\u{f062}";
/// `nf-fa-arrow_down`
pub const BEHIND: &str = "\u{f063}";
/// `nf-fa-folder`
pub const FOLDER: &str = "\u{f07b}";
/// `nf-fa-caret_right`: a line of the selection.
pub const SELECTED: &str = "\u{f0da}";
/// `nf-fa-lightbulb_o`: a tip in the banner.
pub const TIP: &str = "\u{f0eb}";
/// `nf-fa-times`: the banner's close button.
pub const CLOSE: &str = "\u{f00d}";
/// `nf-fa-chevron_right`: something folded that a click unfolds.
pub const FOLDED: &str = "\u{f054}";
/// `nf-fa-chevron_down`: something unfolded.
pub const UNFOLDED: &str = "\u{f078}";

/// `nf-cod-comment`: a review comment that is open.
pub const COMMENT_OPEN: &str = "\u{ea6b}";
/// `nf-cod-question`: an open review comment whose last word is an agent's question.
pub const COMMENT_ASKED: &str = "\u{eb32}";
/// `nf-cod-check`: a review comment an agent handled, waiting for the person.
pub const COMMENT_HANDLED: &str = "\u{eab2}";
/// `nf-cod-pass`: a resolved review comment.
pub const COMMENT_RESOLVED: &str = "\u{eba4}";

/// The icon of a file, by its name: a language's own where Nerd Fonts has one, else a page.
pub fn file(name: &str) -> &'static str {
    if name.ends_with('/') {
        // An untracked folder, as Git lists it.
        return FOLDER;
    }
    let extension = name.rsplit_once('.').map_or("", |(_, extension)| extension);
    match extension {
        "rs" => "\u{e7a8}",                                     // nf-dev-rust
        "py" => "\u{e73c}",                                     // nf-dev-python
        "go" => "\u{e627}",                                     // nf-seti-go
        "ts" | "tsx" => "\u{e628}",                             // nf-seti-typescript
        "js" | "jsx" | "mjs" | "cjs" => "\u{e74e}",             // nf-dev-javascript
        "java" => "\u{e738}",                                   // nf-dev-java
        "c" | "h" => "\u{e61e}",                                // nf-custom-c
        "cpp" | "cc" | "cxx" | "hpp" | "hh" => "\u{e61d}",      // nf-custom-cpp
        "cs" => "\u{f031b}",                                    // nf-md-language_csharp
        "rb" => "\u{e739}",                                     // nf-dev-ruby
        "lua" => "\u{e620}",                                    // nf-seti-lua
        "sh" | "bash" | "zsh" => "\u{e795}",                    // nf-dev-terminal
        "md" => "\u{e73e}",                                     // nf-dev-markdown
        "json" => "\u{e60b}",                                   // nf-seti-json
        "toml" | "yaml" | "yml" | "ini" | "lock" => "\u{e615}", // nf-seti-config
        "html" | "htm" => "\u{e736}",                           // nf-dev-html5
        "css" | "scss" => "\u{e749}",                           // nf-dev-css3
        _ => "\u{f016}",                                        // nf-fa-file_o
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_is_in_a_private_use_area() {
        let private = |text: &str| {
            text.chars().all(|c| {
                ('\u{e000}'..='\u{f8ff}').contains(&c) || ('\u{f0000}'..='\u{fffff}').contains(&c)
            })
        };
        for icon in [BRANCH, AHEAD, BEHIND, FOLDER, SELECTED, FOLDED, UNFOLDED] {
            assert!(private(icon), "{icon:?}");
        }
        for name in ["a.rs", "b.py", "x.unknown", "Makefile", "c.toml", "d.md"] {
            assert!(private(file(name)), "{name}");
        }
    }
}
