# Architecture

How GitMaster is built and the rules that hold it together. What the product does is in [`docs/`](docs/index.md); how to work in the repository is in [`AGENTS.md`](AGENTS.md) and [`CONTRIBUTING.md`](CONTRIBUTING.md).

This file is short on purpose. It states the shape of the system and the rules every change must keep, and leaves the rest to the code. A rule marked **must** is hard: a change that breaks it is wrong, however convenient. Everything else is guidance; follow it unless you have a better reason, and say so in the commit. Only the author changes a hard rule, and the change is made here.

## Shape

One engine, several front ends. Dependencies point inward (ports and adapters).

```
   gm-ui (GPUI window)      gm-tui (terminal)      gitmaster (CLI, composition root)
              \                    |                    /
               \               gm-view                 /
                \     (view models, no UI toolkit)    /
                 \                 |                 /
                              gm-core (engine)
                 commands in, events out; GitPort and its adapters;
                 watcher; history, diff, search, worktrees, workspaces
                                   |
                              gm-schema
                 shared types: commands, events, operation state
```

| Crate | Owns | Must not |
|---|---|---|
| `gm-schema` | The vocabulary: `Command`, `Event`, `OperationId`, operation state, status types. Serde and JSON Schema. | Do I/O or hold logic that needs it. |
| `gm-core` | The engine and its ports (`GitPort` and the others), with the adapters (subprocess `git`, libgit2, filesystem watcher) and fakes for tests. | Depend on any UI crate. |
| `gm-view` | View models shared by the front ends: diff rows, line selection, graph layout, merge rows, time. Pure functions. | Depend on GPUI or ratatui. |
| `gm-ui` | The window. Models and view state kept apart from GPUI elements. | Run `git` or touch the Git adapter directly. |
| `gm-tui` | The terminal companion (`gitmaster tui`). | Run `git` or touch the Git adapter directly. |
| `gm-docs` | Reading `docs/` (front matter, `sections.toml`, page order, heading ids) for the website generator in `tools/docsite` and, with its `manual` feature, the copy of `docs/` embedded in the binary and its rendering as text for `gitmaster manual`. | Depend on any app crate, so the website generator can use it without the app. |
| `gitmaster` | The binary: argument parsing, wiring, subcommands. Thin. | Hold product logic. |

The adapters live in `gm-core` for now; extract them into their own crates when the core gets heavy. Until then "front ends never import the Git adapter" is enforced by review, not by the compiler. GPUI is heavy to compile, which is one more reason the core must build and test without it.

## Engine rules

1. **A feature is a command and its events.** A front end sends `dispatch(command)`, gets an `OperationId` back and subscribes to the stream of `Event`s. Logic that lives only in a view is a bug: the window, the terminal and the command line must be able to reach the same behavior through the same command.
2. **Every operation follows one state machine:** `Requested → Executing → Done | Failed | Cancelled`. A command refused before it runs goes from `Requested` to `Failed`. Every command comes from the person using the app; there is no other actor.
3. **One writer per repository.** A single engine thread owns a repository's state and serializes its mutations. The order of the operation log is the real order of execution.
4. **The UI never waits for the engine.** The engine runs on threads of its own and talks to the front ends over channels; GPUI keeps its own executors. Slow reads run on their own threads and report back through the engine.
5. **Reads are streamed and cancellable.** A superseded read is cancelled (its process is killed) and its late answer is dropped by `OperationId`. No read runs without a way to stop it.
6. **Git is the source of truth.** The engine's state is derived and disposable. A watcher (debounced) emits `RepoChanged` when `HEAD`, the index, the refs or the working tree move, and the views reload. Never trust cached state over what Git reports.
7. **The operation log is an audit trail, not event sourcing.** It records operations with side effects only; reads never appear in it. It lives in memory for the session. Rebuilding state by replaying it is a trap, because Git changes outside the app.

## Talking to Git

- **Subprocess `git` is the default adapter** for every operation with side effects (stage, commit, checkout, fetch, push, merge…), for status and for history (`git log`, streamed, using the commit-graph that exists and never writing it). libgit2 is used only where an in-process read or index write is clearly cheaper.
- **Reads must never take `index.lock`** (`--no-optional-locks`): another process, often an agent, may be running `git` in the same repository.
- **Must never change the user's Git configuration to change Git's behavior.** When the app needs a setting for one call (rerere, a diff style), it passes it with `-c` on that invocation.
- **Native Git hooks stay with Git.** The app neither reimplements nor wraps them; their output reaches the person as Git's error.
- **Typed text is never an option.** A pattern goes after `-e`, paths after `--`, refs are validated before they reach Git.
- **Git's own message is shown, not paraphrased,** when Git refuses something. The app refuses earlier only when it can say why better than Git.
- The minimum Git version is a real constraint: a feature that needs a newer Git checks for it and says so.

## Persistence

**Must: nothing is written into the repository working tree.** Many work repositories do not allow even a `.gitignore` edit. State lives in exactly these places:

| What | Where |
|---|---|
| Preferences | Git config, `gitmaster.*` keys, read with every layer applied (system, global, local, worktree, includes). The app writes only to `--global`, only values that differ from the default. |
| App data (recent repositories, caches) | `$XDG_DATA_HOME/gitmaster` (default `~/.local/share/gitmaster`), on every OS. |
| App config files | `$XDG_CONFIG_HOME/gitmaster` (default `~/.config/gitmaster`), on every OS. |
| Repository-scoped state | Inside `.git/`, such as private refs under `refs/gitmaster/`. |

One resolver (`gm_core::paths`) gives the directories; nothing else computes them. Data that older builds left behind is neither read nor deleted.

## Product-wide rules

- **Determinism.** The same inputs give the same results. Order comes from stable keys (path, line, commit order), never from which thread finished first. When there is more than one candidate, list them all; never guess. A search that would be faster in parallel but could return a different subset under a limit runs in the order that keeps it stable.
- **Self-contained.** The only external program the app may require is `git`. Any other engine (syntax highlighting with tree-sitter, regex matching) is a Rust library compiled into the binary. No ripgrep, ctags or language server.
- **Local-first.** One engineer, one machine. No account, no server or headless mode. CLI subcommands run for the length of one command.
- **Smooth at scale.** The targets are large repositories. Every long list is virtualized; every result set has a ceiling with an explicit "N more"; large files are truncated with a notice instead of freezing the view; expensive work (highlighting, layout) touches only what is visible. Performance is judged in a **release** build, and a feature that cannot meet the bar is made lighter or left out.
- **The code workspace is read-only.** The viewer shows files and the searches find them; there is no editor, no symbol index and no language server. The viewer never follows a symbolic link out of the worktree.
- **The person approves what cannot be undone.** An operation that can lose work (discarding changes, force-deleting a branch, removing a dirty worktree) asks first; nothing destructive hides behind a single keystroke.

## Domain invariants

These are the Git-level guarantees the features rest on. Tests must prove them against real Git.

- **Staging works on the exact diff.** Display filters (whitespace, layout) never change what is staged. Line staging writes the new index blob from the index base plus the selected lines; staged plus unstaged always equals the total change. A removed/added pair staged in half is warned about, not silently allowed.
- **Conflicts are read from the index stages,** never from the working-tree file or the user's conflict style. Sides are labeled by role (current branch, incoming branch, new parent, commit being replayed), not by ours/theirs, which inverts in a rebase. A result that still holds conflict markers is refused.
- **History layout is stable.** The graph is laid out in one top-down pass with no look-ahead, so loading the next page never moves a row already shown. Lane colors derive from the branch name.
- **The file list and search follow Git.** `git ls-files` and `git grep` decide what belongs to the project; `.gitignore`, sparse checkout and submodules apply as Git applies them.

## Front ends

Both front ends follow the same discipline: logic in pure models, the toolkit layer thin, and every user action a **named action in a registry**. Keys, menus, clicks and the command palette only name actions; an action finds its target in the context and decides whether it applies there. The same registry feeds the palette, the menus, the key hints and the keys table in the docs, so they cannot disagree.

**The window (`gm-ui`).** Pure models with `update(event) -> effects`, tested without a window; GPUI elements render them. Long lists use `uniform_list`. Every control that looks enabled must do something.

**GPUI Kit.** The window is built on [GPUI Kit](https://github.com/longbridge/gpui-kit), which pins the GPUI it was built against and re-exports it: `gm-ui` names the kit `gpui` (`gpui = { package = "gpui-kit", version = "=0.13.0" }`), so every `gpui::` path goes through it. The pin is exact because the kit releases weekly and any release may change GPUI's API; upgrade it on purpose, one release at a time. Screens never style a kit control by hand: they use `components.rs`, the design's vocabulary on the kit (action buttons by tone, checkboxes and selection marks, dialogs, hints). `kit_theme.rs` paints the kit with `theme.rs`'s roles, and `text_area.rs` wraps the kit's input. Context and repository menus are the kit's `PopupMenu`; the command palette, Quick Open and the branch list are the kit's `Command`; panel edges are the kit's resize handle, with the sizes kept in our model and saved; the reason a row cannot run, the in-menu confirmation and Tab to a target step are ours on top. Key bindings go through `key_binding::bind`, which turns `secondary-` into `cmd-` on macOS and `ctrl-` elsewhere.

**The terminal companion (`gm-tui`).** Built to sit next to a coding agent in a terminal pane, keyboard first:

- **Navigation** is a stack of screens (Status at the root), with overlays on top (menu, text box, confirm, search). Every screen is a tree of foldable sections under one cursor; one section tree serves every screen.
- **Modes** decide what a key means: Normal, Visual, Insert, and Pending while a prefix waits.
- **Key maps bind key sequences to action names,** one trie per mode. A prefix opens a menu of what may follow; the leader (`Space` by default) is an ordinary prefix. No map can lock a person in: `Esc` always leaves Pending, and `Ctrl+C` twice always quits.
- **Conventions are borrowed before they are invented:** neovim, less, man, classic Unix tools and the terminal Git tools built on them. `$VISUAL`/`$EDITOR`, `NO_COLOR`, `Ctrl+Z` and conventional exit codes behave as expected.
- **Prompts guard against stray keys.** A prompt ignores cancel keys for its first second, and its confirm key too when confirming has a side effect; keys pressed in that time are dropped, not queued.
- Engine events reach every screen on the stack; only the top screen asks for reads.

## Tests

- **Logic is tested as pure functions and models,** with property tests (`proptest`) where an invariant exists.
- **Anything that depends on Git's behavior is tested against real Git** in temporary repositories (`crates/gm-core/tests/*_real_git.rs`). Do not mock Git where a real repository is cheap.
- **The engine is tested with fakes of its ports,** without a window.
- **Determinism is tested:** the same commands on the same repository give the same operation log.
- **Scale is tested** with ignored benchmarks on repositories generated with `git fast-import`.
- There is no automated test of the window. To see a change, run the release build headless and read a screenshot (`AGENTS.md`).

## Evolving the architecture

The app is expected to grow inside these rules, not around them.

- New features start as a `Command` and its `Event`s in `gm-schema`, behavior in `gm-core`, shared presentation in `gm-view`, and only then a view.
- A new dependency must keep the app self-contained, compile into the binary, and pass `make audit`.
- When a change needs a rule here to bend, stop and raise it with the author. If the rule changes, edit this file in the same change.
- The reasons behind individual choices belong in commit messages and in the code next to what they explain, not in a separate log. Keep comments about the code as it is; history is in Git.
