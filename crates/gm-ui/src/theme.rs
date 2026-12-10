//! Colors and fonts. Two palettes, light and dark; the window follows the
//! system appearance unless the mode is set. Views call the accessors at render
//! time and never keep a color.

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{OnceLock, PoisonError, RwLock};

use gpui::{Hsla, SharedString, WindowAppearance, rgb};

const UI_PREFERENCES: &[&str] = &[
    "IBM Plex Sans",
    "Inter",
    "SF Pro Text",
    "Noto Sans",
    "DejaVu Sans",
];
const UI_FALLBACK: &str = "Noto Sans";
const CODE_PREFERENCES: &[&str] = &["JetBrains Mono", "SF Mono", "Menlo", "DejaVu Sans Mono"];
const CODE_FALLBACK: &str = "Noto Sans Mono";

static UI_FAMILY: OnceLock<String> = OnceLock::new();
static CODE_FAMILY: OnceLock<String> = OnceLock::new();
/// The families the system has, as the window found them at the start.
static INSTALLED: OnceLock<Vec<String>> = OnceLock::new();
/// The code family the user chose, installed or not. `None` takes the built-in list.
static CODE_CHOICE: RwLock<Option<String>> = RwLock::new(None);

/// One full set of colors. Every view reads a role through an accessor below,
/// so a new role is added here for both palettes, never as a literal in a view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    /// The window background and the sidebar (`bg_hl` in design/visual-identity.md).
    pub ground: u32,
    /// The diff and the text areas (`bg` in design/visual-identity.md).
    pub editor: u32,
    /// Bars, headers and floating panels (`bg` in design/visual-identity.md).
    pub panel: u32,
    pub hairline: u32,
    pub hairline_strong: u32,
    /// The 1px outline of the frame the app draws itself (Linux, client decorations).
    pub window_border: u32,
    /// The colour of the drop shadow behind that frame. Drawn at reduced alpha.
    pub window_shadow: u32,
    /// Primary text.
    pub text: u32,
    /// Secondary text: labels, counts, hints.
    pub muted: u32,
    /// Decorative text, such as the repository root in the status bar.
    pub faint: u32,
    /// Placeholder text in an empty field.
    pub placeholder: u32,
    /// The text caret.
    pub caret: u32,
    /// Background of a selected text range.
    pub selection: u32,
    /// Line numbers in the diff gutter.
    pub gutter: u32,
    /// Text drawn on a solid accent background.
    pub on_accent: u32,
    pub accent: u32,
    /// Outline of a button drawn on the diff pane.
    pub button_border: u32,
    /// Background of a selected file row.
    pub selected_row: u32,
    /// The odd rows of a dense list, so the eye follows a whole line.
    pub zebra: u32,
    /// Background of the row under the diff cursor, and of a palette row under the pointer.
    pub cursor_row: u32,
    /// Background of a hunk header row in the diff pane.
    pub hunk_header_bg: u32,
    pub added_fg: u32,
    pub added_bg: u32,
    pub removed_fg: u32,
    pub removed_bg: u32,
    /// Behind the part of a changed line that differs from the line it replaces.
    pub added_word_bg: u32,
    pub removed_word_bg: u32,
    pub warn_fg: u32,
    pub warn_bg: u32,
    pub staged: u32,
    pub unstaged: u32,
    pub untracked: u32,
    pub error: u32,
    /// The colours a worktree takes from its name (`LANE_COUNT` of them).
    pub lanes: [u32; LANE_COUNT],
    /// The colours of the history graph's lanes (`GRAPH_SLOTS` of them): the
    /// accents of design/visual-identity.md that are not state colours (not red, yellow, green).
    pub graph_lanes: [u32; GRAPH_SLOTS],
    /// The colours of source code in the file viewer, one per `SyntaxRole` in the order of that
    /// enum (N4). Text with no role keeps `text`. Each keeps 4.5:1 on every background
    /// the viewer draws code on.
    pub syntax: [u32; SYNTAX_ROLES],
}

/// How many colours `syntax` holds: one per `SyntaxRole`.
pub const SYNTAX_ROLES: usize = 12;

/// How many colours `lane` picks from.
pub const LANE_COUNT: usize = 6;

/// How many colours `graph_lane` picks from.
pub use gm_view::history_graph::GRAPH_SLOTS;

pub const LIGHT: Palette = Palette {
    ground: 0xee_ede7,
    editor: 0xf7_f7f4,
    panel: 0xf7_f7f4,
    hairline: 0xdb_d9d2,
    hairline_strong: 0xb7_b5ae,
    window_border: 0xa8_a69f,
    window_shadow: 0x00_0000,
    text: 0x31_302d,
    muted: 0x69_6761,
    faint: 0x69_6761,
    placeholder: 0x69_6761,
    caret: 0xf5_4e00,
    selection: 0xd7_e5ed,
    gutter: 0x69_6761,
    on_accent: 0xf7_f7f4,
    accent: 0x00_6cbc,
    button_border: 0x00_6cbc,
    selected_row: 0xde_e9ee,
    zebra: 0xf0_efea,
    cursor_row: 0xe1_eaef,
    hunk_header_bg: 0xee_ede7,
    added_fg: 0x07_5d27,
    added_bg: 0xdc_e9de,
    removed_fg: 0x89_323a,
    removed_bg: 0xf0_e3e1,
    added_word_bg: 0xd2_e6d4,
    removed_word_bg: 0xee_dad7,
    warn_fg: 0x63_4e06,
    warn_bg: 0xe9_e6d7,
    staged: 0x07_5d27,
    unstaged: 0x63_4e06,
    untracked: 0x00_6cbc,
    error: 0x89_323a,
    lanes: [
        0x00_6cbc, 0x78_56c0, 0x00_7b2f, 0x8a_8882, 0x84_6600, 0xba_3e4b,
    ],
    graph_lanes: [0x00_6cbc, 0x78_56c0, 0x00_7677, 0xa9_438d, 0xaa_5100],
    // Comment, string, number, keyword, operator, function, type, constant, variable, property,
    // punctuation, attribute.
    syntax: [
        0x5d_6159, 0x1a_6e32, 0xa8_3e00, 0x8f_2d9c, 0x6a_4f86, 0x0b_5cad, 0x00_6d69, 0x75_5e00,
        0x8a_3b5e, 0x2f_5f7a, 0x61_605a, 0xa8_2e75,
    ],
};

pub const DARK: Palette = Palette {
    ground: 0x27_2623,
    editor: 0x1a_1918,
    panel: 0x1a_1918,
    hairline: 0x39_3833,
    hairline_strong: 0x52_514b,
    window_border: 0x5e_5c55,
    window_shadow: 0x00_0000,
    text: 0xd2_cfc5,
    muted: 0x9d_9b92,
    faint: 0x9d_9b92,
    placeholder: 0x9d_9b92,
    caret: 0xf5_4e00,
    selection: 0x24_2d36,
    gutter: 0x9d_9b92,
    on_accent: 0x1a_1918,
    accent: 0x64_b2ff,
    button_border: 0x64_b2ff,
    selected_row: 0x23_2b34,
    zebra: 0x25_2423,
    cursor_row: 0x21_272d,
    hunk_header_bg: 0x27_2623,
    added_fg: 0x82_cc8e,
    added_bg: 0x22_2b22,
    removed_fg: 0xfe_a1a4,
    removed_bg: 0x33_2625,
    added_word_bg: 0x21_3426,
    removed_word_bg: 0x42_2827,
    warn_fg: 0xdb_b855,
    warn_bg: 0x30_2a1b,
    staged: 0x82_cc8e,
    unstaged: 0xdb_b855,
    untracked: 0x64_b2ff,
    error: 0xfe_a1a4,
    lanes: [
        0x64_b2ff, 0xb9_9cf0, 0x82_cc8e, 0x9d_9b92, 0xdb_b855, 0xfe_a1a4,
    ],
    graph_lanes: [0x64_b2ff, 0xb8_9fff, 0x00_c0c0, 0xed_8ecf, 0xf6_9557],
    syntax: [
        0x94_9a8f, 0x8f_cf8a, 0xf0_a070, 0xd6_9be8, 0xc2_a8e0, 0x7c_b8ff, 0x5f_d0c8, 0xe0_c46a,
        0xf0_a0c0, 0x9a_c4dc, 0x9d_9b92, 0xf0_8fc4,
    ],
};

/// The setting the user chose. `System` follows the OS appearance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeMode {
    System,
    Light,
    Dark,
}

impl ThemeMode {
    /// Reads a setting name: `system`, `light` or `dark`, in any case.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "system" => Some(Self::System),
            "light" => Some(Self::Light),
            "dark" => Some(Self::Dark),
            _ => None,
        }
    }

    const fn code(self) -> u8 {
        match self {
            Self::System => 0,
            Self::Light => 1,
            Self::Dark => 2,
        }
    }

    fn from_code(code: u8) -> Self {
        match code {
            1 => Self::Light,
            2 => Self::Dark,
            _ => Self::System,
        }
    }
}

static MODE: AtomicU8 = AtomicU8::new(0);
static SYSTEM_DARK: AtomicBool = AtomicBool::new(false);

/// Sets the mode. Views must re-render to show it.
pub fn set_mode(mode: ThemeMode) {
    MODE.store(mode.code(), Ordering::Relaxed);
}

#[must_use]
pub fn mode() -> ThemeMode {
    ThemeMode::from_code(MODE.load(Ordering::Relaxed))
}

/// Records the OS appearance. Returns whether the dark/light choice changed,
/// so the caller re-renders only then.
pub fn follow(appearance: WindowAppearance) -> bool {
    let dark = matches!(
        appearance,
        WindowAppearance::Dark | WindowAppearance::VibrantDark
    );
    SYSTEM_DARK.swap(dark, Ordering::Relaxed) != dark
}

/// Whether the palette in use is the dark one.
#[must_use]
pub fn is_dark() -> bool {
    match mode() {
        ThemeMode::Light => false,
        ThemeMode::Dark => true,
        ThemeMode::System => SYSTEM_DARK.load(Ordering::Relaxed),
    }
}

/// The palette in use.
#[must_use]
pub fn palette() -> &'static Palette {
    if is_dark() { &DARK } else { &LIGHT }
}

/// The colour of source code with `role` in the file viewer.
#[must_use]
pub fn syntax(role: gm_schema::SyntaxRole) -> Hsla {
    color(palette().syntax[role as usize])
}

macro_rules! accessors {
    ($($name:ident),* $(,)?) => {
        $(
            #[must_use]
            pub fn $name() -> Hsla {
                color(palette().$name)
            }
        )*
    };
}

accessors!(
    ground,
    editor,
    panel,
    hairline,
    hairline_strong,
    window_border,
    window_shadow,
    text,
    muted,
    faint,
    placeholder,
    caret,
    selection,
    gutter,
    on_accent,
    accent,
    button_border,
    selected_row,
    zebra,
    cursor_row,
    hunk_header_bg,
    added_fg,
    added_bg,
    removed_fg,
    removed_bg,
    added_word_bg,
    removed_word_bg,
    warn_fg,
    warn_bg,
    staged,
    unstaged,
    untracked,
    error,
);

/// The colour of lane `index` (taken modulo `LANE_COUNT`) in the palette in use.
#[must_use]
pub fn lane(index: usize) -> Hsla {
    color(palette().lanes[index % LANE_COUNT])
}

/// The colour of graph slot `slot` (taken modulo `GRAPH_SLOTS`).
#[must_use]
pub fn graph_lane(slot: usize) -> Hsla {
    color(palette().graph_lanes[slot % GRAPH_SLOTS])
}

/// The colour of the trunk lane (`main`, `master`, `trunk`) in the graph.
#[must_use]
pub fn graph_trunk() -> Hsla {
    color(palette().faint)
}

#[must_use]
pub fn color(hex: u32) -> Hsla {
    rgb(hex).into()
}

/// The first preference that is installed, or `fallback`. Names match without
/// regard to case.
#[must_use]
pub fn pick<'a>(installed: &[String], preferences: &[&'a str], fallback: &'a str) -> &'a str {
    preferences
        .iter()
        .copied()
        .find(|wanted| {
            installed
                .iter()
                .any(|name| name.eq_ignore_ascii_case(wanted))
        })
        .unwrap_or(fallback)
}

/// Chooses the UI and code families. A second call keeps the first choice.
pub fn choose_fonts(installed: &[String]) {
    let _ = INSTALLED.set(installed.to_vec());
    let _ = UI_FAMILY.set(pick(installed, UI_PREFERENCES, UI_FALLBACK).to_owned());
    let _ = CODE_FAMILY.set(pick(installed, CODE_PREFERENCES, CODE_FALLBACK).to_owned());
}

pub fn ui_font() -> SharedString {
    UI_FAMILY
        .get()
        .map_or(UI_FALLBACK, String::as_str)
        .to_owned()
        .into()
}

pub fn code_font() -> SharedString {
    let default = CODE_FAMILY.get().map_or(CODE_FALLBACK, String::as_str);
    let choice = CODE_CHOICE.read().unwrap_or_else(PoisonError::into_inner);
    let installed = INSTALLED.get().map_or(&[][..], Vec::as_slice);
    resolve_code_font(installed, choice.as_deref(), default)
        .to_owned()
        .into()
}

/// The family code is drawn in: the choice when the system has it, else `default`.
fn resolve_code_font<'a>(
    installed: &'a [String],
    choice: Option<&'a str>,
    default: &'a str,
) -> &'a str {
    choice
        .and_then(|wanted| {
            installed
                .iter()
                .find(|name| name.eq_ignore_ascii_case(wanted))
                .map(String::as_str)
        })
        .unwrap_or(default)
}

/// Sets the family the user chose for code; `None` goes back to the built-in list. The next
/// frame draws with it.
pub fn set_code_font_choice(choice: Option<String>) {
    *CODE_CHOICE.write().unwrap_or_else(PoisonError::into_inner) = choice;
}

/// The family the user chose, whether or not the system has it.
pub fn code_font_choice() -> Option<String> {
    CODE_CHOICE
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

/// The families the system has, sorted, as found at the start.
pub fn installed_fonts() -> Vec<String> {
    let mut names = INSTALLED.get().cloned().unwrap_or_default();
    names.sort_by_key(|name| name.to_lowercase());
    names.dedup();
    names
}

/// Whether the system has the code family the user chose; true when none is chosen.
pub fn code_choice_installed() -> bool {
    let choice = CODE_CHOICE.read().unwrap_or_else(PoisonError::into_inner);
    let installed = INSTALLED.get().map_or(&[][..], Vec::as_slice);
    choice.as_deref().is_none_or(|wanted| {
        installed
            .iter()
            .any(|name| name.eq_ignore_ascii_case(wanted))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chosen_code_font_wins_only_when_installed() {
        let installed = names(&["Fira Code", "Menlo"]);
        assert_eq!(
            resolve_code_font(&installed, Some("fira code"), "Menlo"),
            "Fira Code"
        );
        assert_eq!(
            resolve_code_font(&installed, Some("Berkeley Mono"), "Menlo"),
            "Menlo"
        );
        assert_eq!(resolve_code_font(&installed, None, "Menlo"), "Menlo");
    }

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_owned()).collect()
    }

    /// WCAG 2.x relative luminance of an 0xRRGGBB color.
    fn luminance(hex: u32) -> f64 {
        let channel = |shift: u32| {
            let value = f64::from((hex >> shift) & 0xff) / 255.0;
            if value <= 0.03928 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0)
    }

    fn contrast(a: u32, b: u32) -> f64 {
        let (hi, lo) = {
            let (x, y) = (luminance(a), luminance(b));
            if x > y { (x, y) } else { (y, x) }
        };
        (hi + 0.05) / (lo + 0.05)
    }

    /// The text-on-background pairs the views draw, as (name, text, background).
    fn text_pairs(p: &Palette) -> Vec<(&'static str, u32, u32)> {
        vec![
            ("text on ground", p.text, p.ground),
            ("text on panel", p.text, p.panel),
            ("text on selection", p.text, p.selection),
            ("text on selected row", p.text, p.selected_row),
            ("text on cursor row", p.text, p.cursor_row),
            ("text on added line", p.text, p.added_bg),
            ("text on removed line", p.text, p.removed_bg),
            ("muted on ground", p.muted, p.ground),
            ("muted on panel", p.muted, p.panel),
            ("muted on hunk header", p.muted, p.hunk_header_bg),
            ("muted on selected row", p.muted, p.selected_row),
            ("muted on cursor row", p.muted, p.cursor_row),
            ("muted on added line", p.muted, p.added_bg),
            ("muted on removed line", p.muted, p.removed_bg),
            ("muted on warning", p.muted, p.warn_bg),
            ("placeholder on ground", p.placeholder, p.ground),
            ("gutter on ground", p.gutter, p.ground),
            ("text on editor", p.text, p.editor),
            ("muted on editor", p.muted, p.editor),
            ("placeholder on editor", p.placeholder, p.editor),
            ("gutter on editor", p.gutter, p.editor),
            ("added text on editor", p.added_fg, p.editor),
            ("removed text on editor", p.removed_fg, p.editor),
            ("gutter on cursor row", p.gutter, p.cursor_row),
            ("gutter on added line", p.gutter, p.added_bg),
            ("gutter on removed line", p.gutter, p.removed_bg),
            ("faint on panel", p.faint, p.panel),
            ("added text on added line", p.added_fg, p.added_bg),
            ("added text on cursor row", p.added_fg, p.cursor_row),
            ("removed text on removed line", p.removed_fg, p.removed_bg),
            ("text on added word", p.text, p.added_word_bg),
            ("text on removed word", p.text, p.removed_word_bg),
            ("added text on added word", p.added_fg, p.added_word_bg),
            (
                "removed text on removed word",
                p.removed_fg,
                p.removed_word_bg,
            ),
            ("removed text on cursor row", p.removed_fg, p.cursor_row),
            ("removed text on panel", p.removed_fg, p.panel),
            ("error on panel", p.error, p.panel),
            ("warning text on warning", p.warn_fg, p.warn_bg),
            ("warning text on ground", p.warn_fg, p.ground),
            ("text on accent", p.on_accent, p.accent),
        ]
    }

    #[test]
    fn every_syntax_colour_keeps_4_5_to_1_on_each_background_code_is_drawn_on() {
        for (name, palette) in [("light", LIGHT), ("dark", DARK)] {
            let backgrounds = [
                ("editor", palette.editor),
                ("selected row", palette.selected_row),
                ("cursor row", palette.cursor_row),
                ("selection", palette.selection),
                ("added line", palette.added_bg),
                ("removed line", palette.removed_bg),
                ("added word", palette.added_word_bg),
                ("removed word", palette.removed_word_bg),
            ];
            for (role, fg) in palette.syntax.iter().enumerate() {
                for (on, bg) in backgrounds {
                    let ratio = contrast(*fg, bg);
                    assert!(ratio >= 4.5, "{name}: role {role} on {on} is {ratio:.2}:1");
                }
            }
        }
    }

    #[test]
    fn syntax_colours_differ_from_each_other_and_from_plain_text() {
        for (name, palette) in [("light", LIGHT), ("dark", DARK)] {
            for (i, a) in palette.syntax.iter().enumerate() {
                assert_ne!(*a, palette.text, "{name}: role {i} looks like plain text");
                for (j, b) in palette.syntax.iter().enumerate().skip(i + 1) {
                    assert_ne!(a, b, "{name}: roles {i} and {j} share a colour");
                }
            }
        }
    }

    #[test]
    fn there_is_one_syntax_colour_per_role() {
        assert_eq!(
            gm_schema::SyntaxRole::Attribute as usize + 1,
            SYNTAX_ROLES,
            "the palette holds a colour per SyntaxRole, in its order"
        );
    }

    #[test]
    fn both_palettes_keep_every_text_pair_at_least_4_5_to_1() {
        for (name, palette) in [("light", LIGHT), ("dark", DARK)] {
            for (pair, fg, bg) in text_pairs(&palette) {
                let ratio = contrast(fg, bg);
                assert!(ratio >= 4.5, "{name}: {pair} is {ratio:.2}:1");
            }
        }
    }

    #[test]
    fn non_text_marks_keep_3_to_1() {
        for (name, p) in [("light", LIGHT), ("dark", DARK)] {
            for (mark, bg) in [
                (p.button_border, p.panel),
                (p.button_border, p.cursor_row),
                (p.accent, p.panel),
                (p.caret, p.panel),
                (p.caret, p.editor),
            ] {
                let ratio = contrast(mark, bg);
                assert!(
                    ratio >= 3.0,
                    "{name}: {mark:06x} on {bg:06x} is {ratio:.2}:1"
                );
            }
        }
    }

    #[test]
    fn every_graph_lane_is_a_visible_mark_on_the_list() {
        for (name, p) in [("light", LIGHT), ("dark", DARK)] {
            for lane in p.graph_lanes.into_iter().chain([p.faint]) {
                for bg in [p.editor, p.selected_row] {
                    let ratio = contrast(lane, bg);
                    assert!(
                        ratio >= 3.0,
                        "{name}: graph lane {lane:06x} on {bg:06x} is {ratio:.2}:1"
                    );
                }
            }
        }
    }

    #[test]
    fn every_lane_is_a_visible_mark_on_the_sidebar() {
        for (name, p) in [("light", LIGHT), ("dark", DARK)] {
            for lane in p.lanes {
                let ratio = contrast(lane, p.ground);
                assert!(
                    ratio >= 3.0,
                    "{name}: lane {lane:06x} on the sidebar is {ratio:.2}:1"
                );
            }
        }
    }

    #[test]
    fn the_dark_diff_ground_is_dark_and_tints_are_the_dark_backgrounds() {
        assert!(luminance(DARK.ground) < 0.05);
        assert!(luminance(DARK.panel) < 0.05);
        assert!(luminance(DARK.added_bg) < 0.05);
        assert!(luminance(DARK.removed_bg) < 0.05);
        assert_ne!(DARK.added_bg, LIGHT.added_bg);
        assert_ne!(DARK.removed_bg, LIGHT.removed_bg);
    }

    #[test]
    fn mode_names_parse_in_any_case() {
        assert_eq!(ThemeMode::from_name("Dark"), Some(ThemeMode::Dark));
        assert_eq!(ThemeMode::from_name("light"), Some(ThemeMode::Light));
        assert_eq!(ThemeMode::from_name("system"), Some(ThemeMode::System));
        assert_eq!(ThemeMode::from_name("blue"), None);
    }

    #[test]
    fn mode_codes_round_trip() {
        for mode in [ThemeMode::System, ThemeMode::Light, ThemeMode::Dark] {
            assert_eq!(ThemeMode::from_code(mode.code()), mode);
        }
    }

    #[test]
    fn the_first_installed_preference_wins() {
        let installed = names(&["DejaVu Sans", "Inter"]);
        assert_eq!(pick(&installed, UI_PREFERENCES, UI_FALLBACK), "Inter");
    }

    #[test]
    fn names_match_without_regard_to_case() {
        let installed = names(&["jetbrains mono"]);
        assert_eq!(
            pick(&installed, CODE_PREFERENCES, CODE_FALLBACK),
            "JetBrains Mono"
        );
    }

    #[test]
    fn nothing_installed_gives_the_fallback() {
        assert_eq!(pick(&[], UI_PREFERENCES, UI_FALLBACK), UI_FALLBACK);
    }
}
