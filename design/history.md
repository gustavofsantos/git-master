# History

Things that happened to the code base and that someone may want to go back to: features that were removed, where their code lies in Git, and the decisions behind them. Each entry gives the commit to read from; `git show <commit>:<path>` prints a file, `git ls-tree -r --name-only <commit> <dir>` lists a folder, and `git checkout <commit> -- <path>` brings a path back into the working tree.

Newest first.

## 2026-11-28: the app is dehydrated to its Git client and workspace (D275)

The author removed every area that was not the Git client or workspaces, to polish the base before some of it comes back on different machinery. The code was deleted rather than put behind a preview flag (D275 (1)).

- **Last commit with all of it:** `fd24a7042d418e80a84a738443b1a9c095a8463e` (`fd24a70`), the head of `develop` on 2026-11-28.
- **Tag:** `archive/pre-dehydrate` points to it. The tag was made in the session that did the removal; if it is missing from a clone, recreate it with `git tag -a archive/pre-dehydrate fd24a70 -m "Last commit before D275"`.
- **Still there:** Working Copy, history, branches, worktrees, stashes, reflog, compare, blame, branch description, code viewer and search, workspaces, the conflict resolver on the working copy (preview), and the terminal companion's Git screens.

The table lists each removed area: where its code was at `fd24a70`, the commit that started it and the decisions behind it. Every decision in it is marked `Superseded by D275` in `design/decisions.md`; its text there still explains the reasoning.

| Area | Paths at `fd24a70` | First commit | Decisions |
|---|---|---|---|
| MCP server | `crates/gm-mcp/`, the `mcp` subcommand in `crates/gitmaster/src/main.rs`, `docs/agents/mcp-server.md`, `docs/reference/mcp-tools.md` | `b6a289f` (2026-10-16) | D08, D12, D20, D48, D71, D135, D137, D146, D147, D171, D181 |
| Agent plugins | the `ai` submodule (`../git-master-ai.git`, pinned at `ac13d0a`), `crates/gitmaster/tests/{claude,cursor}_plugin.rs`, `design/agent-skills.md`, `docs/agents/agent-integration.md` | moved to a submodule in `8997a3b` | D188, D194, D255 |
| Workflows (Lua scripts) | `crates/gm-core/src/script/`, `script_session.rs`, `script_change.rs`, `workflow_session.rs`, `crates/gm-schema/src/workflow.rs`, `crates/gm-ui/src/{workflows_page,workflow_*,script_view,shell_workflows}.rs`, `docs/workflows/`, `docs/reference/workflow-api.md`, `design/workflow-scripts.md` | `0c8cf88` (2026-10-19), Lua in `8e3e2d5` (2026-10-22) | D60 to D84, D98 to D107, D151 to D168, D233 |
| Hooks and their conversion | `crates/gm-core/src/script/` (gates, transforms, `hook_convert`), `design/hooks-transitional.md` | hook conversion in `04c5c61` | D04 to D07, D16, D17, D30, D70, D75, D160 |
| Extensions | `crates/gm-core/src/extension/`, `crates/gm-schema/src/ext.rs`, `crates/gm-view/src/ext_doc.rs`, the `extension` subcommand, `docs/guide/extensions.md`, `docs/reference/extension-api.md`, `design/extensions.md` | `0684030` (2026-11-14) | D253, D254 |
| Local review and scorecards | `crates/gm-core/src/{review,review_session,review_store,scorecards,script_scorecards,workspace_comments,change}.rs`, `crates/gm-schema/src/{review,scorecard}.rs`, `crates/gm-view/src/{review,local_review,review_scorecards}.rs`, `crates/gm-ui/src/{review_*,shell_review*}.rs`, `docs/agents/{local-review,reviewers}.md`, `design/reviewers.md` | `ea7c3bf` (2026-10-22), review page `e85428f`, scorecards `2020aa5` (2026-11-10) | D11, D96, D97, D140, D182, D189, D198, D200, D209, D212, D214, D219 to D221 |
| Stacks and restack | `crates/gm-core/src/{stack,stack_session,restack,restack_session,restack_resolutions,script_stacks}.rs`, `crates/gm-schema/src/{stack,restack}.rs`, `crates/gm-ui/src/{stacks,restack_dialog}.rs`, the stack marks in `crates/gm-ui/src/history_graph.rs`, `docs/guide/stacks.md`, `design/stacks-restack.md` | `f81453e` (2026-10-31), restack `e7a90c4` | D03, D10, D13 to D15, D25, D68, D138, D139, D142, D154, D162, D165 |
| Threads, labels and provenance | `crates/gm-core/src/threads/`, `threads_session.rs`, `crates/gm-schema/src/threads.rs`, `crates/gm-view/src/{thread_turns,provenance_view}.rs`, `crates/gm-ui/src/{threads,thread_*,commit_threads,labels_page,label_curate,shell_threads,shell_labels,shell_provenance}.rs`, the `thread` and `harness` subcommands, `docs/guide/threads.md`, `design/threads.md` | `73701ad` (2026-10-29), session `383a1f9`, labels `40ca740`, provenance panel `97ccaa9` | D119 to D133, D136, D143 to D145, D187, D199 |
| Memories and contexts | `crates/gm-core/src/{contexts/,contexts_session.rs,memory_scope.rs}`, the memory tables in `crates/gm-core/src/threads/`, `crates/gm-ui/src/{memories,memory_*,contexts_*,shell_memories}.rs`, `docs/guide/{memories,contexts}.md` | `e268911` (2026-11-07), contexts `6e6900b` | D190 to D193, D201 to D205, D213, D217, D222 to D224 |
| Inbox | `crates/gm-ui/src/{inbox,shell_inbox}.rs`, `docs/guide/inbox.md` | `5f0a312` | D210 |
| Code health | `crates/gm-core/src/{health/,health_session.rs}`, `crates/gm-schema/src/health.rs`, `crates/gm-ui/src/{health_page,shell_health}.rs`, `docs/guide/code-health.md` | `3f20243` (2026-11-11) | D225, D226, D228 |
| Terminal companion: agent, review, threads and origin screens | `crates/gm-tui/src/{agent_screen,review_screens,reviews,threads}.rs`, the Origin screen in `crates/gm-tui/src/blame_screens.rs` | agent screen `01dbc92`, reviews `139156b` | D240, D245, D248 |

Notes:

- The engine's tests for these areas were in `crates/gm-core/tests/` (136 files at `fd24a70` match the names above); `git ls-tree -r --name-only fd24a70 crates/gm-core/tests` lists them.
- Data that older builds wrote into a repository's `.git/` or the user's config (`.git/gitmaster/*.db`, `branch.<name>.stackParent`, the review refs) is left as it is; the current app neither reads nor deletes it (D275 (5)).
- Two dependencies went with the code: `mlua` (Luau, for scripts and extensions) and `rusqlite` (threads, memories, review, workflow runs). `pulldown-cmark` in `gm-ui` went with the thread view.
