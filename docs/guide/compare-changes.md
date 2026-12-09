---
title: Compare changes
description: The scopes of the Changes page that show the uncommitted changes, the changes of the branch against its base, the changes between any two revisions, and the branch's review comments.
order: 15
---

The header of the **Changes** page shows what the page is looking at, in a rounded button after its title, such as **against main**. Click it to choose another scope. Each scope answers one question about your code:

| Scope | Question it answers |
| --- | --- |
| **against** a branch | What have I changed, and what does this branch bring compared with its base? |
| **Only uncommitted** | What have I changed since the last commit? |
| **Compare two revisions…** | What changed between this revision and that one? |
| **Review** | Which review comments of this branch are still open, and what do I tell the agent? |

The page opens against the default branch. Its left column lists the **Uncommitted** files first, the [Working Copy](working-copy.md) with staging and every other action of that page, then the files **Committed on this branch**, and ends with the commit composer. The header counts both, such as **8 files committed · 3 uncommitted**. Select an uncommitted file to see its diff, or a committed one to see what the branch changed in it. **Only uncommitted** shows the first list alone. **Compare** is read-only: it never stages, discards or commits anything, and it has no commit composer.

The header also holds **Unified** and **Split**, which choose the layout of every diff, and **⋯**, which lists the page's other actions: **Show Review**, **Copy Review**, **Compare Revisions…** and **Stash Changes…**. When the branch has review comments that are not resolved, **Next of 3 open comments** shows them one after the other, in their diff.

The scope you choose lasts while the window is open. Opening another repository goes back to the default branch. The command palette has one action per scope: **Show Branch Changes**, **Show Uncommitted Changes**, **Compare Revisions…** and **Show Review**. **Review** is described in [Review](review.md).

## Branch changes

The **against** scope shows what the branch you are on brings to its base, under **Committed on this branch**: the changes of its own commits, as if you reviewed it before merging. The diff beside the list opens on all of them, one file after the other.

The base is the default branch: the branch of `origin/HEAD`, else the first of `main`, `master`, `trunk` and `develop` that exists locally or on `origin`. The remote is the source of truth, so the scope compares with the remote branch whenever there is one: the local branch's upstream, else the branch of the same name on `origin`, such as `origin/main`. Your local `main` can be behind or have commits of its own; neither changes what the scope shows. The local branch is used only when no remote has it. Fetch to bring the remote branch up to date. Choose another base under **Against** in the scope menu, which lists the local and the remote branches.

The scope compares the tip of the branch with the **merge base** of the branch and its base, the commit where the two histories split. Commits that landed on the base after that point are not shown as changes of your branch. Uncommitted changes are not part of this list: they are in the **Uncommitted** list above it.

| Situation | What the scope shows |
| --- | --- |
| You are on the base branch itself, local or remote | **You are on the default branch.** Choose another base in the scope menu to compare with it. |
| HEAD is detached | The commit HEAD points at, named **HEAD (detached)**, against the base. |
| The branch has no commits of its own | **No changes against `origin/main`.** |
| The branch and the base share no history | **`feature` and `main` have no common ancestor.** |
| No default branch is found | **No default branch found.** Choose a base in the scope menu. |

## Compare two revisions

**Compare two revisions…** shows the changes between two revisions you name. A revision is anything Git accepts: a branch, a remote branch such as `origin/main`, a tag, a full or short commit hash, `HEAD`, or an expression such as `HEAD~3` or `v1.2^`.

1. Choose **Compare two revisions…** in the scope menu, or run **Compare Revisions…** from the command palette.
2. Type the older revision in **From** and the newer one in **To**. Each field suggests branches and tags as you type. Press `Enter` or click a suggestion to take it.
3. Read the file list and the diff.

**To** starts as `HEAD` and **From** starts empty. Until you fill **From**, the scope says **Type the older revision in From.** **Swap** exchanges the two fields, to read the same change backwards.

The **Mode** selector chooses what is compared:

| Mode | Compares | Use it for |
| --- | --- | --- |
| **Direct** | The tree at **From** with the tree at **To**, exactly. | Two tags, a release and a branch, any two commits. |
| **Since common ancestor** | The merge base of the two revisions with **To**. | What **To** brings over **From**, the way the **against** scope does. |

**Direct** is the default. The header shows what was resolved, such as `v1.4.0 (a1b2c3d) → main (e4f5a6b)`, so a moving branch name is tied to the commit it pointed at when the scope was read.

When a revision cannot be resolved, the message appears under the fields, for example **unknown revision `v9`**. A failed read clears the list and the diff, so no result from earlier revisions stays on screen. The scope never changes your repository, so a wrong name costs nothing.

Comparing a revision with itself shows **No changes between these revisions.**

## Changed files and diff

The **against** and **Compare two revisions…** scopes show the changed files the way a commit's file list does, and the diff of every file in one continuous view, as in the [stacked diff of a commit](diff-and-staging.md#stacked-diff-of-a-commit):

- Each file has its state letter (`M`, `A`, `D`, `R` for renamed), its path (a renamed file shows `old → new`) and its `+` and `−` counts.
- Click a file to scroll the diff to it. The **Unified | Split** selector applies to every file.
- A binary file, a renamed file without text changes and a file whose mode changed show a notice in place of the lines.

The same two limits apply: a file with more than 5,000 lines shows `and N more lines, not shown.`, and after the first 200 files the last line reads `and N more files, not shown.`

The diff is read-only. Select a file and right-click it to open its menu and choose **Copy File Path**. When the diff ends at the commit you have checked out, you can write [review comments](diff-and-staging.md#review-comments) on the files you have not changed since, and the comments already written show under their lines.

## Staying current

Each scope reads again by itself when the repository changes: a commit, a fetch, a checkout or any other move of a reference. A revision typed as a name, such as `main`, follows the name, so the result is up to date. A revision typed as a hash never moves.

Reading runs in the background, so the window stays responsive, and a new request cancels the one still running. While a read runs and nothing is on screen yet, a **Reading** indicator shows. When an earlier result is on screen, it stays until the new one arrives. These reads do not add entries to the [Git commands panel](working-copy.md#git-commands-panel).
