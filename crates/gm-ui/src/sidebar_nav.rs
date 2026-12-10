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
    /// The members of the workspace the window shows; listed only on a workspace.
    Members,
}

impl Page {
    /// The pages, top to bottom.
    pub(crate) const ALL: [Page; 4] = [Page::Changes, Page::History, Page::Code, Page::Members];

    /// Whether the sidebar lists the page: Members only while the window shows a workspace.
    pub(crate) fn listed(self, workspace: bool) -> bool {
        self != Page::Members || workspace
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Page::Changes => "Changes",
            Page::History => "History",
            Page::Code => "Code",
            Page::Members => "Members",
        }
    }

    /// The registry action a click on the page runs. Changes has none: the window shows the
    /// Working Copy itself, as the old Working Copy entry did.
    pub(crate) fn action(self) -> Option<Action> {
        match self {
            Page::Changes => None,
            Page::History => Some(Action::ShowHistory),
            Page::Code => Some(Action::ShowCode),
            Page::Members => Some(Action::ShowMembers),
        }
    }

    /// The page `screen` belongs to; `None` for the screens of the footer.
    pub(crate) fn of(screen: Screen) -> Option<Page> {
        match screen {
            Screen::WorkingCopy | Screen::Conflicts => Some(Page::Changes),
            Screen::History => Some(Page::History),
            Screen::Code | Screen::Search => Some(Page::Code),
            Screen::Members => Some(Page::Members),
            Screen::Stashes
            | Screen::Reflog
            | Screen::Settings
            | Screen::Branches
            | Screen::Worktrees
            | Screen::Workspaces => None,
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
            Footer::Settings => Action::ShowSettings,
        }
    }

    /// The footer entry `screen` is, if any.
    pub(crate) fn of(screen: Screen) -> Option<Footer> {
        match screen {
            Screen::Stashes => Some(Footer::Stashes),
            Screen::Reflog => Some(Footer::Reflog),
            Screen::Settings => Some(Footer::Settings),
            _ => None,
        }
    }
}

/// The badge a page shows, from the counts the window knows. `None` hides it: Changes counts
/// the changed files, Members the members.
/// The REPOSITORY group of the sidebar: pages of the things the repository holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Repo {
    Branches,
    Worktrees,
    Workspaces,
}

impl Repo {
    pub(crate) const ALL: [Repo; 3] = [Repo::Branches, Repo::Worktrees, Repo::Workspaces];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Repo::Branches => "Branches",
            Repo::Worktrees => "Worktrees",
            Repo::Workspaces => "Workspaces",
        }
    }

    pub(crate) fn action(self) -> Action {
        match self {
            Repo::Branches => Action::ShowBranches,
            Repo::Worktrees => Action::ShowWorktrees,
            Repo::Workspaces => Action::ShowWorkspaces,
        }
    }

    pub(crate) fn screen(self) -> Screen {
        match self {
            Repo::Branches => Screen::Branches,
            Repo::Worktrees => Screen::Worktrees,
            Repo::Workspaces => Screen::Workspaces,
        }
    }

    pub(crate) fn of(screen: Screen) -> Option<Repo> {
        Repo::ALL.into_iter().find(|repo| repo.screen() == screen)
    }
}

#[must_use]
pub(crate) fn badge(page: Page, counts: Counts) -> Option<String> {
    match page {
        Page::Changes => Some(counts.changed.to_string()),
        Page::Members => Some(counts.members.to_string()),
        Page::History | Page::Code => None,
    }
}

/// The counts behind the badges.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Counts {
    pub(crate) changed: usize,
    pub(crate) members: usize,
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREENS: [Screen; 12] = [
        Screen::WorkingCopy,
        Screen::History,
        Screen::Code,
        Screen::Search,
        Screen::Stashes,
        Screen::Reflog,
        Screen::Conflicts,
        Screen::Members,
        Screen::Branches,
        Screen::Worktrees,
        Screen::Workspaces,
        Screen::Settings,
    ];

    #[test]
    fn every_screen_belongs_to_exactly_one_page_or_footer_entry() {
        for screen in SCREENS {
            let page = Page::of(screen).is_some();
            let footer = Footer::of(screen).is_some();
            let repo = Repo::of(screen).is_some();
            assert_eq!(
                usize::from(page) + usize::from(footer) + usize::from(repo),
                1,
                "{screen:?}"
            );
        }
    }

    #[test]
    fn the_pages_and_the_footer_in_order() {
        let labels: Vec<_> = Page::ALL.iter().map(|page| page.label()).collect();
        assert_eq!(labels, ["Changes", "History", "Code", "Members"]);
        let footer: Vec<_> = Footer::ALL.iter().map(|entry| entry.label()).collect();
        assert_eq!(footer, ["Stashes", "Reflog", "Settings"]);
        let repo: Vec<_> = Repo::ALL.iter().map(|entry| entry.label()).collect();
        assert_eq!(repo, ["Branches", "Worktrees", "Workspaces"]);
    }

    #[test]
    fn search_is_part_of_code_and_the_resolver_of_changes() {
        assert_eq!(Page::of(Screen::Search), Some(Page::Code));
        assert_eq!(Page::of(Screen::Conflicts), Some(Page::Changes));
    }

    #[test]
    fn changes_and_members_show_a_badge() {
        let counts = Counts {
            changed: 3,
            members: 2,
        };
        assert_eq!(badge(Page::Changes, counts), Some("3".to_owned()));
        assert_eq!(badge(Page::Members, counts), Some("2".to_owned()));
        assert_eq!(badge(Page::History, counts), None);
        assert_eq!(badge(Page::Code, counts), None);
    }

    #[test]
    fn members_is_listed_only_on_a_workspace() {
        assert!(!Page::Members.listed(false));
        assert!(Page::Members.listed(true));
        assert!(Page::Code.listed(false));
    }
}
