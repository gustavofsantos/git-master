---
title: Worktrees
description: Work on several branches at once with worktrees, switch between them in one window, and create, open, remove, lock and prune them safely from the Worktrees page, the menus and the command palette.
order: 50
---

A worktree is a second folder of the same repository, with its own checked-out branch. You can work on two branches at the same time and switch between them in one window, without switching branches in one folder. The **Worktrees** page lists them all.

## The Worktrees page

Click **Worktrees** in the sidebar, under **REPOSITORY**, or run **Show Worktrees** from the command palette. The worktrees are sorted by their last commit, the most recent first. The main checkout, the folder you opened the repository from, is one row among them. Each row shows the worktree's folder name over its branch, or a detached HEAD. At its right, the row says how many files have changes that are not committed, such as **3 uncommitted**, or **Clean**, and how long ago its last commit was made, such as **3h**. When the window is too short for every row, the list scrolls.

Each worktree gets a color from its name, so the same worktree keeps the same color in every session.

Tags mark the state of a row:

| Tag | Meaning |
|---|---|
| **Open here** | The worktree that the window you are in shows. |
| **Missing** | Its folder is gone, and the row says **Folder missing** at its right. Git can prune its record. |
| **Locked** | Git has the worktree locked. Removing it is blocked by default. |

Click a row to show it in the inspector on the right. The inspector shows the branch and the uncommitted count under the name, the folder of the worktree, written from `~` when it is in your home folder, the button **Switch to Worktree** with what it does under it, and the links **Open in New Window**, **Show Branch** and **Open Folder**. **Show Branch** opens the Branches page with the worktree's branch selected. The **⋯** button opens the menu of the worktree, the same menu as a right-click on its row.

**New Worktree…**, in the page header, starts a new worktree.

## Create a worktree

1. Choose **Create Worktree** in the menu of a branch. The dialog opens with that branch chosen. Or choose **New Worktree…** in the header of the Worktrees page or in the command palette. The dialog opens empty.
2. Choose how the worktree starts. The dialog has three modes:
   - **Existing branch**: a branch that has no worktree yet.
   - **New branch**: a new branch, created from a commit.
   - **Detached HEAD**: a commit, with no branch.
3. Check the folder. GitMaster suggests a folder next to the repository, named `<repo>-<branch>`. A `/` in the branch name becomes `-`. The suggestion follows the branch name until you type a different folder.
4. Click **Create worktree**. The command appears in the **Git commands** panel.

The branch field suggests local branches as you type.

### Example: a second worktree for a review

1. Right-click a branch that is not checked out, such as `feature/login`, and choose **Create Worktree**.
2. Choose **Existing branch**. The branch field shows the branch you picked.
3. Leave the folder as suggested: `../myproject-feature-login`, next to the repository.
4. Click **Create worktree**. The row appears in the **Worktrees** section.
5. Double-click the new row. The window switches to it.

### The folder

The dialog suggests a folder next to the repository. `gitmaster worktree add` puts new worktrees under the base folder you set with `gitmaster.worktree.root`; see [Command line](../reference/cli.md#create-a-worktree).

GitMaster follows these rules for the folder:

- The folder must not exist. GitMaster refuses an existing folder, even an empty one, with the same message Git gives.
- Any other error from Git appears in the dialog exactly as Git wrote it.

### A branch that another worktree uses

Git refuses to check out a branch that a worktree already uses. The dialog shows Git's message and the button **Open that worktree**. Choose it to switch to that worktree instead.

## Switch to a worktree

1. On the Worktrees page, double-click a worktree row, or select it and click **Switch to Worktree**. The window switches to that worktree, and the **Open here** tag moves to its row.
2. Double-click the main checkout's row, or any other row, to switch again.

GitMaster keeps the view of each worktree you leave while the window is open: the page, the selected file of the Working Copy and the commit message you were writing. Switching back brings them back. Nothing of it is written to disk, so it is gone when you close the app.

A switch waits for the current one to end and for a branch checkout to finish. Double-clicking the **Open here** row does nothing, and the inspector shows **Switch to Worktree** disabled with the reason under it. A row whose folder is missing shows a message in the status bar instead.

**Switch to Worktree** does the same from the row menu and from the command palette.

### Open a worktree in a new window

**Open in New Window**, in the inspector, in the row menu and in the command palette as **Open Worktree in New Window**, opens the worktree in a window of its own, a separate process. The window you came from does not wait for it and stays as it is.

## Move a file to a worktree

Select a changed file in the Working Copy, run **Move File to Worktree…** from the command palette or the file's menu, and pick the worktree. The change is applied in that worktree, unstaged and uncommitted, and the file leaves the Working Copy you moved it from. The target may already have changes: the move is refused only when they conflict. The rules are on the [Working Copy](working-copy.md#move-a-file-to-a-branch-or-a-worktree) page.

## Remove a worktree

1. Right-click the row, or click **⋯** in the inspector, and choose **Remove Worktree**. In the command palette, choose **Remove Worktree** and pick the worktree with **Tab**.
2. Read the dialog. It checks the worktree and lists what would stop the removal.
3. If a blocker can be overridden, tick the confirmation checkbox. The checkbox names what will be discarded. The remove button stays disabled until you tick it.
4. Click **Remove worktree**.

GitMaster checks the worktree again when you remove it, so the dialog never acts on an old answer.

| Situation | Can the checkbox override it? |
|---|---|
| Staged, unstaged or untracked files | Yes |
| The worktree is locked | Yes |
| Commits that no other local or remote branch has, or commits ahead of the upstream | Yes |
| The main checkout | No |
| The worktree that the window you are in shows | No |
| The folder is missing | No. Use **Prune Worktrees** instead. |

GitMaster removes the folder with `git worktree remove`. It never deletes the folder by hand. Files that Git ignores inside the folder are removed with it.

## Lock and unlock

Choose **Lock Worktree** or **Unlock Worktree** in the row menu, whichever applies. The command palette has both as well.

A locked worktree is blocked from removal until you unlock it or tick the confirmation checkbox. Pruning leaves it out. If Git refuses the lock or the unlock, for example because the worktree is already locked, Git's message appears in the status bar.

## Prune worktrees

Pruning clears the records of worktrees whose folders are gone.

1. On the row of a **missing** worktree, choose **Prune Worktrees**. You can also choose it in the command palette.
2. The dialog, titled **Prune worktrees?**, lists each stale record with the reason Git gives. Nothing has changed yet.
3. Click **Prune** to remove the records.

Pruning removes Git's records only. It never touches a folder. A locked worktree is left out of the list. If the list changed after the dialog showed it, the prune is refused. Open the dialog again to see the current list.

## Branch menu for a worktree branch

When a branch is checked out in a linked worktree, its branch menu offers worktree actions instead of the usual ones. In order, the menu has:

- **Switch to Worktree**
- **Open in New Window**
- **Reveal Worktree in File Manager**
- **Copy Worktree Path**
- **New Branch…**
- **Remove Worktree**, in red

**Checkout Branch**, **Delete Branch**, **Push With Lease** and **Create Worktree** are not in this menu, because the branch already has a worktree. The main checkout keeps the normal branch menu.

## From the shell

`gitmaster worktree` lists worktrees by path or by branch, finds the worktree of a branch and creates one, from a terminal or a script. It also brings ignored files such as `.env` into a new worktree with links, as listed in a `.worktreeinclude` file, instead of copying them. See [Command line](../reference/cli.md#worktrees).

## Worktree actions in the command palette

Open the palette with `Ctrl+K` (`⌘K` on macOS). For the actions that need a worktree, press **Tab** and pick one.

| Action | How the palette runs it |
|---|---|
| **New Worktree…** | Opens the create dialog, empty. |
| **Create Worktree** | Press **Tab** and pick a branch. |
| **Switch to Worktree** | Press **Tab** and pick a worktree. |
| **Open Worktree in New Window** | Press **Tab** and pick a worktree. |
| **Reveal Worktree in File Manager** | Press **Tab** and pick a worktree. |
| **Copy Worktree Path** | Press **Tab** and pick a worktree. |
| **Remove Worktree** | Press **Tab** and pick a worktree. Opens the remove dialog. |
| **Lock Worktree** and **Unlock Worktree** | Press **Tab** and pick a worktree. |
| **Prune Worktrees** | Opens the prune dialog. |

The rules of [Command palette](command-palette.md) apply to every step.
