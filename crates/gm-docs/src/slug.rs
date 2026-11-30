//! Heading ids, shared so a link to `page.md#heading` means the same heading on the website and
//! in the manual.

use std::collections::HashMap;

/// Turns heading text into an id: lowercase words joined by `-`, unique within a page.
#[derive(Default)]
pub struct Slugger {
    seen: HashMap<String, usize>,
}

impl Slugger {
    pub fn slug(&mut self, text: &str) -> String {
        let mut base = String::new();
        for c in text.chars() {
            if c.is_alphanumeric() {
                base.extend(c.to_lowercase());
            } else if (c == ' ' || c == '-' || c == '_') && !base.ends_with('-') {
                base.push('-');
            }
        }
        let base = base.trim_matches('-');
        let base = if base.is_empty() { "section" } else { base };
        let count = self.seen.entry(base.to_owned()).or_insert(0);
        let id = if *count == 0 {
            base.to_owned()
        } else {
            format!("{base}-{count}")
        };
        *count += 1;
        id
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs_are_lowercase_and_unique() {
        let mut slugger = Slugger::default();
        assert_eq!(slugger.slug("Open a repository"), "open-a-repository");
        assert_eq!(
            slugger.slug("Share ignored files: `.worktreeinclude`"),
            "share-ignored-files-worktreeinclude"
        );
        assert_eq!(slugger.slug("Open a repository"), "open-a-repository-1");
        assert_eq!(slugger.slug("!!"), "section");
    }
}
