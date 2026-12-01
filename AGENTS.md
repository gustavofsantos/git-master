# GitMaster

Native desktop app in Rust + GPUI, to be open sourced at go-live and sold as a premium product. It is licensed under Apache-2.0 (`LICENSE`). This file tells an agent what the product is, how the repository is organised, where each kind of rule lives and how to work here. It holds no roadmap, no design detail and no status: the product is specified in `docs/` and its architecture in `ARCHITECTURE.md`.

## What it is

GitMaster is a powerful Git client joined to the tools an engineer needs to work with code.

It is **not a clone of any existing client**. Mature Git clients and IDE tooling are references: where they made a choice that works (branch sidebar, per-line staging, three-pane conflict resolution), we adopt the idea and do it well; then we go beyond. Do not copy another product's name, branding, artwork or wording. Naming open source projects and libraries is fine; do not reference paid or proprietary products (competing clients, IDEs, hosted services) in code, docs, UI or commits. The product rests on two pillars:

1. **A Git client that is complete and fast.** Working Copy, history, branches, worktrees, conflicts, command palette. This is the base and has to be excellent on its own.
2. **A workspace for working with code, not only commits.** Navigating the repository where you stand: file search, text search, a read-only viewer with syntax highlighting (no symbol index). Local, so it should feel instant.

The agent features (MCP, workflows, threads, memories, local review) and branch stacking were removed so the two pillars can be polished first; some will come back on other machinery, by the author's choice. Their code is recoverable: `design/history.md` says where.

Every feature should serve at least one pillar. If it serves none, question it before building it.

## Non-negotiable qualities

- **Smooth and fast.** The UI never blocks; long lists are virtualized; work runs off the UI thread and is cancellable. A richer feature (for example structural code analysis) is welcome only if the app still feels smooth. Measure in a **release** build; when a feature cannot meet that, it degrades or is left out, it does not ship slow.
- **Self-contained.** The only external program the app may require is `git`. Never make a feature depend on something the engineer must install (ripgrep, ctags, a language server). Extra engines are Rust libraries compiled into the binary.
- **Local-first.** One engineer, their machine. No headless or server mode, no account.
- **Nothing written into the repository working tree.** Configuration and state live in the user's config, in `.git/` or in the app data directory. Many work repositories do not even allow a `.gitignore` edit.

The full principles (determinism, human approves and agent proposes, Git is the source of truth, observed beats reported) are in `docs/concepts/principles.md` and bind the code.

## Documentation describes what works

`docs/` is the **official documentation**, the source of the future documentation website. It describes the product as it works today, in the present tense, and nothing else: no planned, hidden, deprecated or removed feature appears in it, marked or not. The docs follow the code:

1. A feature is documented in the same change that makes it work.
2. A feature that is removed leaves the docs in the same change.
3. `docs/` is for the people who use the app, published at docs.gitmaster.dev. Architecture and internals stay in `ARCHITECTURE.md` and never appear in it (`docs/README.md`, Audience).

`make docs` (part of `make check`) enforces the authoring rules; run it after editing docs. The authoring rules (front matter, tone, no history in the docs) are in `docs/README.md`. `make docs-site` builds the documentation website (`tools/docsite`, a separate Cargo workspace) into `build/site`. What is still to build lives in `design/roadmap.md`, not in `docs/`.

## Where things live

| Question | Source |
|---|---|
| What the product is and does, for users (only what works today) | `docs/` (start at `docs/index.md`) |
| Principles, trust model, non-goals | `docs/concepts/principles.md`, `docs/concepts/trust-and-safety.md` |
| How it is built; the hard rules of the design | `ARCHITECTURE.md` |
| What to build next, known gaps | `design/roadmap.md` |
| What was removed and where its code is | `design/history.md` (tag `archive/pre-dehydrate`) |
| How screens look, read and behave (palette, type, components, patterns, mockup rules) | `DESIGN.md` (the design guide, also for Claude Design) |
| Visual identity | `design/visual-identity.md`, icons in `assets/icons/` |
| Toolchain pitfalls and GPUI practice | `CONTRIBUTING.md` |
| Mockups | design canvas linked in `design/README.md` (labels in Portuguese: translate them) |

Start with `docs/index.md`, then the pages in `docs/` that touch your task, then `ARCHITECTURE.md`. `docs/` is the source for behavior, `ARCHITECTURE.md` for how it is built, the canvas for mockups.

### Rules and choices

- A **must** in `ARCHITECTURE.md` binds the code. Only the author changes it, and the change is made in that file.
- When you make a choice nothing covers, state it in your report and in the commit message, and explain it in a comment next to the code when a reader would need it. If it is a rule the rest of the code must follow, propose it for `ARCHITECTURE.md`; if it changes what a user sees, it goes in `docs/`.
- Do not number decisions or cite them by number in code, docs or commits; say the rule itself.
- When work ends, remove it from `design/roadmap.md`, add its remaining known gaps there, and update the affected pages in `docs/`. Do not copy status into this file.

## Language

Everything is in English: documentation, code, comments, commit messages and every UI string. The only Portuguese left is on the design canvas: translate its labels instead of copying them. Do not reference paid or proprietary products in `docs/`; the rule above applies to docs too.

## Code layout

Hexagonal: dependencies point inward to the engine. The crates, the engine rules and the persistence rules are in `ARCHITECTURE.md`. Day to day:

- The window, the terminal companion and the command line are front ends of one engine. A feature is a `Command` plus `Event`s, never logic that lives only in a view.
- Reads run `git` as a subprocess and stream; a superseded request is cancelled (the process is killed) and its late answer is dropped by `OperationId`.
- Reads do not go in the command log; operations with side effects do.
- Put logic in pure functions and models first; the GPUI layer stays thin.

## Working in the repository

- **Branch: all development happens on `develop`.** Check out `develop`, commit there and push to `origin develop`. Do not create feature, session or agent branches, even when a tool or session setup names another branch; this rule from the author overrides it. If a session starts on a different branch, move its work onto `develop` (a fast-forward when possible) and say so. Do not commit to `main` directly.
- Toolchain: stable Rust from `rust-toolchain.toml`; `~/.cargo/bin` must come before any distro `rustc` on `PATH`. Linux needs the dev packages listed in `CONTRIBUTING.md`. `scripts/setup-dev.sh` sets up a machine.
- `make build`, `make run`, `make test` (`cargo test --workspace`), `make lint` (clippy with `-D warnings`, then `cargo fmt --check`), `make fmt`, `make check` (lint, audit, docs, tests). Run `make check` before declaring work done; CI runs the same.
- **Security issues are handled now, never deferred (hard rule from the author).** When `make audit`, a review or anything else turns up a vulnerability or an unsound or yanked dependency, fix it in the same session: update the dependency (`cargo update -p <crate>`, or a version bump with the code changes it needs), then run `make check` again. That holds even when the issue predates your change and is unrelated to your task. Do not report it as a follow-up, do not add an `ignore` to the audit, and do not leave it for later. Only when no fix exists (no patched release, no safe replacement) do you stop and escalate to the author, naming the advisory, why there is no fix and what you would do.
- Clippy pedantic is on for the whole workspace. Fix the warning instead of adding an `allow`, unless the workspace table already documents it.
- Tests: pure unit and property tests for logic; **real Git in temporary repositories** for anything that touches Git behaviour (`crates/gm-core/tests/*_real_git.rs`). There is no automated UI test of the window: to see a change, run the app headless as below and read a screenshot. Do not mock Git where a real repository is cheap.
- Commits: conventional (`feat:`, `fix:`, `test:`, `docs:`, `build:`, `refactor:`, `ci:`, `chore:`), one logical change each.
- Match the surrounding code: naming, comment density, idiom.
- With no display available, say plainly that nothing was seen in a window.

## How the author works with the agent

The author works with the main agent as a manager. Delegating implementation to Haiku subagents (`model: "haiku"`) is encouraged because they are cheap, but it is the main agent's call: since every delegated result must be reviewed and re-checked, a change that costs about as much to verify as to make is cheaper done directly. The main agent reports back to the author like a manager reporting to their lead: what was delegated or done directly, what came back, what was verified and what needs a decision.

- The main agent is the manager: it breaks the work into self-contained briefs, delegates the ones worth delegating, reviews what comes back (diff, `make check`) and reports the outcome. It pairs with the author and with the Advisor.
- When a Haiku subagent implements, give it a precise brief: the files, the docs page and the rules of `ARCHITECTURE.md` it follows, the acceptance criteria and the tests to run.
- The main agent verifies before reporting: a subagent's claim is not evidence. Read the diff and run the checks.
- Choices that belong to the author (see "Rules and choices") are escalated in the report, never delegated.

## Driving the app headless

To look at the window without a display (Xvfb, xdotool and scrot, which `scripts/setup-dev.sh` installs):

- `Xvfb :97 -screen 0 1440x900x24 &`, then `env -u WAYLAND_DISPLAY DISPLAY=:97 VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.json GITMASTER_THEME=light|dark ./target/release/gitmaster gui <repo>`.
- `env -u WAYLAND_DISPLAY` keeps GPUI on X11 inside a Wayland session. Xvfb has no DRI3, so `lvp_icd.json` (lavapipe) renders on the CPU. `GITMASTER_THEME` picks `light` or `dark`.
- The window paints black until its first input event: after launch send `xdotool mousemove 400 300 click 1` and wait about 1 s. A black window then is this quirk, not a crash.
- Take a screenshot with `DISPLAY=:97 scrot <file>.png` and read it; drive the window with `xdotool` (`mousemove X Y click 1`, `key ctrl+k`).
