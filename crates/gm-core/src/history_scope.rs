//! What a history walk starts from (D139), and the local branch names and the default branch
//! the engine reads through the port.

use std::path::Path;

use gm_schema::HistoryScope;

use crate::GitPort;
use crate::branch;
use crate::port::HistoryRevs;

/// The local branch names, as the branch list gives them.
pub(crate) fn locals(git: &dyn GitPort, root: &Path) -> Result<Vec<String>, String> {
    Ok(git
        .branches(root)
        .map_err(|e| e.0)?
        .into_iter()
        .filter(|entry| !entry.is_remote)
        .map(|entry| entry.name)
        .collect())
}

/// What a history walk of `scope` starts from (D139). A local branch is named by its full
/// ref, so a tag or a path of the same name cannot be read in its place.
pub(crate) fn history_revs(
    git: &dyn GitPort,
    root: &Path,
    scope: &HistoryScope,
) -> Result<HistoryRevs, String> {
    Ok(match scope {
        HistoryScope::CurrentBranch => HistoryRevs::Head,
        HistoryScope::AllRefs => HistoryRevs::All,
        HistoryScope::Ref { name } => {
            if let Some(problem) = branch::start_point_problem(name) {
                return Err(problem.to_owned());
            }
            let locals = locals(git, root)?;
            let name = if locals.iter().any(|known| known == name) {
                format!("refs/heads/{name}")
            } else {
                name.clone()
            };
            HistoryRevs::Refs {
                refs: vec![name],
                with_head: false,
            }
        }
    })
}

/// The default branch, by the rule of `ListMergedBranches` without the current
/// branch as the last resort (`branch::merge_base` with no current branch).
pub(crate) fn default_branch(
    git: &dyn GitPort,
    root: &Path,
    locals: &[String],
) -> Result<Option<String>, String> {
    let origin = git.origin_head(root).map_err(|e| e.0)?;
    let refs: Vec<&str> = locals.iter().map(String::as_str).collect();
    Ok(branch::merge_base(
        origin.as_deref().and_then(branch::origin_head_branch),
        &refs,
        None,
    ))
}
