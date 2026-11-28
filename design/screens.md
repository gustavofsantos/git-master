# Screens

Screens: design decisions. Last updated: 2026-11-28 (the screens of the areas removed by D275 are gone). Status of each decision in `design/decisions.md`. The interactive mockups were made in the design conversation of 2026-10-16. This document keeps the decisions, not the exact look.

Visual references from mature desktop Git clients: a sidebar with a folder tree by prefix, a Working Copy with the commit composer above the file list, a diff with "Stage/Unstage chunk", and a commit context menu.

## Branch sidebar

Branches grouped by prefix (`feature/`), the classic view. State is calculated outside the UI thread.

- Virtualized list (`uniform_list` in GPUI), designed for hundreds of remote branches.

## Drag a file to move it (D109)

Drag one changed file from the Working Copy list onto a sidebar row. The ghost shows the file name. Each row answers while the pointer is over it:

- **Accepts**: highlighted, with the hint `Commit to <branch>` or `Move to <worktree>`.
- **Refuses**: dimmed, a "not allowed" pointer and the reason in the hint (conflicts, branch checked out elsewhere, missing folder, Git older than 2.38). The branch and the worktree of the window never accept.
- **Checking**: the conflict check runs after a short pause on the row, in the background, and is cancelled when the pointer leaves. The hint reads `Checking…` until the answer arrives.

Drop on a worktree: runs at once and the status bar offers **Open Worktree**. Drop on a branch: a popover on that row asks for the commit message. Drop on the Worktrees header or `+` opens New Worktree; drop on the Branches header or a prefix group asks for a branch name. The keyboard path is the palette and the file menu.

## Conflict resolution (D22)

Reference: conflict resolvers in IDEs. Three panes: left, result (editable), right.

- **Sides are labeled by role, not by ours/theirs.** In a rebase, `ours` and `theirs` are inverted. Show: the branch name, the role ("new parent") and the commit subject.
- Apply on its own what does not conflict, showing the result ("3 changes applied").
- Three actions per hunk: left, right, both. Base on demand (`merge.conflictStyle = zdiff3`).
- Counter "N of M conflicts resolved". Applying with conflicts pending replies with a message, instead of disabling the button.
- **rerere** reapplies recorded resolutions, showing "resolved by recorded resolution" with an option to review or forget it.
- The operation log records who resolved each hunk (human, rerere or script).
- Alternative layout plan (unified or stacked) for small screens (Q9).

## History and graph

- Lane color comes from a hash of the branch name (stable across sessions). Do not rely on color alone.
- **Default scope: the current branch**, with a visible scope chip and the options "all refs" and one ref. This matters in large repos with many people.
- Deterministic lane layout, in one top-down pass, with checkpoints every N lines so the user can scroll without recalculating.
- Performance: a `commit-graph` file (generation numbers) and changed-path Bloom filters. The revwalk streams in a separate thread.
- Content search (pickaxe, `git log -S` and `-G`).
- Risk: the per-commit graph is only legible with few lanes. Test early with a large real repository.

## Working Copy (D23)

- **Staged and read are orthogonal axes.** Staged means "goes into the commit". Read means "I have reviewed it". "Read" invalidates itself when the hunk's hash changes. It works as a reminder, never as an approval seal.
- One list with a tri-state checkbox (indeterminate) per folder, an always-visible filter, and grouping by directory.
- The composer is always visible. The `pre-commit` hook is Git's native hook (D29): its output appears as the commit error.
- Scale: status streamed ("scanning…"), `core.fsmonitor`, `core.untrackedCache`, sparse-checkout, a virtualized list, and generated files and lockfiles collapsed.
- Keyboard first: `j`/`k` navigate, space stages, `r` marks as read, `a` stages the hunk, `⌘↵` commits.

## Diff and line staging (D24)

- **Exact model, filtered view.** Staging always operates on the exact diff. "Ignore spaces" is only a display filter.
- Mechanics: build the new index blob (the index base plus the selected lines) and write it directly with libgit2, atomically. Testable invariant: staged plus unstaged equals the total change.
- Selection: a checkbox per line in the gutter, a counter per hunk, and a Vim-style visual mode (`V` selects, `s` stages, `u` unstages).
- Warning for a **−/+ pair staged in half**. The index would be left without the old line and without the new one, and may not compile.
- `histogram` (or `patience`) algorithm with an indentation heuristic. Moved-code detection (`--color-moved`). Intra-line diff only in visible hunks.
- Generated files: diff and staging collapsed via `.gitattributes` attributes (read-only).

## Settings screen (D38)

Planned for slice 9 (premium finish), the settings screen is a modal that gathers all app and Git settings in one place.

- **Access**: `⌘,` on macOS, `Ctrl+,` on Linux and Windows. The registered action is `open_settings` in `action_registry.rs`. It also appears in the command palette as `Open Settings`, and as a gear button in the footer. It closes with `Esc`, a click outside it, or the close button.
- **Persistence without a Save button (Principle 5)**: each change is saved at once, when the value changes or the text field loses focus. Writes stay within these boundaries:
  - Git config: written with `git config`, to `~/.gitconfig` (global scope) or `.git/config` (repository scope).
  - App settings: written to `settings.json` in the user's config directory (`~/.config/gitmaster/`, or under `$XDG_CONFIG_HOME`).
  - Nothing is written inside the repository working tree.
- **Sections**: General, Git & Identity, Worktrees (D31), Diff & Files, and Conflict Resolver.

For the field-level details of each section, see docs/reference/configuration.md.
