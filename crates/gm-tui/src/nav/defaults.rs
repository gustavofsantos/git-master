//! The default key maps and the actions they name: the universal keys,
//! vim's for muscle memory, the leader `Space` and its menu, and what is borrowed from
//! less and the Unix terminal. A person's map, later, replaces bindings by action name.

use std::collections::BTreeMap;

use super::Mode;
use super::action::Behavior::{OneShot, Repeat};
use super::action::{Behavior, Registry, Spec};
use super::input::Input;
use super::keymap::KeyMap;

const MOVE: &[Mode] = &[Mode::Normal, Mode::Visual];
const INSERT: &[Mode] = &[Mode::Insert];

const fn spec(
    name: &'static str,
    title: &'static str,
    description: &'static str,
    group: &'static str,
    modes: &'static [Mode],
    behavior: Behavior,
) -> Spec {
    Spec {
        name,
        title,
        description,
        group,
        modes,
        behavior,
    }
}

/// Every action of the companion, in menu order within each group.
const SPECS: &[Spec] = &[
    spec(
        "cursor.down",
        "down",
        "Move the cursor down a row.",
        "Move",
        MOVE,
        OneShot,
    ),
    spec(
        "cursor.up",
        "up",
        "Move the cursor up a row.",
        "Move",
        MOVE,
        OneShot,
    ),
    spec(
        "cursor.page_down",
        "half page down",
        "Move the cursor half a screen down.",
        "Move",
        MOVE,
        OneShot,
    ),
    spec(
        "cursor.page_up",
        "half page up",
        "Move the cursor half a screen up.",
        "Move",
        MOVE,
        OneShot,
    ),
    spec(
        "cursor.top",
        "top",
        "Go to the first row.",
        "Move",
        MOVE,
        OneShot,
    ),
    spec(
        "cursor.bottom",
        "bottom",
        "Go to the last row.",
        "Move",
        MOVE,
        OneShot,
    ),
    spec(
        "hunk.next",
        "next hunk",
        "Go to the next hunk.",
        "Move",
        MOVE,
        Repeat,
    ),
    spec(
        "hunk.previous",
        "previous hunk",
        "Go to the previous hunk.",
        "Move",
        MOVE,
        Repeat,
    ),
    spec(
        "select.toggle",
        "select lines",
        "Start or end a selection of lines.",
        "Move",
        MOVE,
        OneShot,
    ),
    spec(
        "select.down",
        "extend down",
        "Extend the selection down a row.",
        "Move",
        MOVE,
        OneShot,
    ),
    spec(
        "select.up",
        "extend up",
        "Extend the selection up a row.",
        "Move",
        MOVE,
        OneShot,
    ),
    spec(
        "fold.toggle",
        "fold",
        "Fold or unfold the section at the cursor.",
        "Fold",
        MOVE,
        OneShot,
    ),
    spec(
        "fold.open",
        "unfold",
        "Unfold the section at the cursor.",
        "Fold",
        MOVE,
        OneShot,
    ),
    spec(
        "fold.close",
        "fold",
        "Fold the section at the cursor.",
        "Fold",
        MOVE,
        OneShot,
    ),
    spec(
        "fold.open_all",
        "unfold all",
        "Unfold every section.",
        "Fold",
        MOVE,
        OneShot,
    ),
    spec(
        "fold.close_all",
        "fold all",
        "Fold every section.",
        "Fold",
        MOVE,
        OneShot,
    ),
    spec(
        "open",
        "open",
        "Open what is at the cursor.",
        "Go to",
        MOVE,
        OneShot,
    ),
    spec(
        "screen.back",
        "back",
        "Clear the selection, or go back one screen.",
        "Go to",
        MOVE,
        OneShot,
    ),
    spec(
        "search.start",
        "search",
        "Search the screen.",
        "Search",
        MOVE,
        OneShot,
    ),
    spec(
        "search.next",
        "next match",
        "Go to the next match.",
        "Search",
        MOVE,
        Repeat,
    ),
    spec(
        "search.previous",
        "previous match",
        "Go to the previous match.",
        "Search",
        MOVE,
        Repeat,
    ),
    spec(
        "stage",
        "stage",
        "Stage what is under the cursor or selected.",
        "Stage",
        MOVE,
        Repeat,
    ),
    spec(
        "unstage",
        "unstage",
        "Unstage what is under the cursor or selected.",
        "Stage",
        MOVE,
        Repeat,
    ),
    spec(
        "stage.file",
        "stage file",
        "Stage the whole file at the cursor.",
        "Stage",
        MOVE,
        OneShot,
    ),
    spec(
        "commit",
        "commit",
        "Commit the staged changes, with a message written in a box.",
        "Commit",
        MOVE,
        OneShot,
    ),
    spec(
        "remote.fetch",
        "fetch",
        "Fetch every remote and prune the branches they deleted.",
        "Remote",
        MOVE,
        OneShot,
    ),
    spec(
        "remote.pull",
        "pull",
        "Fast-forward the branch to its upstream; never merges or rebases.",
        "Remote",
        MOVE,
        OneShot,
    ),
    spec(
        "remote.push",
        "push",
        "Push the branch to its upstream with a lease, after asking.",
        "Remote",
        MOVE,
        OneShot,
    ),
    spec(
        "workspace.update",
        "update workspace",
        "Update every member of the workspace.",
        "Remote",
        MOVE,
        OneShot,
    ),
    spec(
        "file.open",
        "file",
        "Open the whole file on the File screen.",
        "Go to",
        MOVE,
        OneShot,
    ),
    spec(
        "file.find",
        "open a file",
        "Find a file of the worktree by its name and open it on the File screen.",
        "Go to",
        MOVE,
        OneShot,
    ),
    spec(
        "blame.open",
        "blame",
        "Show who last changed each line of the file on the Blame screen.",
        "Go to",
        MOVE,
        OneShot,
    ),
    spec(
        "history.open",
        "history",
        "Show the commits of every ref, with a graph of how they connect, on the History screen.",
        "Go to",
        MOVE,
        OneShot,
    ),
    spec(
        "history.scope",
        "history scope",
        "Switch the History screen between every ref and the current branch.",
        "History",
        MOVE,
        OneShot,
    ),
    spec(
        "history.reload",
        "reload history",
        "Read the History screen again from the top, keeping the cursor on its commit.",
        "History",
        MOVE,
        OneShot,
    ),
    spec(
        "view.wrap",
        "wrap long lines",
        "Wrap long lines of code, in files and diffs, or cut them at the edge.",
        "View",
        MOVE,
        OneShot,
    ),
    spec(
        "diff.layout",
        "split / unified",
        "Switch the diffs between Unified and Split.",
        "View",
        MOVE,
        OneShot,
    ),
    spec(
        "go.branch",
        "branch changes",
        "Show the branch's changes against its base.",
        "Go to",
        MOVE,
        OneShot,
    ),
    spec(
        "merge.open",
        "resolve conflict",
        "Open the conflicted file on the Merge screen.",
        "Go to",
        MOVE,
        OneShot,
    ),
    spec(
        "merge.left",
        "left",
        "Resolve the conflict under the cursor with the left side.",
        "Merge",
        MOVE,
        OneShot,
    ),
    spec(
        "merge.right",
        "right",
        "Resolve the conflict under the cursor with the right side.",
        "Merge",
        MOVE,
        OneShot,
    ),
    spec(
        "merge.both",
        "both",
        "Resolve the conflict under the cursor with the left side, then the right.",
        "Merge",
        MOVE,
        OneShot,
    ),
    spec(
        "merge.clear",
        "clear",
        "Take back the choice for the conflict under the cursor.",
        "Merge",
        MOVE,
        OneShot,
    ),
    spec(
        "merge.edit",
        "edit",
        "Write the conflict under the cursor in your editor.",
        "Merge",
        MOVE,
        OneShot,
    ),
    spec(
        "merge.apply",
        "apply",
        "Write the Result as the file and stage it.",
        "Merge",
        MOVE,
        OneShot,
    ),
    spec(
        "merge.review",
        "review",
        "Load the recorded resolution into the Result.",
        "Merge",
        MOVE,
        OneShot,
    ),
    spec(
        "merge.forget",
        "forget",
        "Forget the recorded resolution and read the file again.",
        "Merge",
        MOVE,
        OneShot,
    ),
    spec(
        "merge.next_file",
        "next file",
        "Go to the next conflicted file without applying this one.",
        "Merge",
        MOVE,
        OneShot,
    ),
    spec(
        "help.keys",
        "keys",
        "Show every key of this screen.",
        "Help",
        MOVE,
        OneShot,
    ),
    spec(
        "commands.open",
        "commands",
        "Find a command by what it does.",
        "Help",
        MOVE,
        OneShot,
    ),
    spec(
        "terminal.suspend",
        "suspend",
        "Hand the terminal to the shell; fg brings the companion back.",
        "Help",
        MOVE,
        OneShot,
    ),
    spec(
        "terminal.redraw",
        "redraw",
        "Draw the screen again.",
        "Help",
        MOVE,
        OneShot,
    ),
    spec(
        "quit",
        "quit",
        "Quit the companion.",
        "Help",
        MOVE,
        Behavior::OneShot,
    ),
    spec(
        "text.send",
        "send",
        "Send what the box holds.",
        "Write",
        INSERT,
        OneShot,
    ),
    spec(
        "text.cancel",
        "cancel",
        "Close the box, asking first when it holds text.",
        "Write",
        INSERT,
        OneShot,
    ),
    spec(
        "text.newline",
        "new line",
        "Start a new line.",
        "Write",
        INSERT,
        OneShot,
    ),
    spec(
        "text.backspace",
        "erase",
        "Erase the last character.",
        "Write",
        INSERT,
        OneShot,
    ),
    spec(
        "screen.close",
        "back or quit",
        "Clear the selection, go back one screen, or quit on Status.",
        "Go to",
        MOVE,
        OneShot,
    ),
    spec(
        "pick.down",
        "next file",
        "Move to the next file the search found.",
        "Write",
        INSERT,
        OneShot,
    ),
    spec(
        "pick.up",
        "previous file",
        "Move to the previous file the search found.",
        "Write",
        INSERT,
        OneShot,
    ),
    spec(
        "review.comment",
        "comment…",
        "Write a review comment on the lines selected or at the cursor.",
        "Review",
        MOVE,
        OneShot,
    ),
    spec(
        "review.reply",
        "reply…",
        "Reply on the review comment at the cursor.",
        "Review",
        MOVE,
        OneShot,
    ),
    spec(
        "review.resolve",
        "resolve",
        "Resolve the review comment at the cursor; on the Comment screen, go on to the next.",
        "Review",
        MOVE,
        Repeat,
    ),
    spec(
        "review.reopen",
        "reopen…",
        "Reopen the review comment at the cursor, saying what is left.",
        "Review",
        MOVE,
        OneShot,
    ),
    spec(
        "review.walk",
        "review replies",
        "Read the review comments that wait for you, one at a time.",
        "Go to",
        MOVE,
        OneShot,
    ),
    spec(
        "review.resolved",
        "show resolved",
        "Show or hide the resolved review comments under their lines.",
        "Review",
        MOVE,
        OneShot,
    ),
    spec(
        "review.open",
        "review comments",
        "Open the Review screen: every review comment, by whose turn it is.",
        "Go to",
        MOVE,
        OneShot,
    ),
    spec(
        "review.next",
        "next comment",
        "Go to the next review comment.",
        "Move",
        MOVE,
        Repeat,
    ),
    spec(
        "review.previous",
        "previous comment",
        "Go to the previous review comment.",
        "Move",
        MOVE,
        Repeat,
    ),
];

/// The registry of every action.
pub fn registry() -> Registry {
    Registry::new(SPECS.to_vec())
}

/// The default bindings, one list per mode: (sequence, action).
const NORMAL: &[(&str, &str)] = &[
    ("<down>", "cursor.down"),
    ("j", "cursor.down"),
    ("<up>", "cursor.up"),
    ("k", "cursor.up"),
    ("<pagedown>", "cursor.page_down"),
    ("<c-d>", "cursor.page_down"),
    ("<pageup>", "cursor.page_up"),
    ("<c-u>", "cursor.page_up"),
    ("<home>", "cursor.top"),
    ("g g", "cursor.top"),
    ("<end>", "cursor.bottom"),
    ("G", "cursor.bottom"),
    ("V", "select.toggle"),
    ("<s-down>", "select.down"),
    ("<s-up>", "select.up"),
    ("<tab>", "fold.toggle"),
    ("<cr>", "open"),
    ("<esc>", "screen.back"),
    ("q", "screen.close"),
    ("/", "search.start"),
    ("n", "search.next"),
    ("N", "search.previous"),
    ("?", "help.keys"),
    ("<c-z>", "terminal.suspend"),
    ("<c-l>", "terminal.redraw"),
    // Next and previous.
    ("] c", "hunk.next"),
    ("[ c", "hunk.previous"),
    ("] r", "review.next"),
    ("[ r", "review.previous"),
    // Fold.
    ("z a", "fold.toggle"),
    ("z o", "fold.open"),
    ("z c", "fold.close"),
    ("z R", "fold.open_all"),
    ("z M", "fold.close_all"),
    // Go to a screen.
    ("g f", "file.open"),
    ("g o", "file.find"),
    ("g b", "blame.open"),
    ("g d", "go.branch"),
    ("g h", "history.open"),
    ("g m", "merge.open"),
    ("g r", "review.open"),
    ("g c", "review.walk"),
    // Act: the leader.
    ("<space> s", "stage"),
    ("<space> u", "unstage"),
    ("<space> S", "stage.file"),
    ("<space> c", "commit"),
    ("<space> f", "remote.fetch"),
    ("<space> p", "remote.pull"),
    ("<space> P", "remote.push"),
    ("<space> ?", "help.keys"),
    ("<space> <space>", "commands.open"),
    ("<space> v s", "diff.layout"),
    ("<space> v w", "view.wrap"),
    ("<space> h s", "history.scope"),
    ("<space> h r", "history.reload"),
    ("<space> m l", "merge.left"),
    ("<space> m r", "merge.right"),
    ("<space> m b", "merge.both"),
    ("<space> m x", "merge.clear"),
    ("<space> m e", "merge.edit"),
    ("<space> m a", "merge.apply"),
    ("<space> m n", "merge.next_file"),
    ("<space> m R", "merge.review"),
    ("<space> m f", "merge.forget"),
    ("<space> r c", "review.comment"),
    ("<space> r r", "review.reply"),
    ("<space> r R", "review.resolve"),
    ("<space> r o", "review.reopen"),
    ("<space> r h", "review.resolved"),
];

const INSERT_KEYS: &[(&str, &str)] = &[
    ("<c-s>", "text.send"),
    ("<esc>", "text.cancel"),
    ("<cr>", "text.newline"),
    ("<bs>", "text.backspace"),
    ("<down>", "pick.down"),
    ("<c-n>", "pick.down"),
    ("<c-j>", "pick.down"),
    ("<up>", "pick.up"),
    ("<c-p>", "pick.up"),
    ("<c-k>", "pick.up"),
];

/// A prefix of the default map: the name its menu shows and the registry groups whose actions
/// it holds.
struct Prefix {
    keys: &'static str,
    label: &'static str,
    /// Read by the tests that hold the map to these rules.
    #[cfg(test)]
    groups: &'static [&'static str],
}

/// Every prefix of the default map. This table is the grammar of the keys, and the tests below
/// hold every binding to it:
///
/// - A single key is a motion or a universal key (vim's, less's, the terminal's). It never
///   changes the repository.
/// - `g` goes to a screen, `z` folds, `]` and `[` go to the next and the previous of something.
///   These only move; they change nothing.
/// - The leader acts. What changes the repository or the view is under it, in the group the
///   registry gives the action; a group of its own has a prefix of its own, such as `Space m`.
/// - An action's group decides its prefix: an action is never under a prefix that does not hold
///   its group, and it has at most one key outside the single keys.
/// - `] x` and `[ x` come in pairs: `<thing>.next` and `<thing>.previous`.
/// - Lowercase first: a capital letter is bound under a prefix only when its lowercase letter is
///   taken there, so Shift is never a second way to reach a free key.
///
/// `VIM` lists the bindings that keep vim's keys against these rules.
const PREFIXES: &[Prefix] = &[
    Prefix {
        keys: "g",
        label: "Go to",
        #[cfg(test)]
        groups: &["Go to"],
    },
    Prefix {
        keys: "z",
        label: "Fold",
        #[cfg(test)]
        groups: &["Fold"],
    },
    Prefix {
        keys: "]",
        label: "Next",
        #[cfg(test)]
        groups: &["Move"],
    },
    Prefix {
        keys: "[",
        label: "Previous",
        #[cfg(test)]
        groups: &["Move"],
    },
    Prefix {
        keys: "<space>",
        label: "Actions",
        #[cfg(test)]
        groups: &["Stage", "Commit", "Remote", "Help"],
    },
    Prefix {
        keys: "<space> v",
        label: "View",
        #[cfg(test)]
        groups: &["View"],
    },
    Prefix {
        keys: "<space> h",
        label: "History",
        #[cfg(test)]
        groups: &["History"],
    },
    Prefix {
        keys: "<space> m",
        label: "Merge",
        #[cfg(test)]
        groups: &["Merge"],
    },
    Prefix {
        keys: "<space> r",
        label: "Review",
        #[cfg(test)]
        groups: &["Review"],
    },
];

/// The bindings kept from vim against the rules of `PREFIXES`: `g g` moves rather than goes to a
/// screen, and `z R` and `z M` are capitals with no lowercase beside them.
#[cfg(test)]
const VIM: &[&str] = &["g g", "z R", "z M"];

/// The default input: the maps of every mode. Visual takes Normal's keys.
///
/// # Panics
///
/// If the built-in bindings clash, which a test rules out.
pub fn input() -> Input {
    let mut normal = KeyMap::default();
    for (keys, action) in NORMAL {
        normal
            .bind(keys, action)
            .expect("the default map does not clash");
    }
    for prefix in PREFIXES {
        normal
            .label(prefix.keys, prefix.label)
            .expect("a valid label");
    }
    let mut insert = KeyMap::default();
    for (keys, action) in INSERT_KEYS {
        insert
            .bind(keys, action)
            .expect("the default map does not clash");
    }
    Input::new(BTreeMap::from([
        (Mode::Normal, normal.clone()),
        (Mode::Visual, normal),
        (Mode::Insert, insert),
    ]))
}

#[cfg(test)]
mod tests {
    use super::super::keys::{Code, Key, parse_sequence, show_sequence};
    use super::*;

    #[test]
    fn every_default_binding_names_an_action_of_its_mode() {
        let registry = registry();
        let input = input();
        for mode in Mode::ALL {
            for (keys, action) in input.map(mode).unwrap().bindings() {
                let spec = registry
                    .get(action)
                    .unwrap_or_else(|| panic!("{action} is not in the registry"));
                assert!(
                    spec.modes.contains(&mode),
                    "{action} bound in {mode:?} by {keys:?}"
                );
            }
        }
    }

    /// The bindings of the Normal map with more than one key, as (prefix, last key, action),
    /// leaving out the vim ones `VIM` names.
    fn sequences() -> Vec<(Vec<Key>, Key, &'static str)> {
        let vim: Vec<Vec<Key>> = VIM.iter().map(|s| parse_sequence(s).unwrap()).collect();
        input()
            .map(Mode::Normal)
            .unwrap()
            .bindings()
            .into_iter()
            .filter(|(keys, _)| keys.len() > 1 && !vim.contains(keys))
            .map(|(mut keys, action)| {
                let last = keys.pop().unwrap();
                (keys, last, action)
            })
            .collect()
    }

    fn prefix(keys: &[Key]) -> Option<&'static Prefix> {
        PREFIXES
            .iter()
            .find(|prefix| parse_sequence(prefix.keys).unwrap() == keys)
    }

    #[test]
    fn an_action_sits_under_the_prefix_of_its_group() {
        let registry = registry();
        for (keys, last, action) in sequences() {
            let shown = show_sequence(&[keys.clone(), vec![last]].concat());
            let prefix = prefix(&keys)
                .unwrap_or_else(|| panic!("{shown} ({action}) is under a prefix PREFIXES lacks"));
            let group = registry.get(action).unwrap().group;
            assert!(
                prefix.groups.contains(&group),
                "{shown} binds {action}, of group {group}, under {}, which holds {:?}",
                prefix.label,
                prefix.groups
            );
        }
    }

    #[test]
    fn a_group_has_one_prefix_and_an_action_one_sequence() {
        let mut homes: BTreeMap<&str, &str> = BTreeMap::new();
        for prefix in PREFIXES {
            for group in prefix.groups {
                // `]` and `[` both hold the moves to the next and the previous.
                if let Some(other) = homes.insert(group, prefix.keys) {
                    assert!(
                        *group == "Move" && matches!((other, prefix.keys), ("]", "[")),
                        "{group} is under both {other} and {}",
                        prefix.keys
                    );
                }
            }
        }
        let mut seen: BTreeMap<&str, Vec<Key>> = BTreeMap::new();
        for (keys, last, action) in sequences() {
            let here = [keys, vec![last]].concat();
            if let Some(before) = seen.insert(action, here.clone()) {
                panic!(
                    "{action} has two keys: {} and {}",
                    show_sequence(&before),
                    show_sequence(&here)
                );
            }
        }
    }

    #[test]
    fn next_and_previous_come_in_pairs() {
        let all = sequences();
        let find = |bracket: char, last: Key| {
            all.iter()
                .find(|(keys, key, _)| *keys == [Key::char(bracket)] && *key == last)
                .map(|(_, _, action)| *action)
        };
        for (keys, last, action) in &all {
            let (mine, other, ending, pair) = match keys.as_slice() {
                [k] if *k == Key::char(']') => (']', '[', ".next", ".previous"),
                [k] if *k == Key::char('[') => ('[', ']', ".previous", ".next"),
                _ => continue,
            };
            let thing = action
                .strip_suffix(ending)
                .unwrap_or_else(|| panic!("{mine} binds {action}, which does not end in {ending}"));
            assert_eq!(
                find(other, *last),
                Some(format!("{thing}{pair}").as_str()),
                "{mine} {last:?} has no {other} pair"
            );
        }
    }

    #[test]
    fn a_capital_letter_is_bound_only_when_its_lowercase_is_taken() {
        let all = sequences();
        for (keys, last, action) in &all {
            let Code::Char(c) = last.code else { continue };
            if !c.is_uppercase() {
                continue;
            }
            let lower = Key::char(c.to_ascii_lowercase());
            assert!(
                all.iter().any(|(k, l, _)| k == keys && *l == lower),
                "{} binds {action} though {} is free",
                show_sequence(&[keys.clone(), vec![*last]].concat()),
                show_sequence(&[keys.clone(), vec![lower]].concat())
            );
        }
    }

    #[test]
    fn every_vim_exception_is_bound_and_every_prefix_is_used() {
        let map = input();
        let normal = map.map(Mode::Normal).unwrap();
        for vim in VIM {
            let keys = parse_sequence(vim).unwrap();
            assert!(
                normal.bindings().iter().any(|(bound, _)| *bound == keys),
                "VIM names {vim}, which is not bound"
            );
        }
        for prefix in PREFIXES {
            let keys = parse_sequence(prefix.keys).unwrap();
            assert!(
                matches!(normal.step(&keys), super::super::keymap::Step::Prefix(_)),
                "{} is not a prefix of the map",
                prefix.keys
            );
        }
    }

    #[test]
    fn every_action_has_a_description_for_the_keys_screen_and_a_palette() {
        for spec in registry().all() {
            assert!(!spec.description.is_empty(), "{}", spec.name);
            assert!(spec.description.ends_with('.'), "{}", spec.name);
        }
    }
}
