---
title: Diff and staging
description: Reading diffs, staging and unstaging chunks, review comments on lines, the Unified and Split layouts, the stacked commit diff and the keyboard shortcuts of the diff views.
order: 20
---

The diff shows the changes of one file. Read it on the side you choose, stage or unstage whole chunks, and pick one of two layouts. The same view shows the changes in the Working Copy and the changes of a commit opened from [History](history.md).

## Staged and Unstaged

The **Staged | Unstaged** selector in the diff header chooses the side you look at:

- **Staged** shows the changes already staged for the next commit.
- **Unstaged** shows the changes you have not staged yet.

The header is one row. It shows the file path, then the totals, such as `+5 −1 · 2 chunks`. On the right it has the **Staged | Unstaged** selector.

## Reading changed lines

Added lines are tinted green and removed lines red, and the code keeps its syntax colors. When a line changed only in part, the words that differ from the line it replaces are underlined and tinted more strongly, on both the removed and the added line. A line that changed almost everywhere has no such mark.

A very large diff is drawn without syntax colors, so it opens as fast as a small one.

## Stage and unstage chunks

A chunk is a block of changed lines. Each chunk starts with a header line that names the code it is in, such as `fn main() {`, or the lines it spans, such as `Lines 12–18`, when there is no such name. The chunk's buttons sit on that line:

- **Discard Chunk** throws away the chunk's changes. Click it, and the header asks **Discard this chunk?** with **Discard** and **Cancel** buttons. Only the Unstaged side can discard. On the Staged side the button is dimmed and does nothing.
- **Stage Chunk** stages the chunk. On the Staged side, the button reads **Unstage Chunk** and unstages it.

To stage a chunk:

1. Select the file in the [Working Copy](working-copy.md).
2. Open the Unstaged side.
3. Click **Stage Chunk** on the chunk's header line.

## Choose lines to comment on

Staging takes whole chunks. To comment on several lines, choose them first: press `Space` on each line, or press `Ctrl+Shift+V` (`⇧⌘V` on macOS) to start a visual selection at the cursor and move the cursor. The chosen lines are drawn selected. Then press `Ctrl+Shift+C` (`⇧⌘C` on macOS).

## Staging uses the exact diff

Staging always works on the exact diff that Git computes for the file. The lines you stage and the lines you leave out always add up to the whole change: the staged part plus the unstaged part equals the full change.

## Diff algorithm

The diff uses Git's `histogram` algorithm, the one that `git diff --histogram` uses.

## Unified and Split layouts

Use the **Unified | Split** selector to switch layouts: on the **Changes** page it is in the page header, and in the diff of a commit opened from [History](history.md) it is in the diff header. **Unified** is the default.

- **Unified** shows removed and added lines one after another, in one column.
- **Split** shows the old side on the left and the new side on the right. The two sides are paired one row at a time: each row holds one line of the old side and one line of the new side. Where a side has no line for a row, that side stays empty, with no line number and no marker. Each side's gutter marks only its own line.

Each line shows its line number. Both layouts scroll sideways (in Split, both sides together): use a horizontal wheel or a trackpad gesture.

The layout you choose is saved for your user account as `gitmaster.diffLayout` in `~/.gitconfig`. The Working Copy diff and the commit diff share the choice, so changing it in one changes both. A repository can override it with `git config gitmaster.diffLayout split`. If the key is missing or has another value, Unified is used. See [Configuration](../reference/configuration.md#preferences).

## Open the file

Every diff view has an **Open File** button in the header of a file: the Working Copy diff, the stacked diff of a commit, and the diffs of the files committed on the branch and of two revisions compared, described in [Compare changes](compare-changes.md). Click it, or press `Ctrl+Shift+O` (`⇧⌘O` on macOS), to read the whole file where you are looking.

The file opens in the read-only viewer of the [Code](code-navigation.md#view-file) page, with the first line you see in the diff marked and shown near the top. The line is the one of the new side of the diff. In a stacked diff, the file is the one at the top of the view, and each file header has its own button. When the first row you see has no line on the new side, such as a removed line, the nearest line on the new side after it is used, or the last one before it when there is none.

The viewer shows the file as it is on disk. This has two consequences:

- In the **Unstaged** diff the line numbers are those of the file on disk. In the **Staged** diff, and in the diff of a commit or of a revision, they are the numbers of that version. When the file changed since, the marked line can be a few lines off.
- A file the diff deletes is not on disk. The button is disabled and says **The file is deleted in the working tree.** A binary file has no lines to show, and its button is disabled too.

## Review comments

A review comment is a note on lines of code, for yourself or for a coding agent, and the start of a thread of replies. The window writes and reads the same comments as the [terminal companion](terminal-companion.md#review-comments) and [`gitmaster review`](../reference/cli.md#review): an agent lists the open ones in its shell, changes the code, and marks each one handled with a summary of what it did. You read what it did in the diff, and resolve the comment or reopen it. Comments are kept in the repository's `.git` folder, never in the working tree. The [Review scope](review.md) of the Changes page gathers the comments of a branch.

### Write a comment

A comment is on lines of the working tree, so you write one where the lines shown are the working tree's:

- On the **Unstaged** side of the Working Copy diff, and on the **Staged** side of a file with nothing unstaged.
- Under **Committed on this branch** and in **Compare two revisions…** of [Compare changes](compare-changes.md), when the diff ends at the commit you have checked out, on a file you have not changed since.

There, a comment button shows in the gutter of a line when the pointer is over it. Click it to comment on that line. In the Working Copy diff you can also select lines, or put the cursor on one, and press `Ctrl+Shift+C` (`⇧⌘C` on macOS). A selection that holds removed lines comments on the lines around them that are still in the file.

A box opens under the diff, with the lines quoted above it. Write the comment and press `Ctrl+Enter` (`⌘↵` on macOS) or click **Add Comment**. `Esc` or **Cancel** closes the box without writing. When the comment cannot be written, the box stays open and says why.

### Read comments where they are

Each comment shows under the last line it is on. Its header gives the lines, the number of messages, its state, and its actions; under it come the comment and each reply, with who wrote it and when. A message from an agent is marked **Agent**. Each line a comment that is not resolved is on has a bar in the gutter.

| State | Meaning |
| --- | --- |
| **Open** | Waiting for someone to work on it. |
| **Asked** | Open, and an agent's question is its last reply. Waiting for you. |
| **Handled** | An agent worked on it and left a summary. Waiting for you. |
| **Resolved** | Done. It shows folded to its header. |

Click a comment's header to fold it to that one row or to unfold it. A folded comment shows the first line of its text.

When the lines of a comment changed since it was written, as they do once an agent has done what you asked, the comment says **Its lines changed since the comment was written:** and shows the lines as you commented on them, removed, then what replaced them, added. It stays between the lines that were around it.

Comments that an agent writes or answers from its shell show up on their own, as soon as the file that keeps them changes.

### Reply, resolve and reopen

The header of a comment that is not resolved has two buttons:

- **Reply** opens the box to answer in the thread. A reply to a handled comment opens it again.
- **Resolve** marks the comment done. Only you resolve a comment.

A resolved comment has a **Reopen** button instead. It opens the box, where you can say why it opens again, or leave the box empty.

The command palette lists **Comment on Lines**, **Reply to Comment**, **Resolve Comment** and **Reopen Comment**. Each one acts on lines or on a comment you pick in a diff, so the palette shows them dimmed.

## Binary files

A binary file shows the notice **Binary file (n/a)** in the Working Copy diff, instead of lines. In the stacked diff of a commit, the notice is **Binary file: its contents are not shown.**

## Stacked diff of a commit

Open a commit from [History](history.md), then click a file in its file list. GitMaster shows the diff of every file in the commit in one continuous view, in the order of the file list, and scrolls to the file you clicked.

The same continuous view shows the files committed on the branch, on the **Changes** page (see [Compare changes](compare-changes.md)).

Each file has a header with its status letter, its path (a renamed file shows `old → new`), its `+` and `−` counts, **Open File** and a **Viewed** box. When you scroll past a file's header, the header stays pinned at the top of the view until the next file starts, so you always see which file you are reading.

Tick **Viewed** once you have read a file: its chunks fold away and the file shows **Viewed. Show diff** under its header. Click **Show diff**, or clear the box, to see the chunks again. The header above the files counts your progress, such as **1 of 4 files viewed**, with a bar. Viewed files stay marked while GitMaster runs; a file that changes after you viewed it shows again.

Two chunks of the same file far apart are separated by a line such as **18 unchanged lines**. On the branch and in a compare, each chunk header names the commit that wrote most of the chunk's added lines, such as **in 27b14c4**: GitMaster asks `git blame` for the first 100 files of the range. A chunk whose lines all predate the range has no commit tag.

A file with nothing to show as lines has a notice in place of the lines. This applies to a binary file, a renamed file with no text changes, a file whose mode changed, and an empty file.

Two limits apply:

- A file with more than 5,000 lines shows the line `and N more lines, not shown.`
- After the first 200 files, the last line reads `and N more files, not shown.`

The stacked commit diff is read-only. It has no stage or discard buttons. Press `Esc` to return to the commit.

## Keyboard in the diff views

The diff views have no single-letter shortcuts. Every letter shortcut uses `Ctrl+Shift` (`⇧⌘` on macOS). The [keyboard shortcuts reference](../reference/keyboard-shortcuts.md) lists every shortcut in the app.

### Working Copy diff

| Shortcut | Action |
| --- | --- |
| Up, Down | Move the cursor to the previous and next changed line. |
| `Ctrl+Shift+N`, `Ctrl+Shift+B` (`⇧⌘N`, `⇧⌘B` on macOS) | Next and previous hunk. |
| `Space` | Choose or clear the line at the cursor, for a comment. |
| `Ctrl+Shift+V` (`⇧⌘V` on macOS) | Start a visual selection at the cursor, for a comment. |
| `Ctrl+Shift+A` (`⇧⌘A` on macOS) | Stage or unstage the chunk at the cursor. |
| `Ctrl+Shift+O` (`⇧⌘O` on macOS) | Open the file at the first line in view. |
| `Ctrl+Shift+C` (`⇧⌘C` on macOS) | Comment on the selected lines, or on the line at the cursor. |
| `Esc` | Clear the selection. |

### Stacked commit diff

| Shortcut | Action |
| --- | --- |
| Up, Down | Scroll one row. |
| PageUp, PageDown | Scroll one page. |
| `Ctrl+Shift+N`, `Ctrl+Shift+P` (`⇧⌘N`, `⇧⌘P` on macOS) | Next and previous file. Both wrap around at the first and last file. |
| `Ctrl+Shift+O` (`⇧⌘O` on macOS) | Open the file at the top of the view, at its first line in view. |
| `Esc` | Return to the commit. |
