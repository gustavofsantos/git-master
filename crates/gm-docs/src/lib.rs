//! The pages of `docs/`, read the same way for every reader of the documentation.
//!
//! `docs/` is the single source of the documentation (`docs/README.md`). Two programs read it:
//! the website generator (`tools/docsite`) from disk, and `gitmaster manual` from a copy embedded
//! in the binary at build time (the `manual` feature). Both take the front matter, the section
//! titles and the page order from this crate, so the website and the offline manual hold the same
//! pages in the same order.

mod frontmatter;
mod page;
mod sections;
mod slug;

#[cfg(feature = "manual")]
pub mod embedded;
#[cfg(feature = "manual")]
pub mod manual;
#[cfg(feature = "manual")]
pub mod text;

pub use frontmatter::{FrontMatter, FrontMatterError, split};
pub use page::{Page, Section};
pub use sections::{NOT_PUBLISHED, is_markdown, parse_sections, sort_pages};
pub use slug::Slugger;
