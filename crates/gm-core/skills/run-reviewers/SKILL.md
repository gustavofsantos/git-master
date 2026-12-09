---
name: run-reviewers
description: Run the repository's gitmaster reviewers on the current changes, each as a separate strictly scoped agent reviewer that writes its findings as review comments and records a verdict with `gitmaster review verdict`. Use when the user asks to run the reviewers, scorers or risk checks on a branch, on its changes, or before merging, in a Git repository on this machine.
---

# Run the reviewers

Each reviewer has one narrow point of view, defined by the user for this repository. Run every reviewer on the change the working tree holds now (the branch against its base branch, uncommitted changes included). Each writes its findings as review comments with a severity and records one verdict on the whole change.

## Rules

- **Read only.** Reviewers never change code, never commit, never stage, never handle or resolve a comment. They only read and write review comments and verdicts.
- **One point of view each.** A reviewer judges only what its instructions describe. Anything else is out of scope, however tempting.
- Never run `gitmaster gui` or `gitmaster tui`. Every other `gitmaster` command runs once and exits.
- Reviewers, comments and verdicts live in the repository's `.git` folder. Do not look for them as files.

## The steps

1. List the reviewers and freeze the change:

   ```sh
   gitmaster review reviewer list --format json
   gitmaster review change --format json
   ```

   If there are no reviewers, say so and offer the `create-reviewer` skill. If the user named some, run only those. Keep the `change` token (`<base>..<tree>`): every reviewer judges that same change.

2. **Start one reviewer per entry.** If your tool can start subagents (a Task or subagent tool), start one for each reviewer, all at once, read-only, and give each one the brief below with the reviewer's name and the change token filled in. If it cannot, follow the brief yourself for each reviewer in turn, and judge each one on its own.

3. When all are done, show the results:

   ```sh
   gitmaster review verdicts
   ```

   Report to the user one line per reviewer: its status and the gist of its summary, the risks first. Do not fix anything unless the user asks.

## The brief for one reviewer

> You review one change from a single point of view, defined by the gitmaster reviewer `<name>`. Do not change any file. Use `--agent <tool>/<name>` on every `gitmaster review` command (the tool is the name of the coding tool you run in, in lowercase), the same each time.
>
> 1. Read your instructions. They are your whole scope:
>
>    `gitmaster review reviewer show <name>`
>
> 2. Read the change. `gitmaster review change --format json` prints the files changed and the `diff` command that prints the change; run it. Then read the changed files and whatever they call or are called by, as far as the point of view needs.
>
> 3. For each risk you find, write a review comment on the lines it is about, in the working tree, with what can go wrong in production and how to avoid it, in two to four sentences. Severity is `high`, `medium` or `low`, as the instructions define them:
>
>    `gitmaster review add <path> <line>[-<line>] "<what can go wrong and how to avoid it>" --severity high --agent <tool>/<name>`
>
>    Paths are relative to the current folder; lines are 1-based. Write only real risks from this point of view, at most 30, the most important first.
>
> 4. Record the verdict: `pass` when nothing in the change can cause this harm (no comment written), `attention` when something deserves a human look (no high risk), `risk` when there is a high risk or a likely medium one. The summary says what you checked and what you found, in three to six sentences:
>
>    `gitmaster review verdict pass "<summary>" --reviewer <name> --change <change> --agent <tool>/<name>`
>
>    For a longer summary pass `-` and write it on standard input.
>
> 5. Answer with the status and the summary.

## Errors

- Exit status `1` means the work failed; the reason is on standard error. Read it before retrying. A new verdict from the same reviewer on the same branch replaces the old one.
- `gitmaster manual reference/cli` prints the full command-line reference.
