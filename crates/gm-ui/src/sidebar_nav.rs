//! The sidebar's navigation (UI redesign, slice 1): the pages at the top, the footer
//! entries, and which page a screen belongs to. Pure: `shell_sidebar` draws what this lists.
//!
//! A page groups the screens that used to be separate sidebar entries: Code holds the Code
//! viewer and the text search, Changes holds the Working Copy and the conflict resolver.

use crate::action_registry::Action;
use crate::view::Screen;

/// A page of the sidebar's first group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Page {
    Changes,
    History,
    Code,
}

impl Page {
    /// The pages, top to bottom.
    pub(crate) const ALL: [Page; 3] = [Page::Changes, Page::History, Page::Code];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Page::Changes => "Changes",
            Page::History => "History",
            Page::Code => "Code",
        }
    }

    /// The registry action a click on the page runs. Changes has none: the window shows the
    /// Working Copy itself, as the old Working Copy entry did.
    pub(crate) fn action(self) -> Option<Action> {
        match self {
            Page::Changes => None,
            Page::History => Some(Action::ShowHistory),
            Page::Code => Some(Action::ShowCode),
        }
    }

    /// The page `screen` belongs to; `None` for the screens of the footer.
    pub(crate) fn of(screen: Screen) -> Option<Page> {
        match screen {
            Screen::WorkingCopy | Screen::Conflicts => Some(Page::Changes),
            Screen::History => Some(Page::History),
            Screen::Code | Screen::Search => Some(Page::Code),
            Screen::Stashes | Screen::Reflog => None,
        }
    }
}

/// An entry of the sidebar's footer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Footer {
    Stashes,
    Reflog,
    Settings,
}

impl Footer {
    pub(crate) const ALL: [Footer; 3] = [Footer::Stashes, Footer::Reflog, Footer::Settings];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Footer::Stashes => "Stashes",
            Footer::Reflog => "Reflog",
            Footer::Settings => "Settings",
        }
    }

    pub(crate) fn action(self) -> Action {
        match self {
            Footer::Stashes => Action::ShowStashes,
            Footer::Reflog => Action::ShowReflog,
            Footer::Settings => Action::OpenSettings,
        }
    }

    /// The footer entry `screen` is, if any.
    pub(crate) fn of(screen: Screen) -> Option<Footer> {
        match screen {
            Screen::Stashes => Some(Footer::Stashes),
            Screen::Reflog => Some(Footer::Reflog),
            _ => None,
        }
    }
}

/// The badge a page shows, from the counts the window knows. `None` hides it: only Changes
/// has a count.
#[must_use]
pub(crate) fn badge(page: Page, counts: Counts) -> Option<String> {
    match page {
        Page::Changes => Some(counts.changed.to_string()),
        Page::History | Page::Code => None,
    }
}

/// The counts behind the badges.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Counts {
    pub(crate) changed: usize,
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREENS: [Screen; 7] = [
        Screen::WorkingCopy,
        Screen::History,
        Screen::Code,
        Screen::Search,
        Screen::Stashes,
        Screen::Reflog,
        Screen::Conflicts,
    ];

    #[test]
    fn every_screen_belongs_to_exactly_one_page_or_footer_entry() {
        for screen in SCREENS {
            let page = Page::of(screen).is_some();
            let footer = Footer::of(screen).is_some();
            assert!(page ^ footer, "{screen:?}");
        }
    }

    #[test]
    fn the_pages_and_the_footer_in_order() {
        let labels: Vec<_> = Page::ALL.iter().map(|page| page.label()).collect();
        assert_eq!(labels, ["Changes", "History", "Code"]);
        let footer: Vec<_> = Footer::ALL.iter().map(|entry| entry.label()).collect();
        assert_eq!(footer, ["Stashes", "Reflog", "Settings"]);
    }

    #[test]
    fn search_is_part_of_code_and_the_resolver_of_changes() {
        assert_eq!(Page::of(Screen::Search), Some(Page::Code));
        assert_eq!(Page::of(Screen::Conflicts), Some(Page::Changes));
    }

    #[test]
    fn only_changes_shows_a_badge() {
        let counts = Counts { changed: 3 };
        assert_eq!(badge(Page::Changes, counts), Some("3".to_owned()));
        assert_eq!(badge(Page::History, counts), None);
        assert_eq!(badge(Page::Code, counts), None);
    }
}
