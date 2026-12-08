---
title: Workspaces
description: Group branches of several repositories into one workspace, a Git repository whose submodules are worktrees of your own clones, to change and test them together.
order: 55
---

A workspace brings branches of several repositories together in one folder, so you can change them and test them as one system. Use one when a change touches more than one service: each service has its branch, and the workspace holds them side by side.

A workspace is a Git repository of its own. Each repository in it is a submodule, and each submodule is a [worktree](worktrees.md) of the clone you already have. Nothing is cloned again: a workspace shares the `.git` folder of each of your clones, so it costs little more disk than the files it checks out, and a commit made in a workspace is on the branch in your clone at once.

## What a workspace holds

```text
~/workspaces/checkout-v2/      the workspace repository
  .gitmodules                  one entry per repository
  service-a/                   worktree of ~/src/service-a, on feat/checkout-v2
  service-b/                   worktree of ~/src/service-b, on feat/checkout-v2
  service-c/                   worktree of ~/src/service-c, on feat/new-pricing
  shared-lib/                  worktree of ~/src/shared-lib, mirroring origin/main
```

| Part | What it is |
|---|---|
| The workspace repository | A Git repository that GitMaster creates. It records which commit of each repository the workspace points to, and it holds your own files for the integration: notes, scripts, the configuration of a local environment. |
| A member | One repository of the workspace. Its folder is a linked worktree of your clone, registered in the workspace repository as a submodule. A member is either **on a branch**, which you change in the workspace, or **mirroring** a branch of a remote, such as `origin/main`, which it keeps up with and does not change. |

The workspace repository is yours to write in. Your service repositories are not touched: GitMaster writes nothing into their working trees, and adds nothing to them but the worktree records Git keeps in their `.git` folder.

## The Workspaces page

Click **Workspaces** in the sidebar, under **REPOSITORY**, or run **Show Workspaces** from the command palette. The page lists the workspaces under the workspace root, by name over folder, in every window. An **Open here** tag marks the workspace the window shows. Click a row to show it in the inspector on the right, and double-click it, or click **Open Workspace** in the inspector, to switch the window to that workspace; see [Work in a workspace](#work-in-a-workspace). The inspector also has the links **Open in New Window** and **Open Folder**. With no workspace yet, the page says so.

**New Workspace…**, in the page header, creates a workspace. The menu of a row, opened by a right-click or by **⋯** in the inspector, has **Switch to Workspace**, **Open in New Window**, **Add Repository to Workspace…**, **Reveal in File Manager** and **Remove Workspace**.

## Create a workspace

1. Run **New Workspace…** from the command palette, or click **New Workspace…** in the header of the Workspaces page.
2. Name the workspace.
3. Add a member for each repository: choose the repository, then its branch. The repository list offers the repository of the window, your recent repositories, **Choose Folder…** and **Clone from URL…** (see [Add a repository from a URL](#add-a-repository-from-a-url)). The branch button opens the repository's branches, local ones first, then the remote ones that have no local branch, marked as remote. A filter at the top narrows the list as you type, and a name that matches no branch offers **Create branch** with that name. A branch checked out in another worktree, such as `main` in your clone, is offered as a [mirror](#share-a-repository-between-workspaces) of its remote branch, as **Mirror origin/main**, and the last line, **Mirror a remote branch…**, lists the remote branches to mirror any of them. **Branch for all** fills the same branch into every member that does not mirror.
4. Check the folder and click **Create workspace**.

A branch that does not exist yet is created from the repository's base branch, such as `main`; a branch that exists only on a remote is created to track it; a mirror member is checked out at the commit of its remote branch. Each member row says which will happen before you create the workspace.

GitMaster suggests the folder `<root>/<name>`. The root is `~/workspaces` unless you set `gitmaster.workspace.root` (see [Configuration](../reference/configuration.md#git-configuration-keys)).

Every member is checked before anything is created. When one cannot be added, for example because its branch is checked out in another worktree, the dialog says which and where, offers **Go to that worktree**, and creates nothing. The window switches to the new workspace.

## Work in a workspace

Opening a workspace switches the window to it, like a worktree; switching back to where you were brings back its page, selected file and commit message (see [Worktrees](worktrees.md#switch-to-a-worktree)). **Open in New Window** opens it in a window of its own instead. The Working Copy shows the workspace repository, with one row per member that says its branch and whether it has changes or commits the workspace does not point to yet. Open a member to switch to its own Working Copy, history and branches; the workspace's row in the **Workspaces** section switches back.

- [Code navigation](code-navigation.md) searches every member: Quick Open lists the files of all members, and text search looks inside them.
- The diff of a member shows the commits it gained, as a list, and opens each one.
- Each member on a branch keeps its branch checked out. When a Git command leaves such a member on a detached HEAD, its row is marked **detached**, and **Check Out Branch** puts it back on its branch. A mirror member is on a detached HEAD by design: its row says what it mirrors, such as **mirrors origin/main**, and is not marked detached.

When the detached HEAD holds commits that no local or remote branch has, **Check Out Branch** refuses and says how many, so they are not left behind: put them on a branch first, from the member's own view.

### Change and commit members from Changes

The **Uncommitted** list of **Changes** lists the changed files of every member right under the member's row, by their path in the workspace, such as `billing/src/pay.rs`. Select a member's file to see its diff, and stage or discard it by file, chunk or line as in any repository; see [Working Copy](working-copy.md). Each change runs in the member's repository.

The commit composer commits where the selected file lives. With a member's file selected, its heading names the member, such as **Committing in billing**, the line under the button names the member's branch, and the commit takes only that member's staged files. With one of the workspace's own files selected, it commits in the workspace repository. Commit each member in turn, then [record the combination](#record-a-combination).

### Record a combination

The workspace repository records the commit of every member. Record the combination you tested, "these commits of A, B and C work together", with **Record Combination** in the command palette. It stages the new commit of every member that has one, and commits in the workspace repository with a message that lists each member, its branch and its commit:

```text
Record combination

billing   feat/pay-v2  4f2a9c1
checkout  feat/pay-v2  9be03d7
```

Your own files in the workspace repository, such as notes or scripts, are not staged by it: commit them as in any repository. **Record Combination** is not available when no member has a new commit, or when a member that should be on a branch is on a detached HEAD. A mirror member is recorded at the commit it is on.

The combinations follow each other on one branch, `main`. The workspace's [History](history.md) is the list of the combinations you recorded, and each one opens to the commits of each member.

## The Members page

While the window is on a workspace, the sidebar lists a **Members** page under **Code**, with the number of members as its badge. Choose **Show Members** in the command palette to open it too. The page has one row per member, in the order of the workspace:

| Column | What it says |
|---|---|
| Member | The member's folder, with the clone it is a worktree of under it. |
| Branch | The branch the member is on, **mirrors origin/main** for a mirror member, **detached** with the commit for a member that should be on a branch, or **missing** when its folder is gone. |
| Upstream | The member against its upstream: **Up to date**, **Pull ↓2**, **Push ↑1**, or **No upstream**. |
| Changes | How many files of the member have changes, or **Clean**. |
| Recorded | Whether the workspace points to the member's commit: **Recorded**, **2 new commits** since the last [combination](#record-a-combination), or **Not recorded**. |

The page reads every member again each time the workspace's status refreshes.

### Switch a member's branch

Each member's branch button opens a list of its branches under the row: local branches first, then the remote branches that have no local branch, marked **remote only**. Type to filter the list; a name that matches no branch offers **Create branch '…' here** with that name, which starts the branch at the commit the member is on. Use Up, Down and Enter, or click a branch. Escape clears the filter, then closes the list. **Switch Member Branch…** in the command palette opens the same list for the member you choose.

Git lets a branch be checked out in only one worktree, so a branch checked out somewhere else, such as `main` in your clone, cannot be switched to. The list says where it is checked out and offers to [mirror](#share-a-repository-between-workspaces) its remote branch instead, as **Mirror origin/main**. A branch checked out elsewhere that has no remote branch is shown dimmed and cannot be picked. The last line, **Mirror a remote branch…**, lists the repository's remote branches to mirror any of them; Escape goes back to the branches.

Picking a branch switches that member at once, with nothing to confirm: change several members with one pick each. While Git runs, the button reads **Switching to** and the branch, or **Mirroring** and the remote branch, and when it is done the status line says so. The workspace records the member's new branch in its `.gitmodules` and commits that change, so a mirror member that you switch stops mirroring and is on a branch from then on. A member you make mirror a remote branch keeps the branch it was on in its repository; GitMaster refuses to mirror while the member has changes, so nothing is left behind.

When Git refuses, for example because the member's changes would be overwritten, its message stays under the member's row, as Git wrote it. **Show in Changes** opens the Working Copy, and **×** closes the message. The member stays where it was. A member with commits that no branch holds refuses to switch for the same reason as [Check Out Branch](#work-in-a-workspace).

## Change the members of a workspace

A workspace keeps the members you gave it until you change them. Add a repository when a change reaches one more service, and remove one the change no longer touches. Each change of the members is a commit in the workspace repository, so its history says when a repository joined or left.

### Add a repository

1. Choose **Add Repository to Workspace…** in the menu of a workspace's row in the **Workspaces** section, or run it from the command palette, picking the workspace with **Tab**.
2. Add a row for each repository, as in **New Workspace…**: choose the repository, then its branch or a remote branch to mirror. **Branch for all** fills the same branch into every row that does not mirror.
3. Click **Add to workspace**.

Each row says what will happen to its branch before you add it, with the rules of [Create a workspace](#create-a-workspace). A repository that is already a member, a folder name that another member has, and a branch that is checked out in another worktree are refused, and the dialog says which. Nothing is added while one row is refused. The member's folder is the folder name of the repository's main checkout.

### Add a repository from a URL

When you do not have a clone of the repository yet, choose **Clone from URL…** in the repository list of a row. Type the URL of the repository, check the folder the clone goes to and click **Clone**. When the clone is done, the row holds it, and you choose its branch as for any other repository.

GitMaster suggests the folder `<root>/<name>`, where `<name>` is the last part of the URL without `.git`. The root is `~/src` unless you set `gitmaster.clone.root` (see [Configuration](../reference/configuration.md#git-configuration-keys)). The folder must not exist. The clone is a plain clone of your own, like one you make with `git clone`, and it stays when the member is removed or the workspace is. GitMaster leaves the clone on a detached HEAD at the commit it checked out, so its default branch is free for the member: a branch is checked out in one worktree only. Run `git switch <branch>` in the clone when you want it on a branch again.

Git does not ask for a password while GitMaster clones: use a URL your credential helper or SSH agent already serves. When Git cannot reach the repository, the dialog shows Git's message and nothing is created. **Clone from URL…** is offered in **New Workspace…** too.

### Remove a repository

Choose **Remove from Workspace…** in the menu of a member's row in the workspace's Working Copy, or run it from the command palette, picking the member with **Tab**. The window stays on the workspace.

When nothing would be lost, the dialog asks once and **Remove member** removes it. When the member has changes that are not committed, or is on a detached HEAD with commits that no local or remote branch holds, the dialog lists them; tick the confirmation checkbox, which names what will be discarded, to enable **Remove member**.

GitMaster removes the member's worktree from your clone and commits the removal in the workspace repository. The member's branch and its commits stay in your clone. The combinations recorded before still name the member, in the workspace's history.

On the command line, `gitmaster workspace add` adds a repository, from a folder or a URL, and `gitmaster workspace remove-member` removes one; see [Command line](../reference/cli.md#add-a-member).

## Share a repository between workspaces

Some repositories are part of every change without being changed: a shared library, a contract, a key service that other services build against. Two workspaces can both hold such a repository, each with the latest version, by **mirroring** a branch of its remote instead of checking out a branch.

Git lets a branch be checked out in only one worktree at a time, so two workspaces cannot both hold `main` of the same clone. A mirror member holds no branch: it is checked out at the commit of a remote branch, such as `origin/main`, on a detached HEAD. Any number of workspaces can mirror the same remote branch of the same repository at once, and your clone stays on whatever branch you have checked out there.

```text
shared-lib  ─●───●───●   origin/main
                     ├── checkout-v2/shared-lib     mirroring origin/main
                     └── ledger-split/shared-lib    mirroring origin/main
~/src/shared-lib on main, untouched
```

### Add a mirror member

Add a mirror member in **New Workspace…** or **Add Repository to Workspace…**: in the member's branch list, pick **Mirror origin/main** for a branch checked out elsewhere, or **Mirror a remote branch…** for any remote branch. From the command line, run `gitmaster workspace add <repo> --mirror origin/main` (see [Command line](../reference/cli.md#add-a-member)). The member is checked out at that branch's commit. The workspace's `.gitmodules` records what the member mirrors, so the workspace's history says it too.

A mirror member is updated with the others; see [Update every member](#update-every-member).

### Start a branch in a mirror member

When you need to change the repository a member mirrors, start a branch in it with `gitmaster workspace start-branch <member> <branch>` (see [Command line](../reference/cli.md#change-what-a-member-mirrors)). The branch starts at the commit the member is on, and the member becomes a member on that branch: it is no longer updated from the remote branch it mirrored, and you commit and push in it as in any other member.

- Files you changed in the member stay changed, on the new branch.
- The branch name must be free in that repository: a branch that exists already is refused, and so is a branch checked out in another worktree.
- The other workspaces that mirror the same remote branch are not affected.
- The workspace repository commits the change of `.gitmodules`.

### Mirror again

When the change is merged, make the member mirror its remote branch again with `gitmaster workspace mirror <member> <remote>/<branch>` (see [Command line](../reference/cli.md#change-what-a-member-mirrors)). The member goes to the commit of the remote branch, on a detached HEAD, and the branch it was on stays in the repository with its commits.

GitMaster refuses to mirror while the member has staged, unstaged or untracked files, so nothing is left behind.

## Update every member

`gitmaster workspace update` (see [Command line](../reference/cli.md#update-a-workspace)), or the update command of the [terminal companion](terminal-companion.md#the-command-list), brings every member up to date with its remote, with one rule that is the same for every member and every run:

1. **Fetch.** Each repository the members belong to is fetched once, from every remote, as **Fetch** does.
2. **Target.** Each member has a target: for a member on a branch, the branch's upstream, such as `origin/feat/checkout-v2`; for a mirror member, the remote branch it mirrors.
3. **Move.** Each member, in the order of the workspace, moves to its target only when that is a fast-forward and the member has no staged, unstaged or untracked files. The move is the same Git command for both kinds of member, `git merge --ff-only`.

Nothing else happens: no merge commit, no rebase, no stash, no push, and no combination is recorded. A member that cannot move stays exactly as it was, and the result says why:

| Result | When |
|---|---|
| **updated** | The member moved to its target, a fast-forward. The result names the old and the new commit. |
| **up to date** | The member is already at its target, or contains it. |
| **skipped: no upstream** | The member is on a branch that has no upstream, such as a branch not pushed yet. |
| **skipped: changes** | The member has staged, unstaged or untracked files. |
| **skipped: diverged** | The member has commits its target does not, so moving would need a merge or a rebase. |
| **skipped: not on its branch** | The member should be on a branch and is on a detached HEAD or another branch, or it should mirror and is on a branch. |
| **skipped: missing** | The member's folder is gone. |
| **failed** | Git failed, for example when a remote cannot be reached. Git's message is shown. |

Running it again right away answers **up to date** for every member that moved, and the same skip for every member that did not, so it is safe to run as often as you like, before you start work or after you come back to a workspace.

## Remove a workspace

A workspace stays until you remove it. Remove it from wherever you are:

- **Remove Workspace** in the menu of its row on the Workspaces page, or in the command palette, picking the workspace with **Tab**;
- **Remove Workspace** while the window shows the workspace: once it is removed, the window switches back to the repository it showed before, or closes when there was none;
- `gitmaster workspace remove` on the command line; see [Command line](../reference/cli.md#remove-a-workspace).

When nothing would be lost, the dialog asks once and **Remove workspace** removes it. Otherwise the dialog lists what would be lost, following the rules of [removing a worktree](worktrees.md) for each member: a member with changes that are not committed, a member on a detached HEAD with commits that no local or remote branch holds, or changes of the workspace repository's own. Tick the confirmation checkbox, which names what will be discarded, to enable **Remove workspace**.

GitMaster removes each member's worktree from your clone, then the workspace folder. Commits on a member's branch are never lost: the branches stay in your clones.
