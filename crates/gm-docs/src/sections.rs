//! `sections.toml` and the order of the pages.

use serde::Deserialize;

use crate::{Page, Section};

/// The files of `docs/` that are not pages and are not published.
pub const NOT_PUBLISHED: [&str; 2] = ["README.md", "sections.toml"];

#[derive(Deserialize)]
struct SectionsFile {
    #[serde(default)]
    section: Vec<SectionEntry>,
}

#[derive(Deserialize)]
struct SectionEntry {
    dir: String,
    title: String,
    order: i64,
}

/// Reads `sections.toml`, sorted by order then title. The second value names each directory
/// listed more than once; only its first entry is kept. A file that does not parse is an error.
pub fn parse_sections(text: &str) -> Result<(Vec<Section>, Vec<String>), String> {
    let file: SectionsFile = toml::from_str(text).map_err(|e| e.to_string())?;
    let mut sections: Vec<Section> = Vec::new();
    let mut repeated = Vec::new();
    for entry in file.section {
        if sections.iter().any(|s| s.dir == entry.dir) {
            repeated.push(entry.dir);
            continue;
        }
        sections.push(Section {
            dir: entry.dir,
            title: entry.title,
            order: entry.order,
        });
    }
    sections.sort_by(|a, b| a.order.cmp(&b.order).then_with(|| a.title.cmp(&b.title)));
    Ok((sections, repeated))
}

/// `true` for a Markdown file.
pub fn is_markdown(rel: &str) -> bool {
    std::path::Path::new(rel)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("md"))
}

/// The reading order: the top-level pages first, then the sections in their order, and in a
/// section the pages by `order`, then title, then path.
pub fn sort_pages(pages: &mut [Page], sections: &[Section]) {
    let rank = |page: &Page| {
        if page.dir().is_empty() {
            return 0;
        }
        sections
            .iter()
            .position(|s| s.dir == page.dir())
            .map_or(sections.len() + 1, |at| at + 1)
    };
    pages.sort_by(|a, b| {
        rank(a)
            .cmp(&rank(b))
            .then(a.order.cmp(&b.order))
            .then_with(|| a.title.cmp(&b.title))
            .then_with(|| a.rel.cmp(&b.rel))
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(rel: &str, title: &str, order: i64) -> Page {
        let text = format!("---\ntitle: {title}\ndescription: d\norder: {order}\n---\n\nBody.\n");
        Page::parse(rel, &text).unwrap()
    }

    #[test]
    fn sections_sort_by_order_and_report_repeats() {
        let text = "[[section]]\ndir = \"b\"\ntitle = \"B\"\norder = 20\n[[section]]\ndir = \"a\"\ntitle = \"A\"\norder = 10\n[[section]]\ndir = \"a\"\ntitle = \"Again\"\norder = 30\n";
        let (sections, repeated) = parse_sections(text).unwrap();
        let dirs: Vec<&str> = sections.iter().map(|s| s.dir.as_str()).collect();
        assert_eq!(dirs, ["a", "b"]);
        assert_eq!(repeated, ["a"]);
        assert!(parse_sections("[[section]]\ndir = 3\n").is_err());
        assert!(parse_sections("").unwrap().0.is_empty());
    }

    #[test]
    fn pages_sort_top_first_then_by_section_then_order() {
        let (sections, _) = parse_sections(
            "[[section]]\ndir = \"b\"\ntitle = \"B\"\norder = 20\n[[section]]\ndir = \"a\"\ntitle = \"A\"\norder = 10\n",
        )
        .unwrap();
        let mut pages = vec![
            page("b/one.md", "One", 1),
            page("a/two.md", "Two", 2),
            page("z/lost.md", "Lost", 0),
            page("a/one.md", "One", 1),
            page("index.md", "Home", 0),
        ];
        sort_pages(&mut pages, &sections);
        let order: Vec<&str> = pages.iter().map(Page::id).collect();
        assert_eq!(order, ["index", "a/one", "a/two", "b/one", "z/lost"]);
        assert_eq!(pages[1].dir(), "a");
        assert_eq!(pages[1].html_path(), "a/one.html");
    }

    #[test]
    fn markdown_is_recognised_by_extension() {
        assert!(is_markdown("guide/a.md"));
        assert!(is_markdown("A.MD"));
        assert!(!is_markdown("shot.png"));
    }
}
