//! The fonts the Settings page offers for code: which of the system's families are
//! monospaced, and which of them a filter and the Monospaced / All switch let through.
//! Pure: `shell_settings` measures the fonts and draws the list.

/// One family the system has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FontEntry {
    pub(crate) name: String,
    /// Whether every glyph has one width, judged from the advance of a narrow and a wide letter.
    pub(crate) mono: bool,
}

/// Whether two glyphs of different widths in other fonts, `i` and `M`, have the same advance.
pub(crate) fn is_monospaced(narrow: f32, wide: f32) -> bool {
    narrow > 0. && (narrow - wide).abs() < 0.01
}

/// The families to list: those whose name holds `filter` (any case), monospaced ones only
/// unless `all`. System-internal names, which start with a dot, are never listed.
pub(crate) fn visible<'a>(entries: &'a [FontEntry], filter: &str, all: bool) -> Vec<&'a FontEntry> {
    let filter = filter.trim().to_lowercase();
    entries
        .iter()
        .filter(|entry| !entry.name.starts_with('.'))
        .filter(|entry| all || entry.mono)
        .filter(|entry| filter.is_empty() || entry.name.to_lowercase().contains(&filter))
        .collect()
}

/// How many families are monospaced and how many there are, for the switch's counts.
pub(crate) fn counts(entries: &[FontEntry]) -> (usize, usize) {
    let listed = entries.iter().filter(|e| !e.name.starts_with('.'));
    (listed.clone().filter(|e| e.mono).count(), listed.count())
}

/// Whether the family called `name` is known to be monospaced; true for one not measured.
pub(crate) fn known_proportional(entries: &[FontEntry], name: &str) -> bool {
    entries
        .iter()
        .find(|entry| entry.name.eq_ignore_ascii_case(name))
        .is_some_and(|entry| !entry.mono)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, mono: bool) -> FontEntry {
        FontEntry {
            name: name.to_owned(),
            mono,
        }
    }

    fn sample() -> Vec<FontEntry> {
        vec![
            entry(".SystemUIFont", false),
            entry("Fira Code", true),
            entry("Inter", false),
            entry("JetBrains Mono", true),
        ]
    }

    #[test]
    fn equal_advances_are_monospaced() {
        assert!(is_monospaced(7.2, 7.2));
        assert!(!is_monospaced(3.1, 9.0));
        assert!(!is_monospaced(0., 0.));
    }

    #[test]
    fn the_list_is_monospaced_until_all_and_never_has_system_names() {
        let list = sample();
        let names = |all, filter| -> Vec<&str> {
            visible(&list, filter, all)
                .into_iter()
                .map(|e| e.name.as_str())
                .collect()
        };
        assert_eq!(names(false, ""), ["Fira Code", "JetBrains Mono"]);
        assert_eq!(names(true, ""), ["Fira Code", "Inter", "JetBrains Mono"]);
        assert_eq!(names(true, " MONO "), ["JetBrains Mono"]);
        assert_eq!(names(false, "inter"), Vec::<&str>::new());
    }

    #[test]
    fn counts_leave_out_system_names() {
        assert_eq!(counts(&sample()), (2, 3));
    }

    #[test]
    fn only_a_measured_proportional_family_is_proportional() {
        let list = sample();
        assert!(known_proportional(&list, "inter"));
        assert!(!known_proportional(&list, "Fira Code"));
        assert!(!known_proportional(&list, "Unknown"));
    }
}
