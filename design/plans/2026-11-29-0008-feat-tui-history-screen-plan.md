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
- **Means:** A new History screen in `gitmaster tui` that draws the commit graph with box-drawing glyphs, one row per commit.
- **Product authority:** This plan. Its behavior lands first in `docs/guide/terminal-companion.md` (and `docs/guide/history.md` where the window's History page is described), with `Planned` markers. The choices are recorded as a new decision in `design/decisions.md`. AGENTS.md, `docs/` and the Decided entries of `design/decisions.md` outrank this plan where they disagree; D87 binds the lane rules.
- **Open blockers:** None.

---

## Product Contract

### Summary

The terminal companion gets a History screen of its own, a new screen on the stack and not a change to the Commits section of Status. It lists the commits of every reference, newest first in topological order, with a graph column drawn in box-drawing characters. Selecting a commit and pressing Enter opens that commit on the existing Diff screen. The screen only reads.

### Key Decisions

- **Compact rows with rounded lanes.** One row per commit (`●` node, `│` `├` `─` lanes, `╭` `╮` `╰` `╯` joins), the densest of the four shapes sketched. Governs R2, R3. (session-settled: user-directed: chosen over boxed commits with arrows, two-line rows and a graph-plus-detail pane: it fits the most commits on a terminal screen.)
- **All refs by default.** Branching and merging only show when more than one branch is listed. Governs R1. (session-settled: user-approved: chosen over the current branch alone and over a current-branch default with a widening key.)
- **Read-only.** Governs R7. (session-settled: user-approved: chosen over copy actions and over checkout, cherry-pick and revert.)
- **Lane rules come from D87.** The terminal has no hover and fewer colors, so the glyphs and colors adapt, but the layout and lane assignment do not change.

### Requirements

**Graph and rows**

- R1. The History screen lists the commits of `--branches --remotes --tags` plus HEAD, in topological order, newest first, loaded in pages as the cursor nears the end.
- R2. Each commit takes one row: graph lanes, short hash, ref chips (branches, remotes, tags, HEAD), subject, author and age.
- R3. Lanes follow D87: a single top-down pass so a commit's row never changes when a page is added, up to 8 columns with `+N` for the rest, and lane colors from the terminal palette as the rest of the companion does.
- R4. The HEAD commit's node is drawn differently from the others, so it does not rely on color alone.

**Navigation**

- R5. The screen is a stack screen like Diff and Blame: it keeps its cursor and scroll when the engineer goes back to it from a commit, and the bottom line shows its place in the path (`status › history`).
- R6. Enter on a commit opens it on the Diff screen. `/` searches the loaded rows, with `n` and `N` to move between matches, as on the other screens.
- R7. The screen runs no command that writes to the repository.
- R8. A key narrows the list to the current branch and back to all refs. The screen shows which scope is active.

**Behavior of the screen**

- R9. Reading history never blocks the screen: pages stream in, and a superseded read is cancelled and its late answer dropped, as for other reads (AGENTS.md "Code layout").
- R10. The screen follows the repository: a commit made outside GitMaster appears at the top while the screen is open.
- R11. The screen fits the 80-by-24 minimum. When the graph needs more columns than fit beside the subject, the subject is shortened first, never the node.

### Acceptance Examples

- AE1. **Covers R1, R3.** Given `main` with a merged `feat/login` branch and an open `fix/typo`, the screen draws the merge as `├─╮` under the merge commit, keeps the three lanes in stable columns, and adds no row above a commit when the next page loads.
- AE2. **Covers R5, R6.** Given the cursor on the third commit, Enter opens its Diff; `q` returns to History with the cursor on the third commit.
- AE3. **Covers R3.** Given a history with ten parallel lanes, rows show eight lanes and `+2`.

### Scope Boundaries

- **Deferred for later:** a detail pane beside the graph, boxed commits with arrows, two-line rows, file history, searching by commit text (pickaxe), and Git actions on a commit (checkout, cherry-pick, revert, copy).
- **Not part of this plan:** changes to the window's History page, and the Commits section on Status (it stays as it is).

### Success Criteria

- The screen scrolls smoothly in a release build on a repository with tens of thousands of commits.
- A history with merges reads correctly at a glance: each lane can be followed from its tip to where it joins.

### Outstanding Questions

**Deferred to Planning**

- How the screen is reached (a Status menu entry, a key, or both) and its key for narrowing the scope: planning picks them from `design/tui-navigation.md` and the existing keymap.
- Whether the lane layout of the window (D87) can be shared through `gm-view`, so both front ends draw from one model, or whether it needs to move there first.
- The glyph set for a terminal that is not a Nerd Font terminal: the companion requires one already, so box-drawing is assumed available.

### Sources / Research

- `design/decisions.md`: D87 (graph layout), D32 (history reads), D36 (lane colors).
- `docs/guide/history.md`: the window's History page, graph and scope.
- `docs/guide/terminal-companion.md`: the screen stack and the Status Commits section.
- `design/plans/2026-11-28-2017-feat-tui-merge-tool-plan.md`: the previous TUI screen, as a model for how a screen is planned.
- Visual sketch of four graph shapes (A to D), discarded after the choice of A.
