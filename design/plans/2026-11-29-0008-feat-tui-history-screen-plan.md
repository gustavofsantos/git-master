---
title: TUI History Screen - Plan
type: feat
date: 2026-11-29
topic: tui-history-screen
artifact_contract: ce-unified-plan/v1
product_contract_source: ce-brainstorm
execution: code
---

# TUI History Screen - Plan

## Goal Capsule

- **Objective:** An engineer working in the terminal companion can see how the repository's commits connect, branches and merges included, and open any commit from that view, without leaving the terminal.
- **Means:** A new History screen in `gitmaster tui` that draws the commit graph with box-drawing glyphs, one row per commit, from a lane layout shared with the window (KTD1).
- **Product authority:** This plan. Its behavior lands first in `docs/guide/terminal-companion.md` (and `docs/guide/history.md` where the window's History page is described), with `Planned` markers, and the choices are recorded as D278 in `design/decisions.md` (U1). AGENTS.md, `docs/` and the Decided entries of `design/decisions.md` outrank this plan where they disagree; D87 binds the lane rules.
- **Execution profile:** One series of commits on `develop`, one per unit, with no PR or feature branch (AGENTS.md "Working in the repository"). Push only when the author asks.
- **Stop conditions:** Stop and ask the author if moving the layout into `gm-view` changes any row the window draws, or if the screen cannot stay smooth in a release build on a repository with tens of thousands of commits.
- **Open blockers:** None.

**Product Contract preservation:** changed: R2 (the author is dropped: `CommitSummary` carries none, and adding it would widen the schema for this screen alone; connector rows are added, as in the sketch the author chose), R6 and R12 (connector rows are not selectable, and carry lane colors), R3 (the layout is shared through `gm-view`), R9 (a rebased or force-pushed ref reloads the list from the top), R10 (a refresh restarts the walk from the top). The pre-mortem of the first commit found these three conflicts with the code: R10 against D87, the layout living in the GPUI crate, and a paging failure after a ref moves. R2's author was found while planning. Every other R, AE and decision is unchanged.

---

## Product Contract

### Summary

The terminal companion gets a History screen of its own, a new screen on the stack and not a change to the Commits section of Status. It lists the commits of every reference, newest first in topological order, with a graph column drawn in box-drawing characters. Selecting a commit and pressing Enter opens that commit on the existing Diff screen. The screen only reads.

### Key Decisions

- **Compact rows with rounded lanes and connector rows.** One commit row per commit (`●` node, `│` lanes) and, only where lanes split or join, a connector row without text under it (`├─╮`, `│╭╯`, as in the sketch). It is the densest of the four shapes sketched. Governs R2, R3, R12. (session-settled: user-directed: chosen over boxed commits with arrows, two-line rows and a graph-plus-detail pane: it fits the most commits on a terminal screen; and over drawing a merge on the commit's own row: the sketch the user picked showed connector rows.)
- **All refs by default.** Branching and merging only show when more than one branch is listed. Governs R1. (session-settled: user-approved: chosen over the current branch alone and over a current-branch default with a widening key.)
- **Read-only.** Governs R7. (session-settled: user-approved: chosen over copy actions and over checkout, cherry-pick and revert.)
- **Lane rules come from D87.** The terminal has no hover and fewer colors, so the glyphs and colors adapt, but the layout and lane assignment do not change.

### Requirements

**Graph and rows**

- R1. The History screen lists the commits of `--branches --remotes --tags` plus HEAD, in topological order, newest first, loaded in pages as the cursor nears the end.
- R2. Each commit takes one row: graph lanes, short hash, ref chips (branches, remotes, tags, HEAD), subject and age. Where lanes split or join between two commits, a connector row of lane glyphs with no text sits between them; where they do not, none does.
- R3. Lanes follow D87, drawn from the layout the window uses: a single top-down pass so a commit's row does not change when a page is added to the same walk, up to 8 columns with `+N` for the rest, and lane colors from the terminal palette as the rest of the companion does.
- R4. The HEAD commit's node is drawn differently from the others, so it does not rely on color alone.

**Navigation**

- R5. The screen is a stack screen like Diff and Blame: it keeps its cursor and scroll when the engineer goes back to it from a commit, and the bottom line shows its place in the path (`status › history`).
- R6. Connector rows are not selectable: the cursor moves from commit to commit, `/` finds only commits, and the page size counts commits. Enter on a commit opens it on the Diff screen. `/` searches the loaded rows, with `n` and `N` to move between matches, as on the other screens.
- R7. The screen runs no command that writes to the repository.
- R8. A key narrows the list to the current branch and back to all refs. The screen shows which scope is active.

**Behavior of the screen**

- R9. Reading history never blocks the screen: pages stream in, and a superseded read is cancelled and its late answer dropped, as for other reads (AGENTS.md "Code layout"). When a page cannot continue its walk because a ref moved (a rebase or a force-push removed the last commit the list holds), the screen reloads from the top without an error and keeps the cursor on its commit when that commit is still in the list.
- R10. The screen follows the repository: when the refs change while the screen is open, the list is read again from the top, so a commit made outside GitMaster appears at the top, and the cursor stays on its commit when that commit is still in the list. Rows are stable within one walk (R3), not across a reload.
- R11. The screen fits the 80-by-24 minimum. When the graph needs more columns than fit beside the subject, the subject is shortened first, never the node.
- R12. A connector row carries the lane colors of the lanes it draws, and a run of commits on one lane with no split or join has no connector row.

### Acceptance Examples

- AE1. **Covers R1, R2, R3, R6.** Given `main` with a merged `feat/login` branch and an open `fix/typo`, the screen draws the merge as a `├─╮` connector row under the merge commit, keeps the three lanes in stable columns, and adds no row above a commit when the next page loads; the cursor steps from the merge commit to the next commit without stopping on the connector.
- AE2. **Covers R5, R6.** Given the cursor on the third commit, Enter opens its Diff; `q` returns to History with the cursor on the third commit.
- AE3. **Covers R3.** Given a history with ten parallel lanes, rows show eight lanes and `+2`.
- AE4. **Covers R9.** Given the screen holds three pages and the branch is rebased from another pane, the next page does not append commits of another walk: the list is read again from the top, with the cursor on its commit if that commit survives, and on the first row if it does not.
- AE5. **Covers R10.** Given the screen is open and a commit is made from another pane, the new commit appears on the first row and the cursor stays on the commit it was on.

### Scope Boundaries

- **Deferred for later:** a detail pane beside the graph, boxed commits with arrows, two-line rows, an author on the row (needs the author in `CommitSummary`), file history, searching by commit text (pickaxe), and Git actions on a commit (checkout, cherry-pick, revert, copy).
- **Not part of this plan:** changes to the window's History page, and the Commits section on Status (it stays as it is).

### Success Criteria

- The screen scrolls smoothly in a release build on a repository with tens of thousands of commits.
- A history with merges reads correctly at a glance: each lane can be followed from its tip to where it joins.

### Sources / Research

- `design/decisions.md`: D87 (graph layout), D32 (history reads), D36 (lane colors), D139 (history scope).
- `docs/guide/history.md`: the window's History page, graph and scope.
- `docs/guide/terminal-companion.md`: the screen stack and the Status Commits section.
- `design/plans/2026-11-28-2017-feat-tui-merge-tool-plan.md`: the previous TUI screen, as a model.
- Visual sketch of four graph shapes (A to D), discarded after the choice of A.

---

## Planning Contract

### Key Technical Decisions

- KTD1. **The lane layout moves to `gm-view`; the window keeps its pixel geometry.** `GraphLayout`, `GraphRow`, `Link`, `Shift`, `Tint`, `MAX_COLUMNS`, `named_tint`, `GRAPH_SLOTS` and `name_hash` go to a `gm-view` module, and `gm-ui` re-exports them. The terminal then draws the same rows as the window, with no second implementation of D87. `gm-tui` depends on `gm-view` and not on `gm-ui`, which depends on GPUI, so sharing through `gm-ui` is not possible. Governs R3. Rejected: a second layout in `gm-tui` (two copies of D87 drift), and a `gm-tui` dependency on `gm-ui` (it pulls GPUI into the terminal build).
- KTD2. **History owns the engine's single walk while it is on the stack.** The engine keeps one history session; a new `LoadHistory` supersedes it, and a `LoadHistoryPage` after a superseded session silently starts a HEAD-only walk (`crates/gm-core/src/engine.rs`, `start_history`). Status starts its own walk on every range reload (`ui.rs`, `RevisionRangeLoaded`), which would supersede History's and make the next page append HEAD commits to an all-refs list. So Status's Commits read is deferred while History is open and asked again when History closes, and History sends a page only while it knows its own walk is the live one; any doubt reloads from the top (KTD4). Whether History is open is read from `stack.trail()` at the moment a read is about to start, as the `blame/` and `file/` addresses are, not tracked through open and close hooks: a screen leaves the stack by back, close, a click on the trail, re-opening an address, or the depth cap, and a hook would miss some of these. Governs R9, R10. Rejected: changing the engine so a page names its scope (a wider change to a shared command for one front end).
- KTD3. **History data lives in `Repo`, like Blame, and the screen builds its rows from it.** `Repo::history` holds the commits read, the `GraphLayout` extended page by page, the scope, `more`, and the state of the walk. A `history_screens` module builds the screen's sections from it, as `blame_screens` does, so the logic is tested without a terminal. Governs R1, R5, R6.
- KTD4. **A reload keeps the cursor by commit id.** On a reload (a refresh, a scope switch, a page that cannot continue its walk) the screen remembers the oid at the cursor and the number of rows it held, then pages forward until that oid is read or the old row count is reached; the cursor moves to the oid when found, else to the first row. No guess about where the commit went. A reload happens once per cause: a failure of a first page, or of a reload itself, shows the error and stops, so a failing Git cannot loop. Governs R9, R10, AE4, AE5.
- KTD6. **A connector row is derived from two layout rows and is not an item.** Between commit rows `i` and `i+1`, the lanes leaving row `i` (its `outgoing` and `through`) and the lanes reaching row `i+1` (its `incoming`, `converging` and `shifts`) already say which columns split or join; a pure function in `gm-tui` builds the connector glyphs from the pair, or none. The tree's items stay one per commit, so the cursor, `/` search and paging need no change for them. Governs R2, R6, R12. Rejected: connector rows as tree items (the cursor would have to skip them everywhere).
- KTD5. **Ref chips and HEAD come from `CommitSummary::refs`; the author is not shown.** The row has only what `CommitSummary` carries. Governs R2, R4.

### Assumptions

- The window's graph rows are tested by the property and performance tests in `crates/gm-ui/src/history_graph.rs`; they move with the layout and keep passing unchanged.
- A terminal palette has no accent that is neither a state color nor the trunk color beyond blue, magenta, cyan and their bright forms; U4 picks five of them for `GRAPH_SLOTS` lanes, and none is red, yellow or green (D87).

### Key Technical Design

The walk's life while History is open (directional):

```text
Status open        History opens                 History closes
    |                   |                              |
 walk: Status's    LoadHistory(AllRefs)   page, page, ...   reload Status's walk
    |                   |  owns the walk          |              |
    |                   |  refresh / page failure |              |
    |                   |  --> LoadHistory again (cursor kept by oid)
```

---

## Implementation Units

| U-ID | Title | Files (key) | Depends on |
|---|---|---|---|
| U1 | Docs and decision first | `docs/guide/terminal-companion.md`, `design/decisions.md` | none |
| U2 | Share the lane layout through `gm-view` | `crates/gm-view/src/history_graph.rs`, `crates/gm-ui/src/history_graph.rs` | none |
| U3 | History data and walk ownership | `crates/gm-tui/src/data.rs`, `ui.rs`, `history_screens.rs` | U2 |
| U4 | Draw the graph rows and connectors | `crates/gm-tui/src/draw.rs`, `graph_cells.rs` | U2, U3 |
| U5 | Reach, keys and paging | `crates/gm-tui/src/nav/defaults.rs`, `ui.rs` | U3, U4 |
| U6 | Real-Git check and status | `crates/gm-tui/tests/history_real_git.rs`, `docs/`, `design/roadmap.md` | U5 |

### U1. Docs and decision first

- **Goal:** The documentation states the desired behavior before the code does, with `Planned` markers, and the choices are recorded.
- **Requirements:** R1 to R12.
- **Files:** `docs/guide/terminal-companion.md` (the screens table and a History section), `docs/reference/keyboard-shortcuts.md` if the terminal keys are listed there, `design/decisions.md` (D278), `design/roadmap.md`.
- **Approach:** Add History to the screens table and a section that describes the screen in the present tense with a `> **Planned.**` marker on each missing part (scope, graph, refresh, Enter). D278 (the next free number) records: the screen is a new stack screen, the shape A choice, all refs as the default, read-only, the layout shared through `gm-view` (KTD1), History owning the walk (KTD2) and the reload rule (KTD4), and the author left out (KTD5). Run `make docs`.
- **Test scenarios:** Test expectation: none -- documentation; `make docs` is the check.
- **Verification:** `make docs` passes and `make docs-status` lists the History section with its markers.

### U2. Share the lane layout through `gm-view`

- **Goal:** The window and the terminal draw from one layout, with no behavior change in the window.
- **Requirements:** R3.
- **Dependencies:** none.
- **Files:** `crates/gm-view/src/history_graph.rs` (new), `crates/gm-view/src/lib.rs`, `crates/gm-ui/src/history_graph.rs`, `crates/gm-ui/src/worktree_list.rs` (`name_hash`), `crates/gm-ui/src/theme.rs` (`GRAPH_SLOTS`).
- **Approach:** Move the layout types and `GraphLayout` with its tests to `gm-view`; keep the pixel geometry (`column_x`, `graph_width`, `drawing`, `Line`, `Drawing`) in `gm-ui`, which re-exports the moved items so its callers do not change. `GRAPH_SLOTS` (5) and `name_hash` (FNV-1a, D87) move with the layout and `gm-ui` imports them from there.
- **Execution note:** Characterization first: the existing tests move unchanged, and a refactor commit changes no behavior.
- **Patterns to follow:** `crates/gm-view/src/diff_rows.rs`, which moved out of `gm-ui` for the same reason (D235).
- **Test scenarios:**
  - The moved property tests and the 2-second performance test pass in `gm-view` as they did in `gm-ui`.
  - A tip named `main`, `origin/main`, `master` or `trunk` takes the trunk tint; any other name takes the same slot as before (a pinned value for `feature/x`).
  - `cargo test -p gm-ui` still passes with no change to its tests.
- **Verification:** `make check`; `gm-view` has no GPUI dependency (`cargo tree -p gm-view`).

### U3. History data and walk ownership

- **Goal:** The engine's reads fill a History screen model that owns the walk and survives a moved ref.
- **Requirements:** R1, R5, R7, R9, R10, R11 (columns), AE4, AE5.
- **Dependencies:** U2.
- **Files:** `crates/gm-tui/src/data.rs` (`Repo::history`), `crates/gm-tui/src/ui.rs` (`Screen::History`, `Pending`, event handling), `crates/gm-tui/src/history_screens.rs` (new), `crates/gm-tui/src/status.rs` (`Item`).
- **Approach:** Add `Screen::History`, an address `history`, and `Item::HistoryCommit { index }`. `Repo::history` holds `commits`, a `GraphLayout` extended with each page, the scope, `more`, and a walk state (`Starting`, `Open`, `Lost`). Opening the screen sends `LoadHistory` with the scope; the answer is told from Status's by a distinct `Pending` value (KTD2). Status's Commits read is deferred while History is on the stack and asked again when it closes. A page that fails with "not in the history", a scope switch, and a refresh each go to the `Lost` state, which sends `LoadHistory` again and keeps the cursor by oid (KTD4). That failure is not shown as a failed operation (R9); any other failure, and a failure of a first page, is. An unborn HEAD shows a note, not an empty graph.
- **Execution note:** Test-first: the model tests below drive `App::apply` with events, as the Blame and Commits tests in `ui.rs` do.
- **Patterns to follow:** `blame_screens.rs` and the `Pending::Blame` flow in `crates/gm-tui/src/ui.rs`.
- **Test scenarios:**
  - Opening the screen sends `LoadHistory { scope: AllRefs }` once; the answer fills commits and layout.
  - Covers AE4. After three pages, a failed page (the walk lost) sends `LoadHistory` again, not `LoadHistoryPage`; the new list replaces the old; the cursor is on the same oid when present, and on the first row when not.
  - Covers AE5. A refresh while open sends `LoadHistory`; a new first commit appears and the cursor stays on its oid.
  - A cursor past the first page (commit 900) survives a reload: pages are read until its oid is found.
  - Git failing on every read does not loop: a failed first page or reload shows the error and sends nothing more; the "not in the history" page failure shows no error banner.
  - A click on the `status` step of the trail with History open closes it, and Status's deferred Commits read is sent.
  - A file save (a `StatusLoaded` with the same HEAD and branch) does not reload the list.
  - Status's range reload while History is open sends no `LoadHistory` on Status's behalf; closing History sends it.
  - A `HistoryLoaded` answer for Status's read does not enter the History list, and the reverse (told apart by operation id).
  - Unborn HEAD shows the note and no rows.
  - A scope switch to current branch sends `LoadHistory { scope: CurrentBranch }` and shows the scope.
- **Verification:** the model tests above; `make check`.

### U4. Draw the graph rows and connectors

- **Goal:** Each commit shows its graph glyphs, hash, ref chips, subject and age within the screen's width, with a connector row under it where lanes split or join.
- **Requirements:** R2, R3, R4, R11, R12, AE1, AE3.
- **Dependencies:** U2, U3.
- **Files:** `crates/gm-tui/src/graph_cells.rs` (new, pure), `crates/gm-tui/src/draw.rs`, `crates/gm-tui/src/color.rs` (lane colors).
- **Approach:** A pure function turns a `GraphRow` into a fixed-width row of `(glyph, Tint)` cells: `●` node and a distinct node for HEAD (R4), `│` through lanes, and `+N` after eight columns. A second pure function builds the connector row from a commit's row and the next one (KTD6): `├` `─` `╮` `╭` `╯` `╰` `┴` `┬` where lanes split, join or shift, or nothing when the lanes only continue. How a connector row is drawn under a tree row that has no item of its own (extra line height for the commit row, or a second line drawn by the same item) is chosen in this unit, with the cursor and scroll arithmetic tested for it. A second function maps a `Tint` to a terminal color from the palette (Trunk dim; five slots from blue, magenta, cyan and their bright forms; none red, yellow or green). `draw.rs` adds the commit-row line for `Item::HistoryCommit`: graph cells, short hash in the commit color the Status row uses, ref chips, subject cut first when the line is too narrow (R11), age with `relative_time`.
- **Patterns to follow:** the `Item::Commit` row in `crates/gm-tui/src/draw.rs`; `crates/gm-view/src/time.rs`.
- **Test scenarios:**
  - Covers AE1. A merge commit's row is followed by a `├─╮` connector row, and the next commits keep the merged lane in the same column.
  - A run of commits on one lane draws no connector rows.
  - Lanes that cross in a connector row produce a junction glyph, not two overlapping lines, and a fork and a join at the same boundary share one connector row.
  - The connector row carries the lane colors of the lanes it draws (R12).
  - Covers AE3. A row with ten lanes produces eight columns and `+2`.
  - The HEAD node differs from an ordinary node; a root commit has no lane below the node.
  - A line wider than the terminal cuts the subject and never the node or the hash (80 columns, eight lanes).
  - No lane tint maps to a red, yellow or green terminal color.
- **Verification:** the pure tests; `make check`; a screenshot read of the screen in a tmux pane on a repository with merges (AGENTS.md: say plainly if nothing was seen in a window).

### U5. Reach, keys and paging

- **Goal:** The engineer opens the screen from Status, moves through it, pages, narrows the scope and opens a commit.
- **Requirements:** R5, R6, R8, R1 (paging), AE2.
- **Dependencies:** U3, U4.
- **Files:** `crates/gm-tui/src/nav/defaults.rs` (actions and keys), `crates/gm-tui/src/ui.rs` (action handling and `allowed`), `crates/gm-tui/src/tips.rs`, `crates/gm-tui/src/help.rs`.
- **Approach:** Register `history.open` (group Go to), allowed on Status, and `history.scope` (group Go to), allowed on History; choose the keys from the existing map (`g h` for open as a go-to, a menu key for the scope; the unit checks for collisions in `defaults.rs`). Enter on a commit calls `open_diff(DiffKind::Commit(oid))`. When the cursor is within a screen of the end and `more` holds and the walk is `Open`, send `LoadHistoryPage` after the last oid; never while `Lost` or `Starting` (KTD2). `/` search uses `Item::text` for the commit row (subject, hash and refs).
- **Patterns to follow:** `blame.open` in `nav/defaults.rs` and `ui.rs`; the `open_diff` call for `Item::Commit`.
- **Test scenarios:**
  - Covers AE1. Down from a merge commit lands on the next commit, not on its connector row; `/` finds no connector row; a page of 200 commits counts commits only.
  - Covers AE2. Enter on the third commit opens the commit's Diff; back returns with the cursor on the third commit.
  - The cursor within a screen of the end sends one `LoadHistoryPage` with the last oid; a second move before the answer sends none.
  - No page is sent while the walk is lost or starting.
  - `history.open` is offered on Status and not on the Keys screen; `history.scope` only on History.
  - `/` finds a commit by subject and by a ref name; `n` and `N` move between matches.
  - The trail reads `status › history`, and a click on `status` goes back.
- **Verification:** the model tests; `make check`.

### U6. Real-Git check and status

- **Goal:** The screen is proved against a real repository with a merge, and the docs and roadmap say what is done.
- **Requirements:** R1, R3, R9, AE1, AE4.
- **Dependencies:** U5.
- **Files:** `crates/gm-tui/tests/history_real_git.rs` (new), `crates/gm-core/tests/history_real_git.rs` (extend if a read gap shows), `docs/guide/terminal-companion.md`, `docs/reference/keyboard-shortcuts.md`, `design/roadmap.md`.
- **Approach:** A temporary repository with `main`, a merged branch and an open branch, driven through the `App` with the real engine as `crates/gm-tui/tests/open_real_git.rs` does: open the screen, read the rows, check the merge row and the lane columns, then rebase a branch outside the app and check the reload (AE4). Remove the `Planned` markers the code now meets, set the page's `status`, and mark the slice done in the roadmap with its known gaps (the author is not shown; refresh is by the signal U3 chose).
- **Test scenarios:**
  - Covers AE1. The real merge draws `├─╮` and the lane columns stay put across pages of 200 (use a history longer than one page).
  - Covers AE4. A rebase of a branch after the first page: the next page does not mix walks; the list reloads.
  - Reading the history writes nothing: the repository's refs and files are the same before and after.
- **Verification:** `make check`; `make docs-status` shows no `Planned` marker left for this section.

---

## Verification Contract

- `make check` after each unit (lint with clippy pedantic, audit, docs, tests). `make docs` after U1 and U6.
- `cargo test -p gm-view -p gm-ui` after U2; `cargo test -p gm-tui` after U3 to U6; real-Git tests in `crates/gm-tui/tests/`.
- A release-build look at the screen on a large repository (tens of thousands of commits) for scrolling and paging, driven in tmux; say plainly if no display was available.
- Security issues found by `make audit` are fixed in the same session (AGENTS.md).

## Definition of Done

- Every unit is committed on `develop` with a conventional message; nothing is pushed unless the author asks.
- `make check` passes; `docs/` matches the app, the section's `Planned` markers are gone, and D278 is recorded.
- The window's History page behaves as before (U2's tests unchanged).
- No dead code from abandoned attempts remains in the diff.

## Risks & Dependencies

- **One engine walk shared by two screens (KTD2).** The main risk: a page after a superseded walk silently reads HEAD only. Mitigated by History owning the walk and by the tests in U3; a command that names its scope would remove the risk, and is deferred.
- **Refresh signal.** What tells the screen that refs changed is chosen in U3 (a changed HEAD or branch in the status refresh, plus a manual reload key). A ref change that neither sees shows on the next manual reload.
- **Lane colors on a terminal palette.** Five non-state colors are scarce; U4 reports what it picked and whether neighbours are distinguishable.

## Outstanding Questions

**Deferred to Implementation**

- The exact keys for `history.open` and `history.scope`, checked against `nav/defaults.rs` in U5.
- The cheapest signal that the refs changed while the screen is open (U3). It must not be every status refresh, which fires on each file save.
