//! What a page of `docs/` is: its front matter fields, its section and its place in the order.

/// One directory of `docs/`, as listed in `sections.toml`.
#[derive(Clone, Debug)]
pub struct Section {
    pub dir: String,
    pub title: String,
    pub order: i64,
}

/// One Markdown page of `docs/`.
#[derive(Clone, Debug)]
pub struct Page {
    /// Path under `docs/` with forward slashes, such as `guide/branches.md`.
    pub rel: String,
    pub title: String,
    pub description: String,
    pub order: i64,
    /// The Markdown after the front matter.
    pub body: String,
    /// Line of the file where `body` starts (1-based), for diagnostics.
    pub body_start_line: usize,
}

impl Page {
    /// Reads a page from its path under `docs/` and its text.
    pub fn parse(rel: &str, text: &str) -> Result<Self, crate::FrontMatterError> {
        let (front, body, body_start_line) = crate::split(text)?;
        Ok(Self {
            rel: rel.to_owned(),
            title: front.title,
            description: front.description,
            order: front.order,
            body: body.to_owned(),
            body_start_line,
        })
    }

    /// The directory of the page under `docs/`, empty for a page at the top.
    pub fn dir(&self) -> &str {
        self.rel.rsplit_once('/').map_or("", |(dir, _)| dir)
    }

    /// The path without `.md`, such as `guide/branches`: the page's name in the manual.
    pub fn id(&self) -> &str {
        self.rel.strip_suffix(".md").unwrap_or(&self.rel)
    }

    /// The output path under the site root, such as `guide/branches.html`.
    pub fn html_path(&self) -> String {
        match self.rel.strip_suffix(".md") {
            Some(stem) => format!("{stem}.html"),
            None => self.rel.clone(),
        }
    }
}
