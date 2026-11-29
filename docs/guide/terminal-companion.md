---
title: Terminal companion
description: Run GitMaster in a terminal: one status screen of foldable sections, a menu that shows what you can do where you are, commit, pull and push, and keys you can remap.
status: partial
order: 115
---

The terminal companion is GitMaster in a terminal. It runs in a pane of its own, for example in a tmux window split in two, next to your shell or your editor. You read what changed, stage what you accept, commit it, and follow how the code got where it is.

The companion uses the same engine as the app. It writes nothing into your working tree.

## Start it

```sh
gitmaster tui                 # the repository that contains the current directory
gitmaster tui ~/src/project   # the repository at this path
```

The companion opens no window and needs no display, so it works over SSH and inside tmux, screen or any terminal emulator. It takes the whole terminal, or the whole tmux pane, until you quit. On exit the terminal is restored as it was.

```sh
tmux split-window -h 'gitmaster tui'
```

The terminal must be at least 80 columns wide and 24 rows high. A smaller terminal shows only a message that asks for more room.

The terminal must use a Nerd Font: the companion draws its icons, such as the branch, the folders and the file types, with Nerd Font glyphs, and has no other set. With another font they show as empty boxes.

The companion uses your terminal's colors, so it matches your terminal theme and your tmux theme. At start it asks the terminal for its palette and blends those colors into soft backgrounds: the line under the cursor, the selected lines, and the changed lines of a diff tinted by what changed: added lines with your terminal's green, modified lines with its blue, removed lines with its red. The tint covers the whole line, its gutter and its code alike, and is blended into the background so the code stays easy to read. Through tmux this works as it does in the terminal itself. A terminal that does not answer, or that does not set `COLORTERM` to `truecolor` or `24bit`, gets no backgrounds: the line under the cursor is shown reversed. Set `NO_COLOR` to anything to turn colors off. It keeps itself up to date: when a file changes or when Git changes the index, the screen refreshes by itself.

Code is colored by its language wherever the companion shows it: the hunks on Status and Diff, removed lines as well as added ones, and the File and Blame screens. Without the soft backgrounds, removed lines stay in your terminal's red. The language comes from the file's name, as in the app's [file viewer](code-navigation.md); a file of another language, a diff of more than 20,000 lines, or a file that takes more than two seconds to color is shown plain.

## Screens

The companion is a stack of screens. It opens on **Status**. Opening something, such as a commit or the blame of a line, puts its screen on top; `q` or `Esc` goes back to the screen below, exactly as you left it: the same cursor, the same folds, the same selection. The line at the bottom shows where you are, such as `status › file › blame`; click a step to go back to it.

| Screen | Shows |
|---|---|
| **Status** | The repository at a glance, in sections. |
| **Diff** | The changes of the branch against its base, or of a commit. |
| **File** | A whole file, with its changes marked. |
| **Blame** | Who last changed each line of a file, by commit. |
| **History** | The commits of every branch, tag and remote, with a graph of how they connect. |
| **Merge** | The two sides of a conflicted file over the Result, to resolve it (preview). |
| **Keys** | Every key, grouped, with what it does (`?`). |

Every screen is made of sections you can fold. `Tab` folds or unfolds the section at the cursor; a click on a section's title does the same. `/` searches the screen, as in less: type the text and press `Enter`, then `n` and `N` go to the next and the previous match. `Enter` opens what is at the cursor: a commit, a file at that line in your editor.

The mouse scrolls every screen. The wheel moves the view three rows at a time, whether or not the cursor is on screen; when the cursor's row leaves the view, the cursor comes along onto the nearest row shown. A screen longer than the terminal has a scroll bar in its last column, with a thumb as long as the share of the screen you see. Drag the thumb to scroll, or click the bar to jump the thumb to that spot. The next key that moves the cursor brings the view back to follow it.

## The Status screen

Status starts with the branch: **Head**, the branch and its last commit, with the branch's [description](branches.md) under it in italics when it has one (a branch without one takes no line for it); **Merge**, its upstream, with how far ahead and behind it is; **Base**, the default branch it is compared with. Then come its sections, each with a count:

- **Untracked files**, **Unstaged changes** and **Staged changes**. A file unfolds into its hunks, its lines in the same gutter as the [File](#diff-file-and-blame) screen: the change sign (a removed line has a red bar of its own and no number), the number, then the code colored by its language. In Split, each side has that gutter, with the old numbers on the left.
- **Commits** on the branch that are not on its base, newest first, with when each was written.
- **Stashes**, newest first.

Each file shows its status, an icon for its type and `+a -r`.

## Resolve conflicts

The merge screen is a preview feature, hidden in the release build, with the same flag as the app's [conflict resolver](conflicts.md): start the companion with `GITMASTER_ENABLE_CONFLICT_RESOLVER=1`. Without it, `Enter` on a conflicted file in Status does what it does on any file.

When a merge, rebase, cherry-pick or revert stops on conflicts, Status marks the conflicted files. `Enter` on one opens the **Merge** screen. The left and the right side of the file sit side by side on top, each titled by role, with its branch, its role such as **new parent** and the subject of its commit; the names *ours* and *theirs* do not appear. The **Result** spans the full width below. The three panes keep the same rows: the shorter panes get filler rows, drawn hatched and dim so they are not read as code, and one scroll moves all three, with the keys and the wheel. Long lines wrap inside each pane; `Space d w` cuts them at the edge instead. Code is colored by its language. The screen needs no more than the companion's 80 columns.

In the Result, a conflict you have not resolved shows as a band as tall as the conflict that names it and says it is unresolved. A resolved conflict shows its chosen text. The Result's title shows **N of M conflicts resolved**.

For the conflict under the cursor, the **Merge** group of the menu (`Space m`) offers:

| Key | Action |
|---|---|
| `Space m l` | Choose **Left**. |
| `Space m r` | Choose **Right**. |
| `Space m b` | Choose **Both**: left, then right. |
| `Space m x` | **Clear** the choice, so the band returns. |
| `Space m e` | Write the conflict in your editor: `$VISUAL`, else `$EDITOR`, else `vi` opens a temporary file holding the conflict's current choice, or both sides between conflict markers when it is unresolved. Wait for the editor to close the file (for example `code -w`). Saved text replaces the conflict and resolves it; text that still holds a conflict marker leaves it unresolved and the hint line says so. |
| `Space m a` | **Apply**: write the Result as the file and stage it. While conflicts remain, it writes nothing and names what is left. |
| `Space m R` `Space m F` | **Review** or **Forget** a recorded resolution. |
| `] c` `[ c` | Go to the next or the previous unresolved conflict. |
| `] f` | Go to the next conflicted file without applying this one; the choices made here are not kept. |

Apply replaces the file's current text with the Result. Edits you already made in the file are not shown on this screen, since the screen is built from the two sides Git recorded. After Apply, the screen opens the next conflicted file, or goes back to Status when none is left. Each hunk's origin goes to the operation log as in the app: **human** for a hunk you picked or wrote, **recorded resolution** for one that came from Review and was not changed.

When Git has a recorded resolution for the file, a banner says **Resolved by recorded resolution**: **Review** loads the recorded text into the Result and **Forget** removes it and reads the file again. After Review the screen shows only the Result.

A file the engine cannot show, such as one deleted on one side or a binary file, or whose text holds a lone `=======` line, does not open: the hint line says so, and you resolve it outside the companion.

## Modes

What a key does depends on the mode, shown at the left of the bottom line:

| Mode | When |
|---|---|
| **NORMAL** | Moving and acting. |
| **VISUAL** | Lines are selected: an action applies to them. |
| **INSERT** | You are writing a commit message. |

## The menu

Press `Space` to see what you can do where you are. The menu opens at the bottom of the screen, grouped, one key for each action, and lists only what applies to what is under the cursor or selected. Its title says what it acts on, such as `Hunk 2/5 · src/ledger/posting.rs`. Press a key to act, or click the entry. An entry ending in `…` opens a second menu. `Esc` closes it.

Most menus close after one action. A menu for something you repeat, such as staging hunk after hunk, stays open while you work and says so; `Esc` closes it.

You do not have to wait for the menu: `Space s` stages at once.

Press `?` to see every key on the **Keys** screen. It opens on top of the screen you were on: move, scroll and search it like any screen, and `q` or `Esc` takes you back.

## The command list

Press `Space` twice to find a command by what it does: the leader, then the leader again. The list opens at the bottom of the screen: a search field, then one command per row. A row shows the command's key first, when it has one, and a short description in the rest of the row, such as `Space s   Stage the hunk under the cursor`. A command with no key has an empty first column: every command is in the list, whether or not it has a key.

The list holds the commands that apply where you are, as the menu does. Type to narrow it: a row stays when its description holds every word you typed, in any case. `↓` and `↑`, or `Ctrl+N` and `Ctrl+P` (`Ctrl+J` and `Ctrl+K` too), move through it, and `Enter`, or a click on a row, runs the command and closes the list.

A row ending in `…` opens a list of its own, stacked on the one before. The new list has its own search field and starts empty. `Esc` closes the list on top and goes back to the one below, as it was left, with its text and its row; on the last list, it closes the command list. `Ctrl+C` twice quits, here as everywhere.

## Keys

> **Planned.** The keys cannot be changed yet; see [Your own keys](#your-own-keys).

| Key | Action |
|---|---|
| `↓` `↑`, `j` `k` | Move down or up. |
| `PgDn` `PgUp`, `Ctrl+D` `Ctrl+U` | Move half a screen. |
| `Home` `End`, `g g` `G` | Go to the top or the bottom. |
| `Shift+↓` `Shift+↑`, `V`, a drag | Select lines (VISUAL). |
| `] c` `[ c` | Go to the next or the previous hunk. |
| `Tab`, `z a` | Fold or unfold the section at the cursor. |
| `z o` `z c` | Unfold or fold the section at the cursor. |
| `z R` `z M` | Unfold or fold every section. |
| `/`, `n` `N` | Search the screen; the next or the previous match. |
| `Enter` | Open what is at the cursor: a line in your editor, a commit's diff; on a section, fold or unfold it. |
| `Space o` | Find a file of the worktree by its name and open it on the **File** screen; see [Open a file](#open-a-file). |
| `g f` | Open the whole file of the line or file at the cursor on the **File** screen. |
| `Space d b` | Open the branch's changes on the **Diff** screen. |
| `Space d s` | Switch the diffs between **Unified** and **Split**. |
| `Space m` | Open the **Merge** group, on the merge screen; see [Resolve conflicts](#resolve-conflicts). |
| `Space d w` | Wrap long lines of code, on **File** and in the diffs of **Status** and **Diff**, or cut them at the edge. |
| `g b` | Open who last changed each line of the file at the cursor on the **Blame** screen. |
| `g h` | Open the commit graph on the **History** screen. |
| `Space h s` | On **History**, switch between every ref and the current branch. |
| `Space h r` | On **History**, read the list again from the top. |
| `Space C` | Commit the staged changes, with a message written in a text box. |
| `Space F` | Fetch every remote. |
| `Space p` | Pull: fast-forward the branch to its upstream. |
| `Space P` | Push the branch to its upstream, after asking. |
| `q`, `Esc` | Close the menu, clear the selection, or go back one screen; on **Status**, `q` quits. |
| `Space` | Open the menu. |
| `?` | Open the **Keys** screen. |
| `Space Space` | Open the [command list](#the-command-list). |
| `Ctrl+Z` | Suspend to the shell; `fg` brings the companion back. |
| `Ctrl+L` | Redraw the screen. |
| `Ctrl+C` `Ctrl+C` | Quit: press `Ctrl+C` twice within two seconds. The first press only says how. |

## Quit

`q` on Status quits, as in less. `Ctrl+C` quits from anywhere, but only when you press it twice: the first press leaves everything as it is and the hint line says `Press Ctrl+C again to quit.`; a second press within two seconds quits. Any other key in between, or a pause longer than two seconds, starts over, so a stray `Ctrl+C`, such as one meant for the shell in the pane beside it, never closes the companion.

## Stage and unstage

Stage what is under the cursor, at the size you choose: a section, a file, a hunk, or the lines you selected. Open the menu and choose **stage** or **unstage**. Staging lines works as in the app; see [Diff and staging](diff-and-staging.md). A selection over several hunks stages each hunk's selected lines.

## Commit, pull and push

Once you staged what you accept, commit it from Status: open the menu and choose **commit** (`Space C`). A text box opens at the bottom, as for a comment: write the message, the subject on the first line; `Enter` starts a new line, `Ctrl+S` commits and `Esc` cancels, asking first when the box holds text. The commit takes what is staged and nothing else, so **commit** is offered only when something is staged. When Git refuses the commit, the box stays open with Git's reason under your message. When it succeeds, the box closes and the hint line shows the new commit's short id.

The branch's remote is one key away, in the **Remote** group of the menu:

- **fetch** (`Space F`) fetches every remote and removes the remote branches a remote deleted.
- **pull** (`Space p`) fast-forwards the branch to its upstream. It never makes a merge commit and never rebases: when the branch and its upstream have both moved, it fails and says so. It is offered only when the branch has an upstream.
- **push** (`Space P`) pushes the branch alone, with a lease: to its upstream, or, when it has none, to the only remote, which becomes its upstream. It asks first, naming the branch and where it goes, since a remote cannot take a push back. Tags and other branches are never pushed.

These run as the app's own [Fetch, Pull and Push with lease](branches.md#fetch-pull-and-push-with-lease) do, without asking for a password: use a credential helper or an SSH agent. The hint line says what runs (`Pushing…`), after a small animation drawn in Braille dots that moves for as long as Git works, then how it ended, with Git's reason when it failed. Each operation picks one of several animations at random; every one is four columns wide, so the text after it never moves. **Merge** on Status follows: how far ahead and behind the upstream the branch is.

In a [workspace](workspaces.md), started at the workspace's folder, the command list also has **Update every member of the workspace**. It runs [Update every member](workspaces.md#update-every-member): it fetches each repository once and fast-forwards each member to its target, a following member and a member on a branch alike, and leaves every member that cannot move as it was. The hint line says how it ended, such as `Updated 2 · up to date 1 · skipped 1: billing has changes`.

## Open a file

`Space o` opens the file picker at the bottom of the screen, over whatever screen you are on. Type part of a path: the files of the worktree that match it are listed best first, the letters that matched in bold, with how many files matched out of how many there are. The letters only have to appear in order, so `srcpar` finds `src/parser.rs`. Files are ranked as in the app's [Quick Open](code-navigation.md#how-results-are-ranked): a match in the file's name counts for more than one in its folder, and letters typed next to each other or at the start of a name rank higher. Up to 50 files are listed. The list holds tracked files and untracked files that `.gitignore` does not hide, and is read again each time the picker opens, so a file another program just wrote is found.

`↓` and `↑`, or `Ctrl+N` and `Ctrl+P` (`Ctrl+J` and `Ctrl+K` too), move through the list. `Enter`, or a click on a file, opens it on the **File** screen. End the query with `:` and a line number, such as `parser:120`, to open the file at that line. `Esc` closes the picker and leaves the screen as it was. While the picker is open every key types, so `q` and `Space` go into the query.

## Questions wait a second

Every question the companion asks you, and the text box, waits one second before it takes an answer that ends it. In that second, `Esc` and the other ways to cancel are ignored; for a question whose yes changes something you cannot take back, such as discarding changes, the yes is ignored too. Keys pressed in that second are dropped, so a key you meant for the screen behind cannot answer the question by accident. The keys show dimmed until they are taken. `Ctrl+C` twice still quits at once, and the menu and the command list answer your first key without waiting.

## Diff, File and Blame

**Diff** shows the changes of the branch against its base (from the point it split from the default branch to its tip; `Space d b`) or of one commit (`Enter` on a commit). Each file is unfolded into its hunks. It is read-only. One Diff screen is open at a time: opening another replaces it.

Diffs, on Status and on Diff, have two layouts, as in the app's [diff views](diff-and-staging.md#unified-and-split-layouts). **Unified** shows removed and added lines one after another. **Split** shows the old side on the left and the new side on the right, a removed line next to the added line that replaces it; each side has its own line numbers and its own tint. The companion starts in the layout set by `gitmaster.diffLayout` (see [Configuration](../reference/configuration.md#preferences)), and `Space d s` switches it for as long as it runs; the switch does not change the setting, so the app keeps its own. Split needs a terminal at least 100 columns wide: in a narrower one the diffs are shown Unified, and the hint line says why. The cursor stays on the same line when the layout changes.

In Split, a row holds a line of each side, and selecting rows selects both of their lines: staging a selection stages the removed and the added lines of those rows and no others.

**File** (`g f` on a line or a file, or `Space o` from anywhere) shows a whole file as it is in the working tree, every line of it, colored, at the line you came from. The line at the bottom names the file, so the screen has no header. At the left of each line is a gutter, as in an editor's sign column:

- a sign on a line not yet committed. Its color says what changed: green for an added line, blue for a modified one (a line that replaces a removed one), red for lines removed next to it. Its shape says whether the change is staged: solid while it is not, open once it is, so the background shows through:

  | Change | Not staged | Staged |
  |---|---|---|
  | Added or modified line | `▎` | `░` |
  | Lines removed after this line | `▁` | `_` |
  | Lines removed before the first line | `▔` | `‾` |

  A line changed again after it was staged shows its unstaged sign. The diffs use the same signs: the staged changes with the open glyph, the unstaged ones and the changes of a commit or of the branch with the solid glyph, and a removed line, which a diff shows, with a red bar;
- the line's number, in bold on the line under the cursor.
Long lines wrap: the rest of a line continues on the next rows, under the code, with the gutter's bars carried along. A line breaks between words, so a word is never split across rows unless it is longer than a whole row. The diffs on Status and Diff wrap the same way: the number shows on the first row only, and the change bar runs down every row of the line; in Split, each side wraps within its half, and the row is as tall as its taller side. `Space d w` cuts long lines at the edge instead, everywhere, for this session; set `gitmaster.lineWrap` to `false` to start that way (see [Configuration](../reference/configuration.md)). Move with the usual keys, `/` searches the file, `V` selects lines, and `Space o` opens another file. It follows the file as you or another program edit it. One File screen is open at a time.

**Images.** An image (PNG, JPEG, GIF, WebP or BMP) shows as a picture where the companion would otherwise say it is a binary file. On **File** it takes the width of the screen, under a caption with its format, its size in pixels and in bytes; a GIF shows its first frame. In a diff, on **Status** and on **Diff**, a changed image shows its before on the left and its after on the right, whatever the layout, each in half the width and at most 16 rows high: on Status, the before of an unstaged image is what is staged, and the before of a staged image is the last commit; on **Diff**, the before is the commit's parent, or the base of the branch. A new image has only an after, and a deleted image only a before. The picture never grows past its own size, keeps its shape, and is redrawn when the image changes on disk. An image larger than 20 MB is named, not shown.

Pictures are drawn with the kitty graphics protocol, which kitty and Ghostty speak, also inside tmux: tmux needs `set -g allow-passthrough on` in its configuration. In another terminal the caption alone names the image. The companion recognizes kitty and Ghostty by the variables they set; set `gitmaster.images` to `kitty` to draw pictures in a terminal it does not recognize, or to `off` to never draw them (see [Configuration](../reference/configuration.md)).

`Enter` on a line, on Status, Diff or File, opens the file at that line in `$VISUAL`, else `$EDITOR`, else `vi`. The companion hands the terminal to the editor and takes it back when the editor quits.

A file can open in a program of its own instead, by its extension: a spreadsheet viewer for `.csv`, say. Name the program with `gitmaster-open.<extension>.command`:

```sh
git config --global gitmaster-open.csv.command pln
git config --global gitmaster-open.tsv.command "pln -d tab"
```

`Enter` on a line of a `.csv` file then runs `pln` with the file's path as its last argument, in the terminal, as it runs the editor. The program gets no line number. The extension is matched without regard to case, and the command is split into words, never passed to a shell (see [Configuration](../reference/configuration.md#git-configuration-keys)).

**Blame** (`g b` on a line or a file) shows the file as it is in your working tree, cut into runs of lines that one change last touched. Each run is a section headed by the commit, its subject, who made it and when, or **not committed** for lines you have not committed yet, staged or not. `Enter` on a run's heading opens the commit on the **Diff** screen; `Enter` on a line opens your editor there;

## History

**History** (`g h`) shows how the repository's commits connect. It lists the commits of every local branch, remote branch and tag, and of HEAD, newest first in topological order, with a graph to the left of each commit. It is read-only.

Each commit takes one row: the graph, the short hash, the refs that point at it (branches, remotes, tags, and `HEAD`), the subject and when it was written. The graph draws one lane per line of history, in box-drawing characters: `●` is a commit, `│` a lane that goes on. Where lanes split or join between two commits, a row of lane characters without text sits between them, such as `├─╮` for a merge. Where they do not, there is none. A lane that starts at a branch takes its color from the name of that branch, and the color is the same in every session; the main line (`main`, `master` or `trunk`) is dim. The commit HEAD points at has a node of its own shape, so the graph does not rely on color alone. The graph draws up to eight lanes; a row that needs more shows `+N` for the lanes beyond the eighth. When the line is too narrow, the subject is cut first, never the graph or the hash.

The cursor moves from commit to commit; the rows that join lanes are not selectable. `Enter` on a commit opens it on the **Diff** screen, and `q` comes back to History with the cursor where it was. `/` finds a commit by its subject, its hash or the name of a ref that points at it. More commits are read as the cursor nears the end of the list.

`Space h s` switches the list between every ref and the current branch; the screen names the one it shows. `Space h r` reads the list again from the top. Reading history writes nothing to the repository.

The list follows HEAD. When HEAD moves from another pane, by a commit, a rebase or a checkout, the list is read again from the top and the cursor stays on the commit it was on when that commit is still there. A change to another branch, a tag or a remote does not move the list by itself: `Space h r` shows it. A graph read again can draw its lanes differently from the one before, since a new commit can change which lane a line of history sits in.

## Tips

Each time the companion starts, a banner above the mode line shows a tip: something it can do that is easy to miss, such as `g b` to see who last changed a line. A tip names the keys of your own key map, and a tip for an action you left without a key is not shown. Click `✕` at the end of the banner to close it, or press `Esc` on **Status** when there is nothing else to go back from; the banner takes no room once it is closed. To stop the tips, set `gitmaster.tips` to `false` (`git config --global gitmaster.tips false`; see [Configuration](../reference/configuration.md)).

## Your own keys

> **Planned.** A key map of your own is not available yet.

Every action has a name, and every key is a binding of a name, so you can make the keys yours: rebind any action, in any mode, and choose the prefix that opens the menu, such as `,` or `g` in place of `Space`. Two keys cannot be taken away: `Ctrl+C` pressed twice always quits, and `Esc` always closes the menu. A binding that names an unknown action, or a key bound twice, is reported when the companion starts, and the default is kept for it.

## See also

- [Diff and staging](diff-and-staging.md): staging hunks and lines in the app.
- [Command line](../reference/cli.md): every `gitmaster` subcommand.
