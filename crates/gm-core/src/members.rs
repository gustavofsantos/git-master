//! The members of a workspace (D180): the submodules checked out in the workspace's worktree.
//! A repository without a `.gitmodules` file has no members and costs no Git call.

use std::path::Path;
use std::process::{Command, Stdio};

use serde::{Deserialize, Serialize};

use crate::submodule_files::gitlinks;

/// A checked-out member of a workspace, with the commit its `HEAD` named when it was read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Member {
    /// The member's folder, relative to the workspace root.
    pub name: String,
    /// The commit `HEAD` names in the member; `None` on an unborn branch.
    #[serde(default)]
    pub head: Option<String>,
}

/// The checked-out members of the repository at `root`, with their HEADs. A member is a gitlink
/// of the index whose folder holds its own `.git`. Empty without a `.gitmodules` file. Costs one
/// `git ls-files` and one `git rev-parse` per checked-out member.
#[must_use]
pub fn checked_out(root: &Path) -> Vec<Member> {
    if !root.join(".gitmodules").exists() {
        return Vec::new();
    }
    let Some(stage) = git_bytes(root, &["ls-files", "-z", "--stage"]) else {
        return Vec::new();
    };
    gitlinks(&stage)
        .into_iter()
        .filter(|name| root.join(name).join(".git").exists())
        .map(|name| {
            let head = git_bytes(&root.join(&name), &["rev-parse", "--verify", "-q", "HEAD"])
                .and_then(|out| String::from_utf8(out).ok())
                .map(|out| out.trim().to_owned())
                .filter(|head| is_commit_id(head));
            Member { name, head }
        })
        .collect()
}

/// Whether `text` reads as a full or abbreviated commit id.
fn is_commit_id(text: &str) -> bool {
    text.len() >= 7 && text.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// The standard output of `git` run in `cwd`, or `None` when it fails or is missing.
fn git_bytes(cwd: &Path, args: &[&str]) -> Option<Vec<u8>> {
    let output = Command::new("git")
        .args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    output.status.success().then_some(output.stdout)
}
