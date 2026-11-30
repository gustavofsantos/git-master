//! What the generator knows about the documentation: sections, pages and the problems found.

use std::fmt;
use std::path::PathBuf;

pub use gm_docs::{Page, Section};

/// Everything read from `docs/`.
#[derive(Debug)]
pub struct Docs {
    pub root: PathBuf,
    pub sections: Vec<Section>,
    /// Sorted by section order, then page order, then title; the top-level page first.
    pub pages: Vec<Page>,
}

impl Docs {
    pub fn section_of(&self, page: &Page) -> Option<&Section> {
        self.sections
            .iter()
            .find(|section| section.dir == page.dir())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

/// A problem in one file of `docs/`.
#[derive(Clone, Debug)]
pub struct Diagnostic {
    pub severity: Severity,
    pub file: String,
    pub line: Option<usize>,
    pub message: String,
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let kind = match self.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
        };
        match self.line {
            Some(line) => write!(f, "{}:{line}: {kind}: {}", self.file, self.message),
            None => write!(f, "{}: {kind}: {}", self.file, self.message),
        }
    }
}

#[derive(Debug, Default)]
pub struct Diagnostics(pub Vec<Diagnostic>);

impl Diagnostics {
    pub fn error(&mut self, file: &str, line: Option<usize>, message: impl Into<String>) {
        self.push(Severity::Error, file, line, message.into());
    }

    pub fn warn(&mut self, file: &str, line: Option<usize>, message: impl Into<String>) {
        self.push(Severity::Warning, file, line, message.into());
    }

    fn push(&mut self, severity: Severity, file: &str, line: Option<usize>, message: String) {
        self.0.push(Diagnostic {
            severity,
            file: file.to_owned(),
            line,
            message,
        });
    }

    pub fn errors(&self) -> usize {
        self.0
            .iter()
            .filter(|d| d.severity == Severity::Error)
            .count()
    }

    pub fn warnings(&self) -> usize {
        self.0
            .iter()
            .filter(|d| d.severity == Severity::Warning)
            .count()
    }
}
