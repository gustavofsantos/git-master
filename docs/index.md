---
title: GitMaster
description: What GitMaster is, the two pillars it is built on, who it is for, and where to find each part of the documentation.
status: partial
order: 0
---

GitMaster is a native Git client joined to the tools an engineer needs to work with code. It shows the changes in your repository, the history and the branches, and it lets you move around the code itself, from the same window.

## The two pillars

### A complete and fast Git client

GitMaster covers the work you do every day in a repository. The **Working Copy** shows your changes, with staging per file, per chunk and per line, and a commit composer. **History** shows the commit graph with the files and diff of each commit. Branches and worktrees are managed from the sidebar, and the remote operations **Fetch**, **Pull** and **Push with lease** run from the sync button in the top bar. Every action can be reached from the command palette (`Ctrl+K`, `⌘K` on macOS), the menus and the keyboard.

Resolving conflicts by hand is a preview feature. See [Resolving conflicts](guide/conflicts.md).

### A workspace for working with code

You can move around a repository without leaving the app. **Quick Open** (`Ctrl+P`, `⌘P` on macOS) finds a file by name in the active worktree. The **Code** page shows the folder tree and a read-only file viewer on its **Files** tab. Its **Search** tab runs a text search with case, whole word and regular expression options, and groups the matches by file.

## Who it is for

GitMaster is for engineers who work in large repositories with many contributors, and who want Git and the code around it in one window. It is built for one engineer on one machine. It has no account and no server mode.

## What you need

GitMaster needs one external program: `git`. The app does not require anything else to be installed.

GitMaster runs on Linux and macOS. Each release has prebuilt Linux binaries for amd64 and arm64; on macOS you build it from source. To install it, see [Installation](getting-started/installation.md).

### Windows

> **Planned.** Windows is not supported yet.

## Where to go next

| Area | Start with | Covers |
|---|---|---|
| Getting started | [Installation](getting-started/installation.md) | Installing GitMaster on macOS or Linux. |
| Getting started | [First steps](getting-started/first-steps.md) | Opening a repository and getting around the window. |
| Concepts | [Principles](concepts/principles.md) | The rules every feature follows. |
| Concepts | [Trust and safety](concepts/trust-and-safety.md) | What the app changes, what it runs and what it records. |
| Guide | [Working Copy](guide/working-copy.md) | Changes, staging and commits. |
| Guide | [Diff and staging](guide/diff-and-staging.md) | Reading diffs, and staging chunks and lines. |
| Guide | [Compare changes](guide/compare-changes.md) | The branch against the default branch, and any two revisions. |
| Guide | [History](guide/history.md) | The commit graph and commit details. |
| Guide | [Branches](guide/branches.md) | Switching, creating and deleting branches. |
| Guide | [Worktrees](guide/worktrees.md) | Working on several branches at once in one window. |
| Guide | [Workspaces](guide/workspaces.md) | Branches of several repositories, changed and tested together. |
| Guide | [Resolving conflicts](guide/conflicts.md) | Resolving a file's conflicts by hand. Preview feature. |
| Guide | [Code navigation](guide/code-navigation.md) | Quick Open, the folder tree, the file viewer and text search. |
| Guide | [Command palette](guide/command-palette.md) | Finding and running any action. |
| Guide | [Terminal companion](guide/terminal-companion.md) | GitMaster in a terminal: reading, staging and committing changes. |
| Reference | [Keyboard shortcuts](reference/keyboard-shortcuts.md) | Every shortcut in one table. |
| Reference | [Configuration](reference/configuration.md) | Settings and where they are stored. |
| Reference | [Command line](reference/cli.md) | The `gitmaster` command and its subcommands. |

## How to read the status markers

Each page has a `status` in its front matter:

| Status | Meaning |
|---|---|
| `implemented` | Everything on the page works in the app. |
| `partial` | Some of the page works. Each part that does not is marked. |
| `planned` | Nothing on the page works yet. |

A part that the app does not provide yet is marked with a **Planned** label. The label is a blockquote that starts with the bold text **Planned.**, followed by one sentence that says what is missing. It sits directly under the heading of the part it applies to. In a table, a row that the app does not provide has `Planned` in its status column.
