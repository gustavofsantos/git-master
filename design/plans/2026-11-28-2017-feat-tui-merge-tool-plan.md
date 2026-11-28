---
title: TUI Merge Tool - Plan
type: feat
date: 2026-11-28
topic: tui-merge-tool
artifact_contract: ce-unified-plan/v1
product_contract_source: ce-brainstorm
execution: code
---

# TUI Merge Tool - Plan

## Goal Capsule

- **Objective:** An engineer whose merge, rebase, cherry-pick or revert stopped on conflicts can resolve every conflicted file from the terminal companion, without leaving it, and without hand-editing the whole file in an editor.
- **Means:** A merge screen in `gitmaster tui`: the two sides side by side on top, the Result across the full width below, all three on one shared scroll. It is built on the engine's existing conflict commands (`ReadConflict`, `ResolveConflict`, `ForgetRecordedResolution`).
- **Product authority:** This plan. Its behavior lands first in `docs/guide/terminal-companion.md` and `docs/guide/conflicts.md`, following the docs-first rule. The scope it adds beyond D235 is recorded as D277 in `design/decisions.md` (U1). AGENTS.md, `docs/` and the Decided entries of `design/decisions.md` outrank this plan where they disagree.
- **Execution profile:** One series of commits on `develop`, one per unit, with no PR or feature branch (AGENTS.md "Working in the repository"). Push only when the author asks.
- **Stop conditions:** Stop and ask the author if sharing the resolver model would change any behavior of the app's resolver, or if the filler-row layout cannot stay smooth in a release build on a file with several thousand lines.
- **Open blockers:** None.

---

## Product Contract

### Summary

A merge screen for the terminal companion. The two sides of a conflicted file sit side by side on top, labeled by role. The Result spans the full width below. Filler rows keep the three panes on the same rows, so one scroll moves all three. The engineer picks a side for each conflict, or writes that conflict's text in their own editor, then applies, and the file is written and staged.

### Problem Frame

The terminal companion (D235) runs in a tmux pane next to the engineer's shell or a coding agent. When a merge or rebase stops on conflicts, Status marks the conflicted files but offers no way to resolve them. The engineer has to switch to the app's resolver, an external merge tool or their editor's conflict markers, which breaks the flow the companion exists to keep. The engine already reads and resolves conflicts for the app (D114), so the missing piece is a terminal front end for it.

### Key Decisions

- **Two sides over the Result, not three columns.** Each side gets half the width, and the Result keeps the full width, which suits the 80-column minimum. Governs R1. (session-settled: user-directed — chosen over the app's three-column layout: the layout the engineer asked for, modeled on editor merge views.)
- **Filler rows with one shared scroll.** Every region takes the same number of rows in all three panes, so a row is the same place everywhere. Governs R3, R4, R5. (session-settled: user-directed — chosen over lining the panes up at the cursor with no filler, and over showing only the current conflict's sides: the panes must stay consistent all the way down.)
- **An unresolved conflict shows as a placeholder band in the Result, not raw markers.** Raw markers would make every conflict as tall as markers plus base plus both sides. Governs R6. (session-settled: user-directed — chosen over raw zdiff3 markers and over showing the left side as a default.)
- **Text is written in `$VISUAL`/`$EDITOR`, not in the pane.** The TUI already hands files to the engineer's editor; an in-pane editor for a whole file is the largest option and is not needed. Governs R9. (session-settled: user-directed — chosen over choices only and over an editable Result pane.)
- **The editor opens the current conflict only.** Editing the whole file would break the mapping from Result rows to conflicts that alignment depends on. Governs R9, R10. (session-settled: user-directed — chosen over editing the whole file with best-effort re-alignment, and over handing the file off and leaving the merge screen.)
- **The merge screen sits behind the same preview flag as the app's resolver.** It is the same feature on the same engine, so one flag governs both front ends. Governs R16.
- **The TUI records who resolved each hunk.** Sharing the app's resolver model sends the origins at no extra cost. Governs R19. (session-settled: user-approved — chosen over keeping it deferred: the shared model already computes it, and stripping it would take extra code.)

### Requirements

**Layout and alignment**

- R1. The merge screen shows the left side and the right side as two columns on top, and the Result across the full width below them.
- R2. Each side is labeled by role, as in the app's resolver: branch name, role (such as **new parent**) and the subject of its commit. The names *ours* and *theirs* do not appear.
- R3. Every region of the file, whether shared lines or a conflict, takes the same number of rows in all three panes. The shorter panes get filler rows that read as filler, not as file content.
- R4. One scroll offset and one cursor row move all three panes together, from the keyboard and from the mouse wheel.
- R5. Long lines wrap inside each pane, as in the Split diff, and a region's height counts its wrapped rows, so rows still match across the panes. `Space d w` and `gitmaster.lineWrap` cut lines at the edge instead, as on the other screens.
- R6. In the Result, an unresolved conflict shows as a placeholder band as tall as the region, which names the conflict and says it is unresolved. A resolved conflict shows its chosen text.
- R7. Code in all three panes is colored by its language, as on the File screen.

**Resolving a conflict**

- R8. For the conflict under the cursor, the engineer can choose **Left**, **Right** or **Both** (left then right), and **Clear** takes the choice back so the placeholder returns.
- R9. A key opens the conflict under the cursor in `$VISUAL`, or `$EDITOR` when `$VISUAL` is unset. The editor is prefilled with the conflict's current choice, or with both sides and the conflict markers when the conflict is unresolved. Saving replaces that conflict's text in the Result and marks it resolved.
- R10. When the text saved from the editor still contains conflict markers, the conflict stays unresolved, and the screen says why.
- R11. **Previous unresolved** and **Next unresolved** move the cursor to the conflicts that still need a choice. The header shows **N of M conflicts resolved**.

**Applying and moving on**

- R12. **Apply** writes the Result as the file's resolution and stages it, replacing the file's current text; edits already made in the file are not shown in the merge screen (D115 (1)), and the docs say so. While conflicts remain unresolved, Apply answers with a message that names what is left; it is never silently disabled.
- R13. After a successful Apply, the merge screen opens the next conflicted file. When none is left, it returns to Status.
- R14. A key goes to the next conflicted file without applying the current one. Choices already made in the file left behind are not kept.

**Recorded resolutions**

- R15. When Git has a recorded resolution (rerere) for the file, a banner says **Resolved by recorded resolution**, with **Review**, which loads the recorded text into the Result, and **Forget**, which removes the recording, restores the markers and reads the file again.

**Entry and availability**

- R16. The merge screen is available only when the conflict-resolver preview flag is on (`GITMASTER_ENABLE_CONFLICT_RESOLVER=1`), the same flag as the app's resolver.
- R17. With the flag on, `Enter` on a conflicted file in Status opens the merge screen on that file, and the menu offers the same action. `q` or `Esc` goes back to Status exactly as it was, as on every screen.
- R18. All reads and writes go through the engine's existing conflict commands. No resolver behavior lives only in the TUI.
- R19. Apply records who resolved each hunk in the operation log, as the app does: **human** for a hunk picked or written in the merge screen, **recorded resolution** for a hunk whose text came from Review and was not changed since.

### Key Flows

- F1. Resolve a rebase conflict with picks
  - **Trigger:** A rebase stops; Status lists `src/config.rs` as conflicted.
  - **Steps:** The engineer presses `Enter` on the file; the merge screen opens on **0 of 2 conflicts resolved**. They press **Next unresolved**, choose **Right**, move on to the second conflict and choose **Both**. The header reads **2 of 2**; they press **Apply**.
  - **Outcome:** The file is written and staged, and the merge screen opens the next conflicted file, or Status when none is left.
  - **Covered by:** R4, R8, R11, R12, R13, R17
- F2. Write a conflict by hand
  - **Trigger:** Neither side of a conflict is right as it is.
  - **Steps:** The engineer presses the edit key on the conflict; their editor opens with both sides and the markers. They write the merged text, save and quit. The companion takes the terminal back.
  - **Outcome:** The conflict shows the written text in the Result and counts as resolved; the three panes stay lined up.
  - **Covered by:** R3, R9, R10

### Acceptance Examples

- AE1. **Covers R3, R6.** Given a conflict whose left side has 2 lines and right side has 4, when it is unresolved, then the left pane shows the 2 lines and 2 filler rows, the right pane shows 4 lines, and the Result shows a 4-row placeholder band. When the engineer then picks **Left**, the Result shows the 2 lines and 2 filler rows.
- AE2. **Covers R3, R8.** Given the same conflict, when the engineer picks **Both**, then the Result shows 6 lines and both side panes are padded to 6 rows.
- AE3. **Covers R10.** Given an unresolved conflict opened in the editor, when the engineer saves text that still contains `<<<<<<<`, then the conflict stays unresolved, the counter does not move, and the screen says the markers remain.
- AE4. **Covers R12.** Given 1 of 3 conflicts resolved, when the engineer presses **Apply**, then nothing is written and the screen names the two conflicts left.
- AE5. **Covers R16, R17.** Given the preview flag is off, when the engineer presses `Enter` on a conflicted file in Status, then the merge screen does not open and Status behaves as it does today.

### Scope Boundaries

**Deferred for later**

- Showing the base (common ancestor) in the merge screen, even though the engine reads it.
- Keeping choices made in a file the engineer left without applying.

**Considered and not built**

- A narrower fallback layout below 100 columns, like the Split diff's switch to Unified. The merge screen has no layout to fall back to, and wrapping keeps it usable at 80 columns (KTD4). A report that 39-column sides are unreadable in practice would change this.
- Persisting the per-conflict editor text if the editor crashes. The conflict stays as it was and the engineer can open it again; nothing is lost from the file.

**Outside this plan**

- Editing text inside the Result pane.
- Editing the whole file in `$EDITOR` from the merge screen.
- Changes to the app's resolver, including its own stacked layout for small windows.
- New engine commands or changes to how conflicts are read or resolved.

### Dependencies / Assumptions

- The engine's conflict commands are enough for this screen: `ResolveConflict` writes the whole text and stages it, refuses text that still has markers, and accepts an empty list of hunk origins.
- Regions (shared lines and conflicts) can be derived from the zdiff3 text that `ReadConflict` returns, so filler heights can be computed without new engine data.
- Recorded-resolution Review loads text with no conflict regions; the screen then shows only the Result (U6).

### Outstanding Questions

**Deferred to Implementation**

- Whether a key in KTD6 collides with a binding the keymap tests reveal; the docs page from U1 is corrected in the same commit if so.
- The exact temporary-file naming for the per-conflict editor, so the editor picks the file's language from its extension (KTD7).

### Sources / Research

- `docs/guide/conflicts.md`: the app resolver's behavior, role-labeled sides, Apply rules, rerere banner, and the Planned stacked layout for small windows.
- `docs/guide/terminal-companion.md`: screen stack, mouse scrolling, wrapping rules for the Split diff, and the 80 by 24 minimum.
- `design/decisions.md` D114 (conflict reading and resolution) and D235 (terminal companion scope).
- `crates/gm-schema/src/operation.rs`: `ReadConflict`, `ResolveConflict` (with optional `origins`), `ForgetRecordedResolution`.
- `crates/gm-schema/src/conflict.rs`: `ConflictFileRead`, `ConflictSide`, `RecordedResolution`.
- `crates/gm-schema/src/features.rs`: the `GITMASTER_ENABLE_CONFLICT_RESOLVER` preview flag.
- `crates/gm-tui/src/lib.rs`: the existing hand-off to `$VISUAL`/`$EDITOR`.
- `crates/gm-tui/src/status.rs`: Status already marks conflicted files.

**Product Contract preservation:** changed: R19 added and the matching "who resolved each hunk" deferral removed. Planning found the shared resolver model records origins at no cost, and the author chose to include it. R12 gained that Apply replaces the file's current text and the docs say so, which the author chose in review over adding a warning. The Objective's wording now matches the per-conflict editor. No other R, F or AE changed meaning.

---

## Planning Contract

### Key Technical Decisions

- KTD1. **Move the app's resolver model into `gm-view` and share it.** `ResolverState`, `HunkView`, `Side` and `ApplyDecision` in `crates/gm-ui/src/conflict_resolver.rs` are already GPUI-free and own the picks, the counter, Apply, Review/Forget and the origins. Moving them follows D235 (3), which moved `diff_rows.rs` the same way, and keeps one resolver behavior for both front ends (R18). The app's code changes only by import and visibility. Governs R8, R11, R12, R15, R19.
- KTD2. **A pure layout model for the filler rows, in `gm-view`.** A function takes the resolver's segments, a way to count the terminal rows a line takes at a given width, and the pane widths. It returns one row list shared by the three panes: for each row, what each pane shows (a line, part of a wrapped line, a filler row or a placeholder row) and which region it belongs to. Shared text is aligned line by line: each shared line takes as many rows as its largest wrapped count across the three panes, and the shorter panes get filler right after that line, so a long shared region never drifts between the 39-column sides and the 80-column Result. A conflict region is padded as a whole to its tallest pane (R3, R5, R6). Keeping it free of ratatui lets it be tested without a terminal and lets the app use it later for its own stacked layout. Governs R3, R5, R6.
- KTD3. **The merge screen is a new `Screen` variant on the TUI's stack, with one shared scroll offset and cursor row.** It reuses the stack's back behavior (R17) and the existing wheel and scroll-bar handling (R4). The cursor row maps to a region through the layout rows, which picks the conflict that actions apply to.
- KTD4. **No minimum width beyond the companion's 80 columns.** Each side gets half of the width minus a one-column separator, and lines wrap per pane (R5). Neither the Split diff's 100-column floor (D252 (3)) nor D235 (9)'s one-pane-at-a-time rule below 100 columns applies to the merge screen; D277 records the amendment of D235 (9). The merge screen has no narrower layout to switch to. (session-settled: user-directed — chosen over following D235 (9) with one side at a time and a key to switch: both sides stay visible at 80 columns.)
- KTD5. **The preview flag reaches the TUI through `gm_tui::command`.** `crates/gitmaster/src/main.rs` already resolves `Features` before it dispatches `tui`, but does not pass them. The TUI stores them on `App` and checks `Feature::ConflictResolver` before it offers the merge screen (R16).
- KTD6. **Keys.** The merge screen reuses `] c` and `[ c` for the next and the previous unresolved conflict, as diffs use them for hunks. Its actions sit in a `Merge` group of the `Space` menu: `Space m l` Left, `Space m r` Right, `Space m b` Both, `Space m x` Clear, `Space m e` edit the conflict, `Space m a` Apply, `Space m R` Review, `Space m F` Forget. `] f` goes to the next conflicted file (R14). `Enter` on a conflicted file in Status opens the screen (R17). The Keys screen lists them like every other key.
- KTD7. **The per-conflict editor works on a temporary file outside the repository.** The TUI writes the conflict's text to a file in a fresh temporary directory, named after the conflicted file so the editor knows its language, then runs `$VISUAL`, else `$EDITOR`, else `vi` on it and reads the file back. It skips the D272 extension openers that `edit_argv` checks first, which could send a fragment to a viewer instead of an editor. The directory is removed afterwards. Nothing is written into the working tree (AGENTS.md "Non-negotiable qualities"). The `tempfile` crate is already in the workspace and moves from a dev-dependency to a dependency of `gm-tui`. Saved text counts as resolved only when `gm_core::conflict::parse` reads it with no conflict and no stray marker, the same rule the engine applies on `ResolveConflict` (D115 (3)); it then goes through `Resolution::Custom` (R9, R10).
- KTD8. **Coloring uses the existing color-job path.** A new `ColorTarget` for each pane's text (left, right, Result) colors code by the conflicted file's language off the UI thread, as the Blame screen does with `blame_color_job` and `ColorTarget::Blame` (R7). A new job for the same target replaces the old one, so a pick re-colors only the Result.

### High-Level Technical Design

The merge screen is a thin TUI layer over two shared, pure models.

```mermaid
flowchart TB
  E[Engine: ReadConflict / ResolveConflict / ForgetRecordedResolution] -->|ConflictRead event| R[gm-view ResolverState]
  R -->|segments + resolutions| L[gm-view merge layout]
  W[TUI: pane widths, wrap mode, row counter] --> L
  L -->|shared row list| D[TUI draw: left, right, Result panes]
  K[TUI keys and mouse] -->|pick, clear, next, apply, edit| R
  R -->|apply: path, text, origins| E
  X[Editor on a temp file] -->|Custom text| R
```

How one conflict becomes rows (directional):

```text
region kind        left pane          right pane         Result pane
shared line       the line+filler    the line+filler    the line+filler    rows = max wrapped count of that line
conflict, open     left lines+filler  right lines+filler placeholder band   rows = max(left, right)
conflict, picked   left lines+filler  right lines+filler chosen text+filler rows = max(left, right, chosen)
```

### Assumptions

- The layout can be recomputed in full on each pick or resize for files of a few thousand lines without a visible delay in a release build; if not, it is recomputed per region (stop condition in the Goal Capsule).
- In zdiff3 output, the shared lines between conflicts are the same on both sides and in the Result, so a shared region shows the same text in all three panes.

---

## Implementation Units

### U1. Docs and decision first

- **Goal:** The docs describe the merge screen as the desired state, marked Planned, and the decision is recorded.
- **Requirements:** R1–R19 (documentation of all of them).
- **Dependencies:** None.
- **Files:** `docs/guide/terminal-companion.md`, `docs/guide/conflicts.md`, `docs/reference/keyboard-shortcuts.md`, `design/decisions.md`, `design/roadmap.md`.
- **Approach:**
  1. Add a **Merge** row to the Screens table and a "Resolve conflicts" section to the terminal-companion page, with the keys from KTD6 and a `> **Planned.**` marker; keep the page `status: partial`.
  2. In the conflicts page, add a short section that points to the terminal companion's merge screen and says it shares the preview flag.
  3. Record D277 in `design/decisions.md`: the merge screen's scope beyond D235 (5), KTD1, KTD2, KTD4 (amending D235 (9) for the merge screen) and KTD7, with the author's choices from the brainstorm and the review.
  4. In both doc pages, say that Apply replaces the file's current text with the Result, and that edits already made in the file are not shown (D115 (1)). Say that a file the engine refuses or cannot parse is resolved outside the companion, and that the editor must wait until the file is closed (for example `code -w`).
  5. Add the slice to `design/roadmap.md` with this plan's path.
- **Patterns to follow:** How the terminal-companion page documents the File and Blame screens; the D235 entry's format.
- **Test scenarios:** Test expectation: none -- documentation only; `make docs` checks the authoring rules.
- **Verification:** `make docs` passes and `make docs-status` shows the new Planned markers.

### U2. Share the resolver model

- **Goal:** `ResolverState` and its companions live in `gm-view` and the app uses them from there, unchanged in behavior.
- **Requirements:** R18, R19; KTD1.
- **Dependencies:** None.
- **Files:** `crates/gm-view/src/conflict.rs` (new, moved from `crates/gm-ui/src/conflict_resolver.rs` with its tests), `crates/gm-view/src/lib.rs`, `crates/gm-ui/src/conflict_resolver.rs` (removed or reduced to a re-export), `crates/gm-ui/src/shell_conflicts.rs`, `crates/gm-ui/src/model.rs`, `crates/gm-ui/src/lib.rs`.
- **Approach:** Move the file as it is. Change `pub(crate)` to `pub` where the app needs it, and add the `#[must_use]` and doc comments clippy pedantic asks for. Add a read-only accessor for the parsed segments that U3 needs; do not change any existing method.
- **Execution note:** A pure move; the moved tests passing unchanged is the proof.
- **Patterns to follow:** The `diff_rows.rs` move into `gm-view` (D235 (3)).
- **Test scenarios:**
  - The existing resolver tests run from `gm-view` and pass with no change to their assertions.
  - The new segments accessor returns the shared text and the conflicts in file order for a file with two conflicts.
- **Verification:** `cargo test --workspace` passes; the app's conflict code compiles against `gm-view` with no behavior change.

### U3. The merge layout model

- **Goal:** A pure function turns the resolver's state into one row list that keeps the three panes aligned.
- **Requirements:** R3, R5, R6; KTD2; AE1, AE2.
- **Dependencies:** U2.
- **Files:** `crates/gm-view/src/merge_rows.rs` (new), `crates/gm-view/src/lib.rs`.
- **Approach:** Input: the segments with their resolutions, the selected conflict, a row counter for a line at a width (so wrapping stays in the TUI), the side width and the Result width. Output: rows, each naming the region, whether the region is a conflict and its index, and for each pane a line index with a wrap part, a filler marker or a placeholder marker. A shared region uses the Result's text for all three panes. Each shared line is its own alignment unit, as tall as its largest wrapped count across the panes; a conflict region is as tall as its tallest pane, counted in wrapped rows (KTD2). Helpers map a row back to its conflict index and give each conflict's first row.
- **Execution note:** Implement test-first; the acceptance examples are the first tests.
- **Patterns to follow:** `crates/gm-view/src/diff_rows.rs` for a GPUI-free row model.
- **Test scenarios:**
  - Covers AE1. A conflict with 2 left lines and 4 right lines, unresolved: the left pane has 2 lines and 2 fillers, the right has 4 lines, the Result has 4 placeholder rows.
  - Covers AE1. The same conflict after Left: the Result has the 2 left lines and 2 fillers.
  - Covers AE2. The same conflict after Both: 6 rows, with both sides padded to 6.
  - A conflict with one empty side (a deletion against an edit): the empty side is all filler.
  - A custom resolution longer than both sides makes the region as tall as the custom text, and both sides get fillers.
  - With a row counter that wraps a long line into 3 rows, the region's height counts 3 for that line and the other panes get fillers to match.
  - With wrapping off (a counter that always returns 1), heights equal line counts.
  - A file with no conflicts (after Review) gives one shared region where all three panes show the Result's text.
  - Row-to-conflict mapping returns the conflict for rows inside a conflict region and none for shared rows.
  - A shared region of two lines, where the first wraps to 2 rows at the side width and 1 row at the Result width, shows its second line on the same row in all three panes.
  - The first-row helper returns each conflict's first row in file order.
- **Verification:** All scenarios pass in `cargo test -p gm-view`.

### U4. Pass the preview flag to the TUI

- **Goal:** The TUI knows whether the conflict-resolver preview is on.
- **Requirements:** R16; KTD5; AE5.
- **Dependencies:** None.
- **Files:** `crates/gitmaster/src/main.rs`, `crates/gm-tui/src/lib.rs`, `crates/gm-tui/src/ui.rs`.
- **Approach:** Pass the resolved `Features` into `gm_tui::command` and on to `App`. Tests build `App` with features off by default and on where needed.
- **Test scenarios:**
  - An `App` built with the flag off reports the merge screen as unavailable.
  - An `App` built with the flag on reports it as available.
- **Verification:** `gitmaster tui` behaves exactly as before when the flag is off.

### U5. The merge screen: open, act, apply, move on

- **Goal:** The engineer can open a conflicted file, pick per conflict, apply, and continue to the next file, from the keyboard and the menu.
- **Requirements:** R2, R4, R8, R11–R15, R17, R19; KTD3, KTD6; F1; AE4, AE5.
- **Dependencies:** U2, U3, U4.
- **Files:** `crates/gm-tui/src/ui.rs`, `crates/gm-tui/src/data.rs`, `crates/gm-tui/src/nav/defaults.rs`, `crates/gm-tui/src/help.rs` (if the Keys screen needs the new group), `crates/gm-tui/src/status.rs`.
- **Approach:**
  1. Add a `Screen::Merge` variant holding the `ResolverState`, the scroll offset and the cursor row, with address `merge/<path>`.
  2. `open` on a conflicted file row in Status, with the flag on, sends `ReadConflict` and pushes the screen when `ConflictRead` arrives. A read in flight is tracked with a new `Pending` kind, as the File screen does. When the read fails (a delete/modify or binary conflict, D115 (2)) or its text does not parse (a legitimate `=======` line, D115 (3)), the screen does not open and the bottom line names the file, gives the reason and says to resolve it outside the companion.
  3. Register the KTD6 actions. Picks, Clear and edit act on the conflict under the cursor through the shared model. On a shared row they change nothing and the note says there is no conflict under the cursor and that `] c` goes to one.
  4. `] c`/`[ c` work by rows, not by the model's selection: from the cursor row, find the next (or previous) unresolved conflict by its first row from U3, wrapping, then call the model's `select` and move the cursor there. The model's `select_next`/`select_prev` start after the selected conflict and would skip conflict 0 from the top.
  5. Apply sends `ResolveConflict` with the model's path, text and origins (R19), tracked as a pending write so that an engine refusal shows its reason in the bottom line and the screen keeps every pick. On `ConflictResolved`, open the next conflicted file in Status order, or pop back to Status when none is left (R13). `] f` does the same without applying (R14). Moving on skips a file whose read fails or does not parse, names each skipped file in the note, and returns to Status when no readable file is left.
  6. Review and Forget call the model; Forget sends `ForgetRecordedResolution` and reads the file again on its answer.
  7. The model's notes (why Apply did nothing, why a pick did nothing) show in the bottom line, as the other screens' notes do.
- **Patterns to follow:** `open_file` and the `Pending::File` flow in `crates/gm-tui/src/ui.rs`; action specs and bindings in `crates/gm-tui/src/nav/defaults.rs`; the app's event handling in `crates/gm-ui/src/shell_conflicts.rs`.
- **Test scenarios:**
  - Covers AE5. With the flag off, `Enter` on a conflicted Status row sends no `ReadConflict` and pushes no screen.
  - With the flag on, `Enter` on a conflicted row sends `ReadConflict` for that path; the `ConflictRead` answer pushes the merge screen with the counter at 0 of N.
  - `Enter` on a row that is not conflicted keeps today's behavior.
  - `Space m r` on the first conflict sets Right; the counter reads 1 of 2.
  - `Space m x` on a picked conflict clears it; the counter goes back.
  - `] c` from the top (cursor on a shared row above conflict 0) moves the cursor to conflict 0's first row; with conflict 0 resolved, it goes to conflict 1.
  - `Space m r` on a shared row changes nothing and sets the no-conflict note.
  - An engine refusal of `ResolveConflict` keeps the merge screen and its picks and shows the refusal in the bottom line.
  - Covers AE4. With 1 of 3 resolved, `Space m a` sends no command and the note names the 2 conflicts left.
  - With every conflict resolved, `Space m a` sends `ResolveConflict` with the rendered text and one origin per conflict, all `Human`.
  - After Review with the recorded text unchanged, Apply sends the `Rerere` origin.
  - Covers F1. `ConflictResolved` with another conflicted file in Status opens that file; with none left, the stack is back on Status as it was.
  - `] f` opens the next conflicted file without sending `ResolveConflict`.
  - `Enter` on a delete/modify conflict keeps Status in place and shows the engine's reason.
  - `Enter` on a file whose conflict text holds a legitimate `=======` line keeps Status in place and says the file must be resolved outside the companion.
  - Moving on after Apply, with a refused file next in Status order, skips it, names it in the note and opens the readable file after it.
  - `q` on the merge screen returns to Status with its cursor and folds unchanged.
  - The side titles show branch, role and subject and never contain "ours" or "theirs".
- **Verification:** The scenarios pass in `cargo test -p gm-tui`; the Keys screen lists the Merge group.

### U6. Draw the merge screen

- **Goal:** The two sides over the Result, aligned row for row, colored and scrolling together.
- **Requirements:** R1, R3–R7; KTD2, KTD4, KTD8; AE1, AE2.
- **Dependencies:** U3, U5.
- **Files:** `crates/gm-tui/src/draw.rs`, `crates/gm-tui/src/merge_screen.rs` (new, the screen's drawing), `crates/gm-tui/src/data.rs`, `crates/gm-tui/src/lib.rs`.
- **Approach:**
  1. Split the area into a top row of two panes and a full-width Result pane below, each with its title line (R2) and the counter in the Result's title (R11). The sides take 40% of the content rows, at least 4, and the Result the rest. The left side is `(width - 1) / 2` columns, then a one-column separator, then the right side takes what is left. When a recorded resolution exists, a banner row with **Resolved by recorded resolution** and the Review and Forget keys sits above the panes (R15). After Review, when the Result holds no conflict, the side panes are hidden and the Result takes the whole height.
  2. Build the layout rows from U3 with the existing wrap function as the row counter, then draw only the visible slice of rows in each pane (virtualized, as other screens are).
  3. Draw fillers in a dim, hatched style that cannot be mistaken for text. Draw the placeholder band with the conflict's number and "unresolved", and tint the selected conflict's rows (R3, R6).
  4. Add the three `ColorTarget`s and send color jobs for the left text, the right text and the Result text when the screen opens and when the Result changes (KTD8).
  5. Mouse wheel and the scroll bar move the shared offset (R4).
- **Patterns to follow:** The Split row drawing (`split_spans`, the Split side widths) in `crates/gm-tui/src/draw.rs`, and the Blame screen's color job in `crates/gm-tui/src/data.rs` and `crates/gm-tui/src/ui.rs`.
- **Test scenarios:**
  - At 80 columns, the left side is 39 columns, the separator 1 and the right side 40, and the Result is 80.
  - At 80×24, the side panes and the Result get the row counts of the 40% rule.
  - With a recorded resolution, the banner row is drawn; after Review with no conflict left, only the Result is drawn.
  - The visible slice at a scroll offset shows the same row indexes in all three panes.
  - A filler row renders with the filler style and no text from the file.
  - The placeholder band's first row names its conflict number.
  - The wheel moves all three panes by three rows.
- **Verification:** The scenarios pass. In tmux at 80×24 and at 160×40, the panes stay aligned while scrolling through a file with several conflicts of different heights, in light and dark terminal themes. That check is manual; there is no window test (D276).

### U7. Write a conflict in the editor

- **Goal:** A conflict can be written by hand in the engineer's editor without breaking alignment.
- **Requirements:** R9, R10; KTD7; F2; AE3.
- **Dependencies:** U5.
- **Files:** `crates/gm-tui/src/ui.rs`, `crates/gm-tui/src/lib.rs`, `crates/gm-tui/Cargo.toml`.
- **Approach:**
  1. `Space m e` pushes a new `Request::EditConflict` carrying the conflict index and the prefill: the current choice's text, or both sides with their markers when unresolved.
  2. The loop writes the prefill to a temporary file named after the conflicted file, runs `$VISUAL`, else `$EDITOR`, else `vi` on it with no extension opener (KTD7), reads the file back and removes the directory.
  3. `App` takes the text back. Text that `gm_core::conflict::parse` finds a conflict or a stray marker in leaves the conflict as it was and sets the markers-remain note (R10, KTD7). Other text becomes `Resolution::Custom` for that conflict, after one normalization: non-empty text that does not end with a newline gets the hunk's line ending appended, unless the conflict ends the file with no newline, so the next shared line stays on its own line.
  4. An editor that fails to start leaves the conflict unchanged and shows the existing "The editor did not start" note.
- **Patterns to follow:** `Request::Edit` and `edit` in `crates/gm-tui/src/lib.rs`.
- **Test scenarios:**
  - On an unresolved conflict, the edit request carries both sides between markers.
  - On a conflict picked Right, the prefill is the right side's text.
  - Covers AE3. Text returned with a `<<<<<<<` line leaves the conflict unresolved, the counter unchanged and a note set.
  - Text returned with only a stray `=======` line also leaves the conflict unresolved with the same note.
  - Text returned without a final newline renders with the next shared line still on its own line.
  - With an opener configured for the conflicted file's extension, the edit command still names the editor.
  - Text returned without markers makes the conflict resolved with that text and origin `Human`.
  - Returned text identical to the prefill of an unresolved conflict (markers intact) leaves the conflict unresolved and sets the same markers-remain note.
  - The temporary file lives outside the repository root and is gone after the round trip.
- **Verification:** The scenarios pass; with `EDITOR` set to a script that rewrites the file, the round trip resolves the conflict.

### U8. End to end against real Git

- **Goal:** Prove the whole flow on a real conflict.
- **Requirements:** R12, R13, R18, R19; F1.
- **Dependencies:** U5.
- **Files:** `crates/gm-tui/src/lib.rs` (a new `#[cfg(test)] mod merge_real_git`, next to `remote_real_git`). A file under `crates/gm-tui/tests/` cannot reach `App`, which is private to the crate.
- **Approach:** Build a temporary repository with a merge that conflicts in two files, open the TUI's `App` on it with the flag on, drive it through picks and Apply, and check the files on disk and in the index. This seam catches engine and staging behavior that the model tests fake; it does not cover drawing.
- **Patterns to follow:** `remote_real_git` and its `pump` helper in `crates/gm-tui/src/lib.rs`; `crates/gm-core/tests/*_real_git.rs` for conflict setups.
- **Test scenarios:**
  - Picking Left on every conflict of the first file and applying writes the left text with no markers, stages the file, and moves on to the second file.
  - Applying the second file leaves no conflicted entries and returns to Status.
  - A rebase that stops on a conflict labels the sides **new parent** and **commit being replayed**.
- **Verification:** `cargo test -p gm-tui merge_real_git` passes.

---

## Verification Contract

| Check | Command | Applies to |
|---|---|---|
| Docs rules | `make docs` | U1 and any later docs fix |
| Tests | `make test` (`cargo test --workspace`) | U2–U8 |
| Lint | `make lint` (clippy pedantic with `-D warnings`, then `cargo fmt --check`) | All units |
| Full gate | `make check` | Before declaring the slice done |
| Manual look | Run `gitmaster tui` in tmux on a repository with conflicts, flag on; capture with `tmux capture-pane` | U6 |
| Smoothness | Release build, a conflicted file of several thousand lines: scrolling and picks show no visible delay | U3, U6 |

## Definition of Done

- Every unit's verification holds and `make check` passes.
- The `Planned` markers added in U1 are removed, and the terminal-companion and conflicts pages describe what the screen does. Each page's `status` reflects what is left.
- `design/roadmap.md` marks the slice done with its known gaps (base not shown, choices not kept across files) and says what was and was not seen in a terminal.
- With the flag off, the companion behaves exactly as before.
- No experimental or abandoned code remains in the diff; one conventional commit per unit on `develop`.
