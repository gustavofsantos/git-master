//! The engine's review commands (docs/reference/cli.md, "Review"): read the threads of the open
//! repository placed in its working tree, and write as the person. The window and the terminal
//! companion reach review through these, never through the store directly; `gitmaster review`
//! reads and writes the same store from the command line.

use std::collections::HashMap;
use std::path::{Component, Path};

use gm_schema::{CommandKind, Event, OperationId, PlacedThread, ReviewStore, ReviewThread};

use crate::GitPort;
use crate::review::{self, Author, Placement, Store};

/// Whether `kind` is a review command.
pub(crate) fn is_review_command(kind: &CommandKind) -> bool {
    matches!(
        kind,
        CommandKind::ListReviewComments
            | CommandKind::AddReviewComment { .. }
            | CommandKind::ReplyReviewComment { .. }
            | CommandKind::ResolveReviewComment { .. }
            | CommandKind::ReopenReviewComment { .. }
            | CommandKind::SetReviewMessage { .. }
    )
}

/// Runs review command `kind` in the repository at `root`, with `now` (Unix seconds) as the time
/// of what it writes. Every command answers with the threads as they are after it.
pub(crate) fn run(
    git: &dyn GitPort,
    root: &Path,
    id: OperationId,
    kind: &CommandKind,
    now: i64,
) -> Result<Vec<Event>, String> {
    let store = Store::of(&git.common_dir(root).map_err(|e| e.0)?);
    let mut events = Vec::new();
    let person = Author::Human;
    match kind {
        CommandKind::ListReviewComments => {}
        CommandKind::AddReviewComment {
            path,
            start_line,
            end_line,
            text,
        } => {
            let text = review::body(text)?;
            let content = worktree_text(root, path)?
                .ok_or_else(|| format!("{path} is not a text file in the working tree"))?;
            let branch = git.status(root).map_err(|e| e.0)?.branch;
            let anchor = review::anchor_at(
                path,
                &content,
                *start_line,
                *end_line,
                branch.oid,
                branch.head,
            )?;
            let thread =
                store.update(|threads| Ok(review::open(threads, anchor, &person, text, now)))?;
            events.push(Event::ReviewCommentAdded { id, thread });
        }
        CommandKind::ReplyReviewComment { thread, text } => {
            let text = review::body(text)?;
            store.update(|threads| review::reply(find(threads, *thread)?, &person, text, now))?;
        }
        CommandKind::ResolveReviewComment { thread } => {
            store.update(|threads| review::resolve(find(threads, *thread)?, &person))?;
        }
        CommandKind::ReopenReviewComment { thread, text } => {
            let text = text.as_deref().map(review::body).transpose()?;
            store.update(|threads| {
                let found = find(threads, *thread)?;
                review::reopen(found, &person)?;
                match text {
                    Some(text) => review::reply(found, &person, text, now),
                    None => Ok(()),
                }
            })?;
        }
        CommandKind::SetReviewMessage { branch, text } => {
            store.update(|store| review::set_message(store, &person, branch, text))?;
        }
        _ => return Err("not a review command".to_owned()),
    }
    let store = store.load()?;
    let common = git.common_dir(root).map_err(|e| e.0)?;
    // A reviewer file that cannot be read leaves the list short rather than failing the comments.
    let reviewers = crate::reviewers::Reviewers::of(&common)
        .list()
        .unwrap_or_default();
    // The change now is read only when there is a verdict to compare it with: it costs a pass
    // over the working tree.
    let snapshot = if store.verdicts.is_empty() {
        None
    } else {
        git.review_snapshot(root).ok()
    };
    events.push(Event::ReviewCommentsListed {
        id,
        threads: placed(root, &store),
        messages: store.messages,
        reviewers,
        verdicts: store.verdicts,
        snapshot,
    });
    Ok(events)
}

fn find(store: &mut ReviewStore, id: u64) -> Result<&mut ReviewThread, String> {
    store
        .threads
        .iter_mut()
        .find(|thread| thread.id == id)
        .ok_or_else(|| format!("there is no review comment {id}"))
}

/// Every thread of `store`, oldest first, placed in the working tree at `root`. Each file is
/// read once; a file that is gone, or is not text, leaves its threads outdated.
pub(crate) fn placed(root: &Path, store: &ReviewStore) -> Vec<PlacedThread> {
    let mut texts: HashMap<&str, Option<String>> = HashMap::new();
    store
        .threads
        .iter()
        .map(|thread| {
            let text = texts
                .entry(thread.anchor.path.as_str())
                .or_insert_with(|| worktree_text(root, &thread.anchor.path).ok().flatten());
            match text {
                Some(text) => review::place(thread, text),
                None => PlacedThread {
                    thread: thread.clone(),
                    placement: Placement::Outdated,
                    now: Vec::new(),
                },
            }
        })
        .collect()
}

/// The text of the working tree's `path`: `None` when it is not a regular file or not UTF-8. A
/// path that leaves the working tree is refused.
fn worktree_text(root: &Path, path: &str) -> Result<Option<String>, String> {
    let relative = Path::new(path);
    if relative.is_absolute()
        || relative
            .components()
            .any(|part| !matches!(part, Component::Normal(_)))
    {
        return Err(format!("not a path in the working tree: {path:?}"));
    }
    let full = root.join(relative);
    match std::fs::symlink_metadata(&full) {
        Ok(meta) if meta.is_file() => Ok(std::fs::read_to_string(&full).ok()),
        _ => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_that_leaves_the_working_tree_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        assert!(worktree_text(dir.path(), "../etc/passwd").is_err());
        assert!(worktree_text(dir.path(), "/etc/passwd").is_err());
        assert_eq!(worktree_text(dir.path(), "missing.rs"), Ok(None));
    }
}
