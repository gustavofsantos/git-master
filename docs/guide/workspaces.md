---
title: Workspaces
description: Group branches of several repositories into one workspace, a Git repository whose submodules are worktrees of your own clones, to change and test them together with an agent.
status: partial
order: 55
---

A workspace brings branches of several repositories together in one folder, so you can change them and test them as one system. Use one when a change touches more than one service: each service has its branch, and the workspace holds them side by side, for you and for your agent.

A workspace is a Git repository of its own. Each repository in it is a submodule, and each submodule is a [worktree](worktrees.md) of the clone you already have. Nothing is cloned again: a workspace shares the `.git` folder of each of your clones, so it costs little more disk than the files it checks out, and a commit made in a workspace is on the branch in your clone at once.

## What a workspace holds

```text
~/workspaces/checkout-v2/      the workspace repository
  .gitmodules                  one entry per repository
  service-a/                   worktree of ~/src/service-a, on feat/checkout-v2
  service-b/                   worktree of ~/src/service-b, on feat/checkout-v2
  service-c/                   worktree of ~/src/service-c, on feat/new-pricing
  shared-lib/                  worktree of ~/src/shared-lib, following origin/main
```

| Part | What it is |
|---|---|
| The workspace repository | A Git repository that GitMaster creates. It records which commit of each repository the workspace points to, and it holds your own files for the integration: notes, scripts, the configuration of a local environment. |
| A member | One repository of the workspace. Its folder is a linked worktree of your clone, registered in the workspace repository as a submodule. A member is either **on a branch**, which you change in the workspace, or **following** a branch of a remote, such as `origin/main`, which it keeps up with and does not change. |

The workspace repository is yours to write in. Your service repositories are not touched: GitMaster writes nothing into their working trees, and adds nothing to them but the worktree records Git keeps in their `.git` folder.

## Memories and contexts in a workspace

A workspace keeps the knowledge you already have. When you open a workspace, an agent and you see the [memories](memories.md) of every [context](contexts.md) a member is bound to, of every context the workspace itself is bound to, and of every context above them. Nothing is copied: a memory you add to one of those contexts later appears in the workspace, and removing the workspace removes none of them. Each memory shows its context, and a context a member is bound to names that member.

The workspace keeps its own [threads](threads.md). A new memory you write or an agent proposes in the workspace goes to the context you name. When the workspace and its members are bound to one context in all, that context is the default; when they are bound to none, the memory goes to the context of the workspace, which GitMaster creates for it as for a repository. Binding a context from a workspace window binds the workspace repository, not its members.

## The Workspaces section

The **Workspaces** section of the sidebar lists the workspaces under the workspace root, by name, in every window. A **here** badge marks the workspace the window shows. Click a row to switch the window to that workspace; see [Work in a workspace](#work-in-a-workspace).

The **+** in the section header opens **New Workspace…**. The menu of a row has **Switch to Workspace**, **Open in New Window**, **Add Repository to Workspace…**, **Reveal in File Manager** and **Remove Workspace**. A **×** appears when you point at a row: it removes that workspace, as **Remove Workspace** does. The section starts folded, like **Branches** and **Worktrees**: click its header to open it; see [Branches](branches.md#fold-the-sections).

## Create a workspace

1. Run **New Workspace…** from the command palette, or click **+** in the **Workspaces** section of the sidebar.
2. Name the workspace.
3. Add a member for each repository: choose the repository, then its branch. The repository list offers the repository of the window, your recent repositories, **Choose Folder…** and **Clone from URL…** (see [Add a repository from a URL](#add-a-repository-from-a-url)). The branch button opens the repository's branches, local ones first, then the remote ones that have no local branch, marked as remote. A filter at the top narrows the list as you type, and a name that matches no branch offers **Create branch** with that name. **Branch for all** fills the same branch into every member.
4. Check the folder and click **Create workspace**.

A branch that does not exist yet is created from the repository's base branch, such as `main`; a branch that exists only on a remote is created to track it. Each member row says which will happen before you create the workspace.

GitMaster suggests the folder `<root>/<name>`. The root is `~/workspaces` unless you set `gitmaster.workspace.root` (see [Configuration](../reference/configuration.md#git-configuration-keys)).

Every member is checked before anything is created. When one cannot be added, for example because its branch is checked out in another worktree, the dialog says which and where, offers **Go to that worktree**, and creates nothing. The window switches to the new workspace.

## Work in a workspace

Opening a workspace switches the window to it, like a worktree; switching back to where you were brings back its page, selected file and commit message (see [Worktrees](worktrees.md#switch-to-a-worktree)). **Open in New Window** opens it in a window of its own instead. The Working Copy shows the workspace repository, with one row per member that says its branch and whether it has changes or commits the workspace does not point to yet. Open a member to switch to its own Working Copy, history and branches; the workspace's row in the **Workspaces** section switches back.

- [Code navigation](code-navigation.md) searches every member: Quick Open lists the files of all members, and text search looks inside them.
- The diff of a member shows the commits it gained, as a list, and opens each one.
- Each member on a branch keeps its branch checked out. When a Git command leaves such a member on a detached HEAD, its row is marked **detached**, and **Check Out Branch** puts it back on its branch. A following member is on a detached HEAD by design: its row says what it follows, such as **follows origin/main**, and is not marked detached.

When the detached HEAD holds commits that no local or remote branch has, **Check Out Branch** refuses and says how many, so they are not left behind: put them on a branch first, from the member's own view.

### Record a combination

The workspace repository records the commit of every member. Record the combination you tested, "these commits of A, B and C work together", with **Record Combination** in the command palette. It stages the new commit of every member that has one, and commits in the workspace repository with a message that lists each member, its branch and its commit:

```text
Record combination

billing   feat/pay-v2  4f2a9c1
checkout  feat/pay-v2  9be03d7
```

Your own files in the workspace repository, such as notes or scripts, are not staged by it: commit them as in any repository. **Record Combination** is not available when no member has a new commit, or when a member that should be on a branch is on a detached HEAD. A following member is recorded at the commit it is on.

The combinations follow each other on one branch, `main`. The workspace's [History](history.md) is the list of the combinations you recorded, and each one opens to the commits of each member.

## Change the members of a workspace

A workspace keeps the members you gave it until you change them. Add a repository when a change reaches one more service, and remove one the change no longer touches. Each change of the members is a commit in the workspace repository, so its history says when a repository joined or left.

### Add a repository

1. Choose **Add Repository to Workspace…** in the menu of a workspace's row in the **Workspaces** section, or run it from the command palette, picking the workspace with **Tab**.
2. Add a row for each repository, as in **New Workspace…**: choose the repository, then its branch. **Branch for all** fills the same branch into every row.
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

Some repositories are part of every change without being changed: a shared library, a contract, a key service that other services build against. Two workspaces can both hold such a repository, each with the latest version, by **following** a branch of its remote instead of checking out a branch.

Git lets a branch be checked out in only one worktree at a time, so two workspaces cannot both hold `main` of the same clone. A following member holds no branch: it is checked out at the commit of a remote branch, such as `origin/main`, on a detached HEAD. Any number of workspaces can follow the same remote branch of the same repository at once, and your clone stays on whatever branch you have checked out there.

```text
shared-lib  ─●───●───●   origin/main
                     ├── checkout-v2/shared-lib     following origin/main
                     └── ledger-split/shared-lib    following origin/main
~/src/shared-lib on main, untouched
```

### Add a following member

> **Planned.** The app's **Add Repository to Workspace…** dialog has no **Follow** choice yet. Use `gitmaster workspace add --follow` (see [Command line](../reference/cli.md#add-a-member)).

When you add a repository, choose **Follow** instead of a branch, and pick the remote branch, such as `origin/main`. The member is checked out at that branch's commit. The workspace's `.gitmodules` records what the member follows, so the workspace's history says it too.

A following member is updated with the others; see [Update every member](#update-every-member).

### Start a branch in a following member

When you need to change the repository a member follows, start a branch in it. The branch starts at the commit the member is on, and the member becomes a member on that branch: it is no longer updated from the remote branch it followed, and you commit and push in it as in any other member.

> **Planned.** The app has no **Start Branch Here** command yet. Use `gitmaster workspace start-branch` (see [Command line](../reference/cli.md#change-what-a-member-follows)).

- Files you or an agent changed in the member stay changed, on the new branch.
- The branch name must be free in that repository: a branch that exists already is refused, and so is a branch checked out in another worktree.
- The other workspaces that follow the same remote branch are not affected.
- The workspace repository commits the change of `.gitmodules`.

### Follow again

When the change is merged, make the member follow its remote branch again. The member goes to the commit of the remote branch, on a detached HEAD, and the branch it was on stays in the repository with its commits.

> **Planned.** The app has no **Follow** command for a member yet. Use `gitmaster workspace follow` (see [Command line](../reference/cli.md#change-what-a-member-follows)).

GitMaster refuses to follow while the member has staged, unstaged or untracked files, so nothing is left behind.

## Update every member

**Update Workspace** brings every member up to date with its remote, with one rule that is the same for every member and every run:

1. **Fetch.** Each repository the members belong to is fetched once, from every remote, as **Fetch** does.
2. **Target.** Each member has a target: for a member on a branch, the branch's upstream, such as `origin/feat/checkout-v2`; for a following member, the remote branch it follows.
3. **Move.** Each member, in the order of the workspace, moves to its target only when that is a fast-forward and the member has no staged, unstaged or untracked files. The move is the same Git command for both kinds of member, `git merge --ff-only`.

Nothing else happens: no merge commit, no rebase, no stash, no push, and no combination is recorded. A member that cannot move stays exactly as it was, and the result says why:

| Result | When |
|---|---|
| **updated** | The member moved to its target, a fast-forward. The result names the old and the new commit. |
| **up to date** | The member is already at its target, or contains it. |
| **skipped: no upstream** | The member is on a branch that has no upstream, such as a branch not pushed yet. |
| **skipped: changes** | The member has staged, unstaged or untracked files. |
| **skipped: diverged** | The member has commits its target does not, so moving would need a merge or a rebase. |
| **skipped: not on its branch** | The member should be on a branch and is on a detached HEAD or another branch, or it should follow and is on a branch. |
| **skipped: missing** | The member's folder is gone. |
| **failed** | Git failed, for example when a remote cannot be reached. Git's message is shown. |

Running it again right away answers **up to date** for every member that moved, and the same skip for every member that did not, so it is safe to run as often as you like, before you start an agent or after you come back to a workspace.

> **Planned.** The app has no **Update Workspace** command yet. Use `gitmaster workspace update` (see [Command line](../reference/cli.md#update-a-workspace)) or the [terminal companion](terminal-companion.md#the-command-list).

## Run an agent in a workspace

Start the agent in the folder of the workspace, for example in a [terminal](terminals.md) of the workspace window. The agent sees every member and can change them all.

With the [agent integration](../agents/agent-integration.md) installed, the session is recorded as a [thread](threads.md) of the workspace. The thread is stored once, in the workspace repository, and each edit and each commit in it names the member it was made in. See [Threads in a workspace](threads.md#threads-in-a-workspace). The [MCP tools](../reference/mcp-tools.md#tools-in-a-workspace) take the member a call is about by its path, such as `billing/src/main.rs`.

The [local review](../agents/local-review.md) loop covers the members too: comment on a line of a member's file in the **Code** page, and GitMaster measures the agent's change to it as for any file.

The local environment the agent sets up, such as containers that run the services, is the agent's and yours: GitMaster does not start or stop it. Its files belong in the workspace repository, so they are versioned with the combination they run.

## Remove a workspace

A workspace stays until you remove it. Remove it from wherever you are:

- the **×** on its row in the **Workspaces** section;
- **Remove Workspace** in the menu of its row, or in the command palette, picking the workspace with **Tab**;
- **Remove Workspace** while the window shows the workspace: once it is removed, the window switches back to the repository it showed before, or closes when there was none;
- `gitmaster workspace remove` on the command line; see [Command line](../reference/cli.md#remove-a-workspace).

When nothing would be lost, the dialog asks once and **Remove workspace** removes it. Otherwise the dialog lists what would be lost, following the rules of [removing a worktree](worktrees.md) for each member: a member with changes that are not committed, a member on a detached HEAD with commits that no local or remote branch holds, or changes of the workspace repository's own. Tick the confirmation checkbox, which names what will be discarded, to enable **Remove workspace**.

GitMaster removes each member's worktree from your clone, then the workspace folder. Commits on a member's branch are never lost: the branches stay in your clones.
