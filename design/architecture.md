# Architecture

Last updated: 2026-11-28. The status of each decision is in `design/decisions.md`. What was removed on 2026-11-28 (D275), and where its code is in Git, is in `design/history.md`.

## Overview

One engine, two front ends: the window (GPUI) and the terminal companion (ratatui). Dependencies point inward (hexagonal architecture, ports and adapters).

```
gm-ui (GPUI)          gm-tui (ratatui)
      \                    /
       \     gm-view      /
        \ (GPUI-free view models)
                gm-core
   (engine, ports and their adapters:
    git subprocess, watcher)

gm-schema: shared types (serde + JSON Schema) for the engine and both front ends
```

The terminal companion (`gm-tui`, `gitmaster tui`, D235) runs its own engine on the repository. The view models it shares with `gm-ui` (diff rows, time) live in `gm-view`, which depends on `gm-schema` and `gm-core` and never on GPUI or ratatui.

The core defines the traits (`GitPort` and the others), and the adapters live in `gm-core` too. D27 allows extracting them into crates of their own when the core grows heavy; until then "the UI never imports the Git adapter" is a convention. The core is tested with fakes, without a real repository, and with real Git in temporary repositories where Git's behavior matters.

## Rules

1. **Commands in, events out.** `dispatch(Command { actor, ... })` returns an `OperationId`; the front ends subscribe to a stream of `Event`.
2. **One state machine per operation:** `Requested → Gating → Executing → Done | Failed | Cancelled`. With the workflows gone (D275) nothing gates or vetoes an operation; `Gating` is passed straight through, and `AwaitingApproval` and `Vetoed` are still in the schema but never reached.
3. **One writer per repository (actors).** A mailbox serializes the mutations. The order of the operation log is the real execution order.
4. **Separate runtimes.** GPUI has its own executors. The engine runs on threads of its own and talks to the UI over channels. The UI never waits for the engine.
5. **Git backend:** `git` as a subprocess for reads and writes, streamed and cancellable (a superseded read is killed and its late answer dropped by `OperationId`); libgit2 where an in-process read is cheaper.
6. **Git is the source of truth.** The engine's state is derived and disposable. A watcher (`notify`, with debounce) emits `RepoChanged`.
7. **One `gitmaster` binary** with subcommands: it opens the window by default; `tui`, `worktree` and `workspace` are the others (`docs/reference/cli.md`).

## Persistence

- Nothing in the working tree.
- The user's settings: Git config (`gitmaster.*` keys) and the app's config directory.
- The recent repositories: `recent.json` in the app data directory.
- The operation log: in memory, for the session (D28).
- Snapshots of file moves: private refs under `refs/gitmaster/move/` inside `.git`.
- The operation log is the audit trail. **It is not event sourcing**: rebuilding state by replay is a trap, because Git changes outside the app.

## Tests

- Properties (`proptest`): staged plus unstaged equals the total change.
- Determinism: the same sequence of commands on the same repository produces the same operation log.
- Core tested with fakes of the ports, without GPUI (fast test cycles), and against real Git in `crates/gm-core/tests/*_real_git.rs`.

## Crate structure (D27)

The workspace has `gm-schema`, `gm-core` (with ports and fakes), `gm-view`, `gm-tui`, `gm-ui` and the `gitmaster` binary. The core/UI split matters from day one: GPUI is heavy to compile, and the core must compile and test without it.

## Technical risks

- **Editable, virtualized text in GPUI:** needed for the conflict resolver's result panel and for the diff (Q7).
- **Status in a monorepo:** validate the subprocess approach with fsmonitor.
- **Graph lane layout:** test on a real large repository.
