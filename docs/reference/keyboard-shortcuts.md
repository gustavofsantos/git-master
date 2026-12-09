---
title: Keyboard shortcuts
description: Every keyboard shortcut in GitMaster, grouped by area, with its keys on Linux and Windows and on macOS.
order: 10
---

This page lists the keyboard shortcuts of GitMaster by area. Each row shows the keys on Linux and Windows, then on macOS. Where the macOS key is `⌘`, the Linux and Windows key is `Ctrl`.

Actions without a shortcut on this page can be run from the [command palette](../guide/command-palette.md).

The [terminal companion](../guide/terminal-companion.md) has keys of its own, listed on its page.

## Global

| Action | Linux and Windows | macOS |
|---|---|---|
| Open the command palette | `Ctrl+K` | `⌘K` |
| Quit | `Ctrl+Q` | `⌘Q` |
| Open the context menu of the selected file | `Shift+F10` | `Shift+F10` |
| Refresh | `R` | `R` |
| Move the focus to the next or previous area | `Tab`, `Shift+Tab` | `Tab`, `Shift+Tab` |

`R` does not work while you type in the message box or in a diff.

## Working Copy list

| Action | Linux and Windows | macOS |
|---|---|---|
| Select the next file | `Down`, `J` | `Down`, `J` |
| Select the previous file | `Up`, `K` | `Up`, `K` |
| Stage or unstage the selected file | `Space` | `Space` |
| Commit, from the commit message box | `Ctrl+Enter` | `⌘↵` |

## Diff in Working Copy

| Action | Linux and Windows | macOS |
|---|---|---|
| Move to the previous changed line | `Up` | `Up` |
| Move to the next changed line | `Down` | `Down` |
| Move to the previous hunk | `Ctrl+Shift+B` | `⇧⌘B` |
| Move to the next hunk | `Ctrl+Shift+N` | `⇧⌘N` |
| Choose or clear the line under the cursor, for a comment | `Space` | `Space` |
| Start a visual selection at the cursor | `Ctrl+Shift+V` | `⇧⌘V` |
| Stage or unstage the chunk under the cursor | `Ctrl+Shift+A` | `⇧⌘A` |
| Clear the selection | `Esc` | `Esc` |
| Open the file at the first line in view | `Ctrl+Shift+O` | `⇧⌘O` |
| Comment on the selected lines, or on the line under the cursor | `Ctrl+Shift+C` | `⇧⌘C` |

## Review comment box

| Action | Linux and Windows | macOS |
|---|---|---|
| Write the comment, the reply or the reopen | `Ctrl+Enter` | `⌘↵` |
| Close the box without writing | `Esc` | `Esc` |

## Review message

| Action | Linux and Windows | macOS |
|---|---|---|
| Save the [Review message](../guide/review.md#the-review-message) | `Ctrl+Enter` | `⌘↵` |

## Commit diff (stacked)

| Action | Linux and Windows | macOS |
|---|---|---|
| Scroll one line up or down | `Up`, `Down` | `Up`, `Down` |
| Scroll one page up or down | `PageUp`, `PageDown` | `PageUp`, `PageDown` |
| Move to the next file | `Ctrl+Shift+N` | `⇧⌘N` |
| Move to the previous file | `Ctrl+Shift+P` | `⇧⌘P` |
| Open the file at the first line in view | `Ctrl+Shift+O` | `⇧⌘O` |
| Go back to the commit | `Esc` | `Esc` |

Next file and previous file wrap around at the first and the last file.

## Branch menu

| Action | Linux and Windows | macOS |
|---|---|---|
| Checkout Branch, in the branch picker at the top of the window | `Enter` | `Enter` |
| Copy Branch Name, for the checked-out branch | `Alt+Ctrl+C` | `⌥⌘C` |


## Search and Quick Open

| Action | Linux and Windows | macOS |
|---|---|---|
| Quick Open, find a file in the worktree | `Ctrl+P` | `⌘P` |
| Search Text, search the repository | `Ctrl+Shift+F` | `⇧⌘F` |
