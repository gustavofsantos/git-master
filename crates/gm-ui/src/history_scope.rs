//! The scope of the history list (H6, D34, D139): which commits it reads. The
//! rules are pure and tested here; the pill and its menu are in `shell_history`.
//! The engine resolves a scope to the refs it walks.

use gm_schema::HistoryScope;

/// Why One ref cannot be chosen from the menu.
pub(crate) const PICK_IN_SIDEBAR: &str = "Click a branch in the sidebar.";

/// The scope the person chose for this window. With no choice, the list reads the current
/// branch (D139).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ScopeChoice {
    chosen: Option<HistoryScope>,
}

impl ScopeChoice {
    /// The scope to read now: the choice, else Current branch.
    #[must_use]
    pub(crate) fn effective(&self) -> HistoryScope {
        self.chosen.clone().unwrap_or_default()
    }

    pub(crate) fn choose(&mut self, scope: HistoryScope) {
        self.chosen = Some(scope);
    }

    /// Another repository opened: the choice belongs to the old one.
    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }
}

/// The text of the pill for `scope`.
#[must_use]
pub(crate) fn label(scope: &HistoryScope) -> String {
    match scope {
        HistoryScope::CurrentBranch => "Scope: current branch".to_owned(),
        HistoryScope::AllRefs => "Scope: all refs".to_owned(),
        HistoryScope::Ref { name } => format!("Scope: {name}"),
    }
}

/// One line of the pill's menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ScopeOption {
    pub(crate) title: &'static str,
    /// What choosing the line reads; `None` for One ref, chosen in the sidebar.
    pub(crate) scope: Option<HistoryScope>,
    pub(crate) state: Result<(), &'static str>,
    /// The line is the scope on screen.
    pub(crate) current: bool,
}

/// The lines of the menu, in the order of the docs, for the scope `now`.
#[must_use]
pub(crate) fn options(now: &HistoryScope) -> Vec<ScopeOption> {
    let line = |title, scope: Option<HistoryScope>, state| ScopeOption {
        current: match (&scope, now) {
            (Some(scope), now) => scope == now,
            (None, HistoryScope::Ref { .. }) => true,
            (None, _) => false,
        },
        title,
        scope,
        state,
    };
    vec![
        line("Current branch", Some(HistoryScope::CurrentBranch), Ok(())),
        line("All refs", Some(HistoryScope::AllRefs), Ok(())),
        line("One ref", None, Err(PICK_IN_SIDEBAR)),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn with_no_choice_the_list_reads_the_current_branch() {
        let mut choice = ScopeChoice::default();
        assert_eq!(choice.effective(), HistoryScope::CurrentBranch);
        choice.choose(HistoryScope::AllRefs);
        assert_eq!(choice.effective(), HistoryScope::AllRefs);
        choice.reset();
        assert_eq!(choice.effective(), HistoryScope::CurrentBranch);
    }

    #[test]
    fn the_menu_marks_the_scope_on_screen_and_one_ref_is_picked_in_the_sidebar() {
        let lines = options(&HistoryScope::Ref {
            name: "main".into(),
        });
        let titles: Vec<&str> = lines.iter().map(|line| line.title).collect();
        assert_eq!(titles, ["Current branch", "All refs", "One ref"]);
        assert!(lines[2].current);
        assert_eq!(lines[2].state, Err(PICK_IN_SIDEBAR));
        assert!(options(&HistoryScope::AllRefs)[1].current);
    }
}
