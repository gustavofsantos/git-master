---
title: Principles
description: The rules GitMaster follows in every feature, and what each one means for you.
status: implemented
order: 10
---

GitMaster follows a small set of principles. Each one is a rule you can rely on: every feature keeps it, and a feature that would break one does not ship. This page states the rules and what they mean for you. For what the app changes and records, see [Trust and safety](trust-and-safety.md).

## Determinism

The same inputs give the same results. GitMaster does not act on a guess about what is likely to happen: an operation does exactly what you asked, and the view shows what Git reports.

## Git is the source of truth

GitMaster shows what Git says, and it does not keep a separate copy of the repository state that it trusts over Git. Git changes outside the app all the time: from a terminal or from another tool. GitMaster watches `HEAD`, the index, the refs and the working tree, and refreshes what you see when they change. Stale state is refreshed, not trusted.

For example, if you run `git commit` in a terminal while GitMaster is open, the Working Copy and History update without any action from you.

## The UI never blocks

Work that takes time, such as reading a long history, runs in the background. The window stays responsive while it runs, and long work can be cancelled.

## Nothing is written to the working tree

GitMaster keeps its configuration and state outside the repository: in your user config directory, in the `.git` directory of the repository, or in the app data directory. Your files change only through the Git operations you start. This matters because many work repositories do not allow even a `.gitignore` edit.

## Local-first

GitMaster is for one engineer on one machine. It has no account, and it has no headless, server or CI mode. It runs in two ways: in a window, and in your terminal as the [terminal companion](../guide/terminal-companion.md), which runs while you use it and ends when you quit. The processes that run without a window or a terminal screen are its command-line subcommands, such as `gitmaster worktree`. You start them for the length of one command.

## Self-contained

The only external program GitMaster needs is `git`. Features that would need another program installed, such as a search tool or a language server, are built into the app instead. Text search, for example, uses `git grep`, which is part of Git. The one thing the [terminal companion](../guide/terminal-companion.md) asks of your machine is a Nerd Font in the terminal, for its icons.

## Quality bar

The app stays smooth and fast as repositories grow. Long lists draw only the rows you can see, and long work runs in the background. Speed is measured in release builds. A feature that cannot meet this bar is made lighter or left out; it does not ship slow.

## What GitMaster is not

- **A server or a CI tool.** There is no headless, server or CI mode. GitMaster runs on your machine, in a window, in your terminal or as a command you run.
- **A web or JavaScript front end.** The interface is native and is not built with web or JavaScript technology.
