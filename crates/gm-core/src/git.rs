//! `GitPort` over the `git` executable. Status uses porcelain v2 with `-z`:
//! stable, machine-readable, and it honors fsmonitor and the untracked cache.

use std::collections::BTreeSet;
use std::io::{BufReader, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Output, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use git2::{BranchType, ErrorCode, ObjectType, Oid, Repository};
use gm_schema::{
    BranchEntry, BranchInfo, Change, ChangeStats, CommitFile, ConflictFileRead, ConflictOperation,
    DiffSide, FileDiff, Hunk, HunkId, LineCounts, MergedBranch, PruneCandidate, RangeMode,
    RecentCommit, RecordedResolution, ReflogEntry, RepoStatus, RevisionRange, StageTarget,
    StashEntry, StatusEntry, SubmoduleDetail, WorktreeEntry, WorktreeMode,
};

use crate::blame;
use crate::branch;
use crate::combination::Member;
use crate::command_log::{CommandLog, CommandRecord, Source, bounded_text};
use crate::commit_detail;
use crate::commit_diff;
use crate::conflict;
use crate::conflict_sides::{self, SideCommit, SideFacts};
use crate::diff::{hunk_patch, parse_unified};
use crate::file_index::FileIndex;
use crate::grep::{self, Collector, Flow, GrepRequest};
use crate::history::{self as log_parse, Canceller, HistoryPage, HistoryStream};
use crate::port::{
    BlameRead, DetailRead, FileListRead, GrepRead, HistoryRevs, RangeRead, RemoteRun, StackRead,
    TagsRead,
};
use crate::port::{ConfigValue, DiscardOutcome, FileMerge, TreeMerge};
use crate::reflog;
use crate::remote;
use crate::revision_range;
use crate::stage_math;
use crate::stash;
use crate::worktree;
use crate::{GitError, GitPort};
use crate::{submodule, submodule_files};

/// `login_path` is the user's login-shell PATH, filled in once from a
/// background thread. Until it is set, git runs with the process's own PATH.
/// Passing it per command avoids writing the process environment while other
/// threads run.
#[derive(Clone, Default)]
pub struct SubprocessGit {
    pub login_path: Arc<OnceLock<String>>,
    /// Receives every command that changes the repository. Reads are not logged.
    pub log: Option<CommandLog>,
    /// Makes every command read this file instead of the real global config
    /// (`GIT_CONFIG_GLOBAL`, for the tests), so the user's own settings, such as
    /// `rerere.autoupdate`, cannot change what a test sees.
    pub global_config: Option<PathBuf>,
}

impl SubprocessGit {
    fn git(&self, dir: &Path) -> Command {
        let mut command = Command::new("git");
        if let Some(path) = self.login_path.get() {
            command.env("PATH", path);
        }
        if let Some(path) = &self.global_config {
            command.env("GIT_CONFIG_GLOBAL", path);
        }
        // --no-optional-locks: never take index.lock against an agent running git.
        command
            .arg("--no-optional-locks")
            .current_dir(dir)
            .env("LC_ALL", "C");
        command
    }

    /// Fills each entry's `head_time` with one `git show`, for the commits HEAD points at. All
    /// worktrees share the object store, so `root` can read every one. A commit Git cannot read
    /// leaves its entry's time unset; the list is still shown.
    fn read_head_times(&self, root: &Path, entries: &mut [WorktreeEntry]) {
        let heads: BTreeSet<&str> = entries
            .iter()
            .filter_map(|entry| entry.head.as_deref())
            .filter(|head| require_commit_id(head).is_ok())
            .collect();
        if heads.is_empty() {
            return;
        }
        let mut command = self.git(root);
        command.args(["show", "-s", "--no-walk", "--format=%H %ct %s"]);
        command.args(&heads);
        command.arg("--");
        let Ok(out) = Self::run(command) else {
            return;
        };
        let times = parse_commit_times(&out);
        let subjects = parse_commit_subjects(&out);
        for entry in entries {
            entry.head_time = entry
                .head
                .as_ref()
                .and_then(|head| times.get(head).copied());
            entry.head_subject = entry
                .head
                .as_ref()
                .and_then(|head| subjects.get(head).cloned());
        }
    }

    fn all_worktrees(&self, root: &Path) -> Result<Vec<WorktreeEntry>, GitError> {
        // `-z` needs git 2.36; older gits get the newline form, which cannot
        // tell a path with a newline from two lines.
        let mut command = self.git(root);
        command.args(["worktree", "list", "--porcelain", "-z"]);
        if let Ok(out) = Self::run(command) {
            return worktree::parse(&out, true);
        }
        let mut command = self.git(root);
        command.args(["worktree", "list", "--porcelain"]);
        let out = Self::run(command)?;
        worktree::parse(&out, false)
    }

    /// The paths that differ between `from` and `to`, or `None` when there are more than `limit`
    ///. The limit is a parameter so a test can lower it.
    fn changed_paths_within(
        &self,
        root: &Path,
        from: &str,
        to: &str,
        limit: usize,
    ) -> Result<Option<Vec<String>>, GitError> {
        require_commit_id(from)?;
        require_commit_id(to)?;
        let mut command = self.git(root);
        command.args(["diff", "--name-only", "-z", "--no-renames", from, to, "--"]);
        let out = Self::run(command)?;
        let paths: BTreeSet<String> = String::from_utf8_lossy(&out)
            .split('\0')
            .filter(|path| !path.is_empty())
            .map(str::to_owned)
            .collect();
        if paths.len() > limit {
            return Ok(None);
        }
        Ok(Some(paths.into_iter().collect()))
    }

    fn run(command: Command) -> Result<Vec<u8>, GitError> {
        Self::run_allowing(command, &[0])
    }

    /// Like `run`, but the exit codes in `ok_codes` count as success.
    fn run_allowing(mut command: Command, ok_codes: &[i32]) -> Result<Vec<u8>, GitError> {
        let output = command
            .output()
            .map_err(|e| GitError(format!("cannot run git: {e}")))?;
        Self::checked(output, ok_codes)
    }

    /// Runs `git` in `root` with `args` and returns its stdout. Once `stop` is
    /// set the child is killed and the run fails. Its output is read on threads,
    /// so a large answer cannot fill the pipe and stall git.
    fn run_stoppable(
        &self,
        root: &Path,
        args: &[&str],
        stop: &AtomicBool,
    ) -> Result<Vec<u8>, GitError> {
        self.run_stoppable_codes(root, args, stop, &[0])
    }

    /// `run_stoppable` for a command whose exit codes in `ok_codes` are all answers
    /// (`merge-base` exits 1 when there is no common ancestor).
    fn run_stoppable_codes(
        &self,
        root: &Path,
        args: &[&str],
        stop: &AtomicBool,
        ok_codes: &[i32],
    ) -> Result<Vec<u8>, GitError> {
        const POLL: Duration = Duration::from_millis(5);
        let superseded = || GitError("the commit read was superseded".into());
        if stop.load(Ordering::SeqCst) {
            return Err(superseded());
        }
        let mut command = self.git(root);
        command
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = command
            .spawn()
            .map_err(|e| GitError(format!("cannot run git: {e}")))?;
        let stdout = child.stdout.take().expect("stdout was piped");
        let stderr = child.stderr.take().expect("stderr was piped");
        let out = std::thread::spawn(move || read_all(stdout));
        let err = std::thread::spawn(move || read_all(stderr));
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) => {}
                Err(e) => return Err(GitError(format!("cannot wait for git: {e}"))),
            }
            if stop.load(Ordering::SeqCst) {
                let _ = child.kill();
                let _ = child.wait();
                return Err(superseded());
            }
            std::thread::sleep(POLL);
        };
        let output = Output {
            status,
            stdout: out.join().unwrap_or_default(),
            stderr: err.join().unwrap_or_default(),
        };
        Self::checked(output, ok_codes)
    }

    /// The full id of revision `rev`, as the commit it names. A revision git does not
    /// resolve is named as typed; a read that was superseded keeps its own error.
    fn resolve_revision(
        &self,
        root: &Path,
        rev: &str,
        stop: &AtomicBool,
    ) -> Result<String, GitError> {
        let spec = format!("{rev}^{{commit}}");
        let raw = self
            .run_stoppable(
                root,
                &["rev-parse", "--verify", "--end-of-options", &spec],
                stop,
            )
            .map_err(|error| {
                if stop.load(Ordering::SeqCst) {
                    error
                } else {
                    GitError(format!("unknown revision `{rev}`"))
                }
            })?;
        revision_range::one_id(&raw)
    }

    /// The abbreviated id Git prints for the full id `oid`.
    fn short_id(&self, root: &Path, oid: &str, stop: &AtomicBool) -> Result<String, GitError> {
        let raw = self.run_stoppable(root, &["rev-parse", "--short", oid], stop)?;
        revision_range::one_id(&raw)
    }

    /// The gitlinks of the index: the submodules of the repository. Read
    /// only when `.gitmodules` exists, so a repository without submodules costs no
    /// more than before.
    fn gitlinks(&self, root: &Path, stop: &AtomicBool) -> Result<Vec<String>, GitError> {
        if !root.join(".gitmodules").exists() {
            return Ok(Vec::new());
        }
        let stage = self.run_stoppable(root, &["ls-files", "-z", "--stage"], stop)?;
        Ok(submodule_files::gitlinks(&stage))
    }

    /// `run_grep` over the repository and, with submodules, over each
    /// checked-out submodule with the pathspecs routed to it. The parts are joined
    /// under the limits, so the answer is the same whatever the arrival order.
    fn run_grep_with_submodules(
        &self,
        root: &Path,
        request: &GrepRequest,
        stop: &AtomicBool,
    ) -> Result<gm_schema::GrepResult, GitError> {
        let gitlinks = self.gitlinks(root, stop)?;
        let submodules = checked_out(root, &gitlinks);
        if submodules.is_empty() {
            return self.run_grep(root, request, stop);
        }
        let split = request.split(&submodules);
        let mut parts = Vec::new();
        if let Some(repo) = &split.repo {
            parts.push(self.run_grep(root, repo, stop)?);
        }
        for (folder, search) in &split.submodules {
            let result = self.run_grep(&root.join(folder), search, stop)?;
            parts.push(grep::under_folder(result, folder));
        }
        Ok(grep::merge(&request.query, parts))
    }

    /// Runs `git grep` for `request` and collects its records under the limits.
    /// The output is read on a thread of its own and handed over a bounded
    /// channel, so this thread can notice `stop` and a full result while Git is
    /// still working, and kill it.
    fn run_grep(
        &self,
        root: &Path,
        request: &GrepRequest,
        stop: &AtomicBool,
    ) -> Result<gm_schema::GrepResult, GitError> {
        use std::io::BufRead;
        use std::sync::mpsc::{RecvTimeoutError, sync_channel};
        const POLL: Duration = Duration::from_millis(5);
        let superseded = || GitError("the text search was superseded".into());
        if stop.load(Ordering::SeqCst) {
            return Err(superseded());
        }
        let mut command = self.git(root);
        command
            .args(request.args())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = command
            .spawn()
            .map_err(|e| GitError(format!("cannot run git: {e}")))?;
        let stdout = child.stdout.take().expect("stdout was piped");
        let stderr = child.stderr.take().expect("stderr was piped");
        let (records, arrivals) = sync_channel::<Vec<u8>>(1024);
        let reader = std::thread::spawn(move || {
            let mut input = std::io::BufReader::new(stdout);
            loop {
                let mut record = Vec::new();
                match input.read_until(b'\n', &mut record) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {
                        if record.last() == Some(&b'\n') {
                            record.pop();
                        }
                        if records.send(record).is_err() {
                            break;
                        }
                    }
                }
            }
        });
        let errors = std::thread::spawn(move || read_all(stderr));
        let mut collector = Collector::new(request);
        let mut full = false;
        loop {
            match arrivals.recv_timeout(POLL) {
                Ok(record) => {
                    if collector.push(&record) == Flow::Full {
                        full = true;
                        break;
                    }
                }
                Err(RecvTimeoutError::Timeout) => {
                    if stop.load(Ordering::SeqCst) {
                        let _ = child.kill();
                        let _ = child.wait();
                        return Err(superseded());
                    }
                }
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
        if full {
            let _ = child.kill();
        }
        let status = child
            .wait()
            .map_err(|e| GitError(format!("cannot wait for git: {e}")))?;
        drop(arrivals);
        let _ = reader.join();
        let message = errors.join().unwrap_or_default();
        if !full && !matches!(status.code(), Some(0 | 1)) {
            let text = String::from_utf8_lossy(&message);
            let first = text.lines().map(str::trim).find(|line| !line.is_empty());
            return Err(GitError(first.unwrap_or("git grep failed").to_owned()));
        }
        Ok(collector.finish())
    }

    /// Runs `command`, with `input` on its stdin when given.
    fn execute(command: &mut Command, input: Option<&[u8]>) -> std::io::Result<Output> {
        let Some(input) = input else {
            return command.output();
        };
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = command.spawn()?;
        let mut stdin = child.stdin.take().expect("stdin was piped");
        std::thread::scope(|scope| {
            // A write error means git exited early; its stderr says why.
            scope.spawn(move || {
                let _ = stdin.write_all(input);
            });
            child.wait_with_output()
        })
    }

    /// Runs a command that changes the repository and records it in the log,
    /// whatever its exit code. The caller decides what a failure means.
    fn logged_output(
        &self,
        mut command: Command,
        input: Option<&[u8]>,
    ) -> Result<Output, GitError> {
        let started = Instant::now();
        let output = Self::execute(&mut command, input)
            .map_err(|e| GitError(format!("cannot run git: {e}")))?;
        if let Some(log) = &self.log {
            log.record(CommandRecord {
                source: Source::Git,
                program: "git".to_owned(),
                dir: command.get_current_dir().map_or_default(Path::to_path_buf),
                args: command
                    .get_args()
                    .map(|arg| arg.to_string_lossy().into_owned())
                    .filter(|arg| arg != "--no-optional-locks")
                    .collect(),
                code: output.status.code(),
                stdout_bytes: output.stdout.len(),
                stdout: bounded_text(&output.stdout),
                stderr: bounded_text(&output.stderr),
                took: started.elapsed(),
            });
        }
        Ok(output)
    }

    /// Runs a command that changes the repository and records it in the log.
    fn logged(&self, command: Command, input: Option<&[u8]>) -> Result<Vec<u8>, GitError> {
        let output = self.logged_output(command, input)?;
        Self::checked(output, &[0])
    }

    fn checked(output: Output, ok_codes: &[i32]) -> Result<Vec<u8>, GitError> {
        if output.status.code().is_some_and(|c| ok_codes.contains(&c)) {
            Ok(output.stdout)
        } else {
            Err(GitError(
                String::from_utf8_lossy(&output.stderr).trim().to_owned(),
            ))
        }
    }

    /// The run of one remote command. It is built here and started on its own
    /// thread. Git never prompts: a credential or host question fails the run
    /// with Git's text instead of waiting for an answer nobody can give.
    fn remote_run(&self, root: &Path, args: Vec<String>) -> RemoteRun {
        let git = self.clone();
        let root = root.to_path_buf();
        Box::new(move || {
            let mut command = git.git(&root);
            command
                .args(&args)
                .env("GIT_TERMINAL_PROMPT", "0")
                .stdin(Stdio::null());
            git.logged(command, None).map(drop)
        })
    }

    /// One logged `git` write of `path` for `discard_file`. The path comes after
    /// `--` and the run is `--literal-pathspecs`, so a name such as `:(glob)*`
    /// is never read as a pattern.
    fn discard_run(&self, root: &Path, args: &[&str], path: &str) -> Result<(), GitError> {
        let mut command = self.git(root);
        command
            .arg("--literal-pathspecs")
            .args(args)
            .arg("--")
            .arg(path);
        self.logged(command, None).map(drop)
    }

    /// Deletes the untracked `path`. A folder needs `-d`; a symbolic link is
    /// removed as a link, never followed.
    fn discard_untracked(&self, root: &Path, path: &str) -> Result<(), GitError> {
        let is_dir = std::fs::symlink_metadata(root.join(path.trim_end_matches('/')))
            .is_ok_and(|meta| meta.is_dir());
        let args: &[&str] = if is_dir {
            &["clean", "-fd"]
        } else {
            &["clean", "-f"]
        };
        self.discard_run(root, args, path)
    }

    /// One logged `git stash` write of `stash@{index}`: `apply`, `pop` or `drop`.
    fn stash_command(&self, root: &Path, verb: &str, index: u32) -> Result<(), GitError> {
        let mut command = self.git(root);
        command.args(["stash", verb, &stash_ref(index)]);
        let output = self.logged_output(command, None)?;
        if output.status.success() {
            Ok(())
        } else {
            Err(stash_failure(&output))
        }
    }

    /// The commit HEAD names, `None` on an unborn branch. Never records anything.
    fn head_commit(&self, root: &Path) -> Result<Option<String>, GitError> {
        self.verify_rev(root, "HEAD")
    }

    /// Fills the snapshot index `index` with the tree `tree` (`read-tree`).
    fn read_tree(&self, root: &Path, index: &Path, tree: &str) -> Result<(), GitError> {
        let mut command = self.git(root);
        command
            .env("GIT_INDEX_FILE", index)
            .args(["read-tree", tree]);
        Self::snapshot_step(command).map(drop)
    }

    /// Runs one plumbing step of a snapshot. It only writes objects, so it is not
    /// recorded in the command log.
    fn snapshot_step(command: Command) -> Result<Vec<u8>, GitError> {
        Self::run(command)
    }

    /// A folder under `<common_dir>/gitmaster/tmp` for scratch files. It and its
    /// contents go when the returned value drops, on every way out.
    fn scratch_dir(&self, root: &Path) -> Result<tempfile::TempDir, GitError> {
        let common = self.common_dir(root)?;
        let tmp = common.join("gitmaster").join("tmp");
        std::fs::create_dir_all(&tmp)
            .map_err(|e| GitError(format!("cannot create {}: {e}", tmp.display())))?;
        tempfile::TempDir::new_in(&tmp)
            .map_err(|e| GitError(format!("cannot create a scratch folder: {e}")))
    }

    /// The id `rev` names, `None` when it names nothing. Never records anything.
    fn verify_rev(&self, root: &Path, rev: &str) -> Result<Option<String>, GitError> {
        let mut command = self.git(root);
        command.args(["rev-parse", "--verify", "-q", rev]);
        // Exit 1 is git's answer for a revision that is not there.
        let out = Self::run_allowing(command, &[0, 1])?;
        let text = String::from_utf8_lossy(&out).trim().to_owned();
        Ok((!text.is_empty()).then_some(text))
    }

    /// The commit id that `rev` names, such as `HEAD` or `refs/heads/main`, so
    /// that only object ids reach a command that takes them as arguments. A
    /// name that starts with `-` is refused as an option. Never records anything.
    fn commit_of(&self, root: &Path, rev: &str) -> Result<String, GitError> {
        if rev.starts_with('-') {
            return Err(GitError(format!("not a revision: {rev:?}")));
        }
        self.verify_rev(root, &format!("{rev}^{{commit}}"))?
            .ok_or_else(|| GitError(format!("not a commit: {rev}")))
    }

    /// Whether the index differs from HEAD (from the empty tree on an unborn branch).
    fn has_staged(&self, root: &Path) -> Result<bool, GitError> {
        let mut command = self.git(root);
        command.args(["diff", "--cached", "--quiet"]);
        // `--quiet` exits with 1 when there is a difference.
        let output = command
            .output()
            .map_err(|e| GitError(format!("cannot run git: {e}")))?;
        match output.status.code() {
            Some(0) => Ok(false),
            Some(1) => Ok(true),
            _ => Err(GitError(
                String::from_utf8_lossy(&output.stderr).trim().to_owned(),
            )),
        }
    }

    /// Writes `content` as a blob and returns its id.
    fn write_blob(&self, root: &Path, content: &[u8]) -> Result<String, GitError> {
        let mut command = self.git(root);
        command.args(["hash-object", "-w", "--stdin"]);
        let out = self.logged(command, Some(content))?;
        Ok(String::from_utf8_lossy(&out).trim().to_owned())
    }

    /// Points the index entry of `path` at blob `id`. The entry carries no stat
    /// data, so git re-reads the working tree file to decide whether it is
    /// modified and a partial stage never looks clean.
    fn put_entry(&self, root: &Path, mode: u32, id: &str, path: &str) -> Result<(), GitError> {
        let mut command = self.git(root);
        command
            .args(["update-index", "--add", "--cacheinfo"])
            .arg(format!("{mode:o}"))
            .args([id, path]);
        self.logged(command, None).map(drop)
    }

    fn remove_entry(&self, root: &Path, path: &str) -> Result<(), GitError> {
        let mut command = self.git(root);
        command.args(["update-index", "--force-remove", "--", path]);
        self.logged(command, None).map(drop)
    }

    fn put_content(
        &self,
        root: &Path,
        mode: u32,
        path: &str,
        content: &[u8],
    ) -> Result<(), GitError> {
        let id = self.write_blob(root, content)?;
        self.put_entry(root, mode, &id, path)
    }

    /// Stores the staged content of a file. Empty content of a file that is gone
    /// from the working tree means the deletion is staged, so the entry goes.
    fn store_staged(
        &self,
        root: &Path,
        index: &git2::Index,
        path: &str,
        mode: u32,
        content: &[u8],
    ) -> Result<(), GitError> {
        if content.is_empty() && root.join(path).symlink_metadata().is_err() {
            if index.get_path(Path::new(path), 0).is_some() {
                self.remove_entry(root, path)?;
            }
            return Ok(());
        }
        self.put_content(root, mode, path, content)
    }

    /// Stages the whole working tree state of `path`, or its deletion.
    fn stage_file(&self, root: &Path, index: &git2::Index, path: &str) -> Result<(), GitError> {
        let p = Path::new(path);
        if root.join(p).symlink_metadata().is_err() && index.get_path(p, 0).is_none() {
            return Err(GitError(format!("pathspec did not match any file: {path}")));
        }
        let mut command = self.git(root);
        command.args(["--literal-pathspecs", "add", "--", path]);
        self.logged(command, None).map(drop)
    }

    /// Removes the `selected` changes of a staged `hunk` from the index entry.
    /// A path that is not in HEAD and ends up empty leaves the index entirely.
    fn unstage_hunk(
        &self,
        root: &Path,
        repo: &Repository,
        index: &git2::Index,
        path: &str,
        hunk: &Hunk,
        selected: &[u32],
    ) -> Result<(), GitError> {
        let (mode, current) = index_content(repo, index, path)?
            .ok_or_else(|| GitError(format!("{path} is not in the index")))?;
        let next = stage_math::unstage_selection(&current, hunk, selected).map_err(GitError)?;
        if next.is_empty() && head_entry(repo, path)?.is_none() {
            self.remove_entry(root, path)
        } else {
            self.put_content(root, mode, path, &next)
        }
    }
    /// Builds a commit of HEAD with only `paths` taken from the working tree, for
    /// `message`. The work is done in a copy of the index, which is removed afterwards.
    /// It writes unreferenced objects only, so it is not recorded; the ref that later
    /// points at it is.
    fn snapshot(&self, root: &Path, paths: &[String], message: &str) -> Result<String, GitError> {
        // The folder and the copy of the index in it go when `scratch` drops, on
        // every way out of this function.
        let scratch = self.scratch_dir(root)?;
        let index = scratch.path().join("index");
        let head = self.head_commit(root)?;
        // The snapshot holds HEAD everywhere except the chosen paths, so it starts from
        // HEAD rather than from the real index.
        if let Some(head) = head.as_deref() {
            self.read_tree(root, &index, head)?;
        }
        let mut add = self.git(root);
        add.env("GIT_INDEX_FILE", &index)
            .args(["--literal-pathspecs", "add", "-A", "--"])
            .args(paths);
        Self::snapshot_step(add)?;
        let mut write = self.git(root);
        write.env("GIT_INDEX_FILE", &index).arg("write-tree");
        let tree = String::from_utf8_lossy(&Self::snapshot_step(write)?)
            .trim()
            .to_owned();
        let mut commit = self.git(root);
        commit.args(["-c", "commit.gpgsign=false", "commit-tree", &tree]);
        if let Some(head) = &head {
            commit.args(["-p", head]);
        }
        commit
            .args(["-m", message])
            .env("GIT_AUTHOR_NAME", SNAPSHOT_NAME)
            .env("GIT_AUTHOR_EMAIL", SNAPSHOT_EMAIL)
            .env("GIT_COMMITTER_NAME", SNAPSHOT_NAME)
            .env("GIT_COMMITTER_EMAIL", SNAPSHOT_EMAIL);
        let out = Self::snapshot_step(commit)?;
        Ok(String::from_utf8_lossy(&out).trim().to_owned())
    }
}

impl GitPort for SubprocessGit {
    fn login_path(&self) -> Arc<OnceLock<String>> {
        Arc::clone(&self.login_path)
    }

    fn command_log(&self) -> Option<CommandLog> {
        self.log.clone()
    }

    fn resolve_root(&self, path: &Path) -> Result<PathBuf, GitError> {
        let mut command = self.git(path);
        command.args(["rev-parse", "--show-toplevel"]);
        let out = Self::run(command)?;
        Ok(PathBuf::from(
            String::from_utf8_lossy(&out).trim_end_matches('\n'),
        ))
    }

    fn status(&self, root: &Path) -> Result<RepoStatus, GitError> {
        let mut command = self.git(root);
        command.args([
            "status",
            "--porcelain=v2",
            "-z",
            "--branch",
            "--untracked-files=normal",
        ]);
        let out = Self::run(command)?;
        let mut status = parse_status(&out)?;
        status.root = root.to_string_lossy().into_owned();
        Ok(status)
    }

    fn diff(&self, root: &Path, path: &str, side: DiffSide) -> Result<FileDiff, GitError> {
        let untracked = side == DiffSide::Unstaged && !is_tracked(&open(root)?, path)?;
        let mut command = self.git(root);
        command.args([
            "-c",
            "core.quotepath=off",
            "diff",
            "--no-color",
            "--no-ext-diff",
            "--histogram",
            "-U3",
        ]);
        let raw = if untracked {
            // `--no-index` exits with 1 when the files differ, which is the normal case here.
            command.args(["--no-index", "--", "/dev/null", path]);
            Self::run_allowing(command, &[0, 1])?
        } else {
            match side {
                DiffSide::Staged => command.args(["--cached", "-M", "--", path]),
                DiffSide::Unstaged => command.args(["--", path]),
            };
            Self::run(command)?
        };
        let mut diff = parse_unified(path, &raw)?;
        diff.old_path = None;
        Ok(diff)
    }

    fn change_stats(&self, root: &Path) -> Result<ChangeStats, GitError> {
        let numstat = |cached: bool| -> Result<Vec<LineCounts>, GitError> {
            let mut command = self.git(root);
            command.args(["diff", "--numstat", "-z", "--no-ext-diff", "--no-color"]);
            if cached {
                command.args(["--cached", "-M"]);
            }
            Ok(parse_numstat(&Self::run(command)?))
        };
        Ok(ChangeStats {
            unstaged: numstat(false)?,
            staged: numstat(true)?,
        })
    }

    fn stage(&self, root: &Path, target: &StageTarget) -> Result<(), GitError> {
        let repo = open(root)?;
        check_index_lock(&repo)?;
        let index = repo.index().map_err(|e| git_err(&e))?;
        match target {
            StageTarget::File { path } => self.stage_file(root, &index, path),
            StageTarget::Hunk { path, hunk } => {
                let diff = self.diff(root, path, DiffSide::Unstaged)?;
                let hunk = find_hunk(&diff, hunk)?;
                let (mode, base) = index_base(&repo, &index, root, path)?;
                let next = stage_math::stage_whole_hunk(&base, hunk).map_err(GitError)?;
                self.store_staged(root, &index, path, mode, &next)
            }
            StageTarget::Lines { path, hunk, lines } => {
                let diff = self.diff(root, path, DiffSide::Unstaged)?;
                let hunk = find_hunk(&diff, hunk)?;
                let (mode, base) = index_base(&repo, &index, root, path)?;
                let next = stage_math::stage_selection(&base, hunk, lines).map_err(GitError)?;
                self.store_staged(root, &index, path, mode, &next)
            }
        }
    }

    fn unstage(&self, root: &Path, target: &StageTarget) -> Result<(), GitError> {
        let repo = open(root)?;
        check_index_lock(&repo)?;
        let index = repo.index().map_err(|e| git_err(&e))?;
        match target {
            StageTarget::File { path } => match head_entry(&repo, path)? {
                Some((mode, id)) => self.put_entry(root, mode, &id.to_string(), path),
                None if index.get_path(Path::new(path), 0).is_some() => {
                    self.remove_entry(root, path)
                }
                None => Ok(()),
            },
            StageTarget::Hunk { path, hunk } => {
                let diff = self.diff(root, path, DiffSide::Staged)?;
                let hunk = find_hunk(&diff, hunk)?;
                let selected = change_indices(hunk);
                self.unstage_hunk(root, &repo, &index, path, hunk, &selected)
            }
            StageTarget::Lines { path, hunk, lines } => {
                let diff = self.diff(root, path, DiffSide::Staged)?;
                let hunk = find_hunk(&diff, hunk)?;
                self.unstage_hunk(root, &repo, &index, path, hunk, lines)
            }
        }
    }

    fn discard_hunk(&self, root: &Path, path: &str, hunk: &HunkId) -> Result<(), GitError> {
        let repo = open(root)?;
        if !is_tracked(&repo, path)? {
            return Err(GitError(format!(
                "{path} is untracked: its chunks cannot be discarded"
            )));
        }
        let diff = self.diff(root, path, DiffSide::Unstaged)?;
        let hunk = find_hunk(&diff, hunk)?;
        // Reversed against the working tree only: the index keeps what it has.
        let mut command = self.git(root);
        command.args(["apply", "--reverse"]);
        self.logged(command, Some(hunk_patch(path, hunk).as_bytes()))
            .map(drop)
    }

    fn discard_file(&self, root: &Path, path: &str, include_staged: bool) -> Result<(), GitError> {
        check_index_lock(&open(root)?)?;
        let status = self.status(root)?;
        let entry = status
            .entries
            .iter()
            .find(|entry| entry.path == path)
            .ok_or_else(|| GitError(format!("{path} has no changes to discard")))?;
        if entry.conflicted {
            return Err(GitError(format!(
                "{path} is conflicted: resolve the conflict first"
            )));
        }
        if entry.untracked {
            return self.discard_untracked(root, path);
        }
        if !include_staged {
            return match entry.unstaged {
                None => Err(GitError(format!("{path} has nothing unstaged to discard"))),
                // An intent-to-add file (`git add -N`) has no content in the index to
                // return to, so its whole content is the change: remove it.
                Some(Change::Added) => self.discard_run(root, &["rm", "-f"], path),
                Some(_) => self.discard_run(root, &["restore", "--worktree"], path),
            };
        }
        match entry.staged {
            Some(Change::Added | Change::Copied) => self.discard_run(root, &["rm", "-f"], path),
            Some(Change::Renamed) => {
                // The new path is an addition; the old one is still in HEAD.
                self.discard_run(root, &["rm", "-f"], path)?;
                match &entry.orig_path {
                    Some(orig) => self.discard_run(
                        root,
                        &["restore", "--source=HEAD", "--staged", "--worktree"],
                        orig,
                    ),
                    None => Ok(()),
                }
            }
            _ => self.discard_run(
                root,
                &["restore", "--source=HEAD", "--staged", "--worktree"],
                path,
            ),
        }
    }

    fn commit(&self, root: &Path, message: &str) -> Result<String, GitError> {
        let repo = open(root)?;
        check_index_lock(&repo)?;
        if message.trim().is_empty() {
            return Err(GitError("commit message is empty".into()));
        }
        if !self.has_staged(root)? {
            return Err(GitError("nothing staged to commit".into()));
        }
        // Native hooks run here: the message goes in on stdin, so nothing
        // is written to the working tree, and a failing hook's report is the error.
        let mut command = self.git(root);
        command.args(["commit", "-F", "-"]);
        self.logged(command, Some(message.as_bytes()))?;
        let mut command = self.git(root);
        command.args(["rev-parse", "HEAD"]);
        let out = Self::run(command)?;
        Ok(String::from_utf8_lossy(&out).trim().to_owned())
    }

    /// Record Combination: the gitlinks `paths` are staged, then committed
    /// with `--only` semantics (`git commit -- <paths>`), so what else is staged stays
    /// staged. The hooks and the identity are those of `commit`.
    fn commit_paths(
        &self,
        root: &Path,
        paths: &[String],
        message: &str,
    ) -> Result<String, GitError> {
        check_index_lock(&open(root)?)?;
        if message.trim().is_empty() {
            return Err(GitError("commit message is empty".into()));
        }
        let mut add = self.git(root);
        add.args(["add", "--"]).args(paths);
        self.logged(add, None)?;
        let mut command = self.git(root);
        command.args(["commit", "-F", "-", "--"]).args(paths);
        self.logged(command, Some(message.as_bytes()))?;
        let mut command = self.git(root);
        command.args(["rev-parse", "HEAD"]);
        let out = Self::run(command)?;
        Ok(String::from_utf8_lossy(&out).trim().to_owned())
    }

    fn stage_all(&self, root: &Path) -> Result<(), GitError> {
        check_index_lock(&open(root)?)?;
        let mut command = self.git(root);
        command.args(["add", "-A"]);
        self.logged(command, None).map(drop)
    }

    fn stashes(&self, root: &Path) -> Result<Vec<StashEntry>, GitError> {
        let mut command = self.git(root);
        command.args(["stash", "list", stash::LIST_FORMAT]);
        stash::parse_list(&Self::run(command)?)
    }

    fn resolve_stash(&self, root: &Path, index: u32) -> Result<Option<String>, GitError> {
        let mut command = self.git(root);
        command.args(["rev-parse", "--verify", "-q", &stash_ref(index)]);
        // Exit 1 is git's answer for a stash that is not there.
        let out = Self::run_allowing(command, &[0, 1])?;
        let text = String::from_utf8_lossy(&out).trim().to_owned();
        Ok((!text.is_empty()).then_some(text))
    }

    fn create_stash(
        &self,
        root: &Path,
        message: Option<&str>,
        include_untracked: bool,
    ) -> Result<(), GitError> {
        check_index_lock(&open(root)?)?;
        // Git exits 0 and says so on stdout when nothing is stashed. That is
        // checked here first, so a refusal is not recorded as a write.
        let changed = self.status(root)?.entries.iter().any(|entry| {
            entry.staged.is_some()
                || entry.unstaged.is_some()
                || (include_untracked && entry.untracked)
        });
        if !changed {
            return Err(GitError(NOTHING_TO_STASH.into()));
        }
        let mut command = self.git(root);
        command.args(["stash", "push"]);
        if include_untracked {
            command.arg("--include-untracked");
        }
        if let Some(message) = message {
            command.args(["-m", message]);
        }
        let out = self.logged(command, None)?;
        // A change the status did not show (a file that only looked modified) is
        // still nothing to stash.
        if String::from_utf8_lossy(&out).trim() == NOTHING_TO_STASH {
            return Err(GitError(NOTHING_TO_STASH.into()));
        }
        Ok(())
    }

    fn apply_stash(&self, root: &Path, index: u32) -> Result<(), GitError> {
        check_index_lock(&open(root)?)?;
        self.stash_command(root, "apply", index)
    }

    fn pop_stash(&self, root: &Path, index: u32) -> Result<(), GitError> {
        check_index_lock(&open(root)?)?;
        self.stash_command(root, "pop", index)
    }

    fn drop_stash(&self, root: &Path, index: u32) -> Result<(), GitError> {
        self.stash_command(root, "drop", index)
    }

    fn submodule(
        &self,
        root: &Path,
        path: &str,
        limit: usize,
    ) -> Result<SubmoduleDetail, GitError> {
        let mut index = self.git(root);
        index.args(["ls-files", "-s", "-z", "--", path]);
        let recorded = submodule::recorded_commit(&Self::run(index)?, path)
            .ok_or_else(|| GitError(format!("{path} is not a submodule")))?;
        let folder = root.join(path);
        // An empty folder is not a checkout. Git run inside it would find the
        // superproject instead, so it is not asked.
        if !folder.join(".git").exists() {
            return Ok(SubmoduleDetail {
                path: path.to_owned(),
                branch: None,
                detached: false,
                head: None,
                recorded: Some(recorded),
                checked_out: false,
                commits: Vec::new(),
                more: false,
                missing_commits: 0,
                repo: None,
            });
        }
        // `symbolic-ref` exits 1 when HEAD is detached; the name is then empty.
        let mut symbolic = self.git(&folder);
        symbolic.args(["symbolic-ref", "-q", "--short", "HEAD"]);
        let name = String::from_utf8_lossy(&Self::run_allowing(symbolic, &[0, 1])?)
            .trim()
            .to_owned();
        let branch = (!name.is_empty()).then_some(name);
        // An unborn HEAD has no commit; `rev-parse` exits 1 then.
        let mut rev = self.git(&folder);
        rev.args(["rev-parse", "--verify", "-q", "HEAD"]);
        let head = String::from_utf8_lossy(&Self::run_allowing(rev, &[0, 1])?)
            .trim()
            .to_owned();
        let head = (!head.is_empty()).then_some(head);
        // The common Git directory names the repository the member was made from.
        let mut common = self.git(&folder);
        common.args(["rev-parse", "--path-format=absolute", "--git-common-dir"]);
        let common = String::from_utf8_lossy(&Self::run(common)?)
            .trim()
            .to_owned();
        let repo = submodule_files::main_checkout(&folder.to_string_lossy(), &common);
        let (commits, more, missing_commits) = match &head {
            None => (Vec::new(), false, 0),
            Some(head) => {
                let mut log = self.git(&folder);
                log.args(["log", "-z", submodule::LOG_FORMAT])
                    .arg(format!("-n{}", limit + 1))
                    .arg(format!("{recorded}..{head}"));
                let (commits, more) = submodule::parse_log(&Self::run(log)?, limit)?;
                let mut count = self.git(&folder);
                count
                    .args(["rev-list", "--count"])
                    .arg(format!("{head}..{recorded}"));
                let missing = String::from_utf8_lossy(&Self::run(count)?)
                    .trim()
                    .parse()
                    .map_err(|_| GitError("unexpected count of missing commits".into()))?;
                (commits, more, missing)
            }
        };
        Ok(SubmoduleDetail {
            path: path.to_owned(),
            detached: branch.is_none(),
            branch,
            head,
            recorded: Some(recorded),
            checked_out: true,
            commits,
            more,
            missing_commits,
            repo: Some(repo),
        })
    }

    fn combination_members(&self, root: &Path) -> Result<Vec<Member>, GitError> {
        let mut index = self.git(root);
        index.args(["ls-files", "-z", "--stage"]);
        let gitlinks = submodule_files::gitlinks(&Self::run(index)?);
        let mut members = Vec::new();
        for path in checked_out(root, &gitlinks) {
            let folder = root.join(&path);
            // `symbolic-ref` exits 1 when HEAD is detached, `rev-parse` when there is no commit.
            let mut symbolic = self.git(&folder);
            symbolic.args(["symbolic-ref", "-q", "--short", "HEAD"]);
            let name = String::from_utf8_lossy(&Self::run_allowing(symbolic, &[0, 1])?)
                .trim()
                .to_owned();
            let mut rev = self.git(&folder);
            rev.args(["rev-parse", "--verify", "-q", "HEAD"]);
            let head = String::from_utf8_lossy(&Self::run_allowing(rev, &[0, 1])?)
                .trim()
                .to_owned();
            let mut recorded = self.git(root);
            recorded
                .args(["rev-parse", "--verify", "-q"])
                .arg(format!("HEAD:{path}"));
            let recorded = String::from_utf8_lossy(&Self::run_allowing(recorded, &[0, 1])?)
                .trim()
                .to_owned();
            // What a mirror member mirrors, from the workspace's `.gitmodules`: `mirror`, or
            // `follow`, the name the key had before.
            let mut mirror = String::new();
            for var in ["mirror", "follow"] {
                let mut read = self.git(root);
                read.args(["config", "--file", ".gitmodules", "--get"])
                    .arg(format!("submodule.{path}.{var}"));
                String::from_utf8_lossy(&Self::run_allowing(read, &[0, 1])?)
                    .trim()
                    .clone_into(&mut mirror);
                if !mirror.is_empty() {
                    break;
                }
            }
            members.push(Member {
                path,
                branch: (!name.is_empty()).then_some(name),
                mirror: (!mirror.is_empty()).then_some(mirror),
                head: (!head.is_empty()).then_some(head),
                recorded: (!recorded.is_empty()).then_some(recorded),
            });
        }
        Ok(members)
    }

    fn reflog(&self, root: &Path, skip: u32, limit: usize) -> Result<Vec<ReflogEntry>, GitError> {
        // An unborn HEAD makes `git reflog` fail; asking first keeps Git's wording out.
        let mut head = self.git(root);
        head.args(["rev-parse", "--verify", "-q", "HEAD"]);
        if Self::run_allowing(head, &[0, 1])?.is_empty() {
            return Ok(Vec::new());
        }
        let mut command = self.git(root);
        command
            .args(["reflog", "show", "-z", "--date=unix", reflog::LIST_FORMAT])
            .arg(format!("-n{limit}"))
            .arg(format!("--skip={skip}"))
            .arg("HEAD");
        reflog::parse_list(&Self::run(command)?, skip)
    }

    fn snapshot_paths(&self, root: &Path, paths: &[String]) -> Result<String, GitError> {
        self.snapshot(root, paths, "gitmaster move snapshot")
    }

    fn git_version(&self) -> Result<String, GitError> {
        // Not in a repository: the process's own folder is as good as any.
        let mut command = self.git(Path::new("."));
        command.arg("--version");
        Ok(String::from_utf8_lossy(&Self::run(command)?)
            .trim()
            .to_owned())
    }

    fn merge_trees(
        &self,
        root: &Path,
        base: &str,
        ours: &str,
        theirs: &str,
    ) -> Result<TreeMerge, GitError> {
        let (base, ours, theirs) = (
            self.commit_of(root, base)?,
            self.commit_of(root, ours)?,
            self.commit_of(root, theirs)?,
        );
        let mut command = self.git(root);
        command
            .args(["merge-tree", "--write-tree", "--name-only", "-z"])
            .arg(format!("--merge-base={base}"))
            .args([ours, theirs]);
        // Not logged: it writes objects only, no ref and no index.
        let output = command
            .output()
            .map_err(|e| GitError(format!("cannot run git: {e}")))?;
        match output.status.code() {
            Some(0) => parse_merge_tree(&output.stdout, false),
            Some(1) => parse_merge_tree(&output.stdout, true),
            _ => Err(GitError(
                String::from_utf8_lossy(&output.stderr).trim().to_owned(),
            )),
        }
    }

    fn commit_tree(
        &self,
        root: &Path,
        tree: &str,
        parent: Option<&str>,
        message: &str,
    ) -> Result<String, GitError> {
        require_commit_id(tree)?;
        if let Some(parent) = parent {
            require_commit_id(parent)?;
        }
        // The user's own identity: no snapshot identity is set here.
        let mut command = self.git(root);
        command.args(["commit-tree", tree]);
        if let Some(parent) = parent {
            command.args(["-p", parent]);
        }
        command.args(["-m", message]);
        let out = self.logged(command, None)?;
        Ok(String::from_utf8_lossy(&out).trim().to_owned())
    }

    fn update_ref(
        &self,
        root: &Path,
        name: &str,
        new: &str,
        old: Option<&str>,
    ) -> Result<(), GitError> {
        if !name.starts_with("refs/") {
            return Err(GitError(format!("{name} is not a ref under refs/")));
        }
        require_commit_id(new)?;
        if let Some(old) = old {
            require_commit_id(old)?;
        }
        // An empty old value makes Git require that the ref does not exist.
        let mut command = self.git(root);
        command.args(["update-ref", name, new, old.unwrap_or("")]);
        self.logged(command, None).map(drop)
    }

    fn merge_file(
        &self,
        root: &Path,
        base: &[u8],
        ours: &[u8],
        theirs: &[u8],
    ) -> Result<FileMerge, GitError> {
        if [base, ours, theirs]
            .iter()
            .any(|content| looks_binary(content))
        {
            return Ok(FileMerge::Binary);
        }
        let scratch = self.scratch_dir(root)?;
        let write = |name: &str, content: &[u8]| -> Result<PathBuf, GitError> {
            let path = scratch.path().join(name);
            std::fs::write(&path, content)
                .map_err(|e| GitError(format!("cannot write {}: {e}", path.display())))?;
            Ok(path)
        };
        let base_path = write("base", base)?;
        let ours_path = write("ours", ours)?;
        let theirs_path = write("theirs", theirs)?;
        // Not logged: a computation that changes nothing in the repository.
        let mut command = self.git(root);
        command
            .args(["merge-file", "-p"])
            .arg(&ours_path)
            .arg(&base_path)
            .arg(&theirs_path);
        let output = command
            .output()
            .map_err(|e| GitError(format!("cannot run git: {e}")))?;
        match output.status.code() {
            Some(0) => Ok(FileMerge::Clean(output.stdout)),
            // merge-file exits with the number of conflicts, at most 127.
            Some(1..=127) => Ok(FileMerge::Conflict),
            _ => Err(GitError(
                String::from_utf8_lossy(&output.stderr).trim().to_owned(),
            )),
        }
    }

    fn discard_moved(
        &self,
        root: &Path,
        path: &str,
        snapshot: &str,
    ) -> Result<DiscardOutcome, GitError> {
        require_commit_id(snapshot)?;
        check_worktree_path(root, path)?;
        let in_snapshot = self.verify_rev(root, &format!("{snapshot}:{path}"))?;
        let file = root.join(path);
        let on_disk = match file.symlink_metadata() {
            Ok(meta) if meta.is_file() => {
                let mut command = self.git(root);
                command.args(["hash-object", "--", path]);
                Some(
                    String::from_utf8_lossy(&Self::run(command)?)
                        .trim()
                        .to_owned(),
                )
            }
            // A folder or another non-file now sits at `path`: it is not the file
            // the snapshot holds, so nothing is discarded.
            Ok(_) => {
                return Ok(DiscardOutcome::Kept {
                    reason: MOVED_CHANGED.into(),
                });
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(GitError(format!("cannot read {path}: {e}"))),
        };
        if in_snapshot != on_disk {
            return Ok(DiscardOutcome::Kept {
                reason: MOVED_CHANGED.into(),
            });
        }
        self.discard_file(root, path, true)?;
        Ok(DiscardOutcome::Discarded)
    }

    fn resolve_commit(&self, root: &Path, rev: &str) -> Result<String, GitError> {
        self.commit_of(root, rev)
    }

    fn file_in_index(&self, root: &Path, path: &str) -> Result<Option<Vec<u8>>, GitError> {
        let repo = open(root)?;
        let index = repo.index().map_err(|e| git_err(&e))?;
        Ok(index_content(&repo, &index, path)?.map(|(_, content)| content))
    }

    fn file_at_commit(
        &self,
        root: &Path,
        oid: &str,
        path: &str,
    ) -> Result<Option<Vec<u8>>, GitError> {
        let Some(object) = self.blob_at_commit(root, oid, path)? else {
            return Ok(None);
        };
        let mut cat = self.git(root);
        cat.args(["cat-file", "blob", object.as_str()]);
        Self::run(cat).map(Some)
    }

    fn blob_at_commit(
        &self,
        root: &Path,
        oid: &str,
        path: &str,
    ) -> Result<Option<String>, GitError> {
        // `HEAD` and the like are fine; an option is not.
        if oid.starts_with('-') {
            return Err(GitError(format!("not a revision: {oid:?}")));
        }
        let mut list = self.git(root);
        list.args([
            "--literal-pathspecs",
            "ls-tree",
            "-z",
            "--full-tree",
            oid,
            "--",
            path,
        ]);
        let out = Self::run(list)?;
        // One record: `<mode> SP <type> SP <object> TAB <path>`, then a NUL.
        let record = out.split(|byte| *byte == 0).next().unwrap_or_default();
        let Some(tab) = record.iter().position(|byte| *byte == b'\t') else {
            return Ok(None);
        };
        let header = String::from_utf8_lossy(&record[..tab]).into_owned();
        let mut fields = header.split(' ').skip(1);
        let (Some("blob"), Some(object)) = (fields.next(), fields.next()) else {
            return Ok(None);
        };
        Ok(Some(object.to_owned()))
    }

    fn blame_file(&self, root: &Path, path: &str) -> Result<BlameRead, GitError> {
        let git = self.clone();
        let root = root.to_path_buf();
        let path = path.to_owned();
        Ok(Box::new(move |stop: &AtomicBool| {
            // `-M` follows lines moved within the file; `-C`, across files, is left out, as it
            // costs much more on a whole file.
            let args = ["blame", "--line-porcelain", "-M", "--", path.as_str()];
            let raw = git.run_stoppable(&root, &args, stop)?;
            blame::parse_line_porcelain_all(&raw).map_err(GitError)
        }))
    }

    fn common_dir(&self, root: &Path) -> Result<PathBuf, GitError> {
        let mut command = self.git(root);
        command.args(["rev-parse", "--path-format=absolute", "--git-common-dir"]);
        let out = Self::run(command)?;
        Ok(PathBuf::from(
            String::from_utf8_lossy(&out).trim_end_matches('\n'),
        ))
    }

    fn review_snapshot(&self, root: &Path) -> Result<gm_schema::ReviewSnapshot, GitError> {
        crate::reviewers::snapshot(&|| self.git(root)).map_err(GitError)
    }

    fn config_values(&self, root: &Path, key: &str) -> Result<Vec<String>, GitError> {
        let mut command = self.git(root);
        command.args(["config", "--includes", "--null", "--get-all", key]);
        // Exit 1 is git's answer for a key that is not set.
        let out = Self::run_allowing(command, &[0, 1])?;
        Ok(String::from_utf8_lossy(&out)
            .split('\0')
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
            .collect())
    }

    fn user_email(&self, root: &Path) -> Result<Option<String>, GitError> {
        let mut command = self.git(root);
        command.args(["config", "user.email"]);
        // Exit 1 is git's answer for an unset key, not a failure.
        let out = Self::run_allowing(command, &[0, 1])?;
        Ok(clean_email(&String::from_utf8_lossy(&out)))
    }

    fn branches(&self, root: &Path) -> Result<Vec<BranchEntry>, GitError> {
        let repo = open(root)?;
        let current = current_branch(&repo)?;
        let mut local = Vec::new();
        // The upstream of each local branch, kept for the comparison below.
        let mut upstream_tips = Vec::new();
        for item in repo
            .branches(Some(BranchType::Local))
            .map_err(|e| git_err(&e))?
        {
            let (branch, _) = item.map_err(|e| git_err(&e))?;
            let name = branch_name(&branch)?;
            let upstream_branch = branch.upstream().ok();
            let upstream = upstream_branch.as_ref().map(branch_name).transpose()?;
            upstream_tips.push(upstream_branch.and_then(|up| up.get().target()));
            let recent = recent_commits(&branch);
            local.push(BranchEntry {
                tip_subject: recent.first().map(|commit| commit.subject.clone()),
                tip_time: recent.first().map(|commit| commit.time),
                ahead: 0,
                behind: 0,
                compared_with: None,
                recent,
                is_current: current.as_deref() == Some(name.as_str()),
                author_email: tip_author_email(&branch),
                name,
                is_remote: false,
                upstream,
            });
        }
        let mut remote = Vec::new();
        for item in repo
            .branches(Some(BranchType::Remote))
            .map_err(|e| git_err(&e))?
        {
            let (branch, _) = item.map_err(|e| git_err(&e))?;
            let name = branch_name(&branch)?;
            // `origin/HEAD` is a symbolic alias of the default branch, not a branch.
            if name.ends_with("/HEAD") {
                continue;
            }
            let recent = recent_commits(&branch);
            remote.push(BranchEntry {
                tip_subject: recent.first().map(|commit| commit.subject.clone()),
                tip_time: recent.first().map(|commit| commit.time),
                ahead: 0,
                behind: 0,
                compared_with: None,
                recent,
                author_email: tip_author_email(&branch),
                name,
                is_remote: true,
                is_current: false,
                upstream: None,
            });
        }
        compare_with_base(&repo, &mut local, &upstream_tips, &remote);
        local.sort_by(|a, b| a.name.cmp(&b.name));
        remote.sort_by(|a, b| a.name.cmp(&b.name));
        local.extend(remote);
        Ok(local)
    }

    /// Starts `git log --topo-order` for `revs` and returns its walk, read a page
    /// at a time. `None` when HEAD is unborn and the walk is of HEAD.
    /// Git reads a commit-graph when one exists and never writes one. Runs
    /// without logging.
    fn history_stream(
        &self,
        root: &Path,
        revs: &HistoryRevs,
    ) -> Result<Option<Box<dyn HistoryStream>>, GitError> {
        // An unborn HEAD makes `git log` fail; asking first keeps Git's wording out.
        let mut head = self.git(root);
        head.args(["rev-parse", "--verify", "-q", "HEAD"]);
        let born = !Self::run_allowing(head, &[0, 1])?.is_empty();
        if !born && *revs == HistoryRevs::Head {
            return Ok(None);
        }
        let mut log = self.git(root);
        log.args([
            "log",
            "--no-color",
            "--no-show-signature",
            "--decorate=short",
            "--topo-order",
            log_parse::FORMAT,
        ]);
        match revs {
            HistoryRevs::Head => {
                log.arg("HEAD");
            }
            HistoryRevs::All => {
                log.args(["--branches", "--remotes", "--tags"]);
                if born {
                    log.arg("HEAD");
                }
            }
            HistoryRevs::Refs { refs, with_head } => {
                // After this, nothing Git reads is an option, whatever a name starts with.
                log.arg("--end-of-options").args(refs);
                if *with_head && born {
                    log.arg("HEAD");
                }
            }
        }
        // The paths that would follow: none, so no ref is mistaken for a path.
        log.arg("--")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            // Nothing reads stderr while the walk is paused, so a full pipe would stall git.
            .stderr(Stdio::null());
        let mut child = log
            .spawn()
            .map_err(|e| GitError(format!("cannot run git: {e}")))?;
        let stdout = child.stdout.take().expect("stdout was piped");
        Ok(Some(Box::new(LogStream {
            child: Arc::new(Mutex::new(child)),
            input: BufReader::new(stdout),
        })))
    }

    /// The detail of commit `oid`: its header, then its files against the first
    /// parent. Two `git show` runs, neither logged, both stoppable.
    fn commit_detail(&self, root: &Path, oid: &str) -> Result<DetailRead, GitError> {
        require_commit_id(oid)?;
        let git = self.clone();
        let root = root.to_path_buf();
        let oid = oid.to_owned();
        Ok(Box::new(move |stop: &AtomicBool| {
            let header = git.run_stoppable(
                &root,
                &[
                    "show",
                    "-s",
                    "--no-color",
                    "--no-show-signature",
                    commit_detail::HEADER_FORMAT,
                    &oid,
                ],
                stop,
            )?;
            let mut detail = commit_detail::parse_header(&header)?;
            // `--diff-merges=first-parent` compares a merge with its first parent (Git 2.31+).
            let files = git.run_stoppable(
                &root,
                &[
                    "show",
                    "--raw",
                    "-z",
                    "--numstat",
                    "--format=",
                    "--diff-merges=first-parent",
                    "-M",
                    &oid,
                ],
                stop,
            )?;
            let (files, more) = commit_detail::parse_files(&files)?;
            detail.files = files;
            detail.more_files = more;
            Ok(detail)
        }))
    }

    /// The files of the worktree, from one `git ls-files`: tracked (`--cached`)
    /// and untracked-not-ignored (`--others --exclude-standard`). `-v` tags each
    /// path so the files a sparse checkout leaves out can be dropped. With
    /// submodules, the gitlinks are dropped and the files of each
    /// checked-out submodule are added under its folder. Stoppable and not
    /// logged.
    fn file_list(&self, root: &Path) -> Result<FileListRead, GitError> {
        let git = self.clone();
        let root = root.to_path_buf();
        Ok(Box::new(move |stop: &AtomicBool| {
            let mut raw = git.run_stoppable(&root, LIST_FILES, stop)?;
            let gitlinks = git.gitlinks(&root, stop)?;
            if !gitlinks.is_empty() {
                raw = submodule_files::without_paths(&raw, &gitlinks);
                for folder in checked_out(&root, &gitlinks) {
                    let files = git.run_stoppable(&root.join(&folder), LIST_FILES, stop)?;
                    raw.extend(submodule_files::under_folder(&files, &folder));
                }
            }
            Ok(FileIndex::from_ls_files(raw))
        }))
    }

    /// A text search of the worktree with `git grep` (N3). Git's records are read
    /// as they come, and Git is killed as soon as the result limit is passed or
    /// `stop` is set. Not logged. Exit 1 means no match, not a failure.
    fn grep_text(&self, root: &Path, request: &GrepRequest) -> Result<GrepRead, GitError> {
        let git = self.clone();
        let root = root.to_path_buf();
        let request = request.clone();
        Ok(Box::new(move |stop: &AtomicBool| {
            git.run_grep_with_submodules(&root, &request, stop)
        }))
    }

    /// The diffs of every file of commit `oid` against its first parent, or
    /// against nothing for a root commit, in one `git show` (H4c). The patch
    /// lists the files in the order of the detail's `--raw` listing, so
    /// `commit_diff::parse_stack` pairs them by position. Git is stoppable and
    /// the call is not logged.
    fn commit_stack(
        &self,
        root: &Path,
        oid: &str,
        files: &[CommitFile],
    ) -> Result<StackRead, GitError> {
        require_commit_id(oid)?;
        let git = self.clone();
        let root = root.to_path_buf();
        let oid = oid.to_owned();
        let files = files.to_vec();
        Ok(Box::new(move |stop: &AtomicBool| {
            let args = [
                "show",
                "--no-color",
                "--no-ext-diff",
                "--no-show-signature",
                "--histogram",
                "-U3",
                "--format=",
                "--patch",
                "--diff-merges=first-parent",
                "--root",
                "-M",
                oid.as_str(),
            ];
            let raw = git.run_stoppable(&root, &args, stop)?;
            commit_diff::parse_stack(&files, &raw)
        }))
    }

    /// The changes between revisions `from` and `to`. Both resolve to full ids
    /// first; the base is `from` or the merge base of the two; one `git diff` of the
    /// base to `to` lists the files, and the totals cover all of them. Revisions that
    /// are empty or start with `-` are refused before git runs. Stoppable, and not
    /// logged.
    fn revision_range(
        &self,
        root: &Path,
        from: &str,
        to: &str,
        mode: RangeMode,
    ) -> Result<RangeRead, GitError> {
        revision_range::check_revision("from", from)?;
        revision_range::check_revision("to", to)?;
        let git = self.clone();
        let root = root.to_path_buf();
        let from = from.to_owned();
        let to = to.to_owned();
        Ok(Box::new(move |stop: &AtomicBool| {
            let from_oid = git.resolve_revision(&root, &from, stop)?;
            let to_oid = git.resolve_revision(&root, &to, stop)?;
            let from_short = git.short_id(&root, &from_oid, stop)?;
            let to_short = git.short_id(&root, &to_oid, stop)?;
            let merge_base = match mode {
                RangeMode::Direct => None,
                // Git exits 1, and prints nothing, when the two share no history.
                RangeMode::SinceCommonAncestor => {
                    let raw = git.run_stoppable_codes(
                        &root,
                        &["merge-base", &from_oid, &to_oid],
                        stop,
                        &[0, 1],
                    )?;
                    revision_range::merge_base_from(&raw)?
                }
            };
            let base = revision_range::base_of(mode, &from, &to, &from_oid, merge_base)?;
            let raw = git.run_stoppable(
                &root,
                &[
                    "diff",
                    "--raw",
                    "-z",
                    "--numstat",
                    "--no-color",
                    "--no-ext-diff",
                    "-M",
                    "--end-of-options",
                    &base,
                    &to_oid,
                ],
                stop,
            )?;
            let listed = revision_range::listing(commit_detail::parse_all_files(&raw)?);
            Ok(RevisionRange {
                from_oid,
                to_oid: to_oid.clone(),
                from_short,
                to_short,
                from_name: from,
                to_name: to,
                base,
                tip: to_oid,
                files: listed.files,
                more_files: listed.more_files,
                added: listed.added,
                deleted: listed.deleted,
            })
        }))
    }

    /// The tags, newest first, at most `TAG_LIMIT`, from one
    /// `git for-each-ref`. Stoppable, and not logged.
    fn list_tags(&self, root: &Path) -> Result<TagsRead, GitError> {
        let git = self.clone();
        let root = root.to_path_buf();
        Ok(Box::new(move |stop: &AtomicBool| {
            let count = format!("--count={}", revision_range::TAG_LIMIT);
            let raw = git.run_stoppable(
                &root,
                &[
                    "for-each-ref",
                    "--sort=-creatordate",
                    &count,
                    "--format=%(refname:short)",
                    "refs/tags",
                ],
                stop,
            )?;
            Ok(revision_range::tag_names(&raw))
        }))
    }

    /// The diffs of the files between the full ids `base` and `tip`, in one
    /// `git diff` with the flags of `commit_stack`. The patch lists the files in the
    /// order of the listing `revision_range` made, so `commit_diff::parse_stack` pairs
    /// them by position. Stoppable, and not logged.
    fn revision_stack(
        &self,
        root: &Path,
        base: &str,
        tip: &str,
        files: &[CommitFile],
    ) -> Result<StackRead, GitError> {
        require_commit_id(base)?;
        require_commit_id(tip)?;
        let git = self.clone();
        let root = root.to_path_buf();
        let base = base.to_owned();
        let tip = tip.to_owned();
        let files = files.to_vec();
        Ok(Box::new(move |stop: &AtomicBool| {
            let raw = git.run_stoppable(
                &root,
                &[
                    "diff",
                    "--no-color",
                    "--no-ext-diff",
                    "--histogram",
                    "-U3",
                    "--patch",
                    "-M",
                    "--end-of-options",
                    &base,
                    &tip,
                ],
                stop,
            )?;
            let mut diffs = commit_diff::parse_stack(&files, &raw)?;
            // Each hunk is tagged with the commit of the range that wrote it: one blame of the
            // added lines per file, past the file limit of a review. A blame that fails leaves
            // the file's hunks untagged; the diff itself is still shown.
            for diff in diffs.iter_mut().take(HUNK_COMMIT_FILES) {
                let ranges = commit_diff::added_ranges(diff);
                if ranges.is_empty() || diff.binary {
                    continue;
                }
                let span = format!("{base}..{tip}");
                let mut args: Vec<String> = vec!["blame".into(), "--porcelain".into()];
                for (_, first, last) in &ranges {
                    args.push("-L".into());
                    args.push(format!("{first},{last}"));
                }
                args.extend([span, "--".into(), diff.path.clone()]);
                let args: Vec<&str> = args.iter().map(String::as_str).collect();
                if let Ok(out) = git.run_stoppable(&root, &args, stop) {
                    commit_diff::attribute_hunks(diff, &ranges, &String::from_utf8_lossy(&out));
                }
            }
            Ok(diffs)
        }))
    }

    fn worktrees(&self, root: &Path) -> Result<Vec<WorktreeEntry>, GitError> {
        // The folders under `<common dir>/gitmaster/` are internal: not listed.
        let internal = canonical_or_as_is(&self.common_dir(root)?).join("gitmaster");
        let mut entries = self.all_worktrees(root)?;
        entries.retain(|entry| !canonical_or_as_is(Path::new(&entry.path)).starts_with(&internal));
        self.read_head_times(root, &mut entries);
        Ok(entries)
    }

    fn create_worktree(
        &self,
        root: &Path,
        path: &str,
        mode: &WorktreeMode,
    ) -> Result<(), GitError> {
        // A leading dash would be read as an option by `git worktree add`.
        let refs = match mode {
            WorktreeMode::Existing { branch } => vec![branch],
            WorktreeMode::New { branch, base } => vec![branch, base],
            WorktreeMode::Detached { commit } => vec![commit],
        };
        if path.is_empty()
            || path.starts_with('-')
            || refs.iter().any(|r| r.is_empty() || r.starts_with('-'))
        {
            return Err(GitError("invalid worktree path or revision".into()));
        }
        // Git would accept an empty folder that already exists; the dialog
        // promises a new one, so the refusal is ours, worded as Git words it.
        if root.join(path).exists() {
            return Err(GitError(format!("'{path}' already exists")));
        }
        let mut command = self.git(root);
        match mode {
            WorktreeMode::Existing { branch } => {
                command.args(["worktree", "add", "--", path, branch]);
            }
            WorktreeMode::New { branch, base } => {
                command.args(["worktree", "add", "-b", branch, "--", path, base]);
            }
            WorktreeMode::Detached { commit } => {
                command.args(["worktree", "add", "--detach", "--", path, commit]);
            }
        }
        self.logged(command, None).map(drop)
    }

    fn unpushed_commits(&self, path: &Path, branch: Option<&str>) -> Result<u32, GitError> {
        let repo = open(path)?;
        if repo.head().is_err() {
            // An unborn HEAD has no commits to lose.
            return Ok(0);
        }
        // HEAD's commits that no other local branch or remote has. The
        // worktree's own branch is left out, so its own commits are counted.
        // The refs are listed here, not with `--exclude`, whose matching
        // differs by namespace.
        let own = branch.map(|b| format!("refs/heads/{b}"));
        let mut input = String::from("HEAD\n");
        for reference in repo.references().map_err(|e| git_err(&e))? {
            let reference = reference.map_err(|e| git_err(&e))?;
            let Ok(name) = reference.name() else {
                continue;
            };
            let shared = name.starts_with("refs/heads/") || name.starts_with("refs/remotes/");
            if shared && own.as_deref() != Some(name) {
                input.push('^');
                input.push_str(name);
                input.push('\n');
            }
        }
        let mut command = self.git(path);
        command.args(["rev-list", "--count", "--stdin"]);
        let output = Self::execute(&mut command, Some(input.as_bytes()))
            .map_err(|e| GitError(format!("cannot run git: {e}")))?;
        let mut count = parse_count(&Self::checked(output, &[0])?)?;
        // Commits ahead of the upstream, when the branch has one.
        if let Some(branch) = branch {
            let upstream = repo
                .find_branch(branch, BranchType::Local)
                .ok()
                .and_then(|local| local.upstream().ok())
                .and_then(|upstream| upstream.get().name().ok().map(str::to_owned));
            if let Some(name) = upstream {
                let mut command = self.git(path);
                command.args(["rev-list", "--count", &format!("{name}..HEAD")]);
                count = count.max(parse_count(&Self::run(command)?)?);
            }
        }
        Ok(count)
    }

    fn remove_worktree(&self, root: &Path, path: &str, force: u8) -> Result<(), GitError> {
        if path.is_empty() || path.starts_with('-') {
            return Err(GitError("invalid worktree path".into()));
        }
        // Git deletes the folder itself. Force is one `--force`, or two to take a locked one.
        let mut command = self.git(root);
        command.args(["worktree", "remove"]);
        for _ in 0..force.min(2) {
            command.arg("--force");
        }
        command.args(["--", path]);
        self.logged(command, None).map(drop)
    }

    fn lock_worktree(&self, root: &Path, path: &str, reason: &str) -> Result<(), GitError> {
        if path.is_empty() || path.starts_with('-') {
            return Err(GitError("invalid worktree path".into()));
        }
        let mut command = self.git(root);
        command.args(["worktree", "lock"]);
        if !reason.is_empty() {
            command.arg(format!("--reason={reason}"));
        }
        command.args(["--", path]);
        self.logged(command, None).map(drop)
    }

    fn unlock_worktree(&self, root: &Path, path: &str) -> Result<(), GitError> {
        if path.is_empty() || path.starts_with('-') {
            return Err(GitError("invalid worktree path".into()));
        }
        let mut command = self.git(root);
        command.args(["worktree", "unlock", "--", path]);
        self.logged(command, None).map(drop)
    }

    fn prunable(&self, root: &Path) -> Result<Vec<PruneCandidate>, GitError> {
        // Dry run only. Git prints the records on stdout or stderr depending on
        // the version, so both are read.
        let mut command = self.git(root);
        command.args(["worktree", "prune", "-n", "-v"]);
        let output = command
            .output()
            .map_err(|e| GitError(format!("cannot run git: {e}")))?;
        if !output.status.success() {
            return Err(GitError(
                String::from_utf8_lossy(&output.stderr).trim().to_owned(),
            ));
        }
        let mut text = output.stdout;
        text.push(b'\n');
        text.extend_from_slice(&output.stderr);
        Ok(worktree::prune_candidates(&text))
    }

    fn prune_worktrees(&self, root: &Path) -> Result<(), GitError> {
        let mut command = self.git(root);
        command.args(["worktree", "prune"]);
        self.logged(command, None).map(drop)
    }

    fn checkout(&self, root: &Path, branch: &str) -> Result<(), GitError> {
        // A leading dash would be read as an option by `git switch`.
        if branch.is_empty() || branch.starts_with('-') {
            return Err(GitError(format!("invalid branch name: {branch}")));
        }
        let repo = open(root)?;
        check_index_lock(&repo)?;
        let mut command = self.git(root);
        if has_ref(&repo, &format!("refs/heads/{branch}")) {
            command.args(["switch", "--", branch]);
        } else if has_ref(&repo, &format!("refs/remotes/{branch}")) {
            // A remote-only branch: reuse the local branch of the same short
            // name when there is one, otherwise create it tracking the remote.
            let local = branch.split_once('/').map(|(_, rest)| rest);
            match local {
                Some(local) if has_ref(&repo, &format!("refs/heads/{local}")) => {
                    command.args(["switch", "--", local]);
                }
                _ => {
                    command.args(["switch", "--track", "--", branch]);
                }
            }
        } else {
            // Unknown name: git reports it.
            command.args(["switch", "--", branch]);
        }
        self.logged(command, None).map(drop)
    }

    fn checkout_commit(&self, root: &Path, oid: &str) -> Result<(), GitError> {
        // The same rule the engine applies: only a hex id reaches Git.
        if let Some(problem) = reflog::oid_problem(oid) {
            return Err(GitError(problem.into()));
        }
        let repo = open(root)?;
        check_index_lock(&repo)?;
        let mut command = self.git(root);
        command.args(["checkout", "--detach", oid]);
        self.logged(command, None).map(drop)
    }

    fn create_branch(
        &self,
        root: &Path,
        name: &str,
        start_point: Option<&str>,
        checkout: bool,
    ) -> Result<(), GitError> {
        // The same rules the engine applies: a name or start point read as an option is refused here too.
        if let Some(problem) =
            branch::name_problem(name).or_else(|| start_point.and_then(branch::start_point_problem))
        {
            return Err(GitError(problem.into()));
        }
        let mut command = self.git(root);
        if checkout {
            let repo = open(root)?;
            check_index_lock(&repo)?;
            match start_point {
                Some(start) => command.args(["checkout", "-b", name, start]),
                None => command.args(["checkout", "-b", name]),
            };
        } else {
            match start_point {
                Some(start) => command.args(["branch", name, start]),
                None => command.args(["branch", name]),
            };
        }
        self.logged(command, None).map(drop)
    }

    fn delete_branch(&self, root: &Path, name: &str, force: bool) -> Result<(), GitError> {
        if let Some(problem) = branch::name_problem(name) {
            return Err(GitError(problem.into()));
        }
        let mut command = self.git(root);
        command.args(["branch", if force { "-D" } else { "-d" }, name]);
        self.logged(command, None).map(drop)
    }

    fn branch_tip(&self, root: &Path, name: &str) -> Result<Option<String>, GitError> {
        let repo = open(root)?;
        Ok(local_tip(&repo, name)?.map(|oid| oid.to_string()))
    }

    fn changed_paths(
        &self,
        root: &Path,
        from: &str,
        to: &str,
    ) -> Result<Option<Vec<String>>, GitError> {
        self.changed_paths_within(root, from, to, MAX_CHANGED_PATHS)
    }

    fn merge_base_of_commits(
        &self,
        root: &Path,
        one: &str,
        two: &str,
    ) -> Result<Option<String>, GitError> {
        require_commit_id(one)?;
        require_commit_id(two)?;
        let repo = open(root)?;
        let one = Oid::from_str(one).map_err(|e| git_err(&e))?;
        let two = Oid::from_str(two).map_err(|e| git_err(&e))?;
        Ok(optional_merge_base(&repo, one, two)?.map(|oid| oid.to_string()))
    }

    fn branch_description(&self, root: &Path, branch: &str) -> Result<Option<String>, GitError> {
        let key = description_key(branch)?;
        // `--get-all` lists the values in config order; the last one is what `--get` answers.
        Ok(self.config_values(root, &key)?.pop())
    }

    fn set_branch_description(
        &self,
        root: &Path,
        branch: &str,
        text: Option<&str>,
    ) -> Result<(), GitError> {
        let key = description_key(branch)?;
        if self.branch_tip(root, branch)?.is_none() {
            return Err(GitError(format!("there is no local branch named {branch}")));
        }
        if let Some(text) = text.filter(|text| !text.is_empty()) {
            // The text is one argument of the process, never part of a shell line.
            let mut command = self.git(root);
            command.args(["config", "--local", "--", key.as_str(), text]);
            self.logged(command, None).map(drop)
        } else {
            let mut command = self.git(root);
            command.args(["config", "--local", "--unset-all", key.as_str()]);
            // Exit 5 is git's answer for a key that is not set.
            let output = self.logged_output(command, None)?;
            Self::checked(output, &[0, 5]).map(drop)
        }
    }

    fn upstream_of(&self, root: &Path, branch: &str) -> Result<Option<String>, GitError> {
        if let Some(problem) = branch::name_problem(branch) {
            return Err(GitError(problem.into()));
        }
        // Git fails for a branch with no upstream (and for a branch that does not exist): no answer.
        let mut command = self.git(root);
        command.args([
            "rev-parse",
            "--abbrev-ref",
            format!("{branch}@{{upstream}}").as_str(),
        ]);
        Ok(Self::run(command).ok().and_then(|out| {
            let text = String::from_utf8_lossy(&out).trim().to_owned();
            (!text.is_empty()).then_some(text)
        }))
    }

    fn origin_head(&self, root: &Path) -> Result<Option<String>, GitError> {
        // Git fails when origin/HEAD is not a symbolic ref, which is an answer here.
        let mut command = self.git(root);
        command.args(["symbolic-ref", "--short", "refs/remotes/origin/HEAD"]);
        Ok(Self::run(command).ok().and_then(|out| {
            let text = String::from_utf8_lossy(&out).trim().to_owned();
            (!text.is_empty()).then_some(text)
        }))
    }

    fn merged_branches(&self, root: &Path, base: &str) -> Result<Vec<MergedBranch>, GitError> {
        // NUL separates the fields, so no subject can be mistaken for a separator.
        let mut command = self.git(root);
        command.args([
            "branch",
            "--merged",
            base,
            "--format=%(refname:short)%00%(objectname:short)%00%(contents:subject)",
        ]);
        let out = Self::run(command)?;
        // `git branch -d` checks a branch against HEAD, not against the base, so
        // a branch merged only into the base would be listed and then refused.
        // Only the branches merged into HEAD as well are offered. An unborn HEAD
        // merges nothing.
        let mut into_head = self.git(root);
        into_head.args(["branch", "--merged", "HEAD", "--format=%(refname:short)"]);
        let head_out = Self::run(into_head).unwrap_or_default();
        let head_merged: Vec<String> = String::from_utf8_lossy(&head_out)
            .lines()
            .map(str::to_owned)
            .collect();
        Ok(String::from_utf8_lossy(&out)
            .lines()
            .filter_map(|line| {
                let mut fields = line.splitn(3, '\0');
                let name = fields.next()?.to_owned();
                let tip = fields.next()?.to_owned();
                let subject = fields.next().unwrap_or_default().to_owned();
                Some(MergedBranch { name, tip, subject })
            })
            .filter(|merged| head_merged.contains(&merged.name))
            .collect())
    }

    fn fetch(&self, root: &Path) -> Result<RemoteRun, GitError> {
        Ok(self.remote_run(root, remote::fetch_args()))
    }

    fn clone_repository(&self, url: &str, dest: &Path) -> Result<RemoteRun, GitError> {
        if dest.exists() {
            return Err(GitError(format!("'{}' already exists", dest.display())));
        }
        let parent = dest.parent().unwrap_or(Path::new(".")).to_path_buf();
        let dest = dest.to_path_buf();
        let args = vec![
            "clone".to_owned(),
            "--quiet".to_owned(),
            "--".to_owned(),
            url.to_owned(),
            dest.to_string_lossy().into_owned(),
        ];
        let git = self.clone();
        Ok(Box::new(move || {
            std::fs::create_dir_all(&parent).map_err(|e| GitError(e.to_string()))?;
            let mut command = git.git(&parent);
            command
                .args(&args)
                .env("GIT_TERMINAL_PROMPT", "0")
                .stdin(Stdio::null());
            git.logged(command, None)?;
            // The clone's branch is free for a member; an empty clone has nothing to detach.
            let mut born = git.git(&dest);
            born.args(crate::workspace::BORN_HEAD);
            if git.logged(born, None).is_ok() {
                let mut detach = git.git(&dest);
                detach.args(crate::workspace::DETACH);
                git.logged(detach, None)?;
            }
            Ok(())
        }))
    }

    fn pull(&self, root: &Path) -> Result<RemoteRun, GitError> {
        let repo = open(root)?;
        let branch = current_branch(&repo)?;
        let upstream = match &branch {
            Some(branch) => upstream_of(&repo, branch)?,
            None => None,
        };
        let args = remote::pull_args(branch.as_deref(), upstream.is_some()).map_err(GitError)?;
        Ok(self.remote_run(root, args))
    }

    fn push_with_lease(&self, root: &Path) -> Result<RemoteRun, GitError> {
        let repo = open(root)?;
        let branch = current_branch(&repo)?;
        let upstream = match &branch {
            Some(branch) => upstream_of(&repo, branch)?,
            None => None,
        };
        let names = remote_names(&repo)?;
        let args = remote::push_args(
            branch.as_deref(),
            upstream
                .as_ref()
                .map(|(remote, merge)| (remote.as_str(), merge.as_str())),
            &names,
        )
        .map_err(GitError)?;
        Ok(self.remote_run(root, args))
    }

    /// Merges the stages of `path` with `git merge-file`, so the text does not
    /// depend on `merge.conflictStyle`. It is built from the stages, not the
    /// working tree: edits already made in the file are not in it.
    fn read_conflict(&self, root: &Path, path: &str) -> Result<ConflictFileRead, GitError> {
        self.read_conflict_labelled(root, path, None)
    }

    /// Refuses text that still holds conflict markers, then writes it into the
    /// working tree file (atomically, keeping its mode) and stages it.
    fn resolve_conflict(&self, root: &Path, path: &str, text: &str) -> Result<(), GitError> {
        check_worktree_path(root, path)?;
        let entries = self.unmerged_entries(root, path)?;
        if entries.is_empty() {
            return Err(GitError(format!("{path} is already resolved")));
        }
        match conflict::parse(text) {
            Ok(doc) if doc.conflict_count() == 0 => {}
            Ok(doc) => {
                return Err(GitError(format!(
                    "{path} still has {} conflict(s) to resolve",
                    doc.conflict_count()
                )));
            }
            Err(error) => {
                return Err(GitError(format!(
                    "{path} still has a conflict marker ({error}); remove it before resolving"
                )));
            }
        }
        // Records the conflict before its markers are replaced, so the resolution
        // can be recorded below (rerere). A failure here fails nothing.
        let _ = self.rerere(root);
        let file = root.join(path);
        let mode = match file.metadata() {
            Ok(meta) => Some(meta.permissions()),
            Err(_) => entries
                .iter()
                .find(|entry| entry.stage == 2)
                .and_then(|entry| default_permissions(&entry.mode)),
        };
        let parent = file.parent().unwrap_or(root);
        let mut temp = tempfile::NamedTempFile::new_in(parent)
            .map_err(|e| GitError(format!("cannot write {path}: {e}")))?;
        temp.write_all(text.as_bytes())
            .and_then(|()| temp.as_file().sync_all())
            .map_err(|e| GitError(format!("cannot write {path}: {e}")))?;
        if let Some(mode) = mode {
            temp.as_file()
                .set_permissions(mode)
                .map_err(|e| GitError(format!("cannot write {path}: {e}")))?;
        }
        temp.persist(&file)
            .map_err(|e| GitError(format!("cannot write {path}: {}", e.error)))?;
        let mut command = self.git(root);
        command.args(["--literal-pathspecs", "add", "--", path]);
        self.logged(command, None)?;
        // Records the resolution for the next identical conflict (rerere). The file
        // is staged already, so a failure here does not fail the resolution: the
        // conflict then comes back unrecorded and is resolved from the start.
        let _ = self.rerere(root);
        Ok(())
    }

    /// Forgets the recorded resolution of `path` and restores its conflict markers.
    /// `rerere forget` drops the postimage; `checkout --merge` recreates the
    /// conflict from the stages. Both are logged.
    fn forget_recorded_resolution(&self, root: &Path, path: &str) -> Result<(), GitError> {
        check_worktree_path(root, path)?;
        if self.unmerged_entries(root, path)?.is_empty() {
            return Err(GitError(format!("{path} is not conflicted")));
        }
        // Applies a recorded resolution first, so the check sees the file as the
        // resolver would (rerere).
        self.rerere(root)?;
        if self.recorded_resolution(root, path)?.is_none() {
            return Err(GitError(format!("{path} has no recorded resolution")));
        }
        let mut command = self.git(root);
        command.args([
            "-c",
            "rerere.enabled=true",
            "--literal-pathspecs",
            "rerere",
            "forget",
            "--",
            path,
        ]);
        self.logged(command, None)?;
        let mut command = self.git(root);
        command.args(["--literal-pathspecs", "checkout", "--merge", "--", path]);
        self.logged(command, None).map(drop)
    }
}

impl SubprocessGit {
    /// Reads `path` for the resolver. The sides come from `facts` when given, else from the
    /// operation in progress at `root`.
    fn read_conflict_labelled(
        &self,
        root: &Path,
        path: &str,
        facts: Option<SideFacts>,
    ) -> Result<ConflictFileRead, GitError> {
        check_worktree_path(root, path)?;
        let entries = self.unmerged_entries(root, path)?;
        if entries.is_empty() {
            return Err(GitError(format!("{path} is not conflicted")));
        }
        let stage = |number: u8| entries.iter().find(|entry| entry.stage == number);
        let (Some(ours), Some(theirs)) = (stage(2), stage(3)) else {
            return Err(GitError(format!(
                "{path} is a conflict with a deleted side; the resolver handles only files edited on both sides"
            )));
        };
        let base = stage(1);
        let ours_content = self.blob(root, &ours.oid)?;
        let theirs_content = self.blob(root, &theirs.oid)?;
        let base_content = match base {
            Some(entry) => self.blob(root, &entry.oid)?,
            None => Vec::new(),
        };
        if [&ours_content, &theirs_content, &base_content]
            .iter()
            .any(|content| looks_binary(content))
        {
            return Err(GitError(format!(
                "{path} is binary; the resolver handles text files only"
            )));
        }
        // Records the conflicts not yet known and applies a recorded resolution to
        // the working tree, so the file below is read after that (rerere).
        self.rerere(root)?;
        let (operation, facts) = if let Some(facts) = facts {
            (ConflictOperation::Rebase, facts)
        } else {
            let operation = self.operation_in_progress(root)?;
            (operation, self.side_facts(root, operation)?)
        };
        let labels = conflict_sides::conflict_labels(&facts);
        let text = self.merge_with_markers(
            root,
            &base_content,
            &ours_content,
            &theirs_content,
            [&labels.left.branch, "base", &labels.right.branch],
        )?;
        let recorded = self.recorded_resolution(root, path)?;
        Ok(ConflictFileRead {
            path: path.to_owned(),
            operation,
            left: labels.left,
            right: labels.right,
            text,
            has_base: base.is_some(),
            recorded,
        })
    }

    /// `git rerere` with rerere on for this process only: the user's config is
    /// never written. Logged, since it can change the rerere cache and the working
    /// tree. It records the conflicts not yet known, records the resolution of the
    /// resolved ones and applies a recorded resolution to the conflicts it knows.
    fn rerere(&self, root: &Path) -> Result<(), GitError> {
        let mut command = self.git(root);
        command.args(["-c", "rerere.enabled=true", "rerere"]);
        self.logged(command, None).map(drop)
    }

    /// The text of the working tree file of `path` when it is a recorded
    /// resolution: it holds no conflict and is the postimage of a rerere entry.
    /// Git writes the postimage into the file when it applies a resolution, and the
    /// file stays unmerged in the index until it is staged. Never records anything.
    fn recorded_resolution(
        &self,
        root: &Path,
        path: &str,
    ) -> Result<Option<RecordedResolution>, GitError> {
        let bytes = match std::fs::read(root.join(path)) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(GitError(format!("cannot read {path}: {error}"))),
        };
        let mut command = self.git(root);
        command.args(["rev-parse", "--git-path", "rr-cache"]);
        let out = String::from_utf8_lossy(&Self::run(command)?).into_owned();
        let cache = root.join(out.trim());
        let entries = match std::fs::read_dir(&cache) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(GitError(format!("cannot read the rerere cache: {error}"))),
        };
        let recorded = entries.flatten().any(|entry| {
            std::fs::read(entry.path().join("postimage")).is_ok_and(|postimage| postimage == bytes)
        });
        Ok(recorded
            .then(|| String::from_utf8(bytes).ok())
            .flatten()
            .map(|text| RecordedResolution { text }))
    }
}

/// One unmerged index entry of a path: the stage (1 is the base, 2 the current
/// side, 3 the other side), its mode and the id of its blob.
struct Unmerged {
    mode: String,
    oid: String,
    stage: u8,
}

impl SubprocessGit {
    /// The unmerged entries of `path`, none when it is not conflicted. Never
    /// records anything.
    fn unmerged_entries(&self, root: &Path, path: &str) -> Result<Vec<Unmerged>, GitError> {
        let mut command = self.git(root);
        command.args(["--literal-pathspecs", "ls-files", "-u", "-z", "--", path]);
        let out = Self::run(command)?;
        // One record per stage: `<mode> SP <object> SP <stage> TAB <path>`, then a NUL.
        let mut entries = Vec::new();
        for record in out.split(|byte| *byte == 0).filter(|r| !r.is_empty()) {
            let text = String::from_utf8_lossy(record);
            let Some((header, file)) = text.split_once('\t') else {
                return Err(GitError(format!("unexpected index record: {text}")));
            };
            if file != path {
                continue;
            }
            let mut fields = header.split(' ');
            let (Some(mode), Some(oid), Some(stage)) =
                (fields.next(), fields.next(), fields.next())
            else {
                return Err(GitError(format!("unexpected index record: {text}")));
            };
            let stage = stage
                .parse::<u8>()
                .map_err(|_| GitError(format!("unexpected index record: {text}")))?;
            entries.push(Unmerged {
                mode: mode.to_owned(),
                oid: oid.to_owned(),
                stage,
            });
        }
        Ok(entries)
    }

    /// The content of blob `oid`. Never records anything.
    fn blob(&self, root: &Path, oid: &str) -> Result<Vec<u8>, GitError> {
        let mut command = self.git(root);
        command.args(["cat-file", "blob", oid]);
        Self::run(command)
    }

    /// The path of the git directory entry `name` (`MERGE_HEAD`, `rebase-merge`
    /// and so on) for the worktree at `root`. Per worktree for these names.
    fn git_path(&self, root: &Path, name: &str) -> Result<PathBuf, GitError> {
        let mut command = self.git(root);
        command.args(["rev-parse", "--path-format=absolute", "--git-path", name]);
        let out = Self::run(command)?;
        Ok(PathBuf::from(
            String::from_utf8_lossy(&out).trim_end_matches('\n'),
        ))
    }

    /// The trimmed text of the state file `name`, `None` when it is not there.
    fn state_text(&self, root: &Path, name: &str) -> Result<Option<String>, GitError> {
        let file = self.git_path(root, name)?;
        match std::fs::read_to_string(&file) {
            Ok(text) => Ok(Some(text.trim().to_owned())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(GitError(format!("cannot read {}: {e}", file.display()))),
        }
    }

    /// Which operation stopped. A rebase is recognised by its state folders, then
    /// merge, cherry-pick and revert by their `*_HEAD` files.
    fn operation_in_progress(&self, root: &Path) -> Result<ConflictOperation, GitError> {
        let present =
            |name: &str| -> Result<bool, GitError> { Ok(self.git_path(root, name)?.exists()) };
        Ok(if present("rebase-merge")? || present("rebase-apply")? {
            ConflictOperation::Rebase
        } else if present("MERGE_HEAD")? {
            ConflictOperation::Merge
        } else if present("CHERRY_PICK_HEAD")? {
            ConflictOperation::CherryPick
        } else if present("REVERT_HEAD")? {
            ConflictOperation::Revert
        } else {
            ConflictOperation::Unknown
        })
    }

    /// Reads what the labels need: HEAD, the commit the operation brings in, and
    /// the rebase's onto. Never records anything.
    fn side_facts(&self, root: &Path, operation: ConflictOperation) -> Result<SideFacts, GitError> {
        let head_oid = self.verify_rev(root, "HEAD")?.unwrap_or_default();
        let head = SideCommit {
            branch: self.current_branch(root)?,
            short: short_id(&head_oid),
            subject: self.subject(root, &head_oid)?,
        };
        let incoming_oid = match operation {
            ConflictOperation::Merge => self.state_text(root, "MERGE_HEAD")?,
            ConflictOperation::CherryPick => self.state_text(root, "CHERRY_PICK_HEAD")?,
            ConflictOperation::Revert => self.state_text(root, "REVERT_HEAD")?,
            ConflictOperation::Rebase => match self.state_text(root, "REBASE_HEAD")? {
                Some(oid) => Some(oid),
                None => match self.state_text(root, "rebase-merge/stopped-sha")? {
                    Some(oid) => Some(oid),
                    None => self.state_text(root, "rebase-apply/original-commit")?,
                },
            },
            ConflictOperation::Unknown => None,
        };
        let incoming = match incoming_oid {
            Some(oid) => Some(self.side_commit(root, &oid)?),
            None => None,
        };
        let onto = match operation {
            ConflictOperation::Rebase => match self.state_text(root, "rebase-merge/onto")? {
                Some(oid) => Some(self.side_commit(root, &oid)?),
                None => match self.state_text(root, "rebase-apply/onto")? {
                    Some(oid) => Some(self.side_commit(root, &oid)?),
                    None => None,
                },
            },
            _ => None,
        };
        Ok(SideFacts {
            operation,
            head,
            incoming,
            onto,
        })
    }

    /// A commit named by a state file: its branch when one names it (best
    /// effort), its short id and its subject.
    fn side_commit(&self, root: &Path, oid: &str) -> Result<SideCommit, GitError> {
        require_commit_id(oid)?;
        let mut command = self.git(root);
        command.args([
            "name-rev",
            "--name-only",
            "--refs=refs/heads/*",
            "--refs=refs/remotes/*",
            oid,
        ]);
        let named = String::from_utf8_lossy(&Self::run(command)?)
            .trim()
            .to_owned();
        // A commit below a branch tip is named `main~2`; the branch is what counts.
        let branch = named
            .split(['~', '^'])
            .next()
            .map(|name| {
                name.trim_start_matches("refs/heads/")
                    .trim_start_matches("refs/remotes/")
            })
            .filter(|name| !name.is_empty() && *name != "undefined")
            .map(str::to_owned);
        Ok(SideCommit {
            branch,
            short: short_id(oid),
            subject: self.subject(root, oid)?,
        })
    }

    /// The short name of the branch HEAD is on, `None` when detached. Never
    /// records anything.
    fn current_branch(&self, root: &Path) -> Result<Option<String>, GitError> {
        let mut command = self.git(root);
        command.args(["symbolic-ref", "-q", "--short", "HEAD"]);
        // Exit 1 is git's answer for a detached HEAD.
        let out = Self::run_allowing(command, &[0, 1])?;
        let name = String::from_utf8_lossy(&out).trim().to_owned();
        Ok((!name.is_empty()).then_some(name))
    }

    /// The subject line of commit `oid`, empty for an empty id.
    fn subject(&self, root: &Path, oid: &str) -> Result<String, GitError> {
        if oid.is_empty() {
            return Ok(String::new());
        }
        require_commit_id(oid)?;
        let mut command = self.git(root);
        command.args(["show", "-s", "--format=%s", oid]);
        Ok(String::from_utf8_lossy(&Self::run(command)?)
            .trim()
            .to_owned())
    }

    /// Merges the three contents with `git merge-file` in zdiff3 form, the labels
    /// given by `labels` (left, base, right). Exit codes 1 to 127 are the number
    /// of conflicts, which is the answer, not an error.
    fn merge_with_markers(
        &self,
        root: &Path,
        base: &[u8],
        ours: &[u8],
        theirs: &[u8],
        labels: [&str; 3],
    ) -> Result<String, GitError> {
        let scratch = self.scratch_dir(root)?;
        let write = |name: &str, content: &[u8]| -> Result<PathBuf, GitError> {
            let path = scratch.path().join(name);
            std::fs::write(&path, content)
                .map_err(|e| GitError(format!("cannot write {}: {e}", path.display())))?;
            Ok(path)
        };
        let base_path = write("base", base)?;
        let ours_path = write("ours", ours)?;
        let theirs_path = write("theirs", theirs)?;
        // Not logged: a computation that changes nothing in the repository.
        let mut command = self.git(root);
        command.args(["merge-file", "-p", "--zdiff3"]);
        for label in labels {
            command.args(["-L", label]);
        }
        command.arg(&ours_path).arg(&base_path).arg(&theirs_path);
        let output = command
            .output()
            .map_err(|e| GitError(format!("cannot run git: {e}")))?;
        match output.status.code() {
            Some(0..=127) => String::from_utf8(output.stdout)
                .map_err(|_| GitError("the conflicted file is not UTF-8 text".into())),
            _ => Err(GitError(
                String::from_utf8_lossy(&output.stderr).trim().to_owned(),
            )),
        }
    }
}

fn short_id(oid: &str) -> String {
    oid.chars().take(7).collect()
}

/// The permissions a file of index `mode` gets when it is created: executable
/// for `100755`, `0644` for `100644`, none for anything else (a symlink, say).
/// `None` off Unix.
fn default_permissions(mode: &str) -> Option<std::fs::Permissions> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let bits = match mode {
            "100755" => 0o755,
            "100644" => 0o644,
            _ => return None,
        };
        Some(std::fs::Permissions::from_mode(bits))
    }
    #[cfg(not(unix))]
    {
        let _ = mode;
        None
    }
}

/// The reason `discard_moved` gives when the file changed after the move started.
const MOVED_CHANGED: &str = "the file changed after the move started";

/// Parses `git merge-tree --write-tree --name-only -z`. The first
/// NUL-terminated token is the merged tree. On a conflict the conflicted file
/// names follow, up to an empty token; the informational messages after that
/// empty token are not used.
fn parse_merge_tree(stdout: &[u8], conflicted: bool) -> Result<TreeMerge, GitError> {
    let mut tokens = stdout.split(|byte| *byte == 0);
    let tree = match tokens.next() {
        Some(tree) if !tree.is_empty() => String::from_utf8_lossy(tree).into_owned(),
        _ => return Err(GitError("merge-tree printed no tree".into())),
    };
    if !conflicted {
        return Ok(TreeMerge::Clean { tree });
    }
    let mut paths = Vec::new();
    for token in tokens {
        if token.is_empty() {
            return Ok(TreeMerge::Conflict { paths });
        }
        paths.push(String::from_utf8_lossy(token).into_owned());
    }
    Err(GitError(
        "merge-tree listed its conflicts without an end".into(),
    ))
}

/// Git's own rule for binary content: a NUL byte in the first 8000 bytes.
fn looks_binary(content: &[u8]) -> bool {
    content.iter().take(8000).any(|byte| *byte == 0)
}

/// Refuses a `path` that is not a plain relative path inside `root`, or that
/// goes through a symbolic link on the way (a folder or the file itself).
fn check_worktree_path(root: &Path, path: &str) -> Result<(), GitError> {
    let relative = Path::new(path);
    let plain = !path.is_empty()
        && relative
            .components()
            .all(|part| matches!(part, Component::Normal(_)));
    if !plain {
        return Err(GitError(format!(
            "{path} is not a path in the working tree"
        )));
    }
    let mut current = root.to_path_buf();
    for part in relative.components() {
        current.push(part);
        if current
            .symlink_metadata()
            .is_ok_and(|meta| meta.file_type().is_symlink())
        {
            return Err(GitError(format!("{path} goes through a symbolic link")));
        }
    }
    Ok(())
}

/// `git config --null --get-regexp` output: each record is `key\nvalue`, or
/// just `key` for a bare key.
#[must_use]
pub fn parse_null_config(bytes: &[u8]) -> Vec<ConfigValue> {
    bytes
        .split(|byte| *byte == 0)
        .filter(|record| !record.is_empty())
        .map(|record| {
            let text = String::from_utf8_lossy(record);
            match text.split_once('\n') {
                Some((key, value)) => ConfigValue {
                    key: key.to_owned(),
                    value: Some(value.to_owned()),
                },
                None => ConfigValue {
                    key: text.into_owned(),
                    value: None,
                },
            }
        })
        .collect()
}

/// What `git stash push` says when there is nothing to stash (English: the
/// commands run with `LC_ALL=C`).
const NOTHING_TO_STASH: &str = "No local changes to save";

/// The identity of snapshot commits: they are the engine's, not the user's work.
const SNAPSHOT_NAME: &str = "GitMaster";
const SNAPSHOT_EMAIL: &str = "gitmaster@localhost";

fn stash_ref(index: u32) -> String {
    format!("stash@{{{index}}}")
}

/// Git's text for a failed stash apply or pop. A conflict is printed on stdout
/// (the `CONFLICT` lines, and the note that the stash is kept), so those lines
/// are the message; any other refusal is on stderr.
fn stash_failure(output: &Output) -> GitError {
    let stdout = String::from_utf8_lossy(&output.stdout);
    let conflicts: Vec<&str> = stdout
        .lines()
        .filter(|line| line.starts_with("CONFLICT ") || line.starts_with("The stash entry is kept"))
        .collect();
    if conflicts.is_empty() {
        GitError(String::from_utf8_lossy(&output.stderr).trim().to_owned())
    } else {
        GitError(conflicts.join("\n"))
    }
}

fn git_err(error: &git2::Error) -> GitError {
    GitError(error.message().to_owned())
}

fn branch_name(branch: &git2::Branch<'_>) -> Result<String, GitError> {
    branch
        .name()
        .map_err(|e| git_err(&e))?
        .map(str::to_owned)
        .ok_or_else(|| GitError("branch name is not valid UTF-8".into()))
}

/// The branch HEAD points at, also on an unborn branch. `None` when detached.
fn current_branch(repo: &Repository) -> Result<Option<String>, GitError> {
    let head = repo.find_reference("HEAD").map_err(|e| git_err(&e))?;
    Ok(head
        .symbolic_target()
        .ok()
        .flatten()
        .and_then(|target| target.strip_prefix("refs/heads/"))
        .map(str::to_owned))
}

/// How many commits of a branch's newest are read for the Branches page.
const RECENT_COMMITS: usize = 3;

/// The newest commits of `branch`, the tip first, following first parents.
fn recent_commits(branch: &git2::Branch<'_>) -> Vec<RecentCommit> {
    let Ok(mut commit) = branch.get().peel_to_commit() else {
        return Vec::new();
    };
    let mut recent = Vec::new();
    loop {
        let short_id = commit
            .as_object()
            .short_id()
            .ok()
            .and_then(|buf| buf.as_str().ok().map(str::to_owned))
            .unwrap_or_else(|| commit.id().to_string().chars().take(7).collect());
        recent.push(RecentCommit {
            short_id,
            subject: commit
                .summary()
                .ok()
                .flatten()
                .unwrap_or_default()
                .to_owned(),
            time: commit.time().seconds(),
        });
        if recent.len() == RECENT_COMMITS {
            break;
        }
        match commit.parent(0) {
            Ok(parent) => commit = parent,
            Err(_) => break,
        }
    }
    recent
}

/// Counts each local branch against the default branch (`branch::default_base`): the
/// default branch itself against its upstream, every other one against the default branch.
/// `upstreams` holds the upstream tip of each entry of `local`, in order.
fn compare_with_base(
    repo: &git2::Repository,
    local: &mut [BranchEntry],
    upstreams: &[Option<git2::Oid>],
    remote: &[BranchEntry],
) {
    let origin_head = repo
        .find_reference("refs/remotes/origin/HEAD")
        .ok()
        .and_then(|reference| {
            reference
                .symbolic_target()
                .ok()
                .flatten()
                .map(str::to_owned)
        })
        .and_then(|target| target.strip_prefix("refs/remotes/").map(str::to_owned));
    let listed: Vec<BranchEntry> = local.iter().chain(remote).cloned().collect();
    let Some(base) = crate::branch::default_base(origin_head.as_deref(), &listed) else {
        return;
    };
    let base_tip = repo
        .revparse_single(&base.compared)
        .ok()
        .and_then(|object| object.peel_to_commit().ok())
        .map(|commit| commit.id());
    for (entry, upstream) in local.iter_mut().zip(upstreams) {
        let (against, label) = if entry.name == base.name {
            (*upstream, entry.upstream.clone())
        } else {
            (base_tip, Some(base.name.clone()))
        };
        let Some(tip) = repo
            .revparse_single(&format!("refs/heads/{}", entry.name))
            .ok()
            .and_then(|object| object.peel_to_commit().ok())
            .map(|commit| commit.id())
        else {
            continue;
        };
        let Some(against) = against else { continue };
        let Ok((ahead, behind)) = repo.graph_ahead_behind(tip, against) else {
            continue;
        };
        entry.ahead = u32::try_from(ahead).unwrap_or(u32::MAX);
        entry.behind = u32::try_from(behind).unwrap_or(u32::MAX);
        entry.compared_with = label;
    }
}

fn tip_author_email(branch: &git2::Branch<'_>) -> Option<String> {
    let commit = branch.get().peel_to_commit().ok()?;
    clean_email(commit.author().email().ok()?)
}

/// An email as the listing shows it: trimmed, without the angle brackets Git
/// prints around it, and `None` when nothing is left.
fn clean_email(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let inner = trimmed
        .strip_prefix('<')
        .and_then(|rest| rest.strip_suffix('>'))
        .unwrap_or(trimmed)
        .trim();
    (!inner.is_empty()).then(|| inner.to_owned())
}

/// The remote and the full name of the remote branch that `branch` tracks, when
/// both `branch.<name>.remote` and `branch.<name>.merge` are set.
fn upstream_of(repo: &Repository, branch: &str) -> Result<Option<(String, String)>, GitError> {
    let config = repo.config().map_err(|e| git_err(&e))?;
    let remote = config.get_string(&format!("branch.{branch}.remote")).ok();
    let merge = config.get_string(&format!("branch.{branch}.merge")).ok();
    Ok(remote.zip(merge))
}

fn remote_names(repo: &Repository) -> Result<Vec<String>, GitError> {
    let names = repo.remotes().map_err(|e| git_err(&e))?;
    Ok(names
        .iter()
        .flatten()
        .flatten()
        .map(str::to_owned)
        .collect())
}

fn has_ref(repo: &Repository, name: &str) -> bool {
    repo.find_reference(name).is_ok()
}

/// The most changed paths a change may list; more than this is `None`, which fails closed.
const MAX_CHANGED_PATHS: usize = 10_000;

/// The tip of local branch `name`; `None` when there is no such branch.
fn local_tip(repo: &Repository, name: &str) -> Result<Option<Oid>, GitError> {
    match repo.find_branch(name, BranchType::Local) {
        Ok(branch) => branch
            .get()
            .peel_to_commit()
            .map(|commit| Some(commit.id()))
            .map_err(|e| git_err(&e)),
        Err(e) if e.code() == ErrorCode::NotFound => Ok(None),
        Err(e) => Err(git_err(&e)),
    }
}

/// The merge base of two commits; `None` when they share no history.
fn optional_merge_base(repo: &Repository, one: Oid, two: Oid) -> Result<Option<Oid>, GitError> {
    match repo.merge_base(one, two) {
        Ok(oid) => Ok(Some(oid)),
        Err(e) if e.code() == ErrorCode::NotFound => Ok(None),
        Err(e) => Err(git_err(&e)),
    }
}

fn open(root: &Path) -> Result<Repository, GitError> {
    Repository::open(root).map_err(|e| git_err(&e))
}

/// git2 writes `index.lock` itself. An existing lock means another git process
/// is writing the index, so fail now rather than wait or race it.
fn check_index_lock(repo: &Repository) -> Result<(), GitError> {
    let lock = repo.path().join("index.lock");
    if lock.exists() {
        return Err(GitError(format!(
            "index is locked ({}); another git process may be running",
            lock.display()
        )));
    }
    Ok(())
}

fn is_tracked(repo: &Repository, path: &str) -> Result<bool, GitError> {
    let index = repo.index().map_err(|e| git_err(&e))?;
    Ok(index.get_path(Path::new(path), 0).is_some())
}

fn find_hunk<'a>(diff: &'a FileDiff, id: &HunkId) -> Result<&'a Hunk, GitError> {
    diff.hunks
        .iter()
        .find(|hunk| hunk.id == *id)
        .ok_or_else(|| GitError(format!("hunk not found or changed: {}", id.0)))
}

/// Indices of every added and removed line of `hunk`.
fn change_indices(hunk: &Hunk) -> Vec<u32> {
    hunk.lines
        .iter()
        .enumerate()
        .filter(|(_, line)| line.kind != gm_schema::LineKind::Context)
        .filter_map(|(i, _)| u32::try_from(i).ok())
        .collect()
}

/// Mode and content of the index entry for `path`. `None` when the path is not
/// in the index. A conflicted path is an error.
fn index_content(
    repo: &Repository,
    index: &git2::Index,
    path: &str,
) -> Result<Option<(u32, Vec<u8>)>, GitError> {
    let p = Path::new(path);
    if (1..=3).any(|stage| index.get_path(p, stage).is_some()) {
        return Err(GitError(format!("path has unresolved conflicts: {path}")));
    }
    let Some(entry) = index.get_path(p, 0) else {
        return Ok(None);
    };
    let blob = repo.find_blob(entry.id).map_err(|e| git_err(&e))?;
    Ok(Some((entry.mode, blob.content().to_vec())))
}

/// The base a stage action works on: the index content, or for a path not in
/// the index, empty content with the working tree file's mode.
fn index_base(
    repo: &Repository,
    index: &git2::Index,
    root: &Path,
    path: &str,
) -> Result<(u32, Vec<u8>), GitError> {
    match index_content(repo, index, path)? {
        Some(found) => Ok(found),
        None => Ok((worktree_mode(root, path)?, Vec::new())),
    }
}

/// Mode and blob id of `path` in HEAD. `None` when HEAD is unborn or the path
/// is not a file in HEAD.
fn head_entry(repo: &Repository, path: &str) -> Result<Option<(u32, Oid)>, GitError> {
    let head = match repo.head() {
        Ok(head) => head,
        Err(e) if e.code() == ErrorCode::UnbornBranch => return Ok(None),
        Err(e) => return Err(git_err(&e)),
    };
    let tree = head.peel_to_tree().map_err(|e| git_err(&e))?;
    let Ok(entry) = tree.get_path(Path::new(path)) else {
        return Ok(None);
    };
    if entry.kind() != Some(ObjectType::Blob) {
        return Ok(None);
    }
    let mode = u32::try_from(entry.filemode())
        .map_err(|_| GitError(format!("unexpected file mode in HEAD: {path}")))?;
    Ok(Some((mode, entry.id())))
}

/// Mode of a working tree file, as git would record it when adding it.
fn worktree_mode(root: &Path, path: &str) -> Result<u32, GitError> {
    let meta = root
        .join(path)
        .symlink_metadata()
        .map_err(|e| GitError(format!("cannot read {path}: {e}")))?;
    if meta.file_type().is_symlink() {
        return Ok(0o120_000);
    }
    Ok(file_mode(&meta))
}

#[cfg(unix)]
fn file_mode(meta: &std::fs::Metadata) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    if meta.permissions().mode() & 0o111 != 0 {
        0o100_755
    } else {
        0o100_644
    }
}

#[cfg(not(unix))]
fn file_mode(_meta: &std::fs::Metadata) -> u32 {
    0o100_644
}

fn change(code: u8) -> Option<Change> {
    match code {
        b'A' => Some(Change::Added),
        b'M' => Some(Change::Modified),
        b'D' => Some(Change::Deleted),
        b'R' => Some(Change::Renamed),
        b'C' => Some(Change::Copied),
        b'T' => Some(Change::TypeChanged),
        _ => None,
    }
}

/// The `<oid> <unix time>` lines of `git show -s --format=%H %ct [%s]`, by oid. A subject after
/// the time is ignored here; `parse_commit_subjects` reads it.
#[must_use]
pub fn parse_commit_times(raw: &[u8]) -> std::collections::HashMap<String, i64> {
    String::from_utf8_lossy(raw)
        .lines()
        .filter_map(|line| {
            let (oid, rest) = line.trim().split_once(' ')?;
            let time = rest.split_whitespace().next()?;
            Some((oid.to_owned(), time.parse().ok()?))
        })
        .collect()
}

/// The subjects of `git show -s --format=%H %ct %s` lines, by oid; a commit without one has
/// no entry.
#[must_use]
pub fn parse_commit_subjects(raw: &[u8]) -> std::collections::HashMap<String, String> {
    String::from_utf8_lossy(raw)
        .lines()
        .filter_map(|line| {
            let mut parts = line.trim().splitn(3, ' ');
            let oid = parts.next()?;
            parts.next()?;
            let subject = parts.next()?.trim();
            (!subject.is_empty()).then(|| (oid.to_owned(), subject.to_owned()))
        })
        .collect()
}

/// Parses `git status --porcelain=v2 -z --branch`. `root` is left empty.
/// Parses `git diff --numstat -z`. A file is `added TAB deleted TAB path NUL`; a rename or
/// copy is `added TAB deleted TAB NUL old NUL new NUL`. A binary file (`-` counts) is left
/// out.
pub fn parse_numstat(raw: &[u8]) -> Vec<LineCounts> {
    let mut fields = raw
        .split(|&byte| byte == 0)
        .filter(|field| !field.is_empty());
    let mut counts = Vec::new();
    while let Some(field) = fields.next() {
        let text = String::from_utf8_lossy(field);
        let mut parts = text.splitn(3, '\t');
        let (Some(added), Some(deleted)) = (parts.next(), parts.next()) else {
            continue;
        };
        let path = match parts.next() {
            Some(path) if !path.is_empty() => path.to_owned(),
            // A rename: the old path, then the new one, each its own field.
            _ => {
                let _old = fields.next();
                match fields.next() {
                    Some(new) => String::from_utf8_lossy(new).into_owned(),
                    None => break,
                }
            }
        };
        if let (Ok(added), Ok(deleted)) = (added.parse(), deleted.parse()) {
            counts.push(LineCounts {
                path,
                added,
                deleted,
            });
        }
    }
    counts
}

pub fn parse_status(raw: &[u8]) -> Result<RepoStatus, GitError> {
    let mut status = RepoStatus::default();
    let mut records = raw.split(|b| *b == 0).filter(|r| !r.is_empty());
    while let Some(record) = records.next() {
        let line = String::from_utf8_lossy(record);
        let bad = || GitError(format!("unexpected status record: {line}"));
        if let Some(header) = line.strip_prefix("# ") {
            parse_header(header, &mut status.branch);
        } else if let Some(path) = line.strip_prefix("? ") {
            status.entries.push(StatusEntry {
                path: path.to_owned(),
                orig_path: None,
                staged: None,
                unstaged: None,
                untracked: true,
                conflicted: false,
                submodule: None,
            });
        } else if line.starts_with("1 ") || line.starts_with("2 ") || line.starts_with("u ") {
            // Fixed fields before the path: 1 has 8, 2 has 9, u has 10.
            let kind = line.as_bytes()[0];
            let fields = match kind {
                b'1' => 8,
                b'2' => 9,
                _ => 10,
            };
            let mut parts = line.splitn(fields + 1, ' ');
            let xy = parts.nth(1).ok_or_else(bad)?.as_bytes();
            // The `<sub>` field follows XY in all three kinds.
            let sub = parts.next().ok_or_else(bad)?;
            let path = parts.nth(fields - 3).ok_or_else(bad)?.to_owned();
            if xy.len() != 2 {
                return Err(bad());
            }
            // A rename's source path is the next NUL-separated record.
            let orig_path = if kind == b'2' {
                Some(String::from_utf8_lossy(records.next().ok_or_else(bad)?).into_owned())
            } else {
                None
            };
            let conflicted = kind == b'u';
            status.entries.push(StatusEntry {
                path,
                orig_path,
                staged: if conflicted { None } else { change(xy[0]) },
                unstaged: if conflicted { None } else { change(xy[1]) },
                untracked: false,
                conflicted,
                submodule: submodule::parse_change(sub),
            });
        }
        // "! " (ignored) records are not requested; anything else is skipped.
    }
    Ok(status)
}

fn parse_header(header: &str, branch: &mut BranchInfo) {
    if let Some(oid) = header.strip_prefix("branch.oid ") {
        branch.oid = (oid != "(initial)").then(|| oid.to_owned());
    } else if let Some(head) = header.strip_prefix("branch.head ") {
        branch.head = (head != "(detached)").then(|| head.to_owned());
    } else if let Some(upstream) = header.strip_prefix("branch.upstream ") {
        branch.upstream = Some(upstream.to_owned());
    } else if let Some(ab) = header.strip_prefix("branch.ab ") {
        let mut it = ab.split(' ');
        branch.ahead = it
            .next()
            .and_then(|a| a.trim_start_matches('+').parse().ok())
            .unwrap_or(0);
        branch.behind = it
            .next()
            .and_then(|b| b.trim_start_matches('-').parse().ok())
            .unwrap_or(0);
    }
}

/// The arguments of the file list: tracked and untracked-not-ignored, tagged with
/// their status letter (`-v`) so a sparse checkout's leftovers can be dropped.
const LIST_FILES: &[&str] = &[
    "ls-files",
    "-z",
    "-v",
    "--cached",
    "--others",
    "--exclude-standard",
];

/// The submodules of `gitlinks` that are checked out: a `.git` sits in them, as a
/// folder or, for a linked worktree, as a file. An uninitialised submodule has an
/// empty folder and is left out.
fn checked_out(root: &Path, gitlinks: &[String]) -> Vec<String> {
    gitlinks
        .iter()
        .filter(|path| root.join(path).join(".git").exists())
        .cloned()
        .collect()
}

/// Everything the reader gives until its end. A read that fails keeps what it had.
fn read_all(mut reader: impl Read) -> Vec<u8> {
    let mut buffer = Vec::new();
    let _ = reader.read_to_end(&mut buffer);
    buffer
}

fn lock(child: &Mutex<Child>) -> MutexGuard<'_, Child> {
    // A poisoned lock still holds the child, which must be stopped and reaped anyway.
    child
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The `git log` child behind a history walk. Dropping the walk stops the
/// child and reaps it.
struct LogStream {
    child: Arc<Mutex<Child>>,
    input: BufReader<ChildStdout>,
}

impl LogStream {
    /// Waits for git once its output has ended; a failed walk is an error.
    fn finish(&self) -> Result<(), GitError> {
        let status = lock(&self.child)
            .wait()
            .map_err(|e| GitError(format!("cannot wait for git: {e}")))?;
        if status.success() {
            Ok(())
        } else {
            Err(GitError(format!("git log failed ({status})")))
        }
    }
}

impl HistoryStream for LogStream {
    fn next_page(&mut self, limit: usize) -> Result<HistoryPage, GitError> {
        let (commits, done) = log_parse::read_page(&mut self.input, limit)?;
        if done {
            self.finish()?;
        }
        Ok(HistoryPage {
            commits,
            done,
            unborn: false,
        })
    }

    fn skip_past(&mut self, oid: &str) -> Result<(), GitError> {
        if log_parse::skip_past(&mut self.input, oid)? {
            return Ok(());
        }
        self.finish()?;
        Err(GitError(format!("commit {oid} is not in the history")))
    }

    fn canceller(&self) -> Canceller {
        let child = Arc::clone(&self.child);
        Arc::new(move || {
            // The child may have exited already; then there is nothing to stop.
            let _ = lock(&child).kill();
        })
    }
}

impl Drop for LogStream {
    fn drop(&mut self) {
        let mut child = lock(&self.child);
        let _ = child.kill();
        let _ = child.wait();
    }
}

/// `path` canonicalized, or as given when it cannot be (a folder that is gone).
fn canonical_or_as_is(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// The config key of a branch's description, after the branch name is checked.
fn description_key(branch: &str) -> Result<String, GitError> {
    if let Some(problem) = branch::name_problem(branch) {
        return Err(GitError(problem.into()));
    }
    Ok(format!("branch.{branch}.description"))
}

fn parse_count(out: &[u8]) -> Result<u32, GitError> {
    String::from_utf8_lossy(out)
        .trim()
        .parse()
        .map_err(|_| GitError("unexpected rev-list output".into()))
}

fn require_commit_id(oid: &str) -> Result<(), GitError> {
    if oid.is_empty() || !oid.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(GitError(format!("not a commit id: {oid:?}")));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use gm_schema::SubmoduleChange;

    use super::*;

    #[test]
    fn commit_subjects_are_read_after_the_time() {
        let raw = b"abc 100 Fix the thing\ndef 200\nghi 300 Two  words\n";
        let subjects = parse_commit_subjects(raw);
        assert_eq!(
            subjects.get("abc").map(String::as_str),
            Some("Fix the thing")
        );
        assert_eq!(subjects.get("def"), None);
        assert_eq!(subjects.get("ghi").map(String::as_str), Some("Two  words"));
        assert_eq!(parse_commit_times(raw).get("abc"), Some(&100));
    }

    #[test]
    fn commit_times_are_read_by_oid_and_a_bad_line_is_skipped() {
        let times = parse_commit_times(b"abc 100\ndef 200\nnonsense\nfff notanumber\n");
        assert_eq!(times.len(), 2);
        assert_eq!(times.get("abc"), Some(&100));
        assert_eq!(times.get("def"), Some(&200));
    }

    #[test]
    fn parses_every_record_kind() {
        let raw = b"# branch.oid abc123\0# branch.head main\0# branch.upstream origin/main\0# branch.ab +2 -1\0\
1 .M N... 100644 100644 100644 aaa bbb src/a.rs\0\
1 A. N... 000000 100644 100644 000 bbb new file.txt\0\
2 R. N... 100644 100644 100644 aaa bbb R100 to.rs\0from.rs\0\
u UU N... 100644 100644 100644 100644 a b c both.rs\0\
? untracked.txt\0";
        let status = parse_status(raw).unwrap();
        assert_eq!(status.branch.head.as_deref(), Some("main"));
        assert_eq!((status.branch.ahead, status.branch.behind), (2, 1));
        assert_eq!(status.entries.len(), 5);
        assert_eq!(status.entries[0].unstaged, Some(Change::Modified));
        assert_eq!(status.entries[0].staged, None);
        assert_eq!(status.entries[1].path, "new file.txt");
        assert_eq!(status.entries[1].staged, Some(Change::Added));
        assert_eq!(status.entries[2].path, "to.rs");
        assert_eq!(status.entries[2].orig_path.as_deref(), Some("from.rs"));
        assert!(status.entries[3].conflicted);
        assert!(status.entries[4].untracked);
    }

    #[test]
    fn detached_and_unborn_heads_have_no_name_or_oid() {
        let status = parse_status(b"# branch.oid (initial)\0# branch.head (detached)\0").unwrap();
        assert_eq!(status.branch.head, None);
        assert_eq!(status.branch.oid, None);
    }

    #[test]
    fn a_truncated_record_is_an_error_not_a_panic() {
        assert!(parse_status(b"1 .M N...\0").is_err());
    }

    #[test]
    fn a_submodule_row_reads_its_three_flags_and_a_file_has_none() {
        let raw = b"# branch.oid abc123\0# branch.head main\0\
1 .M S.MU 160000 160000 160000 1111111111111111111111111111111111111111 2222222222222222222222222222222222222222 sub\0\
1 M. SC.. 160000 160000 160000 aaa bbb libs/other\0\
1 .M S..U 160000 160000 160000 aaa bbb third\0\
2 R. N... 100644 100644 100644 aaa bbb R100 to.rs\0from.rs\0\
1 .M N... 100644 100644 100644 aaa bbb src/a.rs\0";
        let status = parse_status(raw).unwrap();
        assert_eq!(status.entries.len(), 5);
        assert_eq!(status.entries[0].path, "sub");
        assert_eq!(
            status.entries[0].submodule,
            Some(SubmoduleChange {
                commit_changed: false,
                modified: true,
                untracked: true,
            })
        );
        assert_eq!(status.entries[0].unstaged, Some(Change::Modified));
        assert_eq!(status.entries[1].path, "libs/other");
        assert_eq!(status.entries[1].staged, Some(Change::Modified));
        assert_eq!(
            status.entries[1].submodule,
            Some(SubmoduleChange {
                commit_changed: true,
                modified: false,
                untracked: false,
            })
        );
        assert_eq!(
            status.entries[2].submodule,
            Some(SubmoduleChange {
                commit_changed: false,
                modified: false,
                untracked: true,
            })
        );
        assert_eq!(status.entries[3].orig_path.as_deref(), Some("from.rs"));
        assert_eq!(status.entries[3].submodule, None);
        assert_eq!(status.entries[4].path, "src/a.rs");
        assert_eq!(status.entries[4].submodule, None);
        assert_eq!(status.entries[4].unstaged, Some(Change::Modified));
    }

    #[test]
    fn clean_email_strips_the_angle_brackets() {
        assert_eq!(
            clean_email("<ana@example.com>").as_deref(),
            Some("ana@example.com")
        );
        assert_eq!(
            clean_email("  ana@example.com \n").as_deref(),
            Some("ana@example.com")
        );
    }

    #[test]
    fn a_clean_merge_tree_answer_is_its_first_token() {
        assert_eq!(
            parse_merge_tree(b"b736e46\0", false),
            Ok(TreeMerge::Clean {
                tree: "b736e46".into()
            })
        );
    }

    #[test]
    fn a_conflicted_merge_tree_answer_lists_the_files_before_the_empty_token() {
        let raw = b"5356250\0f.txt\0g.txt\0\x001\0f.txt\0Auto-merging f.txt\n\0\
1\0f.txt\0CONFLICT (content)\0CONFLICT (content): Merge conflict in f.txt\n\0";
        assert_eq!(
            parse_merge_tree(raw, true),
            Ok(TreeMerge::Conflict {
                paths: vec!["f.txt".into(), "g.txt".into()]
            })
        );
    }

    #[test]
    fn a_merge_tree_answer_without_a_tree_or_an_end_is_an_error() {
        assert!(parse_merge_tree(b"", false).is_err());
        assert!(parse_merge_tree(b"\0", true).is_err());
        assert!(parse_merge_tree(b"tree\0f.txt", true).is_err());
    }

    #[test]
    fn only_a_nul_in_the_first_8000_bytes_makes_content_binary() {
        assert!(looks_binary(b"ab\0cd"));
        let mut late = vec![b'a'; 8000];
        late.push(0);
        assert!(!looks_binary(&late));
        assert!(looks_binary(&[b'a', 0]));
    }

    #[test]
    fn clean_email_gives_none_for_nothing() {
        assert_eq!(clean_email(""), None);
        assert_eq!(clean_email(" \n"), None);
        assert_eq!(clean_email("<>"), None);
        assert_eq!(clean_email("< >"), None);
    }
}

#[cfg(test)]
mod changed_paths_limit_tests {
    use super::*;

    fn git(dir: &Path, args: &[&str]) {
        let status = Command::new("git")
            .args([
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@t",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(args)
            .current_dir(dir)
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?} failed");
    }

    #[test]
    fn more_changed_paths_than_the_limit_is_none_and_at_the_limit_is_listed() {
        let dir = tempfile::tempdir().unwrap();
        git(dir.path(), &["init", "-q", "-b", "main"]);
        for name in ["a.txt", "b.txt", "c.txt"] {
            std::fs::write(dir.path().join(name), "one\n").unwrap();
        }
        git(dir.path(), &["add", "."]);
        git(dir.path(), &["commit", "-q", "-m", "init"]);
        git(dir.path(), &["checkout", "-q", "-b", "feat"]);
        for name in ["a.txt", "b.txt", "c.txt"] {
            std::fs::write(dir.path().join(name), "two\n").unwrap();
        }
        git(dir.path(), &["commit", "-q", "-am", "change"]);
        let adapter = SubprocessGit::default();
        let from = adapter.resolve_commit(dir.path(), "main").unwrap();
        let to = adapter.resolve_commit(dir.path(), "feat").unwrap();
        assert_eq!(
            adapter
                .changed_paths_within(dir.path(), &from, &to, 2)
                .unwrap(),
            None
        );
        assert_eq!(
            adapter
                .changed_paths_within(dir.path(), &from, &to, 3)
                .unwrap(),
            Some(vec![
                "a.txt".to_owned(),
                "b.txt".to_owned(),
                "c.txt".to_owned()
            ])
        );
    }
}

/// How many files of a range's diff have their hunks tagged with the commit that wrote them:
/// one `git blame` each, so a very large range stays quick to open.
const HUNK_COMMIT_FILES: usize = 100;
