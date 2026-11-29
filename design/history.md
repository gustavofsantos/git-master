# History

Things that happened to the code base and that someone may want to go back to: features that were removed and where their code lies in Git. Each entry gives the commit to read from; `git show <commit>:<path>` prints a file, `git ls-tree -r --name-only <commit> <dir>` lists a folder, and `git checkout <commit> -- <path>` brings a path back into the working tree.

Newest first.

## 2026-11-29: one architecture document, no decision log

The engineering records were folded into `ARCHITECTURE.md` at the root, which keeps the shape of the system and its hard rules and leaves implementation detail to the code. The numbered decision log was deleted, with every `D…`/`Q…` reference to it in code, docs and design files, and so were the per-topic design files, the completed implementation plans and the UI redesign records. The roadmap was cut to open work and known gaps.

- **Last commit with all of it:** `2089067`. Read a file with `git show 2089067:<path>`.
- **Deleted:** `design/decisions.md` (the decision log and open questions), `design/architecture.md`, `design/code-navigation.md` (engines, ranking, the spike measurements for search and highlighting), `design/screens.md`, `design/tui-navigation.md` (the terminal companion's navigator in detail), `design/lessons.md` (its toolchain and GPUI pitfalls moved to `CONTRIBUTING.md`), `design/plans/`, `design/ui-redesign/`, and the slice-by-slice log of `design/roadmap.md`.

## 2026-11-28: the app is dehydrated to its Git client and workspace

The author removed every area that was not the Git client or workspaces, to polish the base before some of it comes back on different machinery. The code was deleted rather than put behind a preview flag, since flagged code still has to compile, pass its tests and be kept in step with every change.

- **Last commit with all of it:** `fd24a7042d418e80a84a738443b1a9c095a8463e` (`fd24a70`), the head of `develop` on 2026-11-28.
- **Tag:** `archive/pre-dehydrate` points to it. The tag was made in the session that did the removal; if it is missing from a clone, recreate it with `git tag -a archive/pre-dehydrate fd24a70 -m "Last commit before the dehydration"`.
- **Still there:** Working Copy, history, branches, worktrees, stashes, reflog, compare, blame, branch description, code viewer and search, workspaces, the conflict resolver on the working copy (preview), and the terminal companion's Git screens.

The table lists each removed area: where its code was at `fd24a70` and the commit that started it. The reasoning behind each area is in the decision log as it was at `2089067` (`git show 2089067:design/decisions.md`).

| Area | Paths at `fd24a70` | First commit |
|---|---|---|
| MCP server | `crates/gm-mcp/`, the `mcp` subcommand in `crates/gitmaster/src/main.rs`, `docs/agents/mcp-server.md`, `docs/reference/mcp-tools.md` | `b6a289f` (2026-10-16) |
| Agent plugins | the `ai` submodule (`../git-master-ai.git`, pinned at `ac13d0a`), `crates/gitmaster/tests/{claude,cursor}_plugin.rs`, `design/agent-skills.md`, `docs/agents/agent-integration.md` | moved to a submodule in `8997a3b` |
| Workflows (Lua scripts) | `crates/gm-core/src/script/`, `script_session.rs`, `script_change.rs`, `workflow_session.rs`, `crates/gm-schema/src/workflow.rs`, `crates/gm-ui/src/{workflows_page,workflow_*,script_view,shell_workflows}.rs`, `docs/workflows/`, `docs/reference/workflow-api.md`, `design/workflow-scripts.md` | `0c8cf88` (2026-10-19), Lua in `8e3e2d5` (2026-10-22) |
| Hooks and their conversion | `crates/gm-core/src/script/` (gates, transforms, `hook_convert`), `design/hooks-transitional.md` | hook conversion in `04c5c61` |
| Extensions | `crates/gm-core/src/extension/`, `crates/gm-schema/src/ext.rs`, `crates/gm-view/src/ext_doc.rs`, the `extension` subcommand, `docs/guide/extensions.md`, `docs/reference/extension-api.md`, `design/extensions.md` | `0684030` (2026-11-14) |
| Local review and scorecards | `crates/gm-core/src/{review,review_session,review_store,scorecards,script_scorecards,workspace_comments,change}.rs`, `crates/gm-schema/src/{review,scorecard}.rs`, `crates/gm-view/src/{review,local_review,review_scorecards}.rs`, `crates/gm-ui/src/{review_*,shell_review*}.rs`, `docs/agents/{local-review,reviewers}.md`, `design/reviewers.md` | `ea7c3bf` (2026-10-22), review page `e85428f`, scorecards `2020aa5` (2026-11-10) |
| Stacks and restack | `crates/gm-core/src/{stack,stack_session,restack,restack_session,restack_resolutions,script_stacks}.rs`, `crates/gm-schema/src/{stack,restack}.rs`, `crates/gm-ui/src/{stacks,restack_dialog}.rs`, the stack marks in `crates/gm-ui/src/history_graph.rs`, `docs/guide/stacks.md`, `design/stacks-restack.md` | `f81453e` (2026-10-31), restack `e7a90c4` |
| Threads, labels and provenance | `crates/gm-core/src/threads/`, `threads_session.rs`, `crates/gm-schema/src/threads.rs`, `crates/gm-view/src/{thread_turns,provenance_view}.rs`, `crates/gm-ui/src/{threads,thread_*,commit_threads,labels_page,label_curate,shell_threads,shell_labels,shell_provenance}.rs`, the `thread` and `harness` subcommands, `docs/guide/threads.md`, `design/threads.md` | `73701ad` (2026-10-29), session `383a1f9`, labels `40ca740`, provenance panel `97ccaa9` |
| Memories and contexts | `crates/gm-core/src/{contexts/,contexts_session.rs,memory_scope.rs}`, the memory tables in `crates/gm-core/src/threads/`, `crates/gm-ui/src/{memories,memory_*,contexts_*,shell_memories}.rs`, `docs/guide/{memories,contexts}.md` | `e268911` (2026-11-07), contexts `6e6900b` |
| Inbox | `crates/gm-ui/src/{inbox,shell_inbox}.rs`, `docs/guide/inbox.md` | `5f0a312` |
| Code health | `crates/gm-core/src/{health/,health_session.rs}`, `crates/gm-schema/src/health.rs`, `crates/gm-ui/src/{health_page,shell_health}.rs`, `docs/guide/code-health.md` | `3f20243` (2026-11-11) |
| Terminal companion: agent, review, threads and origin screens | `crates/gm-tui/src/{agent_screen,review_screens,reviews,threads}.rs`, the Origin screen in `crates/gm-tui/src/blame_screens.rs` | agent screen `01dbc92`, reviews `139156b` |

Notes:

- The engine's tests for these areas were in `crates/gm-core/tests/` (136 files at `fd24a70` match the names above); `git ls-tree -r --name-only fd24a70 crates/gm-core/tests` lists them.
- Data that older builds wrote into a repository's `.git/` or the user's config (`.git/gitmaster/*.db`, `branch.<name>.stackParent`, the review refs) is left as it is; the current app neither reads nor deletes it.
- Two dependencies went with the code: `mlua` (Luau, for scripts and extensions) and `rusqlite` (threads, memories, review, workflow runs). `pulldown-cmark` in `gm-ui` went with the thread view.
