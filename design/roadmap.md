# Roadmap

What to build next and the known gaps worth closing. What works today is in `docs/`; the rules every change keeps are in `ARCHITECTURE.md`. The log of finished slices, with their per-item gaps and measurements, is in Git history: `git show 2089067:design/roadmap.md`.

## Order

1. Polish the two pillars (the Git client, and the workspace for working with code) until each part is excellent on its own. Removed areas come back only by the author's choice, on new machinery (`design/history.md`).
2. Technical risk first: measure before building on top of something uncertain.
3. Each slice is vertical and usable on its own, documented in `docs/` in the same change that makes it work.

## Open work

- **Look at the window.** Most recent UI work was checked by tests only. Go through the main flows headless, in both themes, before the first release.
- **History.** Content search (`git log -S`, debounced and cancellable). A performance gate: ignored benchmarks on generated repositories of 50,000 and 200,000 commits.
- **Code workspace.** Browsing a revision (branch, tag, commit) in the Code page and "Browse files at this commit". A performance gate on generated repositories of 100,000 and 1 million files: a Quick Open keystroke under 50 ms with the list ready, the first grep result under 1 s on 100,000 files.
- **Context menus** for commits and stashes.
- **Move a file to a branch or a worktree:** measure the drag gesture in a release build (auto-scroll during a drag, drop on a virtualized row, the ghost's cost) before it ships; the commit-message popover opens beside the sidebar, not on its row.
- **Conflict resolver:** keyboard shortcuts; a count of the changes Git applied on its own; a unified or stacked layout for small screens; a virtualized conflict list and a Result pane that does not re-shape its whole text on each change.
- **Workspaces in the window:** Follow, Start Branch Here and Update Workspace (the engine, the CLI and the terminal companion have them).
  - **Members page.** A page in the sidebar, shown only while the window is on a workspace: one row per member with its branch, upstream state, working tree state and what the workspace does not record yet. The member's menu holds Start Branch Here…, Follow…, Open Member, Open in New Window, Reveal in File Manager and Remove from Workspace….
  - **Switch a member's branch from its row,** at once, one member at a time: the branch button opens a filterable picker (local, then remote, **Create branch … from <base>**, **Follow a remote branch…**); a branch checked out in another worktree is listed dimmed with where it is. The button shows **Switching to <branch>…** while Git runs; a refusal shows Git's message under the row with **Show in Changes**. No confirmation and no batch apply: changing several members is several clicks, by the author's choice, to keep the window simple.
  - **Members in Changes › Uncommitted.** Each member is a group that opens to its changed files, with the full diff and staging by file, chunk and line; the workspace's own files are a group of their own. The commit composer follows the selection: it commits in the member the selected file belongs to (**Commit on <branch>**, labelled with the member), so a member is committed without leaving the workspace.
  - Mockups: the design canvas "GitMaster — Workspace management", https://claude.ai/artifact/6utLw5Pxt6j5ubEDA58aDE
- **Settings dialog.** One place for every preference, saved at once, within the persistence rules.
- **Packaging:** a macOS build in CI and a prebuilt macOS binary.
- **Local review in the window.** The terminal companion writes and reads review comments through the engine's review commands; the window ignores them. Next: the same there; the "before" and "after" snapshots of a handled comment, so the person sees what changed for it even after the lines around it changed; comments on the index, a commit or a stash, not only the working tree; a draft that collects several comments and opens them at once, so an agent working in a loop does not start before the review is written. Then the other agent reads the MCP server had, as CLI commands, one at a time by the author's choice.

## Known gaps

- **Fetch, pull and push** have no timeout or cancel; a stuck fetch holds the remote slot until Git finishes. `GIT_TERMINAL_PROMPT=0` does not stop an `ssh` password prompt when the app is started from a terminal.
- **Delete merged branches** does not detect squash or rebase merges.
- **Stashes:** the untracked files of a stash are not in its file list or diffs; apply runs without `--index`.
- **Reflog:** a refresh re-reads only the first page.
- **Discard:** an intent-to-add file (`git add -N`) is removed from the index and the disk, not restored.
- **Submodules in a workspace:** every status refresh reads every submodule again and superseded reads are not killed; measure with many members in a release build. One failing submodule grep fails the whole search.
- **Open the file from a diff:** the line can be off on the staged side and for a commit diff, because the viewer reads the file on disk.
- **Conflict resolver:** the rebase's left-side label names `onto`, while stage 2 is the partially rebased HEAD; a hand resolution identical to a recorded one reads as recorded; Review replaces the Result text, so edits made there before are lost.
- **Syntax highlighting:** the whole file is parsed on every read; binary growth and the macOS build were not measured.
- **Offline manual (`gitmaster manual`):** table columns are left-aligned whatever the Markdown says; code blocks are not highlighted; the width is not read from the terminal (`--width` sets it).
- **Window size:** no minimum, so a window narrower than about 500 px zeroes the main area.
- **Review comments:** the author is what the caller says (`--agent`, `GITMASTER_AGENT`), so "only the person resolves" holds for agents that name themselves; a second clone of a repository has its own comments; `list` reads each commented file whole, with no ceiling on the number of comments. In the terminal companion, a comment's text box has no `$EDITOR` route as the Merge screen has; a thread shows on a diff line only when that line is the working tree's (a staged file changed again shows none on its staged side); a comment whose lines were all removed is shown under the line above without checking that line's text.

## Cross-cutting risks

- **Editable, virtualized text in GPUI,** for the resolver's Result pane.
- **Scale:** status (with fsmonitor), the graph and the diff in massive repositories.
- **Scope:** pull requests and LFS remain out.
