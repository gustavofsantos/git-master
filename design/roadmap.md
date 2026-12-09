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
- **Workspaces in the window:** Mirror, Start Branch Here and Update Workspace (the engine, the CLI and the terminal companion have them).
  - **Members page, next:** the member's menu (Start Branch Here…, Mirror…, Open Member, Open in New Window, Reveal in File Manager, Remove from Workspace…); in the branch list, **Create branch … from <base>** with a chosen base (today a new branch starts at the member's HEAD).
  - **Members in Changes, next:** a member's group folds and unfolds, with its own header row and its own checkbox; the folder rows of a member's files are shown relative to the member.
  - Mockups: the design canvas "GitMaster — Workspace management", https://claude.ai/artifact/6utLw5Pxt6j5ubEDA58aDE
- **Settings dialog.** One place for every preference, saved at once, within the persistence rules.
- **Packaging:** a macOS build in CI and a prebuilt macOS binary.
- **Review, next.** The branch's commits, each with its stacked diff, reachable from the review (the mockup's Commits tab; the Changes page has no room for a fifth tab, so where it goes is the author's call). Then: the "before" and "after" snapshots of a handled comment, so the person sees what changed for it even after the lines around it changed; comments on the index, a commit or a stash, not only the working tree; when a review message stops applying (rounds of review). Then the other agent reads the MCP server had, as CLI commands, one at a time by the author's choice.

## Known gaps

- **Fetch, pull and push** have no timeout or cancel; a stuck fetch holds the remote slot until Git finishes. `GIT_TERMINAL_PROMPT=0` does not stop an `ssh` password prompt when the app is started from a terminal.
- **Delete merged branches** does not detect squash or rebase merges.
- **Stashes:** the untracked files of a stash are not in its file list or diffs; apply runs without `--index`.
- **Reflog:** a refresh re-reads only the first page.
- **Discard:** an intent-to-add file (`git add -N`) is removed from the index and the disk, not restored.
- **Members of a workspace:** every status refresh of the workspace reads each member's status again, one `git status` after another before the answer goes out, and their files keep the previous read until the new one arrives; measure with many members in a release build. A `git add` run outside the app inside a member is not seen until something else refreshes, since the member's index lives in its clone's `.git`. The Members page draws every row, without virtualization.
- **Submodules in a workspace:** every status refresh reads every submodule again and superseded reads are not killed; measure with many members in a release build. One failing submodule grep fails the whole search.
- **Open the file from a diff:** the line can be off on the staged side and for a commit diff, because the viewer reads the file on disk.
- **Conflict resolver:** the rebase's left-side label names `onto`, while stage 2 is the partially rebased HEAD; a hand resolution identical to a recorded one reads as recorded; Review replaces the Result text, so edits made there before are lost.
- **Syntax highlighting:** the whole file is parsed on every read; binary growth and the macOS build were not measured.
- **Offline manual (`gitmaster manual`):** table columns are left-aligned whatever the Markdown says; code blocks are not highlighted; the width is not read from the terminal (`--width` sets it).
- **Window size:** no minimum, so a window narrower than about 500 px zeroes the main area.
- **Review comments in the window:** no comments in the Code viewer, though the terminal companion's File screen has them; no key to go from comment to comment, nor to show or hide the resolved ones (they show folded); the comment button shows only under the pointer, so it cannot be reached by keyboard on the Branch and Compare tabs; the text of a thread is cut to the width of the list, and a line too long for it without a space is clipped.
- **Review tab:** the comments of a branch are those written while it was checked out, so a comment written on a detached `HEAD` or on another branch is not in its review; **Show in Diff** opens the file's diff but does not scroll to the comment's line; the cards are drawn without virtualization; a card's code line too long for it is clipped; Copy Review names the base only once the Branch tab has read it.
- **Review comments:** the author is what the caller says (`--agent`, `GITMASTER_AGENT`), so "only the person resolves" holds for agents that name themselves; a second clone of a repository has its own comments; `list` reads each commented file whole, with no ceiling on the number of comments. In the terminal companion, a comment's text box has no `$EDITOR` route as the Merge screen has; a thread shows on a diff line only when that line is the working tree's (a staged file changed again shows none on its staged side); a comment whose lines were all removed is shown under the line above without checking that line's text.
- **Diff review (stacked diff):** Viewed marks live in memory only and are lost when the app quits; uncommitted files are not in the continuous list with the branch's files (they keep their own single-file diff); **N unchanged lines** cannot be unfolded; the commit tag needs one `git blame` per file (first 100 files), not measured on a large range in a release build; diff syntax colors stop past 4,000 lines per pane; the terminal companion still stages single lines, the window does not.
- **Agent reviewers and verdicts:** the terminal companion shows neither verdicts nor severities; the window's Review panel draws every row without virtualization and shows only on the Branch and Uncommitted scopes, and a verdict's summary is never cut; the change now is read again on every status refresh while a verdict exists; `change` and `verdict` judge the repository the command runs in, not each member of a workspace; the change is read by `git add -A` on a copy of the index, which writes loose objects and is not measured on a large working tree.

## Cross-cutting risks

- **Editable, virtualized text in GPUI,** for the resolver's Result pane.
- **Scale:** status (with fsmonitor), the graph and the diff in massive repositories.
- **Scope:** pull requests and LFS remain out.
