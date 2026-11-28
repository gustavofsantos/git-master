//! The Blame screen (D241, M5): who last changed each line of a file in the working tree, one
//! section per run of lines of one commit, or **not committed**.

use crate::data::Repo;
use crate::nav::sections::Section;
use crate::status::Item;

/// The Blame screen's sections for `path`.
pub fn blame(repo: &Repo, path: &str) -> Vec<Section<Item>> {
    let mut out = vec![Section::leaf(
        "head",
        Item::Header {
            label: "Blame:",
            text: path.to_owned(),
        },
    )];
    let Some((_, lines)) = repo.blame.as_ref().filter(|(of, _)| of == path) else {
        out.push(Section::leaf(
            "reading",
            Item::Note("Reading who changed each line…".to_owned()),
        ));
        return out;
    };
    if lines.is_empty() {
        out.push(Section::leaf(
            "empty",
            Item::Note("The file is empty.".to_owned()),
        ));
    }
    let mut first = 0;
    while first < lines.len() {
        let commit = &lines[first].commit;
        let last = (first..lines.len())
            .take_while(|&i| &lines[i].commit == commit)
            .last()
            .unwrap_or(first);
        let children = (first..=last)
            .map(|index| {
                Section::leaf(
                    format!("line/{}", lines[index].line),
                    Item::BlameLine { index },
                )
            })
            .collect();
        out.push(Section::with(
            format!("run/{}", lines[first].line),
            Item::BlameRun { first, last },
            children,
        ));
        first = last + 1;
    }
    out
}
