//! The Branches page's filter: the typed query. `branch_page::rows` keeps the names that match
//! it, as the palette's fuzzy match does.

/// What the Branches page filters by: the typed query.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BranchFilter {
    query: String,
}

impl BranchFilter {
    pub fn set_query(&mut self, text: &str) {
        text.clone_into(&mut self.query);
    }

    #[must_use]
    pub fn query(&self) -> &str {
        &self.query
    }
}
