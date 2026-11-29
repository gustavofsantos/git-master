//! The History screen (D278): the commits of every ref, with the lane layout of the graph.
//!
//! `HistoryList` is what the screen knows: the commits read so far, their layout, and the
//! state of the engine's walk, which History owns while it is on the stack. The sections the
//! screen shows are built from it, as `blame_screens` does for Blame.

use gm_schema::{CommitSummary, History, HistoryScope};
use gm_view::history_graph::GraphLayout;

use crate::data::Repo;
use crate::nav::sections::Section;
use crate::status::Item;

/// Where the walk the list reads from stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Walk {
    /// The list has to be read from the top: the screen opened, the scope changed, or the
    /// refs moved. The next reconciliation asks for it.
    Wanted,
    /// The first page was asked for and has not answered.
    Starting,
    /// The first page, or the last page, came: the next page continues the walk.
    Open,
    /// A page was asked for and has not answered.
    Paging,
    /// A read failed and was not retried: the error is shown.
    Failed,
}

/// The commit the cursor goes back to when the list is read again, and how many rows the
/// list had, which bounds how far the reading looks for it (KTD4).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Keep {
    pub oid: String,
    pub rows: usize,
}

/// What the History screen shows of the repository.
#[derive(Debug)]
pub struct HistoryList {
    pub scope: HistoryScope,
    pub commits: Vec<CommitSummary>,
    pub layout: GraphLayout,
    /// More commits follow the last one read.
    pub more: bool,
    /// HEAD points at a branch that has no commits yet.
    pub unborn: bool,
    pub walk: Walk,
    /// Why the last read failed, while `walk` is `Failed`.
    pub error: Option<String>,
    /// Set while a reload looks for the commit the cursor was on.
    pub keep: Option<Keep>,
    /// A page could not continue its walk and the list was read again for it, and no page has
    /// continued a walk since: a second such failure shows the error instead of looping.
    pub retried: bool,
    /// The branch and its commit when the list was last asked for: a status that reports
    /// another means the refs moved.
    pub fingerprint: (Option<String>, Option<String>),
}

impl HistoryList {
    pub fn new(scope: HistoryScope) -> Self {
        Self {
            scope,
            commits: Vec::new(),
            layout: GraphLayout::default(),
            more: false,
            unborn: false,
            walk: Walk::Wanted,
            error: None,
            keep: None,
            retried: false,
            fingerprint: (None, None),
        }
    }

    /// The first page of a read from the top: it replaces what the list held.
    pub fn first_page(&mut self, history: History) {
        self.layout = GraphLayout::from_commits(&history.commits);
        self.commits = history.commits;
        self.more = history.more;
        self.unborn = history.unborn;
        self.error = None;
        self.walk = Walk::Open;
    }

    /// A page that continues the walk: it follows the commits read.
    pub fn next_page(&mut self, history: History) {
        self.layout.extend(&history.commits);
        self.commits.extend(history.commits);
        self.more = history.more;
        self.error = None;
        self.retried = false;
        self.walk = Walk::Open;
    }

    /// The row of the commit `oid`, when it has been read.
    pub fn index_of(&self, oid: &str) -> Option<usize> {
        self.commits.iter().position(|commit| commit.oid == oid)
    }

    /// The last commit read: the page after it continues the walk.
    pub fn last(&self) -> Option<&str> {
        self.commits.last().map(|commit| commit.oid.as_str())
    }

    /// A reload still looks for the commit it keeps: it is not read yet, the list is shorter
    /// than it was, and more commits follow.
    pub fn seeking(&self) -> bool {
        self.keep.as_ref().is_some_and(|keep| {
            self.more && self.commits.len() < keep.rows && self.index_of(&keep.oid).is_none()
        })
    }

    /// What the scope is called on the screen.
    pub fn scope_name(&self) -> &'static str {
        match self.scope {
            HistoryScope::CurrentBranch => "current branch",
            _ => "every ref",
        }
    }

    /// The other scope of the two the screen switches between.
    pub fn other_scope(&self) -> HistoryScope {
        match self.scope {
            HistoryScope::CurrentBranch => HistoryScope::AllRefs,
            _ => HistoryScope::CurrentBranch,
        }
    }
}

/// The History screen's sections.
pub fn history(repo: &Repo) -> Vec<Section<Item>> {
    let Some(list) = repo.history.as_ref() else {
        return Vec::new();
    };
    let count = if list.more {
        format!("{}+", list.commits.len())
    } else {
        list.commits.len().to_string()
    };
    let mut out = vec![Section::leaf(
        "head",
        Item::Header {
            label: "History:",
            text: format!("{} ({count} commits)", list.scope_name()),
        },
    )];
    match (&list.error, list.unborn, list.commits.is_empty()) {
        (Some(error), _, true) => out.push(Section::leaf(
            "error",
            Item::Note(format!("Cannot read the history: {error}")),
        )),
        (_, true, _) => out.push(Section::leaf(
            "unborn",
            Item::Note("No commits yet.".to_owned()),
        )),
        (_, _, true) if list.walk == Walk::Open => {
            out.push(Section::leaf(
                "empty",
                Item::Note("There are no commits.".to_owned()),
            ));
        }
        (_, _, true) => out.push(Section::leaf(
            "reading",
            Item::Note("Reading the history…".to_owned()),
        )),
        _ => {}
    }
    out.extend(
        (0..list.commits.len())
            .map(|index| Section::leaf(format!("commit/{index}"), Item::HistoryCommit { index })),
    );
    if list.walk == Walk::Paging {
        out.push(Section::leaf(
            "paging",
            Item::Note("Reading more commits…".to_owned()),
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn commit(oid: &str) -> CommitSummary {
        CommitSummary {
            oid: oid.to_owned(),
            parents: Vec::new(),
            short: oid.to_owned(),
            subject: oid.to_owned(),
            refs: Vec::new(),
            author_time: 0,
        }
    }

    fn page(oids: &[&str], more: bool) -> History {
        History {
            commits: oids.iter().map(|oid| commit(oid)).collect(),
            unborn: false,
            more,
        }
    }

    #[test]
    fn a_next_page_follows_the_first_and_a_first_page_replaces_it() {
        let mut list = HistoryList::new(HistoryScope::AllRefs);
        list.first_page(page(&["a", "b"], true));
        list.next_page(page(&["c"], false));
        assert_eq!(list.commits.len(), 3);
        assert_eq!(list.layout.len(), 3);
        assert_eq!(list.last(), Some("c"));
        list.first_page(page(&["z"], false));
        assert_eq!(list.commits.len(), 1);
        assert_eq!(list.layout.len(), 1);
    }

    #[test]
    fn a_reload_seeks_its_commit_until_it_is_read_or_the_old_rows_are_reached() {
        let mut list = HistoryList::new(HistoryScope::AllRefs);
        list.first_page(page(&["a", "b"], true));
        list.keep = Some(Keep {
            oid: "d".to_owned(),
            rows: 4,
        });
        assert!(list.seeking());
        list.next_page(page(&["c", "d"], true));
        assert!(!list.seeking(), "found");
        list.keep = Some(Keep {
            oid: "x".to_owned(),
            rows: 4,
        });
        assert!(!list.seeking(), "the old row count is reached");
        list.keep = Some(Keep {
            oid: "x".to_owned(),
            rows: 40,
        });
        list.more = false;
        assert!(!list.seeking(), "nothing follows");
    }
}
