---
title: Branches
description: The Branches page, the branch search, switching, creating and deleting branches, and the Fetch, Pull and Push with lease commands.
order: 40
---

The **Branches** page lists the branches of the repository. Open it from **Branches** under **REPOSITORY** in the sidebar, or run **Show Branches** from the command palette. Use it to see where each branch stands, to search the list, and to check a branch out. Check out, create and delete branches from the page, the branch menu, the branch picker in the top bar or the command palette. The command palette runs the remote commands: **Fetch**, **Pull** and **Push with lease**.

## The Branches page

The header shows the number of local branches, the search box, **Local** and **Remote**, which choose the list, and **New Branch…**.

The branch you are on comes first, with a **Current** tag. The branches without a prefix follow, then each prefix under its heading with how many branches it holds: a branch named `feature/login` is listed under `feature/`. A branch checked out in another worktree has a **worktree** tag.

Each row shows the branch name, the subject of its latest commit, how far it is from the default branch, and how long ago its latest commit was made, such as `2d`. `↑2` means the branch has 2 commits the default branch does not have; `↓5` means the default branch has 5 commits the branch does not have. The default branch is the one `origin/HEAD` names, else the first of `main`, `master`, `trunk` and `develop` that exists. The default branch itself is counted against its upstream. Remote branches show no count.

Click a branch to show it in the panel on the right:

- Its name, and the upstream it tracks.
- How far it is ahead of and behind the default branch, such as **2 ahead of main** and **5 behind main**. The default branch shows how far it is from its upstream instead.
- **Checkout Branch**, with a line under it that says what will happen, such as **Your 3 uncommitted files come along.**, or why it cannot run, such as **You are on this branch.**
- **Compare with Current Branch**, which opens **Changes** against this branch. See [Compare changes](compare-changes.md).
- **Show History**, which opens **History** on the commits of this branch.
- **LATEST COMMITS**: its three newest commits, each with its short id, subject and age.

**⋯** opens the branch menu, described below. Double-click a branch to check it out.

## Search the branches

The search box narrows the list by name. It matches the letters of the full branch name in order, so `flg` finds `feature/login`. The search text is not saved between runs. When nothing matches, the page says **No branch matches the filter.**

The branch picker in the top bar and the command palette always list every branch, whatever the search.

## Switch to another branch

Use any of these ways:

1. Open the branch picker in the top bar, type to filter, and choose a branch.
2. Select a branch on the **Branches** page and click **Checkout Branch**, or double-click it.
3. Run **Checkout Branch** from the command palette (`Ctrl+K`, `⌘K` on macOS), then press `Tab` and choose the branch.

Choosing a remote branch that has no local copy creates a local branch that tracks the remote one.

You cannot check out the current branch again. Its entry says **This is the current branch**.

GitMaster does not stash or carry your uncommitted changes across a checkout. If Git refuses the checkout, for example because of uncommitted changes, Git's message appears in the panel and as a notification. Commit or discard the changes, then try again.

## Create a branch

1. Run **New Branch…** from the command palette, from the branch menu, or with **New Branch…** in the header of the **Branches** page.
2. Type the **New branch name**. The form shows the reason when the name is not valid. A branch name follows Git's rules: it cannot contain spaces or `..`, and no part of it can end with `.lock`.
3. Optionally, type the **Branch, tag or commit** to start from. When it is empty, the new branch starts from HEAD. The branch menu fills this field with the branch you chose.
4. Tick **Check out the new branch** to switch to the new branch as well. The dialog shows the Git command it will run: `git branch` with the name and the start point, or `git checkout -b` when the box is ticked.
5. Click **Create branch**. If Git refuses, its message stays in the dialog.

### Example: a branch for a fix

1. Right-click `main` on the **Branches** page and choose **New Branch…**. The dialog opens with `main` in **Branch, tag or commit**.
2. Type `fix/login-timeout` in **New branch name**.
3. Tick **Check out the new branch**.
4. Click **Create branch**. The **Current** tag moves to `fix/login-timeout`.

## Delete a branch

1. Right-click the branch and choose **Delete Branch**. The item is red, because it asks for confirmation.
2. The dialog is titled **Delete branch** followed by the name of the branch, with a question mark. It says that Git deletes the branch only when its commits are merged into HEAD or its upstream.
3. Click **Delete branch**. GitMaster runs `git branch -d`.

When Git refuses because the branch has commits that are not merged, the dialog shows Git's message and a checkbox, **Discard commits that exist only on this branch**. The delete button stays off until you tick the checkbox. Then GitMaster deletes the branch with `-D`, which discards those commits.

You cannot delete:

- The branch that is checked out.
- A branch that is checked out in another worktree.

The Delete action covers local branches only.

## Delete merged branches

Run **Delete Merged Branches…** from the command palette. This command always works in two steps.

1. The dialog lists the local branches merged into the base branch, under the line **Merged into** and the name of the base.
2. Click the button that shows the count, such as **Delete 3 branches**. GitMaster deletes only the listed branches, one by one, with `git branch -d`.

The base branch is chosen in this order:

1. The local branch that `origin/HEAD` points at.
2. The first of `main`, `master`, `trunk` and `develop` that exists.
3. The current branch.

The list never includes:

- The base branch.
- The current branch.
- A branch that is checked out in another worktree.
- A protected name: `main`, `master`, `trunk`, `develop`, `dev`, `staging`, `production` or `release`.

A branch appears only when it is merged into the base branch and into HEAD. A branch that Git refuses stays, and the other branches are still deleted. The result says how many were deleted and how many Git refused.

If the branches changed after the list was shown, nothing is deleted. The list is read again, and a notice says so.

> **Note.** A branch merged by squash or by rebase is not detected as merged, because Git cannot see it as merged. It stays in the list.

## Fetch, Pull and Push with lease

Run the remote commands from the command palette. Each command appears in the Git commands panel. Only one remote command runs at a time, and while one runs, the right of the top bar shows the progress, such as **Fetching…** or **Pulling…**.

| Command | Runs | Rules |
| --- | --- | --- |
| **Fetch** | `git fetch --all --prune` | Fetches every remote. It removes the remote-tracking branches that no longer exist on their remote. |
| **Pull** | `git pull --ff-only` | Only moves the branch forward. It never creates a merge commit and never rebases. Refuses when HEAD is detached, and when the branch has no upstream. If the branch cannot move forward, Git's message is shown as it is. |
| **Push with lease** | `git push --no-follow-tags --force-with-lease` | Pushes the checked-out branch only. Git refuses the push when the remote branch has changed since your last fetch. The push does not follow tags. |

For **Push with lease**, the upstream decides where the branch goes:

- When the branch has an upstream, the push goes there.
- When the branch has no upstream and the repository has exactly one remote, the push goes to that remote, and the branch's upstream is set to it.
- When the branch has no upstream and the repository has no remote or several remotes, the push is refused. GitMaster does not guess a remote.

GitMaster also runs **Fetch** in the background every 10 minutes, while the current branch has an upstream and no remote command runs. A background fetch shows no notice. If it fails, the error appears only in the Git commands panel.

## The branch menu

Right-click a branch on the **Branches** page, or click **⋯** in its panel, to open its menu. The items appear in this order, split into groups by separators.

| Item | What it does |
| --- | --- |
| **Checkout Branch** | Checks out the branch. |
| **New Branch…** | Opens the New Branch dialog, with this branch as the start point. |
| **Create Worktree** | Opens the Create Worktree dialog with this branch. See [Worktrees](worktrees.md). |
| **Push With Lease** | Pushes the branch with lease. It works for the checked-out branch only. |
| **Copy Branch Name** | Copies the name of the branch. |
| **Delete Branch** | Deletes the branch, after confirmation. The item is red. |

A disabled item shows its reason in place of its shortcut. Items that delete work are red and ask for confirmation first. For the shortcuts of each item, see [Keyboard shortcuts](../reference/keyboard-shortcuts.md).

A branch that is checked out in a linked worktree has a different menu, for working with that worktree. See [Worktrees](worktrees.md#branch-menu-for-a-worktree-branch).

## The description of a branch

A branch can have a description: what the branch is for. Git keeps it in the repository's `.git/config`, and `git branch --edit-description` writes it.

## Move a file to a branch

Run **Move File to Branch…** from the command palette or from a changed file's menu, and choose the branch. A popover asks for the commit message, and the change is committed on that branch. You stay on your current branch, and the file leaves the Working Copy. The rules are on the [Working Copy](working-copy.md#move-a-file-to-a-branch-or-a-worktree) page.

## Reflog and stashes

**HISTORY TOOLS** in the sidebar lists **Stashes** and **Reflog**. Stashes lists the changes you have saved aside. Reflog lists the past positions of HEAD and of the branches.
