---
title: Trust and safety
description: What GitMaster changes in a repository, what it runs, what it records, and where it keeps its data.
status: partial
order: 20
---

GitMaster changes a repository only through Git operations that you start in the app or on the command line. This page explains what the app treats as untrusted data, what it runs, what it records, and where it keeps its data. The principles behind these rules are on the [Principles](principles.md) page.

## Effect levels

Every action in GitMaster either reads the repository or changes it.

| Level | What it does | Examples | Status |
|---|---|---|---|
| Read | Looks at the repository and changes nothing. | Status, diff, history, branch list, text search. | Implemented |
| Apply | Changes the repository or its Git state. | Commit, checkout, push, delete a branch, remove a worktree. | Implemented |

## Who may do what

You act through the window, the menus, the command palette, the keyboard and the [terminal companion](../guide/terminal-companion.md). Each action runs when you start it. Destructive items in menus are shown in red. Those that discard work or delete something ask for confirmation first. Force-deleting a branch needs an explicit confirmation checkbox, labelled **Discard commits that exist only on this branch**.

## Untrusted data

Some text in a repository is written by people or programs you do not control. GitMaster treats the following as data:

- commit messages
- branch names
- file contents
- the output of commands

The app displays this text, searches it and compares it. It never runs it. Text from the repository never becomes an argument of an action unless you chose that action.

## What GitMaster runs

### Git

GitMaster runs `git` as a program with a list of arguments, never through a shell. Git runs its own hooks when you commit, such as `pre-commit`, just as it does on the command line. If a hook stops the commit, its output appears as the error of the commit.

### Programs you run in a terminal

A terminal, and the terminal companion's **Enter** on a line, run the programs you type or choose. Those programs have the same permissions as you, and the app does not sandbox them.

## What GitMaster records

### Git commands

Open the **Git commands** panel from the status bar. It lists every Git command that changes something that the app ran: stage, unstage, commit, checkout, fetch, pull, push, and branch and worktree operations. Each entry shows the program, its arguments, the exit code, the duration, standard output and standard error. Reads, such as status, diff and history, are not listed. The panel keeps the last 1000 entries in memory. Nothing is saved to disk, so the list is empty the next time you open the app.

### Operation log

> **Planned.** The operation log is not available in the app yet.

The operation log records each operation that changes a repository, and what was asked.

## Local-first

GitMaster runs on your machine, for you. It has no account and no server, and it keeps no copy of your repositories anywhere else. Its data stays in the places listed below.

## Git is the source of truth

GitMaster does not keep a repository state of its own that it trusts over Git. What it shows is read from Git, and it is read again when Git changes.

## Where data is kept

| Data | Where it is kept | Status |
|---|---|---|
| Working tree | Never receives GitMaster's own files. Changes come only from Git operations you start. | Implemented |
| Recent repositories | The app data directory. Repositories whose folder no longer exists are not offered. | Implemented |
| Settings, such as the diff layout and whether author pictures show | Git's configuration, as `gitmaster.*` keys: `~/.gitconfig`, and a repository's `.git/config` when you override one. | Implemented |
| Git commands panel | Memory only. | Implemented |
| Operation log | Outside the working tree. | Planned |
