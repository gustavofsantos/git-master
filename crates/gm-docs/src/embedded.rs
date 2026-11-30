//! The copy of `docs/` built into the binary, read into pages in the website's order.

use crate::{Page, Section, parse_sections, sort_pages};

include!(concat!(env!("OUT_DIR"), "/docs.rs"));

/// The embedded documentation: the sections and the pages in reading order.
pub struct Manual {
    pub sections: Vec<Section>,
    pub pages: Vec<Page>,
}

impl Manual {
    /// Reads the embedded copy of `docs/`.
    ///
    /// # Panics
    ///
    /// Never for a binary whose build passed `make docs`: a page that does not parse is a build
    /// of broken docs, and the test `the_embedded_docs_parse` fails on it.
    pub fn load() -> Self {
        Self::from_files(FILES).expect("the embedded docs/ parse")
    }

    /// Reads a set of `(path under docs/, text)` files.
    pub fn from_files(files: &[(&str, &str)]) -> Result<Self, String> {
        let sections_text = files
            .iter()
            .find(|(rel, _)| *rel == "sections.toml")
            .map_or("", |(_, text)| *text);
        let (sections, _) =
            parse_sections(sections_text).map_err(|e| format!("sections.toml: {e}"))?;
        let mut pages = Vec::new();
        for (rel, text) in files {
            if !crate::is_markdown(rel) || crate::NOT_PUBLISHED.contains(rel) {
                continue;
            }
            let page =
                Page::parse(rel, text).map_err(|e| format!("{rel}:{}: {}", e.line, e.message))?;
            pages.push(page);
        }
        sort_pages(&mut pages, &sections);
        Ok(Self { sections, pages })
    }

    pub fn section_of(&self, page: &Page) -> Option<&Section> {
        self.sections.iter().find(|s| s.dir == page.dir())
    }

    /// The page a reader names: its path without `.md` (`guide/branches`), with or without
    /// `.md` and a `#heading`, or its file name alone (`branches`) when only one page has it.
    pub fn find(&self, name: &str) -> Result<&Page, Lookup> {
        let name = name.split_once('#').map_or(name, |(page, _)| page);
        let name = name.trim_matches('/');
        let name = name.strip_suffix(".md").unwrap_or(name);
        if let Some(page) = self.pages.iter().find(|p| p.id() == name) {
            return Ok(page);
        }
        let by_file: Vec<&Page> = self
            .pages
            .iter()
            .filter(|p| p.id().rsplit('/').next() == Some(name))
            .collect();
        match by_file.as_slice() {
            [page] => Ok(page),
            [] => Err(Lookup::Unknown),
            many => Err(Lookup::Ambiguous(
                many.iter().map(|p| p.id().to_owned()).collect(),
            )),
        }
    }
}

/// Why `Manual::find` found no single page.
#[derive(Debug, PartialEq, Eq)]
pub enum Lookup {
    Unknown,
    /// More than one page has that file name; these are their full names.
    Ambiguous(Vec<String>),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_embedded_docs_parse() {
        let manual = Manual::load();
        assert_eq!(manual.pages[0].id(), "index");
        assert!(manual.pages.iter().any(|p| p.id() == "reference/cli"));
        assert!(!manual.sections.is_empty());
        for page in &manual.pages {
            assert!(
                page.dir().is_empty() || manual.section_of(page).is_some(),
                "{} is in no section",
                page.rel
            );
        }
    }

    fn page(title: &str) -> String {
        format!("---\ntitle: {title}\ndescription: d\norder: 1\n---\n\nBody.\n")
    }

    #[test]
    fn finds_a_page_by_path_or_file_name() {
        let (a, b, c) = (page("A"), page("B"), page("C"));
        let files = [
            ("sections.toml", ""),
            ("README.md", "not a page"),
            ("guide/branches.md", a.as_str()),
            ("guide/overview.md", b.as_str()),
            ("workflows/overview.md", c.as_str()),
        ];
        let manual = Manual::from_files(&files).unwrap();
        assert_eq!(manual.pages.len(), 3);
        assert_eq!(manual.find("guide/branches").unwrap().title, "A");
        assert_eq!(manual.find("guide/branches.md#x").unwrap().title, "A");
        assert_eq!(manual.find("branches").unwrap().title, "A");
        assert_eq!(manual.find("workflows/overview").unwrap().title, "C");
        assert_eq!(
            manual.find("overview").unwrap_err(),
            Lookup::Ambiguous(vec!["guide/overview".into(), "workflows/overview".into()])
        );
        assert_eq!(manual.find("nothing").unwrap_err(), Lookup::Unknown);
    }

    #[test]
    fn a_broken_page_is_an_error() {
        let files = [("a.md", "no front matter")];
        let error = Manual::from_files(&files).err().unwrap();
        assert!(error.starts_with("a.md:1:"), "{error}");
    }
}
