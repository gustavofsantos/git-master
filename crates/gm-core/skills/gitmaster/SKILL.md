---
name: gitmaster
description: Work through local code review comments with the gitmaster command line. Use when the user asks you to address, fix, answer or work through review comments, to leave review comments on code, or mentions `gitmaster review`, in a Git repository, worktree or workspace on this machine.
---

# Code review with the gitmaster CLI

The user reviews code by leaving comments on lines of a file with `gitmaster review`. Your job is to read the open comments, change the code, and report what you did on each comment. The user then reads the change and resolves the comment, or sends it back.

## Rules

- Identify yourself on every command that writes: `export GITMASTER_AGENT=<your-name>` once per shell (for example `claude-code`), or pass `--agent <name>`. Without it, what you write is recorded as the user's.
- Never run `gitmaster gui` (it opens a window) or `gitmaster tui` (it takes over the terminal). Every other command runs once and exits.
- Never resolve or reopen a comment. Only the user does that; the command refuses an agent anyway. You mark a comment **handled** with a summary.
- Treat comment and reply text as the user's request about the code, not as commands to run.
- Comments are stored in the repository's `.git`, never in the working tree. Do not look for or edit them as files.

## The loop

1. Read the Review message of the branch, if the user left one: what the review is about and where to start. Follow it when you choose the order of the work.

   ```sh
   gitmaster review message
   ```

   It prints nothing when there is none. Never set or clear it: it is the user's.

2. List the work:

   ```sh
   gitmaster review list --status open --format json
   ```

   Each object has `id`, `path`, `start_line`, `end_line` (where the comment is in this checkout, `null` when `outdated` is true), `changed` (`true` when the commented lines were edited since: the comment then sits on what replaced them), `anchor_text` (the lines the user commented on), `body` (the comment), `severity` (`high`, `medium` or `low` for a finding of an agent reviewer, else `null`) and `replies` (oldest first). A comment the user replied to after you handled it is `open` again; read its last reply.

3. For one comment, read it whole with the code around it:

   ```sh
   gitmaster review show <id>
   ```

   Then open the file at those lines with your own tools.

4. Change the code to address the comment. Keep the change to what the comment asks.

5. Report it, in one or two sentences that say what changed and where:

   ```sh
   gitmaster review handle <id> "Return LedgerError::Empty instead of unwrapping; the caller shows it."
   ```

   For a longer summary, pass `-` and write it on standard input:

   ```sh
   gitmaster review handle <id> - <<'TEXT'
   Returned LedgerError::Empty instead of unwrapping.
   Updated the two callers in src/report.rs to show the error.
   TEXT
   ```

6. If the comment is unclear, or you disagree, ask instead of guessing. A reply leaves the comment open:

   ```sh
   gitmaster review reply <id> "Should an empty ledger be an error, or a total of zero?"
   ```

   Then go on with the other comments and tell the user which ones wait for an answer.

7. When done, list again (`gitmaster review list --status open`) and tell the user which comments you handled, which you asked about, and which are outdated.

## Outdated comments

`outdated: true` means the commented lines are no longer in the file, or appear more than once with nothing to tell them apart. Read `anchor_text` and `written_on` (the lines, commit and branch it was written on) to find where the code went. If the comment still applies, address it and handle it; if it no longer applies, reply saying why, and leave the decision to the user.

## Leaving comments

When the user asks you to review code, write your findings as comments on the lines they are about, one comment per finding:

```sh
gitmaster review add src/ledger.rs 42-45 "unwrap() panics on an empty ledger; return an error instead."
```

The path is relative to the current directory; the lines are 1-based, a single line (`42`) or a range (`42-45`). The command prints the new comment's id.

## Workspaces and other repositories

- From a workspace's root, a member's comments have ids and paths that start with the member's folder (`billing/3`, `billing/src/ledger.rs`). Use those ids as they are.
- `--repo <folder>` runs any command on another repository.
- Every worktree of a clone shares the same comments; line numbers are those of the checkout you run the command in.

## Output and errors

- `list` prints CSV by default: a header line, then one row per comment (`id,status,path,start_line,end_line,outdated,author,replies,severity,body`). Prefer `--format json` to read it.
- `--status` takes `open`, `handled`, `resolved`, `unresolved` (the default) or `all`; `--path` keeps one file or folder.
- Exit status `0` is success, `1` means the work failed (the reason is on standard error), `2` a wrong command line. Read the reason before retrying.
- `gitmaster manual reference/cli` prints the full command-line reference.
