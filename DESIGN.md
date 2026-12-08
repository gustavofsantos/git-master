---
name: GitMaster
description: A native Git client joined to the tools an engineer needs to work with code. Calm, dense, keyboard first, light and dark.
platforms: [desktop window (Rust + GPUI, Linux and macOS), terminal companion (ratatui)]
source_of_values: crates/gm-ui/src/theme.rs
colors:
  light:
    ground: "#eeede7"
    editor: "#f7f7f4"
    panel: "#f7f7f4"
    hairline: "#dbd9d2"
    hairline_strong: "#b7b5ae"
    text: "#31302d"
    text_emph: "#161614"
    muted: "#696761"
    faint_mark: "#8a8882"
    accent: "#006cbc"
    on_accent: "#f7f7f4"
    selection: "#d7e5ed"
    selected_row: "#dee9ee"
    cursor_row: "#e1eaef"
    hunk_header_bg: "#eeede7"
    added_fg: "#075d27"
    added_bg: "#dce9de"
    removed_fg: "#89323a"
    removed_bg: "#f0e3e1"
    warn_fg: "#634e06"
    warn_bg: "#e9e6d7"
    error: "#89323a"
    caret: "#f54e00"
  dark:
    ground: "#272623"
    editor: "#1a1918"
    panel: "#1a1918"
    hairline: "#393833"
    hairline_strong: "#52514b"
    text: "#d2cfc5"
    text_emph: "#faf8f4"
    muted: "#9d9b92"
    faint_mark: "#716f68"
    accent: "#64b2ff"
    on_accent: "#1a1918"
    selection: "#242d36"
    selected_row: "#232b34"
    cursor_row: "#21272d"
    hunk_header_bg: "#272623"
    added_fg: "#82cc8e"
    added_bg: "#222b22"
    removed_fg: "#fea1a4"
    removed_bg: "#332625"
    warn_fg: "#dbb855"
    warn_bg: "#302a1b"
    error: "#fea1a4"
    caret: "#f54e00"
typography:
  ui: ["IBM Plex Sans", "Inter", "SF Pro Text", "Noto Sans", "DejaVu Sans"]
  code: ["JetBrains Mono", "SF Mono", "Menlo", "DejaVu Sans Mono", "Noto Sans Mono"]
  sizes: { xs: 12px, sm: 14px, base: 16px, xl: 20px }
  weights: { regular: 400, medium: 500, semibold: 600 }
  code_line_height: 20px
spacing_unit: 4px
radius: { sm: 2px, md: 6px, full: 9999px, window_frame: 10px }
icons: Phosphor (regular and fill), 16px in rows and buttons, 14px beside counters
---

# GitMaster design guide

This file is the single guide to how GitMaster looks, reads and behaves on screen. It is written for Claude Design (mockups, canvases, design systems) and for anyone who builds a screen, so that every new surface matches the ones that exist.

## How to use this file

- **Read it before drawing or building any screen.** It gathers, in one place, rules that are otherwise spread over `docs/`, `ARCHITECTURE.md`, `design/visual-identity.md` and the code.
- **Precedence when two sources disagree.** Behavior: `docs/` wins (it describes what works today). Engineering rules: `ARCHITECTURE.md`. Exact color values: `crates/gm-ui/src/theme.rs`. This file is then corrected in the same commit.
- **Keep it true.** A change that alters a color, a size, a component or a pattern updates this file in the same commit. A new visual choice that this file does not cover is added here.
- **Language.** Everything is in English. The older design canvas (linked in `design/README.md`) has Portuguese labels: translate them, never copy them.

## The product in one paragraph

GitMaster is a native desktop Git client joined to the tools an engineer needs to work with code. It rests on two pillars: **a complete and fast Git client** (Working Copy, diff and line staging, history and graph, branches, worktrees, workspaces, stashes, reflog, compare, conflicts, command palette) and **a workspace for working with code** (Quick Open, a folder tree, a read-only file viewer with syntax highlighting, text search). It is built for one engineer on one machine, in large repositories with many contributors. It has a second front end, the **terminal companion** (`gitmaster tui`), over the same engine.

Not in the product (do not draw them): stacks and restack, agents, threads, memories, labels, the Inbox, scorecards, workflows, MCP, and symbol navigation (no outline, no go to definition).

## Design principles

1. **Calm and dense.** The screen is a working tool for long sessions. Neutral warm greys carry the layout; color is spent on state and on code. Show a lot, but never crowd: one hairline, one row height, one rhythm.
2. **State is always visible; actions appear on intent.** Sync state, the current branch, counts, conflicts and failures never hide. Buttons for an item appear when it is selected, hovered or asked for in the palette. A control earns permanent space only when the current state makes it relevant.
3. **Keyboard first, pointer complete.** Every action has a keyboard path; every pointer gesture (double-click a branch to check it out) also has a palette and menu path.
4. **One action registry.** A shortcut, a menu item, a top bar button and a palette row are the same action, with the same name, the same enabled rule and the same reason when disabled.
5. **Show what Git says.** Labels use Git's terms. Git's errors appear unchanged. The UI never guesses state, never shows a stale value as current, and refreshes by itself.
6. **The UI never blocks.** Long work streams in place with a progress label (**Fetching…**) and can be cancelled. Errors appear in the window, not in a blocking dialog. Settings save as they change; there is no Save button.
7. **Never rely on color alone.** Every colored state also has a letter, an icon, a label, a position or a shape (the HEAD ring in the graph, `M`/`A`/`D`/`?` letters, `+5 −1` counts).
8. **Legibility before mood.** Every text color passes 4.5:1 on every background it is drawn on; marks pass 3:1. Quiet colors (comments, gutters) are quiet, never unreadable.
9. **Native, not web.** No web look: no large rounded cards, no gradients, no drop shadows on resting surfaces, no hero spacing. It should feel like a fast native tool.

## Brand

- **Name:** GitMaster, one word, capital G and M.
- **Icon:** direction **Divisa** (V01): stacked chevrons, like a rank insignia, with one node above them. The chevrons are "master" and a stack of branches; the node is the HEAD commit. Default icon is the dark variant 6a, light variant 6b (V02). Sources and derived files are in `assets/icons/`; geometry is in `design/visual-identity.md`.
  - Dark (6a): background `#1a1918`, chevrons top to bottom `#faf8f4`, `#64b2ff`, `#b89fff`, node `#f54e00`.
  - Light (6b): background `#f7f7f4`, chevrons `#161614`, `#006cbc`, `#7856c0`, node `#f54e00`.
  - Monochrome glyph (menu bar, tray): two chevrons and the node, one color, no background.
- **Signature color** `#f54e00`: only as a small accent: the icon's node and the text caret. Never as a large fill, a background or a button color (it is close to another product's brand).
- **No other product's identity.** Do not copy another client's name, artwork, layout signature or wording. Mature tools are references for ideas only. Do not name paid or proprietary products anywhere in the UI.

## Color

The palette is the author's editor theme (V03): ink first (code and UI are almost all `text`), eight accents of the same OKLab lightness, a five-step warm ink ramp, and the caret in orange outside the rules. Two variants, light and dark; the window follows the system unless `GITMASTER_THEME` is `light` or `dark`.

### Base palette

| Token | Light | Dark | Use |
|---|---|---|---|
| bg | `#f7f7f4` | `#1a1918` | Editor, diff, panels, bars, dialogs |
| bg_hl | `#eeede7` | `#272623` | Window background (ground), sidebar, hunk headers, inset code blocks |
| border | `#dbd9d2` | `#393833` | Hairlines |
| fg_faint | `#8a8882` | `#716f68` | Marks without text only (fails 4.5:1 as text) |
| fg_comment | `#696761` | `#9d9b92` | Secondary text: labels, counts, hints, gutters, placeholders |
| fg | `#31302d` | `#d2cfc5` | Primary text |
| fg_emph | `#161614` | `#faf8f4` | Strongest ink, rarely used |
| red | `#ba3e4b` | `#ff8b90` | Accent |
| orange | `#aa5100` | `#f69557` | Accent |
| yellow | `#846600` | `#d3a82d` | Accent |
| green | `#007b2f` | `#64c175` | Accent |
| cyan | `#007677` | `#00c0c0` | Accent |
| blue | `#006cbc` | `#64b2ff` | Accent |
| violet | `#7856c0` | `#b89fff` | Accent |
| magenta | `#a9438d` | `#ed8ecf` | Accent |
| signature | `#f54e00` | `#f54e00` | Caret, icon node |

### Roles (what views actually use)

Views never hold a color literal: they read a role from `theme.rs`. Draw mockups with these roles.

| Role | Light | Dark | Where |
|---|---|---|---|
| `ground` | `#eeede7` | `#272623` | Window background, sidebar |
| `editor`, `panel` | `#f7f7f4` | `#1a1918` | Diff, text areas, top bar, headers, floating panels |
| `hairline` | `#dbd9d2` | `#393833` | Dividers, row separators |
| `hairline_strong` | `#b7b5ae` | `#52514b` | Outline of floating panels, disabled button edges |
| `text` | `#31302d` | `#d2cfc5` | Primary text; also the fill of the primary button |
| `muted` (= faint, placeholder, gutter) | `#696761` | `#9d9b92` | Secondary text, line numbers, placeholders |
| `accent` | `#006cbc` | `#64b2ff` | Selection, focus, links, primary emphasis, untracked |
| `on_accent` | `#f7f7f4` | `#1a1918` | Text on a solid accent or error fill |
| `selection` | `#d7e5ed` | `#242d36` | Selected text range |
| `selected_row` | `#dee9ee` | `#232b34` | Selected list row; hover on sidebar buttons |
| `cursor_row` | `#e1eaef` | `#21272d` | Diff cursor row; palette row under the pointer |
| `hunk_header_bg` | `#eeede7` | `#272623` | `@@` header rows |
| `added_fg` / `added_bg` | `#075d27` / `#dce9de` | `#82cc8e` / `#222b22` | Added lines, staged state |
| `removed_fg` / `removed_bg` | `#89323a` / `#f0e3e1` | `#fea1a4` / `#332625` | Removed lines, errors |
| `warn_fg` / `warn_bg` | `#634e06` / `#e9e6d7` | `#dbb855` / `#302a1b` | Warnings, unstaged state, half-staged banner |
| `staged` / `unstaged` / `untracked` | green / yellow / blue roles above | same | File state marks |
| `error` | `#89323a` | `#fea1a4` | Error text, destructive button fill |
| `caret` | `#f54e00` | `#f54e00` | Text caret |

### State colors

- **green** = ok, staged, resolved, added.
- **yellow** = warning, unstaged, stale, behind.
- **red** = conflict, error, removed, destructive.
- **blue** = selection, focus, primary emphasis, untracked.
- Grey (`muted`) = everything else that is secondary. Red, yellow and green are reserved for state and never decorate.

### Tints

A tinted background is the accent mixed over `bg` at 9 to 13%. Text on a tint is the accent mixed toward `fg_emph` (30% in light, 20% in dark). Never put plain accent text on a tint.

### History graph and worktree lanes

- Graph lanes use the five accents that are not state colors, in this order: blue, violet, cyan, magenta, orange (`graph_lanes`). A lane's color comes from a hash of its branch name, stable across sessions.
- The trunk (`main`, `master`, `trunk`, local or remote) is drawn in `muted`.
- HEAD's node has a ring. At most 8 columns; beyond that the row shows `+N`. Column width 14 px.
- Worktrees take one of six colors from their name (`lanes`): blue, violet, green, grey, yellow, red.

### Source code

Twelve syntax roles; plain names keep `text`. Each color keeps 4.5:1 on the editor, the selected row, the cursor row and the selection; no two roles share a color.

| Role | Light | Dark |
|---|---|---|
| comment | `#5d6159` | `#949a8f` |
| string | `#1a6e32` | `#8fcf8a` |
| number | `#a83e00` | `#f0a070` |
| keyword | `#8f2d9c` | `#d69be8` |
| operator | `#6a4f86` | `#c2a8e0` |
| function | `#0b5cad` | `#7cb8ff` |
| type | `#006d69` | `#5fd0c8` |
| constant | `#755e00` | `#e0c46a` |
| variable | `#8a3b5e` | `#f0a0c0` |
| property | `#2f5f7a` | `#9ac4dc` |
| punctuation | `#61605a` | `#9d9b92` |
| attribute | `#a82e75` | `#f08fc4` |

### Contrast rules

4.5:1 for every text-on-background pair the views draw, 3:1 for marks (checkbox outlines, graph lines, icons without text), in both themes. The tests in `theme.rs` enforce this; a new role or pair is added to those tests. `fg_faint` is never used for text.

## Typography

- **UI family:** IBM Plex Sans, then Inter, SF Pro Text, Noto Sans, DejaVu Sans (first one installed). **Code family:** JetBrains Mono, then SF Mono, Menlo, DejaVu Sans Mono, Noto Sans Mono. The final choice of UI font is still open (see Open questions); draw with IBM Plex Sans and JetBrains Mono.
- **Sizes:** `xs` 12 px is the workhorse (rows, labels, code in dialogs, status bar); `sm` 14 px for body text, dialog text and primary labels; 16 px rarely; `xl` 20 px only for the welcome screen title. Do not introduce other sizes.
- **Weights:** regular for content, medium (500) for buttons and emphasised labels, semibold (600) for dialog and section titles. No bold display type, no italics.
- **Code** (diff, viewer, search results, commit hashes, Git output, paths in code contexts) uses the code family, 20 px line height. Hashes are short (7 characters) and monospaced.
- **Case:** sidebar section headers in capitals (**BRANCHES · repo**, **WORKTREES**, **WORKSPACES**); everything else in normal case.

## Space, size and shape

- **Grid:** 4 px. Common paddings are 8 and 12 px horizontally (`px_2`, `px_3`), 4 and 8 px vertically; gaps of 4, 8 and 12 px. Dialog padding 16 px.
- **Row heights:** sidebar row 28, sidebar header 26, Quick Open row 28, folder tree and search result rows 24, code and diff lines 20, two-line rows (stashes, reflog) 48. Buttons 26 (dialogs) and 28 (composer commit button). Window controls 28.
- **Bars:** top bar 44 px; window header 36 px.
- **Widths:** sidebar 240 px by default, between 200 px and 40% of the window, double-click resets; the main area keeps at least 320 px. Dialogs 480 to 520 px wide, centred, 96 px from the top. Quick Open 640 px. Repository menu 360 px. Notices up to 480 px.
- **Radius:** 6 px (`rounded_md`) for buttons, inputs, menus, dialogs and panels; 2 px (`rounded_sm`) for inset blocks and small chips; full for dots and avatars; 10 px for the window frame the app draws on Linux.
- **Borders:** 1 px hairlines. Floating layers (dialogs, menus, palette, popovers) get a `hairline_strong` outline and a large soft shadow; resting surfaces never have shadows.
- **Elevation:** two levels only: the window (ground, panels) and floating layers above it. A dialog's backdrop is not dimmed; a click outside closes it.

## Icons

- **Window:** Phosphor icons (MIT), regular and fill weights, painted in their parent's text color. 16 px in rows and buttons, 14 px beside counters. Bundled set today: check-square, square, caret-down, caret-right, check, folder, git-branch, magnifying-glass, warning, check-circle, terminal, and the window controls. Add new icons from Phosphor only, and keep them outline-first.
- **Terminal companion:** Nerd Font glyphs only, no fallback.
- Icons support a label; they rarely replace one. An icon-only button has a tooltip with its action's title.

## Window layout

```
┌──────────────────────────────────────────────────────────────────────┐
│ Top bar: repo / on <branch> ▾ │ Selected: <item> [A1][A2][A3] ⋯ ⌘K │ Sync │
├──────────────┬───────────────────────────────────────────────────────┤
│ Sidebar      │ Main area                                             │
│  Changes  12 │  the page: Changes, History or Code                   │
│  History     │                                                       │
│  Code        │                                                       │
│ ▸ BRANCHES · │                                                       │
│ ▸ WORKTREES  │                                                       │
│ ▸ WORKSPACES │                                                       │
│ Stashes Reflog Settings                                              │
├──────────────┴───────────────────────────────────────────────────────┤
│ Status bar: notices, drop hints, [Git commands]                      │
└──────────────────────────────────────────────────────────────────────┘
```

- **Top bar**, three zones: left, the repository name over **on <branch> ▾** (repository menu, branch picker; no path). Middle, **Selected** with the kind and name of the selection and up to three actions from its context menu (enabled, not destructive, not ask-first, in menu order, primary first and highlighted), then **⋯** with the palette shortcut, which opens the palette filtered to that selection. Right, one sync button whose label is the state: **Up to date**, **Push ↑N**, **Pull ↓N**, **Pull ↓N ↑M**, **Publish**, or **Fetching…** / **Pulling…** / **Pushing…** while it runs; its ▾ holds **Fetch**, **Pull**, **Push with lease**.
- **Sidebar** on `ground`, 36 px rows: the pages (**Changes** with a count badge, **History**, **Code**, **Members** in a workspace), then **REPOSITORY** (**Branches** with the local count, **Worktrees**, **Workspaces**) and **HISTORY TOOLS** (**Stashes** with a count, **Reflog**). Branches, Worktrees and Workspaces are pages, not sidebar trees.
- **List + Inspector pages** (Branches, Worktrees, Workspaces): a page header with title, count and one quiet button (**New …**); a list of two-line rows (48 px branches, 64 px worktrees) with tags such as **Current**, **Open here**, **Folder missing**, **Locked**; a 380 px inspector with the one filled primary action and its consequence line, quiet links under it, and the whole menu behind **⋯** (destructive items last).
- **Main area** on `editor`/`panel`: one page at a time. Pages with tabs draw one tab strip (Code: **Files | Search**; Changes: **Uncommitted | Branch | Compare | Review**).
- **Status bar:** transient notices and the **Git commands** button, which turns red while the newest command failed. No path, no counts.
- **One window, many roots:** switching worktree or workspace replaces the view in place and restores the page, selected file and draft message left there.

## Pages

- **Changes**: a page header (title **Changes**, the scope pill **against main ▾** with the scope menu, the counts, **Next of N open comments** when there are any, **Unified | Split**, **⋯**), then the left column: **UNCOMMITTED** with its files, **COMMITTED ON THIS BRANCH** with the branch's files, and the composer at the bottom (one box for subject and description, the primary **Commit N Files ⌘↵** 44 px, and the consequence line under it: **Commits review.rs to main.**, or the reason it cannot run). The uncommitted file list is grouped under folder rows, each file with a tri-state box (checked, dash, empty), a state letter and its name; then the diff. The diff header is one row: path, `+a −r`, **Staged | Unstaged**, **Open File**; **Unified | Split** lives in the page header. Chunk actions sit on the `@@` header row across the full width. A half-staged −/+ pair shows a warning banner with **Select the pair**. Staging and "read" are separate ideas; "read" is never an approval. Review comments sit in the diff, under the line they end on: a card set in from the left with a bar in the state's color (open accent, asked warning, handled green, resolved muted and folded), a header row (lines, message count, state tag, **Reply**, **Resolve** or **Reopen**), then each message (author, **Agent** tag for an agent, relative time, text). A comment button shows in the gutter of a working-tree line under the pointer; the comment box opens under the diff with the lines quoted.
- **History:** one row per commit (graph, ref chips with **HEAD**, subject, short hash, relative time), a header count (`12 commits`, `First 200 commits`), a scope pill in the header (**Current branch**, **All refs**, one ref; opens on Current branch), content search in the header, commit details with files and a stacked diff of the commit.
- **Code:** **Files** (folder tree and a read-only viewer with line numbers and syntax colors) and **Search** (options **Aa**, **ab**, **.\***, a pathspec box; results grouped by file with a 56 px gutter).
- **Changes → Review tab:** the tab label carries the count of unresolved comments as a small accent badge. Left column: **Review message** (bold) with `N unresolved` muted on the right, the message box, a row with its saved state (`Saved`, `Not saved`, `No message`, `Saving…`) and **Save**, then under a hairline **Copy Review (n)** and one muted line on what it copies. Main area: the filter row (**Unresolved | All | Resolved** with counts, `N files` on the right) and the comment cards (icon and color of the state, `path · Line N`, state tag, **Show in Diff**, **Reply**, **Resolve** or **Reopen**, the code with line numbers, the messages). No "viewed" state and no "resolve all".
- **Conflicts** (preview feature): three panes, left, editable result, right. Sides are labelled by role (branch name, role such as "new parent", commit subject), never "ours" and "theirs". Counter "N of M conflicts resolved"; per hunk: left, right, both.
- **Welcome screen:** the name, one line of description, **Open a repository**, and **Recent repositories** when there are any. Errors appear on the screen itself.
- **Settings** (planned): a modal with General, Git & Identity, Worktrees, Diff & Files and Conflict Resolver; every change saves at once.

## Components

Every component below is built on GPUI Kit: buttons (the action ladder: `action` by tone, `inline_action`, `icon_action`), switches (`segmented`), checkboxes, dialogs, hints and tabs through `crates/gm-ui/src/components.rs`, the design's vocabulary on the kit; text boxes through `text_area.rs`; context, repository and branch menus on the kit's popup menu; the palette, Quick Open and the branch list on the kit's command list; panel edges on the kit's resize handle. A screen composes those and never styles a control by hand. A new component, or a v2 change to one, goes there first, so every screen picks it up.

### Buttons

| Kind | Look | Use |
|---|---|---|
| Primary | Fill `text`, label `ground`, medium weight, 6 px radius | The one main action of a surface: **Commit 1 File** |
| Primary, disabled | Fill `panel`, label `muted`, outline `hairline_strong` | Keeps the label readable |
| Destructive | Fill `error`, label `on_accent`, medium weight | Confirm buttons that discard or delete: **Discard changes**, **Drop stash** |
| Secondary / ghost | No fill, label `text`; hover `selected_row` | **Cancel** and small row buttons (**+**, **×**) |
| Accent outline | Outline `button_border` (= accent) on the diff | Buttons drawn over the diff |

A button that starts work shows its running label and 50% opacity while it runs (**Discarding…**, **Dropping…**), then returns. Labels are verbs naming the result; a destructive button says exactly what it destroys (**Discard all changes**), and its dialog title asks the question (**Drop stash@{2}?**).

### Lists and rows

- Every long list is virtualized and has one fixed row height.
- Row states: rest (no fill), hover (`selected_row` on buttons, text to `text` on muted labels), selected (`selected_row`), cursor in a diff or palette (`cursor_row`). Keyboard focus and selection move together.
- Counts and badges are `muted` and right-aligned; they never shrink. Long branch names keep their last 16 characters and lose the head with an ellipsis; above 24 characters the full name is in the tooltip (proposed).
- Grouping uses folder or prefix rows with a caret (caret-right folded, caret-down open).

### Checkboxes

Three states: checked (check-square), mixed (a dash), unchecked (square). A folder's box is mixed when some files under it are staged. In the diff gutter, a box per line.

### Dialogs

A panel on `panel`, 480 to 520 px, 16 px padding, 12 px gaps, `hairline_strong` outline, 6 px radius, large shadow, 96 px from the top. Title in semibold; Git output in an inset code block on `ground` (shows 15 lines, then "and N more lines"); buttons right-aligned, **Cancel** then the action. `Esc` cancels, `Enter` runs the dialog's action, a click outside closes. Use a dialog only to ask before a destructive or hard-to-undo step, or to collect a name; never to report an error the window could show in place.

### Menus and popovers

Context menus and the branch and repository menus are floating panels with the same outline and shadow. Item order is fixed (do not reorder existing menus). Disabled items stay listed, dimmed, with their reason. A popover anchors to the row that opened it (a drop on a branch asks for the commit message in a popover on that row).

### Command palette

`⌘K` / `Ctrl+K`. A floating panel with an input, a result count (`3 results`) and sections **Actions**, **Worktrees**, **Branches** (branches only after typing). Fuzzy match with the matched characters highlighted. Shortcut right-aligned on each row. Enabled actions first; disabled ones collapse into one line, **N unavailable — show**, and once shown are dimmed with the reason in place of the shortcut (`Nothing is staged.`). `Tab` moves to choosing a target ("Move File to Branch…: choose a branch"); `Esc` clears the input, then steps back, then closes. The arrows skip disabled rows. Quick Open (`⌘P` / `Ctrl+P`) has the same look, 640 px wide, for files.

### Notices and tooltips

Notices are short sentences in the status bar, at most 480 px, that go away by themselves after 4 seconds; an error notice uses `error`. Persistent conditions say so once ("Watching is limited; refreshing when the window gains focus."). Tooltips (hint cards) are small floating panels with the full name or the action's title. Every icon-only or glyph-only button (**+**, **×**) has one.

### Drag and drop

The ghost shows the file name. A target row that accepts is highlighted with a hint (`Commit to <branch>`, `Move to <worktree>`); one that refuses is dimmed with a "not allowed" pointer and the reason; while it checks, the hint reads `Checking…`. The status bar repeats what the drop will do.

### Diff

- Unified (default) or Split; the choice is shared by every diff and saved in Git config (`gitmaster.diffLayout`).
- Added and removed lines tinted with `added_bg` / `removed_bg`; the code keeps its syntax colors (plain text in `text`); gutters show line numbers in `muted`. No line wrap; horizontal scroll, both sides together in Split.
- Chunk header: the function context git gives, else `Lines a–b`; never the raw `@@` ranges.
- Word-level marks: the part of a changed line that differs from its pair gets `added_word_bg` / `removed_word_bg` and a 1px underline in `added_fg` / `removed_fg`. The tint stays faint so every syntax color keeps 4.5:1 on it; the underline carries the mark.
- Moved code and whitespace filters are display only; staging always uses the exact diff.
- Binary files say so instead of drawing lines.

## Interaction

- **Shortcuts:** `⌘` on macOS is `Ctrl` on Linux and Windows. Diff views use `⇧⌘` combinations (`⇧⌘A` stage chunk, `⇧⌘S` stage lines, `⇧⌘N` next hunk). `Space` stages the selected item, `Enter` runs the primary action of a selected list item, `Esc` clears or closes, `Shift+F10` opens the context menu, `R` refreshes outside text fields. No new single-letter shortcuts. Every shortcut is listed in `docs/reference/keyboard-shortcuts.md`.
- **Disabled actions explain themselves.** A key, a menu item and a palette row of a disabled action all give the same one-sentence reason. Prefer an action that answers with a message over a disabled button when the user needs to learn why (the resolver's Apply with conflicts pending).
- **Confirmation** only before destructive or hard-to-undo steps (discard, force delete, drop a stash, remove a worktree). Force variants sit behind an explicit checkbox in the dialog.
- **Progress** is a label on the control that started the work, never a blocking spinner over the window.
- **Motion:** the app draws no animations; state changes are immediate. Do not add decorative motion. Feedback comes from state, labels and color.
- **Persistence:** no Save buttons. Choices that last (diff layout, preferences) live in Git config or the user's config directory, never in the working tree. Window-only state (folded sections, sidebar width, Viewed marks) is not saved.
- **Focus:** after a dialog closes, focus returns to the list it came from. A field commits its text before a tab change or an action that would lose it.

## Writing

- English, plain and short. Address the user as "you" only in longer text; labels are verbs and nouns.
- **Action names** are in Title Case and are the same everywhere (registry, menu, palette, docs): **Stage File**, **Stage Chunk**, **Checkout Branch**, **Open in New Window**, **Switch to Worktree**. An action that needs more input ends with an ellipsis character: **New Worktree…**, **Move File to Branch…**. Running labels end with `…`: **Fetching…**.
- **Dialog buttons and dialog-only labels** are in sentence case: **Discard changes**, **Drop stash**, **Cancel**. The action that opened the dialog keeps its Title Case name.
- Git's names for Git things: Fetch, Pull, **Push with lease**, stash, reflog, HEAD, upstream. Keep Git's error messages unchanged.
- Notices and reasons are full sentences with a period: `Nothing is staged.` No exclamation marks, no jokes, no "Oops".
- Counts read naturally: "1 changed", "3 results", "and 1 more line", "N of M".
- Symbols: `↑` ahead, `↓` behind, `▾` opens a menu, `·` separates a label from its subject (**BRANCHES · repo**), `−` (minus sign) in `+5 −1`.

## Terminal companion

The same engine in a terminal (`gitmaster tui`), meant to sit beside an editor or a coding agent in tmux. Its own design rules:

- A **stack of screens** (Status, Diff, File, Blame, History, Merge, Review, Comment, Keys); `q` or `Esc` goes back to the screen below exactly as it was left; a breadcrumb at the bottom (`status › file › blame`).
- Keys are borrowed from neovim, less, man and classic Unix tools before anything is invented (`/`, `n`, `N`, `] c`, `z a`, `Space` leader with a which-key menu, `?` for keys); a departure is recorded.
- Every prompt ignores cancel keys for its first second, and confirm keys too when the confirmation has a side effect.
- Colors come from the terminal's own palette, blended into backgrounds rather than reversed; diff lines are tinted by kind, gutter and code alike; code is syntax colored wherever it appears. `NO_COLOR` turns color off.
- Icons are Nerd Font glyphs only.

## Accessibility

- Contrast as in Color: 4.5:1 for text, 3:1 for marks, tested in both themes.
- Color is never the only signal (letters, icons, rings, labels, position).
- Every pointer gesture has a keyboard path; every action is in the palette.
- Rows are clickable across their full width; small buttons are at least 26 × 26 px.

## Drawing mockups (for Claude Design)

- Frame the desktop window at 1440 × 900. Draw both **light and dark** variants; the dark screens have not been drawn yet (V05), so dark mockups are welcome.
- Use only the roles, sizes and components above. If a screen needs something new, propose it as a new role or component, named, with both theme values, and say it needs a decision.
- Use realistic Git data: real-looking branch names (`feature/ledger-export`), short hashes, relative ages, long names that hit the 16-character rule, repositories with hundreds of branches and files.
- Show the states, not only the happy path: empty (no changes), loading (streamed, with **Scanning…**-style labels), error (Git's message in place), disabled with reason, conflict.
- Respect what `docs/` marks **Planned**: draw it only when asked, and label it as planned.
- Do not draw removed areas (stacks, agents, agent threads, inbox, workflows, symbols) or any other product's branding.

## Open questions

- UI font: IBM Plex Sans and JetBrains Mono are placeholders; the final UI font for GPUI is not decided.
- Dark variant screens are not drawn yet (V05).
- Long branch names are still Proposed.
- Alternative app icon per theme, or only the dark icon (visual identity).
- Linux desktop entry and window icon.
