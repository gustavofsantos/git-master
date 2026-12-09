---
title: GitMaster
description: What GitMaster is, the two pillars it is built on, who it is for, and where to find each part of the documentation.
order: 0
---

GitMaster is a native Git client joined to the tools an engineer needs to work with code. It shows the changes in your repository, the history and the branches, and it lets you move around the code itself, from the same window.

## The two pillars

### A complete and fast Git client

GitMaster covers the work you do every day in a repository. The **Changes** page shows what your branch changed against the default branch and your uncommitted changes, with staging per file and per chunk, and a commit composer. **History** shows the commit graph with the files and diff of each commit. **Branches**, **Worktrees** and **Workspaces** each have a page, and the remote operations **Fetch**, **Pull** and **Push with lease** run from the command palette. Every action can be reached from the command palette (`Ctrl+K`, `⌘K` on macOS), the menus and the keyboard.

Conflicts are resolved by hand in a three-way view. See [Resolving conflicts](guide/conflicts.md).

The diff of a branch is read like a review: file after file, each marked **Viewed** once read, with review comments under the lines they are on. A coding agent reads and answers those comments from its shell, and agent reviewers you write for the repository give the change a verdict. See [Review](guide/review.md).

### A workspace for working with code

You can move around a repository without leaving the app. **Quick Open** (`Ctrl+P`, `⌘P` on macOS) finds a file by name in the active worktree. The **Code** page shows the folder tree and a read-only file viewer on its **Files** tab. Its **Search** tab runs a text search with case, whole word and regular expression options, and groups the matches by file.

## The same everywhere

The window, the [terminal companion](guide/terminal-companion.md) and the [command line](reference/cli.md) do the same thing: an operation gives the same result and follows the same safety rules whichever one you start it from. Each shows the result the way that suits it: a window, a terminal screen, or lines of text for a script. Every page of the guide says where an operation is available.

## Who it is for

GitMaster is for engineers who work in large repositories with many contributors, and who want Git and the code around it in one window. It is built for one engineer on one machine. It has no account and no server mode.

## What you need

GitMaster needs one external program: `git`. The app does not require anything else to be installed.

GitMaster runs on Linux and macOS. Each release has prebuilt Linux binaries for amd64 and arm64; on macOS you build it from source. To install it, see [Installation](getting-started/installation.md).

## Where to go next

| Area | Start with | Covers |
|---|---|---|
| Getting started | [Installation](getting-started/installation.md) | Installing GitMaster on macOS or Linux. |
| Getting started | [First steps](getting-started/first-steps.md) | Opening a repository and getting around the window. |
| Concepts | [Principles](concepts/principles.md) | The rules every feature follows. |
| Concepts | [Trust and safety](concepts/trust-and-safety.md) | What the app changes, what it runs and what it records. |
| Guide | [Working Copy](guide/working-copy.md) | Changes, staging and commits. |
| Guide | [Diff and staging](guide/diff-and-staging.md) | Reading diffs, staging chunks, and review comments. |
| Guide | [Compare changes](guide/compare-changes.md) | The branch against the default branch, and any two revisions. |
| Guide | [Review](guide/review.md) | A branch's review comments, the Review message, Copy Review and agent reviewers. |
| Guide | [History](guide/history.md) | The commit graph and commit details. |
| Guide | [Branches](guide/branches.md) | Switching, creating and deleting branches. |
| Guide | [Worktrees](guide/worktrees.md) | Working on several branches at once in one window. |
| Guide | [Workspaces](guide/workspaces.md) | Branches of several repositories, changed and tested together. |
| Guide | [Resolving conflicts](guide/conflicts.md) | Resolving a file's conflicts by hand. |
| Guide | [Code navigation](guide/code-navigation.md) | Quick Open, the folder tree, the file viewer and text search. |
| Guide | [Command palette](guide/command-palette.md) | Finding and running any action. |
| Guide | [Terminal companion](guide/terminal-companion.md) | GitMaster in a terminal: reading, staging and committing changes. |
| Reference | [Keyboard shortcuts](reference/keyboard-shortcuts.md) | Every shortcut in one table. |
| Reference | [Configuration](reference/configuration.md) | Settings and where they are stored. |
| Reference | [Command line](reference/cli.md) | The `gitmaster` command and its subcommands. |
