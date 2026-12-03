//! What a history walk starts from, and the local branch names and the default branch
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

/// What a history walk of `scope` starts from. A local branch is named by its full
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

/// The default base of the Branch tab: the remote branch of the default branch when a
/// remote has it, else the local branch (`branch::default_base`).
pub(crate) fn default_base(
    git: &dyn GitPort,
    root: &Path,
) -> Result<Option<branch::DefaultBase>, String> {
    let origin = git.origin_head(root).map_err(|e| e.0)?;
    let branches = git.branches(root).map_err(|e| e.0)?;
    Ok(branch::default_base(origin.as_deref(), &branches))
}
