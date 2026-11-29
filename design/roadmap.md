# Roadmap

The order of the work. Status marks: **(done)** in the code and verified; **(to do)** not started; no mark = future slice. The order prioritizes reaching something the author uses daily and that already shows a differentiator. The documentation in docs/ is the desired state; this file orders the work toward it, and `make docs-status` lists what the docs still mark as planned.

Last updated: 2026-11-28 (slice D: the app is dehydrated to its Git client and workspace, D275; the slices of the removed areas are gone from this file and are mapped in `design/history.md`).

## Order criteria

1. Technical risk first (spikes), before building on top of it.
2. Each slice is vertical and usable on its own.
3. Since D275 the work is the Git client and workspaces, polished until each part is excellent on its own. Agent features come back only through new decisions, on new machinery.

## Slice D: dehydrate the app (done 2026-11-28; D275)

The author asked to remove everything that is not the Git client or workspaces, so the base can be polished first. Removed: stacks and restack, threads, labels, memories, contexts, provenance, the Inbox, local review and scorecards, workflows, Lua scripts, extensions and hook conversion, code health, the MCP server and the agent plugins (the `ai` submodule), with their docs pages, design files, subcommands, terminal companion screens and the dependencies only they used (`mlua`, `rusqlite`, `pulldown-cmark`). The last commit with all of it is `fd24a70`, tagged `archive/pre-dehydrate`; `design/history.md` maps each area to its paths, first commit and decisions.

Known gaps:

- The slices below still describe, as history, parts that were removed, and UI smoke scenarios that no longer exist (D276) (the restack site of the resolver, the companion's threads, review and agent screens). Their text is not rewritten.

## Slice 0: spikes and skeleton (done)

Goal: validate what could invalidate the design.

**Scope**

- Spike A (dropped by the author on 2026-10-16): virtualized list in GPUI with 100,000 rows.
- Spike B (done): editable text in GPUI, for the resolver's result panel. Libraries and licenses evaluated. Verdict in Q7.
- Spike C (done): in-memory rebase with libgit2 (coverage) and `git merge-tree --write-tree`, compared with gitoxide. Verdict in Q6.
- Spike D (done, no fsmonitor verdict): status in a massive repository through a subprocess with fsmonitor. Findings in `FINDINGS.md` of the d-status spike (git history, 7932c61).
- Skeleton (done): Cargo workspace with `gm-schema`, `gm-core`, `gm-ui` and `gm-mcp`; GPUI window; open a repository; minimal operation log; base property tests.

**Done when:** the app opens a large repository and lists its changes without freezing. The spike verdicts are recorded in design/decisions.md (Q6, Q7).

**Known gaps:**

- fsmonitor could not be measured on this Git build, so Spike D has no verdict.

## Slice 1: Working Copy and commit (done)

**Scope**

- File list with tri-state checkbox, filter and grouping by directory (done).
- Unified diff (histogram), stage per file, hunk and line, with a warning for a −/+ pair (done).
- Commit composer and commit (done).
- Keyboard shortcuts: navigation, stage, filter, refresh and focus (done).

**Done when:** it replaces `git add -p` plus `git commit` in daily use. The code is complete; the author's daily use is the test.

**Known gaps:** none recorded.

## Slice 1b: the basics still missing, before the differentiators (done)

Review of 2026-10-16. With the Working Copy ready, three things are still missing before the app can replace a Git client day to day. They come before slice 2, in this order: command log, branch switch, project switch. The log comes first so the other two operations show up in it.

**Scope**

1. **Git command log** (done).
   - Logs only side-effecting operations (D28): stage, unstage, commit and checkout. Reads are not logged.
   - Each `git` run is a structured entry: program, directory, arguments, exit code, duration, stdout and stderr. The last 1,000 are kept in memory, never in the repository.
   - A status bar button opens a read-only panel: newest at the bottom, failures highlighted, output expandable.
   - Stage, unstage and commit now run the `git` executable (D26 revised), so commit runs Git's native hooks (D18). Per-line staging (D24) also uses Git commands.
   - Restack changes refs; logging it belongs to slice 5. This is not the engine's operation log (D14, design/architecture.md), which records what was requested and by whom.
2. **Switch branch** (done). `ListBranches` and `Checkout { branch }` commands. A selector in the status bar or header lists local and remote branches with a filter. A remote branch with no local copy creates a tracking branch. If Git refuses a checkout on a dirty working copy, its error shows in the panel and a notification appears. There is no hidden autostash (Q2, Q11).
3. **Switch project** (done). Native folder picker and a recent list, stored in the app's data directory, never in the repository (docs/concepts/principles.md). Switching explicitly discards the current state (selection, diff, commit draft). One repository per window in v1.
4. **Welcome screen** (done). Shown when no project is open: first run, no command-line argument, current directory not a repository, and no recent that still exists. It has the logo, one sentence about the app, an "Open a repository" action, the recent list (missing entries drop out) and the shortcut hint. Opening a repository switches the screen with no restart. A folder that is not a repository shows the error on the screen. Repository-only actions are hidden, not disabled. Strings are in English; the icon comes from `assets/icons/`, in the theme colors (design/visual-identity.md). There is no keyboard shortcut to open.
5. **Design sidebar** (done, with placeholders). Left column, as in the canvas: "Workspace" (Working Copy with a file count; History, Stashes, Local review and Reflog are placeholders), a "By stack" / "By name" switch, and the branch tree.
   - "By name" is real: branches grouped by prefix. Clicking one checks it out. The current branch gets the HEAD badge.
   - "By stack" shows "No stacks yet" and lists all local branches under "No stack" until slice 4.
   - Top bar: the repository name, with `branch · path` below. Fetch, Pull, Push with lease and Restack sit on the right, disabled with "Not available yet" until the engine has them. Fetch, Pull and Push with lease work now (slice 1d). Restack has no counter until the stack model exists. No search in the top bar, by decision of this slice.

**Done when:** switching project and branch works without leaving the app. Every Git command run can be inspected in the panel. Opening the app with no project shows a screen that explains what to do, not an empty window.

**Known gaps:**

- The native folder picker was tested only up to opening it, because the dialog needs a display.
- Missing from the design: stack indicators (`restack N`, `↑N`, amber dot, PR), the scoped status bar, fsmonitor, the operation log and MCP.

## Slice 1c: simple Working Copy, context menus and command palette (done, except the commit and stash menus)

Requested by the author on 2026-10-16, from two new canvas boards (branch context menu; command palette). It comes before slice 2 gets an interface, because slice 2's composer and chips live on this simplified screen.

**Scope**

1. **Simplified Working Copy** (done). `DiscardHunk` was added. Discard on the Staged side is refused.
   - Header "Working Copy" with the count ("6 changed"). A flat list, one row per file: state letter (M, A, D, ?) and full path. No filter, count or per-row checkbox.
   - Composer at the bottom: message box and a "Commit on <branch>" button.
   - Diff header with the path and a `+5 −1` summary. No extra button bar.
   - Stage and unstage work as in the reference clients (decided by the author on 2026-10-16):
     - A "Staged | Unstaged" selector at the top of the diff picks the side to view.
     - A summary under the header ("2 chunks, 3 insertions, 4 deletions").
     - Each hunk header has "Discard Chunk" (asks for confirmation) and "Stage Chunk" ("Unstage Chunk" on the staged side). Per-line staging (D24) stays, through the gutter.
     - Space and the file's menu stage or unstage the whole file. A file with anything staged gets a discreet mark. "Read" stays a separate axis (D23).
2. **Action registry** (done). Prerequisite for items 3 and 4. Per-line staging (D24) stays outside it. Each action has a stable id, a title, a shortcut, typed arguments (branch, file) and an "enabled now?" check that gives the reason when it is not. Keys, menus and the palette read the same registry. Actions the engine does not support are disabled with "not available yet". Running an action dispatches the same `CommandKind` as before, with `Actor::Human`.
3. **Context menus** (done for branch and file; commit and stash still to do). Right-click on a sidebar branch or a file in the list. `shift-F10` opens the selected file's menu; `Esc` closes it. Items come from the registry, with separators per group. A disabled item shows its reason in place of the shortcut. Destructive items are red and ask for confirmation.
   - Branch menu: Checkout, New child branch, Create worktree, Restack this stack, Push with lease, Copy branch name, Rename, Delete. Only Checkout, Copy branch name and Create worktree run.
   - File menu: Stage file, Unstage file, Discard changes, Copy file path, Reveal in file manager. Discard changes is disabled, because the engine only discards hunks (`DiscardHunk`).
   - Design shortcuts: Checkout Enter, New child branch ⌘B, Create worktree ⌥⌘W, Restack ⇧⌘R, Push with lease ⇧⌘P, Copy branch name ⌥⌘C, Rename F2, Delete ⌫. Only ⌥⌘C runs, on the current branch.
4. **Command palette** (done; `⌘K` on macOS not yet tested there). `Ctrl+K` opens it, with fuzzy search over the sections "Actions", "Worktrees" and "Branches". A section appears only when it has results; branches appear only after typing. Matches are highlighted, with a result count. Arrows move, Enter runs, Tab picks the action's argument (branch or file), and Esc backs out or closes. The list is virtualized, and disabled actions show their reason. It runs through the same path as keys and menus (`run_action`, `Actor::Human`). Sorting runs off the UI thread, and only the newest query's results show.
5. **Worktrees** (decided 2026-10-17, D31; in sub-slices). Patterns and out-of-scope items are in D31 (design/decisions.md). Each sub-slice enables only its own actions; the rest show "Not available yet".
   - **W1, listing** (done). Lists each worktree's path, branch or detached HEAD, lock state, prunable and bare status. The main checkout is first. The list comes with every status refresh and with `ListWorktrees`.
   - **W2, sidebar section** (done). A "Worktrees" section under the branch tree, with "here" and "missing" badges and a color from a hash of the name. No agent badge (Q12). The worktree registry is watched, so a worktree added or removed from the CLI updates the section.
   - **W3, create** (done). A dialog with three modes: existing branch, new branch from a commit, detached HEAD. The folder defaults to `../<repo>-<branch>`. It must not exist; that refusal is ours, with Git's wording. Git's error shows in the dialog. The command runs in the engine, off the UI thread.
   - **W4, open** (done). Double-click opens the worktree in its own window, which is another process of this program started in that folder. A missing folder warns in the status bar. When a branch is used by another worktree, the dialog offers "Open that worktree".
   - **W5, remove with checks** (done). The row menu has Open, Reveal, Copy path and Remove worktree (red). The dialog runs `InspectWorktree`, a read-only check of what removal would lose or refuse.
     - Blocks that force can override: dirty (staged, unstaged or untracked); locked (with Git's reason); commits that no other local or remote branch has, or that are ahead of upstream (the larger count).
     - Blocks that force cannot override: main checkout, current window, missing folder.
     - With force, the user ticks a confirmation box instead of typing the name (changed 2026-10-17, see D31). The engine re-checks and runs `git worktree remove` (`--force`, or twice for a locked worktree). Never `rm -rf`. Only `Actor::Human`.
   - **W6, lock and clean** (done). The row menu has Lock or Unlock, and Prune Worktrees on a missing-folder row. Cleaning runs Git's dry run and shows each record with Git's reason. The prune runs only on that same list and refuses if it changed. Folders are not touched, and locked worktrees are skipped, as Git does. The sidebar shows a "locked" badge.
   - **W7, agent path** (`Actor::Agent`): not in this slice. It goes to slice 7 (MCP), per Q12.
   - **W8, branch menu variant** (done). A branch checked out in a linked worktree gets: Open Worktree, Reveal Worktree in File Manager, Copy Worktree Path, New Child Branch, Restack This Stack and Remove Worktree (red), with the rules of W4 to W6. The main checkout keeps the normal menu.
   - **W9, shell commands** (done, D172; checked with real Git in `crates/gm-core/tests/worktree_cli_real_git.rs` and through the binary in `crates/gitmaster/tests/worktree_cli.rs`). `gitmaster worktree list|branches|path|add|remove|include`, with `.worktreeinclude` shared by symbolic link or reflink. The author's tmux scripts call it; nothing in the app changes. Known gaps: no `prune` or `lock` from the shell; the worktree dialog does not read `gitmaster.worktree.root` or `.worktreeinclude`; a Windows build has no links.
6. **Automatic refresh, no refresh button** (done; design confirmed by the author on 2026-10-16). The button left the top bar. "Refresh" stays in the registry and on `r`.
   - Premise: the screen never goes stale, and the user never has to ask.
   - Triggers: the window regains focus; changes in `.git` (HEAD, index, refs, `packed-refs`, `MERGE_HEAD` and similar), watched non-recursively; changes in the working tree, watched recursively, skipping what `.gitignore` ignores and `.git`.
   - A debounce of about 150 ms. Never two status calls in flight. The app's own writes do not trigger a second refresh.
   - If the system refuses the watch (inotify limit) or the tree is too large, the app refreshes on focus only, and the status bar says so once. Do not enable `core.fsmonitor` or `untrackedCache` without consent.
   - It never writes to the repository. Status runs off the UI thread, and the indicator shows only past about 300 ms.

**Done when:** the Working Copy is in the simplified design. Every action on screen exists in the registry and is reachable by key, context menu and palette. A disabled action says why.

**Known gaps:**

- Items 1 and 2: none recorded.
- Item 3:
  - Commit and stash have no menus yet.
  - The branch menu does not open from the keyboard and does not close with `Esc`. Enter on checkout has no keyboard target. The menu key uses the pointer position, not the row's.
  - The Discard confirmation is not exercised while the item is disabled. Reveal is not in the smoke test, and it offers the path even when the file is gone.
- Item 4:
  - Chunk actions show as disabled with "Pick a chunk in the diff first.", because they run from the diff panel.
  - The file list updates only on the next status event.
  - The smoke test covers only the keyboard. Highlighting is greedy, so with repeated letters it can mark a less obvious one.
- Item 5:
  - W1: the newline-separated fallback is covered only by parser tests. A worktree removed by hand shows as `prunable` only on the next refresh.
  - W2: the section does not scroll, so six rows show. Lock and unlock from the CLI appear on the next refresh, and so does a folder removed by hand. Bare worktrees do not appear. The color comes from the hash; the lane rule of D25 does not exist yet. "here" may miss a symlinked path.
  - W3: `gitmaster.worktree.root` is not read yet, so the suggested folder is always a sibling of the repository. The new-branch and detached modes have no smoke coverage. Sparse checkout, stack parent and the `post-worktree-add` hook are out of scope (not in D31).
  - W4: no smoke coverage; checked by hand. The new window is a separate process, because each window has its own engine. No palette action opens a worktree.
  - W5: "also delete the branch" and "undo" are not built. Open review comments and ignored-file sizes are not computed, so ignored files are deleted with no size warning. The current-window check resolves symlinks, but the registry compares text. The dialog has one field and no branch list.
  - W6: Lock sends an empty reason. The clean dialog does not close with `Escape`. "Prune Worktrees" in the palette opens the dialog with no target. The list shows the record name (`repo-gone`), not the path. Cleaning does not count the locked records Git skipped.
  - W8: there is no "Open in terminal" (no terminal integration). No registry shortcuts exist, so ⇧⌘C and ⌘⌫ do not show. The top bar's branch menu lacks the variant, and the palette does not list it.
- Item 6:
  - External edits within 150 ms after an app write may be missed. One extra refresh happens on open.
  - macOS (FSEvents) and trees near the 5,000-directory cap are untested.

## Slice 1d: the basics still missing from daily use (done, with gaps)

Requested by the author on 2026-10-19. Decisions D54 to D59 in design/decisions.md. Nothing here was seen in a window, because there was no display. The UI is covered by unit tests of the pure models, and the engine by tests with real Git. `scripts/ui-smoke.sh` did not run (`xdotool` and `scrot` are missing), and no smoke scenario was written.

**Scope**

1. **Copy from the commit panel** (done, D58).
2. **Create and delete branch** (done, D55). Local branches only.
3. **Worktrees** (done, D59). The branch field suggests local branches (up to 8). Branches already used in another worktree are not marked. The palette lists worktrees to remove, lock and unlock. The sidebar section has "+" and "×".
4. **Resizable sidebar** (done, D57).
5. **Delete merged branches** (done, D56), from the palette ("Delete Merged Branches…").
6. **Fetch, Pull and Push with lease** (done, D54).

**Done when:** the author's five complaints work in the real window: copy; create and delete branch and worktree; resize the sidebar; delete merged branches; Fetch, Pull and Push. Still to check by hand.

**Known gaps:**

- Item 1: file paths are not selectable or copyable. Selection is per area, so selecting in one field does not clear another's highlight. Esc in a focused area sends `Cancel` to the `TextArea` (not checked in a window). Drag, double- and triple-click selection and Ctrl/Cmd+C are untested, because the UI crate has no GPUI test harness.
- Item 2: the ⌫ registry action is not bound to a key. "is not fully merged" is recognized by text, with `LC_ALL=C`. The delete dialog is the only confirmation.
- Item 3: "New Worktree…" has no shortcut. Only the branch field suggests, not the commit field. Lock still sends an empty reason. The section still cuts off at six rows.
- Item 4: windows narrower than about 500 px still zero the main area, because there is no minimum window size.
- Item 5: squash and rebase merges are not detected. The preview shows at most 15 lines and says how many are left, since the dialog does not scroll. If re-reading status fails after a delete, the report is lost.
- Item 6: no timeout or cancel, so a stuck fetch holds the remote slot until Git finishes. `GIT_TERMINAL_PROMPT=0` does not stop the `ssh` password prompt when the app is started from a terminal. A status read that fails after the operation is silently ignored. No smoke scenario covers the buttons.

## Slice 1e: the basics still missing (done, with gaps)

The author's request of 2026-10-22, before H5: close what a Git client needs day to day and is still a placeholder. Decisions D93 to D97 in `design/decisions.md`. Order: B1, B2, B3, B4; each sub-slice is usable alone and enables only its own actions in the registry. No smoke scenario in this slice (D88).

- **B1, discard a file's changes** (done 2026-10-22, D93; only the Discard Changes path of a modified file was seen in a window). Enables `file.discard` ("Discard Changes"), disabled until now.
  - A tracked file goes back to the index content (`git restore --worktree`); what is staged stays. An untracked file is deleted. A second action, "Discard All Changes", also discards what is staged (`git restore --source=HEAD --staged --worktree`); for a new staged file it removes it from the index and the disk.
  - Command `DiscardFile { path, include_staged }` in `gm-schema`; `GitPort::discard_file`; human only; recorded in the command log (D28). No safety net: the loss is final, so the confirmation lists what goes away (D87).
  - Done when: real-Git tests (modified, deleted, new untracked, new staged, staged plus unstaged, binary, path with spaces and Unicode, a path outside the working copy refused, agent refused); rule and plan in the registry; confirmation dialog with the summary; file menu and palette.
  - Known gaps: not seen in a window: Cancel, Escape, the Discard All Changes mode, Git's error in the dialog and the palette (the rule and the summary have unit tests); no smoke scenario (D88); no safety net (D93); a `git add -N` (intent-to-add) file is removed from the index and the disk, not restored; the dialog shows an untracked folder by its status path (`dir/`); "Discard Changes" on a file that is only staged is disabled (use Discard All Changes).
- **B2, Stashes** (done 2026-10-22, D94; seen in a window in the light theme, not the dark). The sidebar's "Stashes" page.
  - List (`stash@{n}`, message, source branch, time), detail with files and a read-only diff (reuses the history panel, H3 and H4), create (with a message; option to include untracked files), apply, pop and drop, with context menu and palette. Applying with a conflict shows Git's error and does not try to resolve it (Q11).
  - Done when: real-Git tests for each action, including `-u`, the index, a conflict on apply and a numbered stash after a drop; the list refreshes by itself through the watcher (`refs/stash`).
  - Known gaps: the untracked files of a stash (third parent) are not in the file list or the diffs; the check against an old list and the execution are not atomic (a tiny window); the sidebar count does not update while the page is closed; Cancel, Escape and Enter in the dialogs, apply and pop from the context menu, the pop conflict that keeps the stash and the dark theme were not seen in a window; no smoke scenario (D88); apply runs without `--index` (the stash's staged state comes back unstaged); the palette lists stashes only after the page was opened once; the grep test `git_is_killed_when_the_result_is_full_not_waited_for` is flaky inside the full suite (passes alone).
- **B3, Reflog** (done 2026-10-22, D95; seen in a window in both themes). The sidebar's "Reflog" page.
  - Paged list of HEAD (`git reflog`) with index, action (checkout, commit, reset, rebase...), short hash and time; detail and diff through the history panel. Actions: create a branch from the entry and check it out (detached). No `reset --hard` on this screen.
  - Done when: real-Git tests (commit, checkout, reset, rebase, amend); cursor paging like H2.
  - Known gaps: a refresh on a status event re-reads only the first page (200), so later pages come back when you scroll; the `time` of a commit entry is the commit date, not the write date (that is how Git records it); the palette lists "Check Out Commit (Detached)" and "New Branch From Commit…" disabled, because there is no commit picker; the success notice of the detached checkout, the hint of the disabled buttons, Escape and Enter in the error dialog and the palette were not seen in a window; only HEAD's reflog (not other branches'); no smoke scenario (D88); a commit subject with U+001F is cut on read.
- **B4, local review without MCP** (done 2026-10-22, D96 and D97; Q3 resolved: `.git/gitmaster/review.db`; only the Working Copy diff in the first version). Steps: B4a, anchors and storage; B4b, snapshots and engine commands; B4c, comments in the Working Copy diff; B4d, the Local review page and Before/After.
  - Inline comments in the diff, states `open` and `resolved` (the agent's `handled` comes with slice 7), anchors that never guess (exact text once; otherwise `outdated`), a working tree snapshot at the moment of the comment (D97), a Before/After selector. The MCP tools stay for slice 7.
  - Done when: anchor and states in a pure module with property tests; real-Git tests of the snapshot (touching neither public refs nor the working tree).
  - Known gaps: the Before/After selector marks no line: with the anchor found exactly once both sides have the same text, and an outdated comment has no "after" (D97 forbids re-anchoring by approximation); what really changed comes with the agent's "after" snapshot in slice 7; only the Working Copy diff (the commit diff comes later), commenting only on the unstaged side, and on the staged side the cards anchor by the index's line numbers; the margin marker is a dot (there is no balloon icon in `assets/icons`); the palette lists the comment actions disabled (there is no comment picker); a snapshot that fails is silent (the comment is left without a snapshot); resolving as a human takes no "after" snapshot; the cost of the snapshot's `git add -A` was not measured in release and a split index (`core.splitIndex`) was not checked; not seen in a window: the "Comments outside the changed lines" strip, Escape in the composer, the engine's refusal in the composer, saving an edit from the page, the split layout on the page and the keyboard-only paths. The composer returns focus to the diff when it closes; the other dialogs (discard file, stash, branch, worktree, merge, workflow, message) still return focus to the file list, which only matters when they are opened from the palette with the focus in the diff.

## Slice 1f: move a file to a branch or a worktree (M1 to M3 and M5 to M7 built; M4 not done; nothing seen in a window)

Requested by the author on 2026-10-23. Decision D109 in `design/decisions.md`; the undo that this slice prepares is Q24. The behavior is in `docs/guide/working-copy.md` ("Move a file to a branch or a worktree"), marked `Planned`.

**Scope**

1. **M1, engine core** (done 2026-10-23, with gaps). `GitPort` methods: snapshot of given paths (generalises `snapshot_worktree`), tree merge (`merge-tree --write-tree`), `commit-tree`, `update-ref` with the old value, a per-file three-way merge (`merge-file -p`) and an atomic write into another worktree, discard of paths with the check against the snapshot (D93), the safety ref `refs/gitmaster/move/<id>`, and the Git version read (floor 2.38, only for this feature). Command `PreviewMoveChanges` (read) with its blockers. Pure module `move_changes.rs` for the rules (blockers, names, step order). Done when: real-Git tests (new, modified, deleted, renamed, binary, untracked; clean merge and conflict; branch checked out elsewhere; a race on `update-ref`; a target file that changed after the read; a failure injected after the write proves nothing is lost and the ref stays).
   Known gaps of M1: `PreviewMoveChanges` is wired in the engine, but `MoveChanges` and the safety ref `refs/gitmaster/move/<id>` come with M2 and M3; the per-file write into another worktree (atomic rename) is M2; an unborn HEAD (no commit yet), a directory at the target path or a file where a parent folder is needed make the preview fail as an operation error, not as a blocker; each preview writes an unreferenced snapshot commit (cheap, collected by `git gc`; its cost in a large repository was not measured in release); `safe_relative` refuses any path with a backslash; the move snapshot is not in the command log, the review snapshot still is; `merge_trees` takes any revision and resolves it to a commit first. Nothing was seen in a window and no smoke scenario ran.
2. **M2, move to an existing worktree** (done 2026-10-23; `MoveChanges`, logged, human only), including a dirty target. Known gaps: the equal-oid path of the safety ref (two snapshots of identical content in the same second) is not forced by a test; a failure in the cleanup of the source after the target holds the change is reported as an error that says so; nothing was seen in a window.
3. **M3, move to an existing or new branch** (done 2026-10-23), with the commit message. Known gaps: a new untracked folder is one entry in the status, so it is refused as a folder (`IsFolder`) and its files move one at a time; the commit runs no Git hooks (D109).
4. **M4, spike of drag in GPUI, measured in a release build.** It can run in parallel with M1 to M3. It checks auto-scroll of the sidebar during a drag, dropping on a virtualized row, and the cost of the drag ghost. If it fails the bar of "smooth and fast", the gesture degrades to the menu and palette, it does not ship slow. **Not done:** no spike was measured. M5 and M6 were built on the GPUI API without it, so the release-build check is still owed before the gesture ships.
5. **M5, drag and drop UI** (built 2026-10-23, with gaps). Pure model in `crates/gm-ui/src/move_file.rs` (answers, hover check, popover, notice, drag poll), a drag source on each Working Copy file row, drop zones on branch rows, worktree rows and the Local header, the 50 ms drag poll that asks Git after the 150 ms rest and ends a drag gpui no longer carries, the message popover, and the status bar notice with **Open Worktree**. Known gaps: nothing seen in a window and the drag was not tried by hand, so the threshold, the hover timing and the styles are untested; the hint is in the status bar and the ghost shows only the file name; the popover opens beside the sidebar, not on its row; Esc ends the app's drag state but gpui keeps its own drag until the mouse is released (the drop then does nothing); the preview has no cancel in the engine, so a superseded answer runs to its end and is dropped; a drop from the palette has no preview yet, so it goes ahead while checking; the Git 2.38 floor is known only after a preview reports it; the **Open Worktree** button is refused with "This worktree is not listed." until the worktree list holds the new worktree.
6. **M6, creation targets** (built 2026-10-23, with gaps): drop on the Worktrees header (its `+` is inside it) opens New Worktree in the new-branch mode and moves the file into the worktree it creates; drop on the Local header or a prefix group opens the branch popover with the name. Known gaps: the chained move uses the folder path as typed, so a relative path fails with `WorktreeNotFound`; the Branches header is a target only in the **By name** view, since **By stack** has no Local header; a worktree created from the dialog is moved to at once, with no confirmation of the dialog.
7. **M7, palette, file menu and keyboard** (built 2026-10-23, with gaps): `Move File to Branch…` and `Move File to Worktree…` in the file menu after View File and in the palette (the file is the selected row; Tab picks the target), with no default shortcut. The menu item opens the palette's target step. Known gaps: the actions are not refused for an old Git until a preview says so; the markers of `docs/` were updated for what the code paths cover, and the parts not done keep a `Planned` marker (the hint beside the row, the popover on its row, the By stack header); `make check` was run for the code and docs, not for a window.

**Out of this slice:** Undo (Q24), multiple selection, moving by hunk or the staged side only, carrying the staged state, agents and workflows (Q12).

## Slice 3: history and branches (by-name view) (in progress: H1 to H5 done, with H4b-A, H4b-B and H4c)

**Next step (author's decision, 2026-11-01):** the order is (1) **resolving a restack conflict** (slice 5, sub-slice 5f; done), (2) **WF3** (slice 3w, sub-slices in D155; done), (3) ~~N5~~, removed by the author on 2026-11-02 (D163); then (4) **WF4** (author, 2026-11-02; sub-slices in D164; done), then (5) **`transform.conflict_hunk`** (author, 2026-11-02; D168). H6 is done in slice 4c; H7 and H8 stay postponed. The "How to continue" note below is from 2026-10-25 and describes N5 as it was then.

### How to continue (end of the 2026-10-25 session)

**Where the code is.** Everything is on the working branch of the session. Before this session: H5 (lane graph), spikes S-A to S-C, N1 to N3. This session added N4 (syntax highlighting, D111). The agent did not see any of it in a window, because the container has no display. `make lint`, `make docs` and `cargo test --workspace` are the checks; there are no new smoke scenarios (D88).

**Next work (superseded: N5 was removed by D163 on 2026-11-02): N5, symbols and the single box.** It reuses the tree-sitter of N4 and the proposals of D92: definitions by tree walk where the language allows it (Rust, Python, Go) and by query for TypeScript and JavaScript, an index in `.git/gitmaster/symbols.db` keyed by blob, language and query version, and the single search box of D50. D45 stays Proposed for the symbol index: confirm it with the author, and agree the "Done when" of N5 in `design/code-navigation.md`, before writing code.

**Owed after N4:**

- Look at the colors in a window, in both themes, on real files of each language, and tune the queries in `crates/gm-core/queries/` where a role looks wrong. A change there is a change of product: keep the tests of `syntax.rs` green and add a sample for a fix.
- Measure the binary growth and the build on macOS (`measure.sh` of the nav-b-treesitter spike, git history, 7932c61).

**Minor pending items, by value** (all details are in the known gaps of each sub-slice):

- Quick Open: the list of new files (`--others`) takes about 0.75 s on 100,000 files. A two-phase list (tracked files first, new ones after) fixes it. It is reread only when Quick Open opens.
- Search: a case-insensitive match on a character whose lowercase has another byte length (U+212A KELVIN SIGN folds to ASCII `k`) puts the mark at the wrong byte offsets; the property test `grep::tests::a_shaped_line_is_valid_text_with_marks_inside_it` finds it now and then (seen 2026-11-01). Not fixed.
- Search: no streaming and no progress. Clearing the box does not cancel the running Git. Measure `--threads` for `git grep` on macOS (D91).
- Try on macOS: Quick Open, Code and Search (none has been seen in a window). Run `measure.sh` and `run.sh` of S-B.
- Code: the viewer has no text selection and no line wrap. The tree has no keyboard support. "View file" from the commit waits for N6.

**Preparing a new session** (the cloud container starts clean): `rustup update stable` (`rust-toolchain.toml` asks for the newest stable; the container came with a version that is too old), `~/.cargo/bin` first on `PATH`, `apt-get update && apt-get install libxcb1-dev libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libfontconfig-dev pkg-config` (to link `gm-ui`), then `make lint` and `cargo test --workspace`. The spike corpora (`~/.cache/gm-smoke`) do not survive. `fetch-corpora.sh` of the nav-b-treesitter spike (git history, 7932c61) downloads the repositories, and `FINDINGS.md` says how to redo the rest. Files the editor reformats (`cargo fmt`) change lines: if a script's text replacement does not match, reread the file.

Order set by the author on 2026-10-16: this slice, together with the diff view (below), is the next work after finishing 1c (including automatic refresh) and the slice 2 UI. The author's decisions of 2026-10-17 are in D32 to D37 (design/decisions.md). The slice is split into sub-slices H1 to H8, each with its own done-when. Reading history uses `git log` as a subprocess, without writing a commit-graph (D32).

### H1: real commit list (done)

- HEAD's first 200 commits, flat, in 48 px rows: ref chips (HEAD, branches, tags), subject, short hash and relative time.
- HEAD with no commits shows a message instead of an empty list.
- A "Show History" action in the action registry opens the page from the sidebar. Read command, not logged (D28, D33).

Done when: the page matches real Git for linear repos, merges, root commits, HEAD with no commits, detached HEAD and Unicode subjects, and the UI smoke passes in both themes.

Known gaps:

- Ref chips cannot tell local refs from remote ones (`%D` does not say).
- The list refreshes only when the page opens (H2). No paging beyond 200, no selection, no keyboard shortcut for "Show History".
- The list uses Git's default date order, not `--topo-order` (H5). Relative time uses the author date.

### H2: paging and refresh (done)

- Pages of 200 commits, requested near the end of the list from the last listed commit (cursor by oid). Output is streamed and resumes where it stopped. If the cursor does not match, the read restarts.
- Each watcher status update rereads the top, so commits made outside the app appear.
- A click selects a row by oid. The selection survives updates.
- Reads run on their own thread. A superseded answer is dropped by `OperationId`, and its git process is killed. Nothing is written to the commit-graph or the command log.

Done when: a 5,000-commit merged repo (made with `git fast-import`) pages exactly like `git rev-list --topo-order HEAD`, with no repeats or gaps; outside commits appear with the selection kept; the UI smoke passes in both themes.

Known gaps:

- Refresh rereads only the first page.
- Every status update rereads the top, even when only the working tree changed.
- Paging has no UI test and no smoke run with 5,000 commits (the performance gate is H8).

### H3: commit detail (done)

- A 360 px panel: subject, full body, full hash, author name and email, author date, short parents, and the changed files. Each file has a status letter (A, M, D, R; a rename shows `old → new`) and + and − counts. Binary files show `bin`. Over 200 files show "and N more". No selection shows "Select a commit to see its details."; an error shows Git's own message.
- Merges compare with the first parent (`--diff-merges=first-parent`). A root commit lists every file as A.
- Reads on their own thread with the H2 model. A new selection kills the ongoing read.

Done when: real-Git tests cover add, modify, delete, rename, binary, root commit, merge, multi-paragraph body, Unicode and the file limit. Superseded reads are dropped and stopped. The UI smoke passes in both themes.

Known gaps:

- `git show` output is read fully into memory before the 200-file limit applies.
- The hash and parents wrap to two lines. The date has no relative time.
- File rows are not clickable yet (H4). The panel has no UI test; the smoke checks pixels, not text.
- Killing a running `git show` has no real-Git test. Non-UTF-8 names show replacement characters.
- The design's "Range" is outside H3's scope.

### H4: read-only commit diff (done)

- Clicking a file opens its diff in place of the list. Up and Down go to the previous and next file. Esc or "Back to commit" returns to the commit. The header shows the path, `+ −` and the chunk summary. Hunks look as in the Working Copy, without stage or chunk controls.
- Merges compare with the first parent. Root commits use `--root`. Renames show both paths. Binary shows "Binary file".
- A read-only mode of the diff pane, not a new component.
- Reads on their own thread with the H2 and H3 model. Emits no stage.

Done when: real-Git tests cover add, modify, delete, rename with edits, binary, root commit, merge, mode change, large file and non-UTF-8 content. Superseded answers are dropped and reads are stopped. The UI smoke passes in both themes, with the related scenarios green.

Known gaps:

- "Back to commit" does not stop the ongoing read.
- A non-UTF-8 file name shows replacement characters, and its diff comes out empty.
- A mode change with no content shows "No text changes in this file.", the same as an empty file.
- Up and Down skip the "and N more" files. The smoke covers add and delete only.

### H4b-A: split commit diff (done)

- A "Unified | Split" selector in the commit diff header, saved per user in `settings.json` (D39, D40). Default: Unified.
- Split shows old and new lines side by side, paired as in the D24 warning. A missing side is blank. Horizontal scroll is shared by both sides.
- Cursor and selection follow the unified lines, mapped to their split rows. Switching layout keeps the cursor line.
- No automatic switch to Unified in narrow windows (D41).

Done when: pairing tests (2 vs 3 lines, pure addition, pure removal, interleaved lines, context) pass, and a property test shows each changed line appears once per side. Real-Git tests for add, remove and rename with edits pass. The UI smoke passes in both themes, and the choice survives a restart.

Known gaps:

- No keyboard shortcut for the layout.
- Horizontal scroll is wheel-only, in fixed steps. Its limit is the widest line, not the visible width.
- The choice is saved only from the header. Its own screen is slice 9 (D38).
- Split and unified rows have separate draw functions, so a visual change to one must be checked in the other.
- No UI test for the split panel.

### H4b-B: split Working Copy diff (done, with gaps)

- The same selector and row model as the commit diff. The choice is shared by both diffs and saved (D39, D40). Stage, unstage and discard work as before. The D24 half-pair warning applies to both.
- Each split cell has its own line box. Only the cursor's cell is highlighted. Keys are the unified ones (D43): Up and Down walk the changed lines, so a −/+ pair visits each of its cells in turn.
- It also closes two H4b-A gaps. A second Down pressed while a file loads is no longer lost. The "\ No newline at end of file" marker is drawn after the line text, in both layouts.

Done when: cell and unified-line selection give the same result, and the written index matches real Git; the split-stage smoke passes in both themes (single-line stage, a second `s` on a half pair, Stage Chunk); the other staging and history scenarios stay green in both layouts.

Known gaps:

- No keyboard shortcut for the layout, and no keys to jump between the cells of a pair.
- No UI test for the split panel. The smoke checks git and pixels; the half-pair warning is checked by pixels, not text.
- The end-of-file marker is tested only as a text function. No smoke scenario draws it.
- The horizontal offset resets when the file or side changes. There is no unit test for it.
- Intra-line highlighting waits until after slice 3 (D42).

### H4c: stacked commit diff (done, with gaps)

- Clicking a file shows one continuous diff of all the commit's files, in order, like `git show`, scrolled to the clicked file. Each file has a header with its status letter, path (old → new for renames) and `+ −`. Binary, mode-change and empty files show a notice. A file over 5,000 lines shows "and N more lines, not shown.". Past 200 files, the last line reads "and N more files, not shown.". The header shows "N files" and the Unified | Split selector, which applies to all files.
- Keys (D43 to D46) are Ctrl+Shift plus a letter (⇧⌘ on macOS, D44); neither diff binds bare letters. Ctrl+Shift+N and Ctrl+Shift+B mean next and previous hunk in the Working Copy, and next and previous file in the commit view. Tests check for bare letters, repeated keys and macOS clashes with registry shortcuts (exception: Ctrl+Shift+P, Q13).

| Screen | Key (Linux and Windows; macOS) | Action |
| --- | --- | --- |
| Working Copy | Up, Down | Cursor to the previous and next changed line |
| Working Copy | Ctrl+Shift+N, Ctrl+Shift+B (⇧⌘N, ⇧⌘B) | Next and previous hunk |
| Working Copy | Space | Marks or unmarks the cursor line |
| Working Copy | Ctrl+Shift+V (⇧⌘V) | Visual selection from the cursor |
| Working Copy | Ctrl+Shift+A (⇧⌘A) | Stage or unstage the cursor's chunk (the registry label is ⇧⌘A) |
| Working Copy | Ctrl+Shift+S (⇧⌘S) | Stage the selected lines |
| Working Copy | Ctrl+Shift+I (⇧⌘I) | Unstage the selected lines |
| Working Copy | Esc | Clears the selection |
| Commit, stacked | Up, Down | Scrolls one line |
| Commit, stacked | PageUp, PageDown | Scrolls one page |
| Commit, stacked | Ctrl+Shift+N, Ctrl+Shift+P (⇧⌘N, ⇧⌘P) | Next and previous file; they wrap around at the ends (D45) |
| Commit, stacked | Esc | Back to the commit |

- The stacked view has one page of space after the last file, so any file can scroll to the top (D46).
- One read of the commit patch (`git show --format= --patch --histogram --diff-merges=first-parent -M --root`), split per file and paired with the file list by position. It runs on its own thread with the H3 and H4 model. Read command, not logged.

Done when: pure tests cover the layout, notices, line limit and steps; real-Git tests cover two files, rename, binary, mode, root commit and merge; superseded reads are cancelled and nothing is written; the UI smoke passes in both themes, with the related scenarios (split variants included) green.

Known gaps:

- The whole commit patch is in memory before the 200-file limit applies, as in H3 and H4.
- The file header scrolls away; it does not stick.
- The "current" file for next and previous is the one holding the top line.
- The 5,000-line limit hides the rest of a file, with no way to view it on this screen.
- Up and Down move one fixed line, with no acceleration.
- Non-UTF-8 names show replacement characters, as in H4.
- Scroll-to-top works only after the window has been drawn.
- Not tested on macOS, including the ⇧⌘ shortcuts (D44). Ctrl+Shift+P is still the Push With Lease label in the registry (Q13). The Working Copy file list still uses j, k and r (Q14).

### H5: lane graph (done, with gaps)

- Reads now request parents (`%P`): full oids, first parent first. The order is still `--topo-order`, page by page.
- A pure, deterministic layout built in one top-to-bottom pass that does not look ahead. Each new page extends the previous layout, and lanes still open at a page's end carry over. Each commit is one row: its node column, plus the lanes that pass, arrive, leave or shift. Drawing only paints.
- The graph column sits left of the subject, up to 8 columns. Beyond that, the row shows `+N`. Rows join seamlessly. Row height stays 48 px. HEAD's node has a ring.
- Colors: five lane accents (not state colors) and a faint trunk color. The theme contrast test covers all six in both themes, normal and selected.

Done when: `%P` matches `git rev-list --parents --topo-order`; layout property tests pass (one row per commit, every parent edge drawn, deterministic, pages extend the layout); case tests pass (linear, fork, merge, octopus, two roots, parent outside the page, repeated parent, over 8 columns); a real repo with two merges draws every edge; `make lint` and `cargo test --workspace` pass. The author used the graph on macOS on 2026-10-21 and confirmed it works.

Deviations from what was agreed: the layout runs on the UI thread, not off it, because 20,000 commits take about 45 ms in a debug build, so a 200-row page takes well under 1 ms. The timing test is 20,000 commits under 2 s in debug, not 200 rows under 5 ms in release. A lane born from a merge takes its color from the hash of the oid it expects, not the branch name, because looking ahead would recolor rows already drawn.

Known gaps:

- No smoke scenario and no UI test of the drawing (D88).
- A shifting lane changes tint where it joins. The `+N` label counts columns, not hidden lanes. No hover highlight for lanes.
- The graph column takes 14 px even in linear history.
- Local and remote names (`feature` and `origin/feature`) get different colors, because `%D` does not say which is which.
- No dashed edge and no commit owner (D25 stays Proposed). The graph shows only HEAD; choosing other scopes is H6.

### H6, scope (done in slice 4c, see there; D139)

Pill with the current branch, all refs, or one ref. Left-clicking a branch in the sidebar, on the history page, sets the scope. Checkout stays on double-click or the context menu. "Current stack" shows disabled with "Not available yet" (D34).

### H7, content search

`git log -S` for fixed text. The field sits in the history header, not in the top bar. It is debounced and cancellable (D35).

### H8, performance gate

Benchmarks, ignored by default, on repos of 50,000 and 200,000 commits, generated with `git fast-import` (D37).

Out of slice 3 (author's decision on 2026-10-17): stack scope, commit owner, stack parent, dashed edge, Stacks tab, Restack counter, Fetch and Pull, reflog, stashes and local review. The stack items stay "Not available yet".

Done when: browses the history of a large repository with smooth scrolling.

## Slice 3d: branch filter in the sidebar (done, with gaps)

Decision D53 (design/decisions.md, proposed on 2026-10-19). The sidebar shows "Mine" (the current branch, and branches whose tip commit is the user's) or "All", with a search by name and a "N of M" count. If no branch matches, "No branches match" shows, with a link to show all. The Mine/All scope, its two palette actions and the `branch_scope` setting were removed again (D134): the sidebar lists every branch and the search narrows it.

- Done when: the scope, search and default rules are tested in a pure module (`branch_filter.rs`). Tree rows come from the filtered set, with no empty group header (`sidebar.rs`). The actions have tested rules and plans. The scope survives a restart (round-trip test of the file).
- Known gaps: nothing was seen in a window. The smoke scenario was neither written nor run. On this machine GPUI does not start (no software Vulkan driver), so the UI has not been checked on screen. Remote branches with no readable author are hidden under "Mine". The filter is recomputed every frame, with no cache. Keyboard navigation inside the filtered tree did not change. The search text is not saved. "Mine" looks only at each branch's tip commit. The "Local" section disappears when there are no local branches, also without a filter.

## Slice 3c: code navigation (in progress: S-A, S-B, S-C, N1, N2, N3 and N4 done; N5 removed by D163; N6 to do)

Details, engines and risks are in `design/code-navigation.md`. Decisions D43 to D51 are in `design/decisions.md`: D43 is decided; D44 to D51 are proposed, with D44 and D46 supported by the spikes (D89). The slice adds a Code page with Quick Open for files, grep and symbols, on top of a read-only viewer. Each sub-slice has its "Done when" in `design/code-navigation.md`.

- **Spikes S-A, S-B and S-C** (lists and grep at scale, tree-sitter, path matcher), before building.
  - **S-A and S-C done on 2026-10-21** (`FINDINGS.md` of the nav-a-lists spike (git history, 7932c61), `FINDINGS.md` of the nav-c-match spike (git history, 7932c61), D89). They confirm D44 and D46 at 100 thousand files, and the matcher up to 1 million. Still to measure on a Mac: grep's `--threads`, and grep on the 1-million-file worktree.
  - **S-B done on 2026-10-22** (`FINDINGS.md` of the nav-b-treesitter spike (git history, 7932c61), D92). Tree-sitter is viable (speed, size, accuracy), but only with its own queries. macOS was not measured; `measure.sh` and `run.sh` run there unchanged.
- **N1, Quick Open** for files in the active worktree (done on 2026-10-21, with N2; D89, D90; no smoke scenario, per D88).
  - `Ctrl/⌘+P` opens a layer with a field and up to 10 visible lines (50 results). Each line shows the file name and, in a weaker style, its folder, with matched letters highlighted. `Enter` or a click opens the file in the Code page; `name.rs:120` opens at line 120. `Esc` closes it. "Quick Open…" is a registry action (palette and key) and needs an open repository.
  - The file list is read once from `git ls-files` and kept in memory. A new search cancels the previous one, and a late answer is dropped by its `OperationId`. The first search waits for the first read of the list.
  - Done when: the matcher, property and real-Git tests pass. The list matches `git ls-files` for ignored, renamed, spaced, quoted and Unicode names, deleted files and sparse checkouts, and reading it writes nothing to the repository. The engine and UI model tests also pass, and so do lint and tests. Nothing was seen in a window by the agent.
  - Known gaps:
    - the list is reread only when Quick Open opens, not by the watcher;
    - no recent files for an empty query, and no folder filter;
    - the ranking weights are a first draft, not tuned on real repositories;
    - a non-ASCII query uses the slow per-character path;
    - a file name that is not UTF-8 shows replacement characters and does not open;
    - submodules appear as files and open as folders;
    - a failed list read with no search waiting is silent;
    - the field has no UI test;
    - with untracked files the list takes about 0.75 s on 100 thousand files, not 0.05 s for tracked files; a two-phase list (tracked first, untracked later) would fix it, but it was not built.
- **N2, viewer and tree** (done on 2026-10-21, with N1; D90; no smoke scenario, per D88).
  - The **Code** page (a "Code" sidebar line and a "Show Code" action) has the folder tree on the left and a read-only viewer on the right. The tree shows one folder at a time: folders first, then files, each group sorted by name. A folder whose only content is another folder is shown joined (`a/b/c`). Opening a file from Quick Open expands the folders above it and scrolls the tree to it.
  - The viewer shows the worktree file, with line numbers and virtualized rows in the code font. The wheel scrolls sideways in steps of 4 columns, tabs are 4 columns wide, and the line is highlighted when the query has `:line`. The header shows the path, the size and, when cut, "showing the first part".
  - Guards: binary files, missing files ("not in the worktree now"), symlinks (they show the target and never follow it), folders, empty files, non-UTF-8 text (replacement characters), and files over 2 MiB, which are cut at a line break. The engine refuses absolute paths, `..`, and paths that leave the worktree through a link. Pipes and devices are not read.
  - Entry points: Quick Open, the "Code" line, and "View File" in the context menu of a working copy file and in the palette (Tab picks the file).
  - Done when: the engine tests for each file kind and guard pass, the UI model tests pass, the real-Git folder list test passes, and lint and tests pass. Nothing was seen in a window by the agent.
  - Known gaps:
    - no syntax highlighting (N4), no text selection or copy, no wrapping, no typed go-to-line and no copy of `path:line`;
    - horizontal scrolling is wheel-only and long lines are cut;
    - the tree has no keyboard support, cannot be resized and has no search;
    - "View file" from a commit's detail and diff is not included, because the viewer shows the current file, not the commit's (N6);
    - the tree reloads only when the page is entered;
    - folder names that are not UTF-8 do not open.
- **N3, grep** with `git grep` (done on 2026-10-22; D44, D91; no smoke scenario, per D88).
  - The **Search** page ("Search" sidebar line; action "Search Text…", `⇧⌘F` / `Ctrl+Shift+F`) has a text box, four toggles (`Aa` case, `ab` whole word, `.*` regular expression, `new` new files) and a files box (`src crates/ui !docs`: space-separated, with `!x` to exclude). The search starts 250 ms after typing stops, or at once on Enter or on a toggle change. Results are grouped by file, with matched lines and snippets highlighted. Clicking a line opens the file at that line in the Code page. Clicking a file collapses or expands its lines. The summary line shows the count, "Searching…", or Git's message for an invalid regex or pathspec.
  - The engine reads Git's output as it arrives. It kills Git when the output reaches the limit or when a newer search asks for it. Exit code 1 (no matches) is not a failure; code 128 returns the first line of Git's error. Nothing is written to the repository, and the command is not in the command log (D28).
  - Done when: pure tests (arguments, validation, parsing, ordering, limits, highlights, properties) pass. Real-Git tests cover edge cases such as option-like text, binary and ignored files, renamed and deleted files, spaces, Unicode, quotes, and pathspecs that include and exclude. Tests with fake Git prove that the process is killed. Engine and UI model tests pass, and so do lint and tests. Nothing was seen in a window by the agent.
  - Measured on 100 thousand files: for tracked files only, a common pattern reaches the limit in 0.065 s and a full scan takes 0.9 s. With untracked files, the times are 1.1 s and 2.0 s. The extra 1 s is Git's worktree scan for untracked files, the same cost as `status`, and it is paid even when there are none. See the correction in `FINDINGS.md` of the nav-a-lists spike (git history, 7932c61) and D91.
  - Known gaps:
    - the result arrives whole, with no streaming or progress, so a full scan on a huge repository (about 9 s over blobs in 1 million files) stays at "Searching…" until it ends; only a new search cancels it;
    - the search covers the worktree, not a revision;
    - the files box splits on spaces, so a path with a space works only through a glob;
    - the regex is Git's extended syntax (`-E`), with no `\d`, and highlighting uses Rust's `regex` and may differ from Git in rare cases;
    - a file name with a line break splits the record, and that line disappears;
    - the results list has no keyboard support and no text selection;
    - `--threads` must be measured on the Mac;
    - the Code page's search field and Quick Open are separate boxes (by design since D163).
- **N4, syntax highlighting** (done on 2026-10-25, D111; no smoke scenario, per D88; nothing seen in a window).
  - The viewer colors Rust, Python, Go, TypeScript with TSX, and JavaScript (widened on the same day by D112 to Java, C, C++, C#, Ruby, Bash, JSON, TOML, YAML, HTML and CSS, and by D113 to Clojure), in twelve roles with palette tokens in both themes (design/visual-identity.md). The text shows first and the colors follow in a `FileHighlighted` event; a file in another language, a binary and a missing file stay plain.
  - D112 samples: one test per added language checks its roles, a test checks every compiled-in query compiles and names only known captures, and one checks the path-to-language table. Not done: the timing and binary size of the added grammars, Markdown, SCSS and PHP.
  - Built: pure module `gm-core/src/syntax.rs` (language by extension, capture name to role, `highlight(language, text, stop)` with a 2 s budget checked by the parser and the query cursor, long lines left plain), the product's queries in `gm-core/queries/`, one Cargo feature per grammar, `HighlightJob` on its own thread stopped by a newer read, `SyntaxRole` and `HighlightSpan` in `gm-schema`, `Shown.spans` and `styled()` in `gm-ui/src/code_page.rs`, and the painter in `shell_code.rs`.
  - Checked: 20 unit and property tests of the module (samples per language, span order and character boundaries, determinism, stop, budget, long lines, multibyte, syntax errors, every capture of every query has a role), 4 engine tests (text before colors, no job for plain files, a newer read stops and drops the colors), 8 model tests for the pieces of a line (scroll, tabs, spans from earlier lines, the colors of a file no longer on screen are dropped), and 3 theme tests (4.5:1 on four backgrounds in both themes, distinct colors, one per role). Release build on Linux: 2 MiB of Rust (58,000 lines) in 0.9 s, first-use query compile 37 ms (`cargo test --release -p gm-core --lib syntax::tests::timing -- --ignored --nocapture`).
  - Known gaps: nothing was seen in a window, so the actual look of the colors and the legibility on a real screen are unchecked; the binary growth (about 5 MB) and the macOS and Windows builds were not measured; the whole file is parsed on every read (no incremental parsing, the viewer is read-only); there is no text selection, so the `selection` background is checked in theme tests only; the queries are the crates' seeds with a few corrections, not yet tuned on real code (for example Rust `self` and attribute items, Python decorators, TypeScript generics), and an unlisted capture name is silent (a test lists them); `.d.ts` files go through the TypeScript grammar, and no extensionless file (a shebang script) gets a language; highlighting in the diff is separate (D42); injections (code in markdown) are out; Markdown, SCSS and PHP have no grammar yet.
- **N5, symbols and single box: removed by the author on 2026-11-02 (D163).** Nothing was built.
- **N6, revisions and performance gate** (the MCP Read tools were dropped by D135).

Done when: opening a file by name and finding text take seconds in a 100 thousand file repository, without freezing the UI.

## Slice 6: conflict resolution

- Three panes, with sides labeled by role, base on demand, rerere.

Done when: the conflicts of a merge, rebase or cherry-pick in the working copy are resolved without leaving the app.

**Status:** C1 to C4 built except script suggestions (parser, engine commands, the resolver page from the Working Copy's file menu, recorded resolutions with the Review and Forget banner, and the origin of each hunk: human or recorded resolution). Nothing seen in a window; no smoke scenario, at the author's request.

Known gaps:

- The Result pane re-shapes its whole text on each change, and the conflict list is not virtualized, so large files with many conflicts are slow.
- No count of the non-conflicting changes Git applied on its own ("N changes applied").
- No keyboard shortcuts in the resolver; Escape and focus behaviour not seen in a window; the dark theme not seen.
- The unified or stacked layout (Q9) is not built.
- The rebase's left-side label names `onto`, while stage 2 is the partially rebased HEAD.
- Recorded resolutions (D117): a hand resolution identical to a postimage reads as recorded; forget restores markers in the user's conflict style; resolving a recorded file to different text is not recorded; `ReadConflict` fails when the rerere pass fails.
- Review replaces the Result pane text, so edits made there before Review are lost.
- A recorded text that still has markers leaves its hunks unresolved, so no card shows the recorded origin; the banner carries it. A free edit that changes the text makes every origin human (D118).

## Path unification (D197): one config and data path (done 2026-11-07, commit fec4253)

Settings, workflows, the recent list and the trust store use one resolver, `gm_core::paths`, with the XDG layout on Linux and macOS: `$XDG_CONFIG_HOME/gitmaster` and `$XDG_DATA_HOME/gitmaster`, with the home-directory defaults. The earlier macOS locations are not migrated, since the app has no users before go-live (D197 (3)).

## Slice 6r: compare changes (planned 2026-11-11; D231)

Requested by the author on 2026-11-11: the Changes page gets tabs for the branch against the default branch, any two revisions, and the uncommitted changes. Behavior: `docs/guide/compare-changes.md`, `Planned`. Sub-slices use the prefix CR.

- **CR0, docs and decision** (done 2026-11-11): the page, D231, this entry.
- **CR1, engine:** `GitPort::revision_range` and `GitPort::revision_stack`, the `Command`s and `Event`s of D231 (4), the engine's supersede handling, and real-git tests in `crates/gm-core/tests/compare_real_git.rs` (branch against its base with commits landed on the base since, two tags, a rename, a binary file, a root commit, an unknown revision, a revision that starts with `-`).
- **CR2, UI model** (done 2026-11-11): the pure state of the tabs, the two pickers and the suggestions, in `gm-ui` and tested without a window; the palette actions in `action_registry.rs`.
- **CR3, UI view:** the tab bar, the pickers, the file list and the read-only stacked diff, reusing the commit view's rows; the refresh after a status refresh.
  - **CR3a, tab bar, Branch tab and file list** (done 2026-11-11).
  - **CR3b, Compare fields and a steady list** (done 2026-11-11): From and To with suggestions, Swap, Mode, the defaults, the tags, the errors under the fields, and a re-read that keeps the last result on screen. Known gaps of CR3: the inline Base picker is not a popover; nothing was seen in a window; the Branch tab re-reads on every status refresh.
- **CR4, close** (done 2026-11-11): the UI smoke scenario `o-compare-tabs` passes in both themes (Uncommitted, Branch, Compare with an unknown revision and Since common ancestor, and Open File). The docs `status` and `Planned` markers of `docs/guide/compare-changes.md` are not part of this note.

## Open the file from a diff (planned 2026-11-11; D232)

Requested by the author on 2026-11-11. Behavior: `docs/guide/diff-and-staging.md#open-the-file`, `Planned`. Sub-slices use the prefix DV.

- **DV0, docs and decision** (done 2026-11-11): the pages above, D232, this entry.
- **DV1, the button and the shortcut** (done 2026-11-11): the pure row-to-line function in `diff_rows.rs`, the pane's event, the button in every file header of `diff_pane.rs`, `Ctrl+Shift+O`, and the window's call to `view_file`. Known gaps: nothing was seen in a window (no display in the build environment); the line can be off on the staged side and for a commit or revision diff, because the viewer reads the file on disk (as the docs say); a submodule entry listed in a commit's stack is not refused by the button, so it would try to read the submodule path (the registry's `ViewFile` refuses submodules; the pane does not yet).

## Slice 7s: workspaces (planned 2026-11-06; D174, D175, Q36)

Several repositories in one workspace: a superproject whose submodules are linked worktrees of the user's clones. Docs: `guide/workspaces.md`. The ids are `SW*` because `WS*` belongs to the workflow slice.

- **SW0, engine and CLI (D177) (done 2026-11-06, with gaps):** built in `gm-core::workspace_cli`, 22 real-Git tests in `workspace_cli_real_git.rs`, routing tests in `gitmaster/tests/workspace_cli.rs`, and checked by hand with the binary over three repositories. Gaps: Q36 (b) and (d) are still open (a moved workspace folder or a moved member repository is not repaired, only refused or reported); a locked member is not handled specially; removal is not transactional; no engine `Command` yet, so the UI cannot use it. Original scope: `gitmaster workspace create|add|list|status|remove` over the worktree commands of D172; real-Git tests in temporary repositories for the shape of D174 (worktree member added as a submodule in place, no `protocol.file.allow`, detached member detected, removal blocked as D31 says). Answer Q36 (b) and (d) here.
- **SW1, submodule reads in the UI (D175) (done 2026-11-06, with gaps; seen in a window under Xvfb, both themes: the row and its marks, the commit pane, the context menu, Quick Open, the Code page and text search across two members, and Open Submodule by double-click):** member rows in the Working Copy (branch, dirty, new commits, detached), submodule diff as a commit list, opening a member, `--recurse-submodules` in Quick Open and text search.
  - **SW1a, files and search (engine) (done; gaps: gitlinks without a `.gitmodules` entry still list as files; one failing submodule grep fails the whole search; one extra `ls-files --stage` per read when `.gitmodules` exists):** the file list and `git grep` run in the repository and in each checked-out submodule and merge by full path; the gitlink is no longer listed as a file; files-box words route to the submodule they name. Docs: `guide/code-navigation.md`, "Submodules".
  - **SW1b, submodule state (engine) (done 2026-11-06, with gaps):** built as specified; 8 real-Git tests in `submodule_real_git.rs`. The status flag is `commit_changed` (Git's `C`: the checked-out commit is not the recorded one, ahead or behind); the row's "N new commits" and "N behind" come from `LoadSubmodule`. Gaps: a submodule that lacks the recorded commit fails with Git's message instead of answering; no UI consumes `SubmoduleLoaded` yet. Spec: `StatusEntry.submodule` from porcelain v2 `S<c><m><u>`; `LoadSubmodule` gives the branch, detached state, recorded and checked-out commits, the new commits (capped at 200) and how many are missing.
  - **SW1c, Working Copy rows (UI) (done; gaps: every status refresh reads every submodule again and superseded reads are not killed, to be measured in a release build with many members; the context menu has a fixed width, so long disabled reasons, these and older ones, run past its edge):** the submodule row with its marks, the commit list in place of the diff, staging the row, **Open Submodule** in a new window. Docs: `guide/working-copy.md`, "Submodules".
- **SW2, provenance:** threads of the workspace name the member of each edit and commit (Q36 a); recording a combination as a superproject commit (Q36 c).
  - **SW2a, member-aware capture (D180 (1)) (done 2026-11-06, with gaps):** schema v6 and the hook work as specified; hook cost measured in a release build, 30 runs of a PostToolUse event: plain repository p50 21 ms, p95 22 ms; workspace with three members p50 28 ms, p95 36 ms (budget 100 ms). Gaps: the UI and MCP do not show `member` yet; edits stored before v6 keep no member and read the workspace's `HEAD`; a member's commit links are re-read on each invocation once its HEAD moved. Spec: schema v6; the member of each edit and its state from the member; per-member heads and commit links in the hook pipeline. Docs: `guide/threads.md`, "Threads in a workspace".
  - **SW2b, the pointer (D180 (2)) (done 2026-11-06, with gaps; seen in a window under Xvfb: a member clone with no thread of its own lists the workspace thread under THREADS, `in workspace <name>`, and selecting it opens the workspace's window):** review found that the commit panel asked for no threads in a repository with none of its own, which is every plain member clone; it now always asks. `Event::ThreadRead.detail` is boxed (clippy `large_enum_variant`; the JSON is unchanged). Gaps: workspace threads only on the first page of a commit's lookup; the Files panel shows no member tag (its paths start with the member folder); a read-only open creates the workspace store's `-shm`/`-wal` side files in its `.git` when they are missing; the lookup SQL repeats the commit rule of `FILTER_SQL`. Spec: `workspace add`/`remove` keep `gitmaster/workspaces` in each member's common directory; the commit lookup reads the listed workspaces' stores read-only.
  - **SW2c, Record Combination (D180 (3)) (done 2026-11-06; seen in a window under Xvfb: palette, the commit and its message, the row after it):** a pathspec commit (`git commit -- <gitlinks>`) leaves other staged files staged; a member with no commit yet is refused too. Gaps: palette only (the Working Copy has no repository-wide menu); no workflow trigger fires for it. Spec: engine command and UI action. Docs: `guide/workspaces.md`, "Record a combination".
- **SW3, agent tools (done 2026-11-06, with gaps):** MCP tools that take a member, a workspace status tool, the review loop over every member.
  - **SW3a, read tools (D181) (done 2026-11-06; checked through the real MCP server over stdio on a two-member workspace: `workspace_status` fields, and `provenance` on a member line found the member commit and the thread with `blob_match` and `observed_commit`):** review reverted an unasked change that had taken status refreshes out of the command log. Gaps: `new_commits` is capped at 200. `workspace_status`; `provenance` on a member's path (blame in the member, threads from the workspace). Docs: `reference/mcp-tools.md`, "Tools in a workspace".
  - **SW3b, review across members (D182) (done 2026-11-06; checked in a window and over MCP: a comment from the Code page on a member's line, then `review_comment_resolve` measured the before and after text; the refs are in the workspace and none in the member clone; one member file adds about 9 ms to a snapshot):** gaps: `hash-object` applies the workspace's attributes and filters, not the member's own `.gitattributes`; `Ctrl+Shift+M` did not open the composer after a click on a line number in that run (the **Comment on line** button did), not investigated. a comment on a member's file snapshots that one file into the workspace's object store, so the before and after text and the measured change work as for the workspace's own files.

## Slice 7m: maintain the members of a workspace (D256)

Requested by the author on 2026-11-17: add repositories to a workspace that exists, add one from a URL, remove one. Behavior in `docs/guide/workspaces.md` ("Change the members of a workspace"), `docs/reference/cli.md` ("Add a member", "Remove a member") and `docs/reference/configuration.md` (`gitmaster.clone.root`).

- **SM1, engine and CLI (done 2026-11-17):** `Workspaces::plan_members`, `add_planned`, `clone_root`, `clone`, `inspect_member_removal` and `remove_member`, the pure `looks_like_url`, `clone_name` and `clone_target`; the engine commands `PlanWorkspaceMembers`, `AddWorkspaceMembers`, `PlanClone`, `CloneRepository` (a remote operation on its own thread, `GitPort::clone_repository`), `InspectMemberRemoval` and `RemoveWorkspaceMember`; `gitmaster workspace add <url>` with `--clone-to`, and `gitmaster workspace remove-member`. Tests: unit tests of the URL rules; real Git in `workspace_engine_real_git.rs` (plan and add to a workspace that exists, a refused row adds none, removal with its commit, pointer line and config, the last member, a dirty member and `force`, the window's own member, agents refused, a clone into the configured root and its failure) and `workspace_cli_real_git.rs` (add from a `file://` URL into the default root and into `--clone-to`, a failed clone, `remove-member` and its refusals). Known gaps: a clone cannot be cancelled once started (as fetch); SSH may still ask about an unknown host key, which fails the clone since stdin is closed; the CLI clone lets Git prompt on the terminal; nothing is removed when a member's removal commit fails, the removal stays staged.
- **SM2, app (done 2026-11-17, with gaps; seen in a window under Xvfb in both themes: the palette's Remove from Workspace… on a clean member, which has no Working Copy row, so the window lists the members with `ListMembers`; Add Repository to Workspace…, Clone from URL… from a `file://` URL into `~/src/<name>`, the row filled with the clone and its plan, Add to workspace and its commit; a dirty member's row menu, its checkbox and the forced removal of the last member, checked with `git` each time. Fixed after that check: the workspace was offered as a repository to add to itself, and a member's reason started in lower case):** **Add Repository to Workspace…** (`workspace.add_repository`, a workspace row's menu and the palette) opens the New Workspace dialog in an add mode (`WorkspaceDialog.target`: no name field, `PlanWorkspaceMembers` and `AddWorkspaceMembers`, the window's own root left out of the repository list); **Clone from URL…** in the repository list opens `workspace_clone.rs`'s form (the suggested folder follows the URL until the person types one; Enter clones; Escape closes the form first); **Remove from Workspace…** (`workspace.remove_member`, a member row's menu and the palette) reuses the Remove Workspace dialog with a `member`, its inspection kept under `member_key`. Tests: unit tests of the clone state, the member key and body, the registry rules and plans, the menus, and the model's routing of the new events. Known gaps: the toast that confirms an add or a removal was hidden in that run by an older status-bar error of the workspace window ("this is a workspace: name the member", from a review read that names no member; not caused by this slice); a workspace outside the listed root is not offered **Add Repository to Workspace…** (its rule needs the sidebar's row); the clone form has no progress, only **Cloning…**; the dialog does not scroll with many rows, as before.

## Slice 7f: following members and Update Workspace (7f1 and 7f2 done 2026-11-27, with gaps; D269)

A member can follow a remote branch on a detached HEAD, so several workspaces hold the newest version of one repository; **Update Workspace** fast-forwards every member with one rule. Behaviour in `docs/guide/workspaces.md` ("Share a repository between workspaces", "Update every member") and `docs/reference/cli.md`.

1. **7f1, engine and CLI (done 2026-11-27):** `.gitmodules` `follow`, status, `add --follow`, `update`, `start-branch`, `follow`, the `UpdateWorkspace` command (fetched off the engine thread as a remote operation, then the moves), Record Combination accepting a following member; real-Git tests in `workspace_follow_real_git.rs` and `workspace_engine_real_git.rs`. The fetch runs in each repository's main checkout, so a remote named by a relative path resolves (found running the companion against such a remote). Gaps: `create` takes no `--follow` (add followers with `add`); no MCP tool, by design; a following member's agent edits do not hold back an update by thread, only by its changed files.
2. **7f2, terminal companion (done 2026-11-27):** **Update every member of the workspace** in the command list when the companion starts at a workspace's folder; the hint line gives the counts and each member that did not move. Seen in tmux: the list shows the row, the member moved, the hint line read `Updated 1 · up to date 0`. Gap: the companion has no workspace screen, so the per-member result is the hint line only.
3. **7f3, app:** Follow in the add dialog, Start Branch Here, Follow, Update Workspace in the palette and the member menu (marked Planned).

## Slice 7x: one window switches between worktrees and workspaces (done 2026-11-12, with gaps; D234)

Requested by the author on 2026-11-12. Behaviour in `docs/guide/worktrees.md` ("Switch to a worktree"), `docs/guide/workspaces.md` and `docs/getting-started/first-steps.md`, marked `Planned`.

1. **SW1, switch in place.** Every open from inside the app (worktree, workspace, submodule, thread's workspace, "Open that worktree", "Go to that worktree", a new worktree or workspace) dispatches `OpenRepo` in the same window. **Open in New Window** in the row menus and the palette keeps the separate process. Palette titles: **Switch to Worktree**, **Switch to Workspace**.
2. **SW2, kept views.** Per root, in memory: screen, selected Working Copy path, commit message draft; restored on return. Removing the shown workspace switches back to the previous root.

**Done when:** the palette and the sidebar switch the window, switching back restores the three kept items, `make check` passes.

Done: SW1 (`open_window.rs`, action registry, row menus) and SW2 (`kept_views.rs`, `Model::apply` captures the root left, `StatusView::on_switched` keeps and restores, `workspace_remove.rs` goes back to the previous root). Checked by unit tests of the models and the registry, `make lint` and `cargo test -p gm-ui`.

Known gaps: nothing was seen in a window and no smoke scenario was written or run; **Open Worktree in New Window** is refused on the worktree the window shows (same rule as the switch; for the author to confirm); when the removed workspace's window cannot switch back because an open or a checkout is in flight, it stays on the removed root and says why, with no retry; kept views are keyed by the root text Git resolves, not a normalised path; the view of the root shown when the window closes is not kept (memory only, by design).

## Slice 7u: workspace UI (done 2026-11-06, with gaps; D183, D185)

- **SW4a, engine:** move the `gitmaster workspace` logic into `gm-core::workspace`; the engine commands of D183 (1); the CLI keeps its behaviour and tests.
- **SW4a, engine (done 2026-11-06).**
- **SW4b, UI (done 2026-11-06, with gaps; seen in a window under Xvfb: the folded section and its list, the dialog with a member's plan (`creates feat/pay from main`), the name check, creating opens the new workspace's window, the remove dialog with a dirty member blocked until the checkbox, removal keeps the branch and drops the pointer line, Check Out Branch on a detached member). The window review found five defects, fixed the same day and re-checked in a window: Check Out Branch now refuses a detached HEAD whose commits no branch holds (it had left them behind), **Branch for all** takes focus on a click, Escape closes the repository list before the dialog, long paths are cut at the list's edge, and the title is "New workspace". Gaps: branch suggestions only for the window's own repository; the dialog does not scroll with many members; uneven space between folded section headers.)** Spec: the Workspaces section, the New Workspace dialog, the Remove Workspace dialog, **Check Out Branch** on a detached member row. Docs: `guide/workspaces.md`.
- **SW4c, ephemeral on close (D185) (done 2026-11-06; seen in a window under Xvfb through `Ctrl+Q`: a clean ephemeral workspace is removed on exit with its worktree and pointer line, the branch kept; a dirty one holds the exit with the dialog, and Cancel, Keep workspace and Remove workspace each do what the docs say). Gap: the window manager's close button goes through the same state machine (`on_window_should_close`) but could not be driven here (no window manager under Xvfb, and this xdotool has no `windowclose`); not seen.** Spec: remove an ephemeral workspace when its window closes, asking when something would be lost.

## Slice 7v: workspaces without kinds (done 2026-11-07; D186; seen in a window under Xvfb: the × on a hovered row, removing another workspace keeps the window, removing the window's own workspace closes it, a workspace with only the old `gitmaster.workspace.kind` is listed; `--ephemeral` is a usage error)

- **SW5:** remove the ephemeral kind end to end (CLI flag, marker, list formats, dialog toggle, badge, the close check of SW4c); the × on a workspace row; Remove Workspace from the workspace's own window, which then closes. Docs: `guide/workspaces.md`, "Remove a workspace"; `reference/cli.md`, "Workspaces".
- **SW6, branch picker for every member (D195) (done 2026-11-07, with gaps; checked by unit tests of the picker rules and the listing cache, real-Git tests of `ListRepoBranches`, and the model routing; not seen in a window, no display here):** each member row's branch is a button that opens a filterable list of the repository's branches, local first, remote-only ones marked, with **Create branch** for a new name; `ListRepoBranches` reads any repository without opening it. Gaps: the list shows the first 8 matches and does not scroll, as the worktree dialog; a remote branch is listed once per short name across remotes. Spec: `ListRepoBranches`, the picker in the New Workspace dialog. Docs: `guide/workspaces.md`, "Create a workspace".

## UI smoke suite: stale coordinates (found 2026-11-06, repaired 2026-11-07)

`scripts/ui-smoke.sh` had drifted from the app before D184. Repaired: every scenario passes in both themes (agent run 2026-11-07; re-run by the manager: all 31 light scenarios and the first 6 dark ones, stopped by a container restart, no failure). Each scenario now opens only the sidebar section it needs (Worktrees alone for the worktree scenarios, Branches alone otherwise). Fixed coordinates: stage lines (gutter x), branch menu, worktree section crop, remove/lock/prune worktree rows and menus, commit diff split (file row), commit stack rows, split gutter checkboxes, script editor caret. The `v-lock-prune-worktree` scenario passes again since the app stopped pruning missing worktrees on open (96cb74f). Unconfirmed: `Ctrl+End` did not move the caret in the Script editor in one run. Known gap (CR4, 2026-11-11): the older scenarios were not repaired then and are stale since the sidebar redesign; only `n-code-health` and `o-compare-tabs` were run against the current layout.

## Slice T: terminal companion (planned 2026-11-13; D235)

Requested by the author on 2026-11-13: GitMaster in a terminal pane next to Claude Code in tmux, as a code-review companion. Behaviour in `docs/guide/terminal-companion.md` (`status: planned`) and the `gitmaster tui` section of `docs/reference/cli.md`. Each slice is one brief; every engine command it needs exists already.

1. **T0, docs and decision (done 2026-11-13):** the guide page, the CLI section, the principles (window, terminal or CLI), D235, `architecture.md`, the crate table in `AGENTS.md`.
2. **T1, `gm-view` (done 2026-11-13):** `diff_rows.rs`, `review.rs` and `relative_time` (now `gm_view::time`) moved from `gm-ui` into `gm-view` (depends on `gm-schema` and `gm-core`; `cargo tree -p gm-view` has no GPUI); `gm-ui` re-exports the modules at its root, so its call sites did not change; the tests moved with them (130 in `gm-view`). No behaviour change. CI's MSRV check covers `gm-view`. Found on the way: stable clippy 1.100's `map_unwrap_or` failed `make lint` on `develop`; fixed across the workspace and `tools/docsite` in its own commit. Gap: the review page model (`local_review.rs`) stays in `gm-ui`; move what the TUI needs from it when T5 needs it.
3. **T2, skeleton (done 2026-11-13):** crate `gm-tui` (`app.rs` model, `render.rs`, `terminal.rs`, `lib.rs` command, open and loop); `gitmaster tui [PATH]` dispatched before GPUI starts; raw mode, alternate screen, mouse capture and focus reports, restored on exit and on panic; the engine (triggers off, D235 (11)) and the watcher started; file list in **Unstaged** and **Staged** groups that keeps the selected file across refreshes; status bar with branch, upstream, ahead/behind and change count; `j`/`k`/arrows, `Ctrl+D`/`Ctrl+U`, `g`/`G`, `Tab`, `q`/`Ctrl+C`; click to select, wheel to scroll; the size rules. Checked by 17 model and render tests (`TestBackend`), 3 real-Git tests, clippy and, by hand in tmux (debug build, 120x30, then 90x30 and 70x20): the screen, `j`, an SGR mouse click, a new file appearing by itself with the selection kept, the one-pane and too-small layouts, `q` exiting 0, and the exits 1 (no repository, no terminal) and 2 (two paths). Gaps: the diff pane shows the path only; the status bar has no comment counts yet; nothing was measured in a release build; not yet used by the author.
Re-cut on 2026-11-13 after the author's sketch (D236): the slices below replace the earlier T3 to T7.

4. **T3, the frame (done 2026-11-13):** top bar with the tabs (**Diff**, **File**, **Reviews N**) and the branch; sidebar grouped by folder (D236 (12)) with the **Unstaged**/**Staged** chips, folders that fold, `+a −r` per file from the new engine read `LoadChangeStats` (`git diff --numstat -z` per side, D236 (8); real-Git test `change_stats_real_git.rs`) and `◫N` unresolved threads from `ListReviewComments` (`author: any`); the button bar; the click registry every draw fills (D236 (2)); the `?` keys window; keys `1` `2` `3`, `t`, `Tab`, `?`, `q`. Checked by 12 model and 5 render tests (`TestBackend`, clicks on chips, tabs, bar and the keys window), clippy, `cargo test -p gm-ui`, and by hand in tmux (debug build, 120x24) on a repository with folders, both sides, a deletion, an untracked file and an agent thread made through `gitmaster mcp`: the frame, clicks on the **Staged** chip, a folder, a file, the **Reviews** tab and **? keys**, and `git add` from another pane moving a file to **Staged** within a second. Gaps: the **Diff**, **File** and **Reviews** tabs are placeholders; the threads count refreshes only with the status (a thread an agent writes shows on the next file change or focus); not measured in a release build; not yet used by the author.
5. **T4, the Diff tab (done 2026-11-13):** `diff.rs` (the view over `gm_view::diff_rows`, cursor, hunk jumps, scroll, the text to color and its split per line), `color.rs` (the highlighter on its own thread, D236 (15)), `render_diff.rs` (header with `+a −r · hunk i/n`, hunk bars with Git's function context and **[stage]**/**[unstage]**, numbered lines, `+`/`−` gutter, colored code, tabs as spaces); the diff follows the selection and reloads with each status; `Enter` on a file goes to the diff; `j`/`k`, `J`/`K`, `Ctrl+D`/`Ctrl+U`, `g`/`G`, click a line, the wheel; staging a hunk by button, `s` and `u` (D236 (16)); a failed read or write shows its reason. Checked by 25 unit and render tests (a click on **[stage]** gives the `Stage` command with the hunk's id), clippy, and by hand in tmux on a Rust file with two hunks: the header and bars, syntax colors reaching the terminal (five ANSI colors on an added line), **[stage]** on the second hunk staging exactly that hunk (`git diff --cached`), the diff, counts and chips refreshing by themselves, **Staged** showing **[unstage]**, `u` unstaging it. Gaps: no horizontal scroll (long lines are cut); `}`/`{`, `f`, `e` wait for T6 and T8; not measured in a release build.
6. **T5, staging and selection (done 2026-11-13):** a selection in the diff (`DiffView::anchor`, the cursor is the other end) by drag (press, drag, release) and by `V`, `o`, `Esc`; the `▌` mark in the gutter; the header becomes the selection bar with the range, **[stage lines]**/**[unstage lines]** and **[clear]** (D236 (18)); `s`/`u` stage the selection, else the hunk; one `Lines` command per hunk (D236 (19)); a file stages from **[stage]** on the selected row or `s`/`u` in the sidebar. Checked by 29 unit and render tests (a drag then **[stage lines]** gives the `Lines` command; the row's **[stage]** gives the `File` command), clippy, and by hand in tmux: a drag from the first hunk into the second, **[stage lines]**, and `git diff --cached` holding exactly the selected changes (`-4 +three +four -25`) with the rest unstaged; **[stage]** on a file's row; `s` on an untracked folder staging its file. Gaps: a drag does not scroll the diff past its edge; **[comment]** waits for T6.
7. **T6, threads (done 2026-11-13):** the engine takes an optional `label` on a person's comment (`store.add_with_label`; real-Git test in `review_real_git.rs`); the composer's rules moved from `gm-ui` to `gm_view::compose` (`CommentSpot`, `diff_spot`, `spot_refusal`, `ReviewTarget`, `command`, `title`), the app re-exports them; the companion's `threads.rs` (the box, its type chips, the folds) and `render_threads.rs` (cards from `gm_view::review::notes`/`card_entries`, the strips, the box); keys `c`, `r`, `R`, `o`, `D`, `}`, `{`, `Enter`, with matching buttons on each card and in the bar; the `┃` mark on lines an open thread covers (D236 (21)–(25)). Checked by 33 unit and render tests (a selection, `c`, typing and `Enter` give `AddReviewComment` with the `issue` label; the listed thread draws under its line with **[reply] [resolve] [delete]**, and **[resolve]** gives the command), `cargo test -p gm-ui` (1719), clippy, and by hand in tmux with an agent over `gitmaster mcp`: a drag, **[comment]**, typing, **[comment]** in the box; the thread under its lines with `issue`, `Reviews 1` and `◫1`; the agent listing it, rewriting the lines and resolving it with a summary; the companion refreshing by itself on the file change and showing the thread under **▸ 1 outdated thread** with the agent's reply; **[delete]** asking first; **[resolve]** folding it and `Reviews 0`. Gaps: the measured change is not shown (T7); whether an agent's reply alone, with no file change, refreshes the screen is for the author's real session (it refreshed here because the agent also edited the file); with T6 the first version the author asked for is complete. Whether the screen refreshes when `gitmaster mcp` in another process changes the review store is checked by the author in a real session (author, 2026-11-13).
7b. **T6b, branch changes (done 2026-11-13; D237):** the **Branch** chip lists the branch's files against the default branch (`LoadBranchChange`), the diff reads them in one `LoadRevisionStack` and keeps them by path, read-only, threads by text; the range follows HEAD. Checked by 3 new model tests (the range's files in the sidebar, the one read for all files and the second file from it, `s`/`u` refused; the failure's reason) and by hand in tmux on a feature branch with two commits: the chip, `feature against main`, both files' diffs, a commit from another pane moving the counts, a checkout of `main` showing "You are on the default branch.". Found on the way: the stack read reports Done before its answer, and the model had dropped the request on Done (D237 (6)). Gaps: no base picker; a range of many files is read whole on the first branch file shown.
8. **T7, the Reviews tab (done 2026-11-13; D240):** `local_review.rs` and `review_scorecards.rs` moved to `gm-view` (`bf9e20e`); the companion's `reviews.rs` (grouping by who acts next over the app's filter, the cursor, the text reads) and `render_reviews.rs` (filter chips with counts, the grouped list, the thread with Before/After, the measured change, messages and buttons); keys `j`/`k`, `F`, `Enter`, `b`, `r`, `R`, `o`, `D`, `g`; **[go to diff]** with the cursor on the line. Checked by 4 new tests (grouping, the cursor across a relist, the reads of a handled thread, and a render test from the listing through the change read, `b` and **[go to diff]**), `cargo test -p gm-view -p gm-ui` (183 and 1668), clippy, and by hand in tmux with an agent over `gitmaster mcp`: a comment written in the companion, the agent rewriting the lines and resolving it, the tab showing it under **Waiting for you** with the measured `+3 -2`, the agent's reply, `b` to After, **[resolve]** and the **Resolved** filter. Gaps: a long thread is cut at the pane's bottom (no scroll in the thread pane); after a resolve under **Open** the list empties while the pane keeps the thread, as the app's page does; the measured change is not in the diff's cards.
Re-cut on 2026-11-13 after the author used T1 to T7 and asked for a Magit-like companion with modes and configurable keys (D241, `design/tui-navigation.md`). T8 and T9 are dropped; the slices below replace the tabs, the sidebar and the chips. What T1 to T7 built underneath (engine reads, `gm-view` models, staging, threads, colors, icons, the Reviews model) carries over.

9. **M0, the navigator (done 2026-11-13):** step 1, the pure core in `gm-tui/src/nav/` (key notation, key maps as tries with labels, input routing with the `Ctrl+C` and `Esc` rules and Insert typing, modes, the action registry, the default maps, the screen stack, the prompt guard, the section tree). Step 2 put the companion on it and removed the tabs, the sidebar and the chips (`app.rs`, `diff.rs`, `render*.rs` deleted): `data.rs` (what the engine reported, per group and path), `status.rs` (the Status sections), `ui.rs` (the stack, overlays, routing, the actions by name with `applies` and `run`, so a palette can call them), `draw.rs` (rows, mode line with the clickable trail, hint line, the which-key menu built from the registry and filtered by what applies, the keys overlay, the text box, Confirm, Search); the temporary `allow(dead_code)` is gone, unused pieces kept for M3 to M6 are `#[cfg(test)]`. Checked by 38 unit and render tests (Status sections; `Tab` asking `LoadDiff`; `Space s` on a hunk and on a VISUAL selection giving the `Hunk` and `Lines` commands with the menu kept; the comment box dropping `Esc` and `Ctrl+S` inside the second and sending after it with the `issue` label; delete through Confirm with the same wait; `q`; `/`; the menu showing **stage** but not **unstage** on unstaged files), `make check`, and by hand in tmux (debug build, 110x32) on a feature branch: Status with Head and Base, unfolding a file into its hunk with colored lines, `Space` then `s` staging the hunk (`git diff --cached`), a VISUAL selection, `Space c`, `Esc` ignored in the first second, `Ctrl+S`, the thread under its line and under **Review threads**, `Space D` with an early `y` dropped and a later one deleting, `?`, `q`. The render tests found two bugs fixed on the way (the "clean" note shown with files when there is no upstream; a doubled `…` on the Diff submenu). Gaps: a file that moves group (staged) comes back folded; the copy reference reaches the clipboard only through OSC 52 (tmux needs `set-clipboard on`); not measured in a release build; not yet used by the author.
10. **M1, the Status screen (done 2026-11-13; D243):** with M0, the Head, Merge and Base lines, the file groups unfolding to hunks with threads inline, Review threads and staging from the menu; then the **Stack** line (`LoadStacks`), **Commits** on the branch not on its base (`LoadHistory` on `base..tip`; real-Git test `one_ref_reads_a_range_as_git_does`) and **Stashes** (`ListStashes`). Checked by a model test (the reads asked, the range turning into the history read across its early Done, the three sections and the stack line, `/` finding a commit), `make check`, and by hand in tmux on a stack `main › api › feature` with a stash: the Stack line with `↑2 ↓0`, three commits, the stash; a commit and a `git stash drop` from another pane, together, refreshing both (a stash change alone was not tried). Fixed on the way: a note at the top level was indented like one under a file. Gaps: a commit row does nothing on `Enter` yet (the Diff screen, M4); a stash drop or apply from another pane that leaves the working tree as it was may show only on the next status change; a branch of more than 200 commits shows the first 200; the Stack line is read again only when HEAD moves.
10b. **The Keys screen (done 2026-11-13; D244):** `?` opens Keys as a screen on the stack instead of an overlay, after the author could not scroll the list; groups fold, it moves, scrolls and searches, `q`/`Esc` go back to Status as it was. Checked by a model test (the trail, `G`, a search, Status's actions refused on it, an engine answer landing on Status under it, each group once, back with the cursor kept, `?` then `Esc`), `make check`, and by hand in tmux at 100x24 (46 rows scrolled to the last, `q` back). Found on the way: the "Go to" group showed twice, `q` being declared late in the registry.
11. **M2, writing and threads (done with M0):** the text box overlay (`Ctrl+S`, `Esc`, the type with `Tab`); comment, reply, resolve, reopen, delete (Confirm) and copy reference from the menu; the one-second wait on every prompt (D242).
12. **M3, Threads and Thread (done 2026-11-13; D245):** `review_screens.rs` (the Threads sections over the app's filters with the shared `status::thread_groups`; `ThreadPage`, the Thread screen over `gm_view::local_review::LocalReview` with its reads, Before and After with marks, the measured change and the messages from `card_entries`); `Screen::Threads` and `Screen::Thread` on the stack, events reaching every screen (`Stack::iter_mut`), each screen rebuilt from the repository; `Space t`, `Enter`, `Space g`, `Space f …`. Checked by 2 model tests (the groups and a filter from the menu, the filter refused on Status; a handled thread opening on its screen with the one change read, After lines marked, the measured `+2 -1`, `Space R` acting on the screen's thread from the top row, `Space g` back to Status), `make check`, and by hand in tmux (debug build) with `gitmaster mcp` over stdio: a comment written on Status, `Space t`, `Enter`, the After text following an edit of the file, the agent's `review_comment_resolve` turning the open screen to **Handled** by itself with `+1 -1`, Before and After from the snapshots and the agent's reply, `Space R`, the list empty under Open and the thread under `Space f r`. Gaps: the reply count and the measured line are not on the Threads rows; long lines are cut, not wrapped, on the Before and After texts; no syntax colors there; the scorecard, label and blocking filters of the app's page are not offered.
13. **M4, Diff and File (done 2026-11-13; D246):** `diff_screen.rs` (the Diff sections for the branch and a commit over `status::file_children`; the File sections with marks carried from the index through the unstaged hunks and folded unchanged runs), `Group::Commit`, `FileText` with its colors, `Screen::Diff` and `Screen::File` replacing their own kind on the stack, `Request::Edit` and the editor run in the loop; Branch changes left Status. Checked by 3 new tests (the branch's one stack read and its hunks, read-only; a commit's detail then stack read replacing the branch's screen; `g f` at a diff line reading the file and its diffs, the cursor on that line marked, the far lines folded, `Enter` asking the editor at `/repo/src/lib.rs` line 4) and a unit test of `index_to_worktree`, `make check`, and by hand in tmux on a branch with a commit, a staged and an unstaged change: `Space d b`, `Enter` on the commit, `g f`, the marks in green and cyan with syntax colors, `/`, `Enter` running a recording `$EDITOR` with `+13 <path>` and the companion coming back. Gaps: lines only removed are not marked on File; no horizontal scroll on long lines; a branch of more files than `DETAIL_FILE_LIMIT` lists the first ones; the File screen holds every line as a section, not measured on a very large file; not measured in a release build.
14. **M5, Blame and Origin (done 2026-11-13; D247):** the engine read `LoadBlame` (schema `BlameEntry`, `BlameLoaded`; `GitPort::blame_file`, `blame::parse_line_porcelain_all`, a blame slot answered through the provenance job; real-Git tests for the lines with their commits and the uncommitted line, a superseded blame and a refused path); `provenance_view.rs` moved from `gm-ui` to `gm-view`; `blame_screens.rs` (Blame runs, Origin rows nested); `g b`, `Space w`, `Enter` on a run or an Origin commit to the commit's diff, `Enter` on a Blame line to the editor. Checked by 2 model tests (`g b` at a diff line: the runs, the cursor on the line, the editor, `Space w`, a run's commit; Origin from a VISUAL selection with the range 3–4, its states before the answer not ending it, the thread under its commit, the commit's diff), `make check`, and by hand in tmux: Blame of a file with two commits, a staged and an unstaged line (both **Not committed**), `Space w` on a line answering "No thread is linked to these lines" with its commit, `Enter` to the commit's diff. Found by hand: the companion passed every operation state to the panel, which ended the read on Executing. Gaps: no agent and thread per Blame run; Origin's agent threads were seen only in the test (no captured thread in the tmux repository); Blame lines have colors only when the File screen read the same file; review threads answered and tests run are not on Origin.
15. **M6, Agent thread (done 2026-11-13; D248):** the turn model moved to `gm_view::thread_turns` (re-exported by `gm-ui`; its tests stay with the app's page and pass); `agent_screen.rs` (`AgentPage`, its paged reads and its six sections), `Screen::Agent`, `Enter` on Origin's thread, edit and link rows, `g f` and `g b` on a changed file. Checked by 3 new tests (the sections of a session with a question, a read, an edit and a failed command; a second page asked from the last `seq` and no entry kept twice; the screen opened from Origin and filled by `ThreadRead`), `make check`, and by hand in tmux on a session captured through `gitmaster thread hook --harness claude-code` (a prompt, a Read, an Edit of `parser.rs`, a failing Bash) whose edit was then committed: Blame, `Space w` on the edited line showing the commit, the thread with a blob match, the edit and the prompt around it, `Enter` to the Agent thread with all six sections. Fixed by hand: absolute paths in Files read, "1 edits", empty sections without a word. Gaps: Decisions finds questions by tool name only; long lines are cut, not wrapped; the model line said "model unknown" for the scripted session (the hook events carried none); a thread with sub-agents was not seen by hand. Also on the way: the disk allowance ran out during a build; `target/debug/incremental` (9 GB) was removed.
15b. **Syntax colors everywhere code shows (done 2026-11-13; D251):** the companion's colorer takes jobs by target (`data::ColorTarget`: a diff file and its side, Blame, a thread's version, an edit's side); a newer job replaces only its own target's, and an answer whose text changed since is dropped. Found on the way: every job stopped the one before it, so a Diff of several files colored only the last (a failing test first, `color.rs`). Removed lines are colored from the old side; with tints they keep their syntax colors on the red background, without tints they stay red (amends D250 (3)). Blame colors its own lines (closes M5's gap); the Thread screen colors Before and After (closes M3's "no syntax colors there"); Agent thread patches are colored per edit and side, signs and headers left out. Checked by 5 new tests (two jobs both answered and a superseded one dropped; both sides of two files and a late answer dropped; Blame drawn in the keyword's color with no File read; a thread's texts colored once; a patch's sides, keys and the keyword counted after the sign), `make check`, and by hand in tmux (debug build, 120x40) on a commit touching two Rust files: both files' hunks colored, then `g b` with Blame colored. Gaps: tmux here had no outer terminal, so no tints: removed lines were seen whole red, the tinted path (syntax colors on removed and marked lines) only in code and tests; an edit's patch is a fragment, so its colors are only as good as the parse of a fragment; not measured in a release build.
15c. **The Split diff layout (done 2026-11-13; D252):** `Item::Pair` from `gm_view::diff_rows::split_rows` and `review::notes(..).split` (cards under their split row); `Item::diff_rows`/`diff_row` route every line action (stage, comment, copy reference, `Enter`, `g f`, `g b`, `Space w`, search, the mode line) through one place; a selection is the set of the rows' lines, not a span; `Space d s` (`diff.layout`) for the session, starting from `gitmaster.diffLayout`; Unified below 100 columns with the reason on the hint line, Split back when the terminal widens; the cursor kept on its line across a switch; each side drawn with its own gutter, colors and tint. Checked by 6 model and render tests (a pair staging lines 1 and 3 but not 2 between them; a comment on the second pair covering new line 3 only (found by review: the span took the unselected `ONE` between the pair's halves); the cursor across two switches with `Enter`'s line; the narrow fallback and back; a pair drawn old left, new right; Split chosen before a diff is read), `make check`, and by hand in tmux (debug build, 120x30): the companion opening in Split from the author's `~/.gitconfig`, `Space d s` both ways, `V` on the first pair then `Space s` leaving `git diff --cached` with `-one(); +ONE(1);` and `two();` unstaged, a resize to 90 columns showing Unified with the reason and back at 120. Gaps: no test of a card under a pair in the companion (placement is `gm_view`'s, tested there); no horizontal scroll, so long lines are cut at half the width; the tinted halves were not seen (no outer terminal in tmux here); not measured in a release build.
15d. **Commit, fetch, pull and push (done 2026-11-17; D257):** actions `commit`, `remote.fetch`, `remote.pull`, `remote.push` (`Space C`, `Space F`, `Space p`, `Space P`) over the engine's existing commands; the text box takes a commit target (`threads::Target`); push through Confirm; the hint line follows each operation. Checked by 4 unit tests (the commit box with its guard, a single send while in flight and the short id; a refused commit keeping the box and its reason, no commit with nothing staged; fetch, pull and its failure, push asking with an early yes dropped) and a test against the real engine (`lib.rs`, `remote_real_git`: `Space C`, a message, `Ctrl+S`, then `Space P`, `y`, the commit on a bare remote), `make check`. Gaps: not driven by hand in tmux; no progress beyond the hint line; no amend, no merge or rebase pull, no choice of remote; no workflow runs (D235 (11)).
15e. **Find a file and comment on the File screen (done 2026-11-25; D258):** `Space o` opens the file picker over any screen (`picker.rs`, `Overlay::Files`, `draw_files`) over the engine's `IndexFiles` and `SearchFiles`; `Enter` or a click opens the file on the File screen at the query's `:line`; `thread.reopen` moved to `Space O`. On File, `Space c` comments on the cursor's line or a VISUAL selection with the file's own numbers, threads are drawn under their lines from the new `gm_view::review::file_notes` (outdated and outside strips above), and the thread actions reach them. Checked by 3 picker unit tests, 1 `file_notes` test, 4 model and render tests (a late answer dropped, `FilesIndexed` searching again, `Enter` opening at line 4, `Esc`; a click on a listed file; a failed search's reason; a comment on one line and on three, the card under its last line, `Space O` reopening it) and a test against the real engine and Git (an untracked file found, `parser:3` opening at line 3, a comment there drawn under it), `make check`, and by hand in tmux (debug build, 110x32): `Space o`, `pars:12`, `Enter` opening at line 12, `V j`, `Space c`, the thread under line 13 with the far lines folded, the menu offering **open a file**. The menu's title names the line on File and Blame (`Line 12 · src/parser.rs`). Found on the way: `url` 2.5.8 had RUSTSEC-2026-0592, updated to 2.5.9. Then the File screen's gutter (D258 (7)): line numbers, the `┃` thread bar in the state's color, `Tab` on any line of a thread folding it with `▸` on its last line; checked by the model test (the bar on lines 5 and 6 and not 7, `Tab` on line 5 folding the card and keeping the cursor, the chevron, `Tab` again), `make check` and by hand in tmux. Then the visual pass of D258 (8) to (10): no header and no folded unchanged runs on File, the trail without `gitmaster://`, the change bar before the number, long lines wrapping (`gitmaster.lineWrap`, `Space d w`); checked by model and render tests (all 30 lines shown with the bar on line 4 and the trail `status › file/src/lib.rs`; a 130-column line drawn on two rows with its continuation under the code, a click area two rows high, `Space d w` cutting it) and a settings test, `make check`, and by hand in tmux. Then the signs of D258 (11): added, modified and removed by color, staged or not by a solid or open glyph; checked by 2 unit tests (a run's modified and added lines, removals above and below; an unstaged change over a staged one and a removal on a free line only) and by hand in tmux. Gaps: no preview pane; only File wraps; the fold of a thread is kept by line number and can move when lines are added above it; not measured in a release build on a large repository (the search is N1's, measured for Quick Open).
15f. **Comment on any lines shown (done 2026-11-25; D259):** the engine's `AddReviewCommentOn` builds the anchor from the version the lines belong to (working tree, index through `GitPort::file_in_index`, a commit through `file_at_commit`) and keeps it in `ReviewAnchor::revision`; `locate` tells repeated text apart by context, then by the nearest start line; MCP lists `revision`; the companion sends the version of the lines picked on Status and Diff, removed lines alone on the version before. Checked by the updated `locate` unit and property tests, 3 new real-Git tests (a commit's line repeated now placed by context, a commit's line gone kept outdated with its commit, staged lines read from the index), a `compose` test, and a test against the real engine (a commit diff's repeated line commented and placed on line 6, its removed line commented on the parent); found on the way: the companion did not wait for the answer of the new command, so its box stayed open. `make check`. Gaps: the window's staged, commit and stash diffs still send `AddReviewCommentByText` (Planned in `local-review.md`); an agent's `review_comment_create` still refuses repeated text; the Thread screen's Before side shows the working tree's snapshot, not the commit's text, for a comment made on a commit.
15g. **Markdown highlighting (done 2026-11-25; D260):** `tree-sitter-md` 0.5 behind `syntax-md`, the block query and an inline query run per `inline` node; the File screen, the diffs and the app's viewer color `.md` files through the engine as any language. Checked by a highlighting test (heading, code span, fenced block and its language, link text and address, emphasis, strong, markers), the capture-name test over both queries, and a release measurement on this repository's guide pages: 100 kB in 0.09 s, 1 MB in 0.97 s, 2 MiB (the viewer limit) in 1.8 s, under the 2 s budget. Found on the way: one inline parse over all `inline` ranges at once (`set_included_ranges`) grew with the square of their count (1 MB in 5.7 s); one parse per range is linear, and ranges without `*`, `_`, a backtick, `[`, `<` or `\` are skipped. Gaps: no injection, so code inside a fence is one color; a paragraph inside a block quote is parsed with its `>` markers; at 2 MiB the margin under the budget is thin, and a slower machine may show such a file plain.
15h. **Line wrap in the diffs (done 2026-11-25; D261):** Unified lines and Split rows of Status and Diff wrap with `gitmaster.lineWrap` and `Space d w`, number on the first row, sign on every row, each Split side in its half. Checked by a model and render test (a 130-column added line on two rows with its sign, the Split new side on two rows, `Space d w` cutting it), `make check`. Gaps: hunk headers, cards and the Thread screen's texts are not wrapped; a very long line costs one render per frame to know its height.
15i. **One gutter for files and diffs (done 2026-11-25; D262):** `gutter_rows` draws every line of code, on File, in Unified and on each Split side; `diff_screen::run_change` tells modified from added lines in a diff; the threads' bars and the number's styles follow File. Checked by a `run_change` unit test and render tests (a Split row with both gutters; a modified line under an open thread with its bars; a removed line with a bar and no number; the wrap test with the bar carried down), `make check`. Gaps: the Thread screen keeps `-` and `+`; a thread's bar in a staged or commit diff is placed by the diff's new numbers, which are the working tree's only for unstaged changes, as the cards already are.
15j. **Diff lines tinted by kind (done 2026-11-25; D263):** `Tints::modified`; `line_tone` from the run of the line; one tone over gutter and code in Unified and on each Split side. Checked by a palette test (blue leads in the modified tint) and a render test (a replaced line red, its replacement blue, each over the whole row; a context line untinted), `make check`. Gaps: seen in tests only, as tmux here has no outer terminal to answer the palette query; the File screen is not tinted.
15k. **An animation while a remote operation runs (done 2026-11-28; D273):** `gm-tui/src/spinner.rs`, ten Braille animations on an 8 by 4 dot grid (four columns each), one picked at random per fetch, pull or push and drawn before the hint line's notice; `App::tick` asks for a draw only when the frame changes. Checked by 7 tests (Braille bits against known glyphs; every frame of every animation four columns wide by ratatui's width; each one moves and is not always blank; the frame follows the clock and wraps; the seed picks; the spinner's start, a refused second operation keeping it, its end on Done and Failed, no draw when idle or when the frame is unchanged; a render where the glyphs change between two frames and `Pushing…` stays in its column). Gaps: not seen animating in a real terminal; the commit and the reads show no animation.
15l. **Merge screen (done 2026-11-28; D277):** resolve the conflicted files of a merge, rebase, cherry-pick or revert from the companion, behind `GITMASTER_ENABLE_CONFLICT_RESOLVER`. `ResolverState` moved to `gm_view::conflict` and the app uses it from there; `gm_view::merge_rows` lays the rows that keep the two sides and the Result aligned; `gm-tui` adds `Screen::Merge` (`ui/merge.rs` for state and actions, `merge_screen.rs` for drawing), the `Space m` group, `] c` / `[ c` / `] f`, the per-conflict editor on a temporary file, and the preview flag passed from `gitmaster`. Plan: `design/plans/2026-11-28-2017-feat-tui-merge-tool-plan.md`. Checked by unit and render tests, two tests against real Git (`merge_real_git`: picks, Apply, moving on to the next file, rebase role labels), `make check`, and by hand in tmux at 80x24 (debug build, dark terminal): the panes aligned while scrolling, a pick, Both and Apply staged the file and returned to Status. Not seen: 160x40, a light terminal theme, a release build on a file of several thousand lines. Gaps: the base is not shown; choices made in a file left without applying are not kept; at 80 columns each side is 39 columns, since the scroll bar takes the last one; `/` search finds nothing on this screen; Git's rerere resolves a second file with an identical conflict by itself, so the screen can skip it.
15m. **History screen (done 2026-11-29; D278):** the commit graph in the companion, `g h` from Status or Diff, File and Blame. The lane layout moved from `gm-ui` to `gm_view::history_graph` (the window keeps its pixel geometry and re-exports it); `gm-tui` adds `history_screens.rs` (the list and the engine's walk), `graph_cells.rs` (glyphs and connector rows built from two layout rows) and `Screen::History`. History owns the engine's one history walk while it is on the stack, read from the screen stack; Status's Commits read waits and comes back when it closes; a refresh (HEAD moved), a scope switch, `Space h r` and a page that cannot continue its walk read the list again from the top, paging forward to find the cursor's commit. Checked by 20 model, render and layout tests, 2 real-Git tests (a merge over a 450-commit history paged past 200 with the top rows unchanged and no ref written; a rebase from another pane keeping the cursor), `make check`. Gaps: not seen in a terminal in this session; the author is not shown on the row (`CommitSummary` has none); a change to a branch other than HEAD shows only on `Space h r`; no pickaxe search, file history or Git actions on a commit.
16. **M7, smoke (to do):** `scripts/tui-smoke.sh` drives the companion inside a private tmux server.

**Done when:** in tmux, with the mouse, a person stages a line range, comments on another, an agent over MCP handles the comment and the companion shows it **Handled** without a key press; the page's `Planned` marker is removed; `make check` passes.

## Slice TK: the companion's command list (done 2026-11-27, with gaps; D270)

`Space Space` (the leader twice) opens a list of the commands that apply where you are, a key column and a description, filtered as you type; rows ending in `…` stack a list of their own, and `Esc` pops one list at a time; `Ctrl+C` quits, as everywhere (D270 as revised). Behaviour in `docs/guide/terminal-companion.md`, "The command list". Model in `crates/gm-tui/src/commands.rs`, the overlay in `ui.rs`, the drawing in `draw.rs`. Seen in tmux at 120×32: the list, the key column, typing to narrow it, the stacked **Diffs and long lines…** list with the title `Commands › Diffs and long lines`, `Esc` back one list, then closed (seen with `Ctrl+C` in the first version, which the author then removed). Gaps: the registry's descriptions are written for the keys screen, so a few rows are longer than a short description should be; the first sub-lists are the `Filter` and `Diff` groups only.

## Slice 9: premium polish

Decided by the author on 2026-10-17 (D38): the settings screen goes into this slice, consolidating everything the app allows configuring up to this point.

1. **Settings screen (settings modal, D38)**
   - A centered modal dialog in GPUI, with a semi-transparent dimmed backdrop (`black/50`). It closes with the `Esc` key, a click on the backdrop, or the close button.
   - Two columns: a category sidebar on the left (fixed width of about 200 px) and a form panel on the right, with its own scrolling.
   - Access: the shortcut `⌘,` (macOS) or `Ctrl+,` (Linux/Windows), the typed action `open_settings` in the registry (`action_registry.rs`), the command palette (`Open Settings`), and a gear button in the footer.
   - Changes are saved at once, with no "Save" button. The rule to stay out of the working tree still applies (Principle 5):
     - `git config`: identity, default branch, worktree root and hook settings go to `~/.gitconfig` (global) or `.git/config` (local), through `git config`.
     - `settings.json`: theme, font, recent-project and MCP preferences go to the user config directory (`~/.config/gitmaster/`).
     - `hook-approvals.json`: the list of script approvals by hash, in the data directory (`~/.local/share/gitmaster/`).
   - Sections, covering slices 1 to 8. The field-level list is in `docs/reference/configuration.md`:
     - *General*: appearance, UI and code fonts, recent-project cleanup, status watcher file limit.
     - *Git & Identity*: scope selector (Global vs This Repository), identity, default branch, editor and commit signing.
     - *Worktrees*: default root directory (`gitmaster.worktree.root`, D31) and safe-removal protection options.
     - *Diff & Files*: diff algorithm, context lines, ignore whitespace by default.
     - *Conflict Resolver*: default style (`merge.conflictStyle = zdiff3`) and rerere reuse.
2. **Performance in monorepos**: profiling and optimization of diff, status and revwalk in massive repositories.
3. **Alternative layouts**: a unified or stacked layout for smaller screens (Q9).
4. **Packaging and distribution**: native packaging (macOS, Linux), desktop metadata, and the icons from `design/visual-identity.md`.
5. **Documentation and product model**: end-user documentation, license terms and the premium product model (Q10).

Done when: every option of the app and of the Git environment can be inspected and adjusted in the settings modal, without editing configuration files by hand, and the binary is packaged for native installation.

## Cross-cutting risks

- GPUI: editable text, component ecosystem and licenses.
- Scale: status, graph and diff in massive repositories.
- Scope: reference clients have pull requests, worktrees, submodules and LFS. Worktrees enter v1 (D31); pull requests, submodules and LFS remain open (Q8).
