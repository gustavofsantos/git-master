---
title: Command line
description: The gitmaster command and its subcommands, the window and the terminal companion, local review comments, agent reviewers and their verdicts, the skills for coding agents, the offline manual, and the subcommands that list and create worktrees and workspaces.
order: 30
---

`gitmaster` is a command line first. Run with no argument, it prints its commands and exits. Only `gitmaster gui` opens the window, so a script or an agent that runs `gitmaster` in a shell never opens one by accident.

The manual, review, skill, worktree and workspace subcommands run once and exit. They keep no process running and no state between runs. Only `gitmaster worktree add`, `remove` and `include`, `gitmaster workspace create`, `add`, `remove-member` and `remove`, the writing `gitmaster review` commands, and `gitmaster skill install`, which writes into your agents' skills folders, change anything. `gitmaster gui` runs until you close the window, and `gitmaster tui` runs GitMaster in the terminal until you quit it.

```sh
gitmaster                 # print the commands
gitmaster --help          # the same
gitmaster --version       # print the version and exit
```

- `--version` prints `gitmaster` followed by the version number, then exits.
- A first word that is not a command prints the commands to the standard error and exits with status `2`. When it names a folder, the message also says how to open it: `gitmaster gui <folder>`. A path never opens the window by itself.

## Open the window

```sh
gitmaster gui                 # open the repository that contains the current directory
gitmaster gui ~/src/project   # open the repository at this path
```

Each window shows one repository.

- With no path, the window opens the repository that contains the current directory. Outside a repository, it opens the most recent repository that still exists.
- With a path, the window opens the repository at that path. A relative path is resolved from the current directory.
- More than one path, or an option, prints `usage: gitmaster gui [PATH]` to the standard error and exits with status `2`.

The application menu on Linux and the app in the Applications folder on macOS open the window the same way. The theme is chosen with the `GITMASTER_THEME` environment variable, as described in [Configuration](configuration.md). Installation puts the command on your `PATH`, as described in [Installation](../getting-started/installation.md).

## Read the manual

```sh
gitmaster manual [<page>] [--list] [--width <columns>] [--color auto|always|never]
```

Prints this documentation as text, for reading in a terminal without a network connection. The manual is built into the binary from the same pages as the documentation website, so the two always say the same thing for the version you run.

```sh
gitmaster manual | less                  # the whole manual: a table of contents, then every page
gitmaster manual cli | less              # one page
gitmaster manual --list                  # the name and title of every page
gitmaster manual --color always | less -R
```

- With no page, the manual holds a table of contents and then every page, in the order of the website. In `less`, type `/` and a page's title or name to jump to it.
- `<page>` names one page: its path in the documentation without `.md`, such as `guide/branches` or `reference/cli`, or only its last part, such as `branches`, when no other page has that name. `--list` prints every name with the page's title.
- Each page starts with a header that holds its title, its name and its section. Paragraphs are wrapped to `--width` columns, 80 by default. Code blocks keep their lines as they are; `less -S` scrolls a long one sideways instead of folding it. Tables are laid out in columns that fit the width. A link to another page is followed by the name of that page, such as `(see guide/branches)`, so you can open it with `gitmaster manual guide/branches`.
- `--color` chooses whether bold text, code and headings are drawn with terminal colors. `auto`, the default, uses them when the output is a terminal and the `NO_COLOR` environment variable is not set. When you pipe the output, use `--color always` with `less -R` to keep the colors.

The exit status is `0` after the text is written, also when the reader stops early, as `less` does when you quit before the end. It is `1` when no page has the name, or more than one does, and `2` for a wrong command line.

## Worktrees

```sh
gitmaster worktree list [--format paths|branches|tsv|json] [--linked]
gitmaster worktree branches [--missing]
gitmaster worktree path <branch>
gitmaster worktree add <branch> [<base>] [--root <dir>] [--include symlink|reflink|none]
gitmaster worktree remove <branch> [--force]
gitmaster worktree include [<branch>] [--include symlink|reflink] [--dry-run]
```

These subcommands work on the repository that contains the current directory, from the main checkout or from any worktree. Every one can work on other repositories too, as the section Several repositories describes. They are made for shell scripts and key bindings: the result is on the standard output, one item per line, and messages are on the standard error. Worktrees whose folder is gone are left out, because there is nowhere to go.

The exit status is `0` on success, `1` when the work fails and `2` for a wrong command line.

### List worktrees

`list` prints one line per worktree, the main checkout first. `--format` chooses what a line holds:

| Format | A line holds |
|---|---|
| `paths` (the default) | The absolute path of the worktree. |
| `branches` | The branch the worktree has checked out. A detached worktree has no line. |
| `tsv` | The branch, a tab and the path. A detached worktree shows `(detached)` as its branch. |
| `json` | One line with a JSON array that has an object per worktree: `path`, `head`, `branch`, `detached`, `bare`, `is_main`, `locked` and `prunable`. |

`--linked` leaves out the main checkout.

### Find a branch

`branches` prints the names of the branches a worktree can be made for: the local branches, then the branches that exist only on a remote, each once and without the remote's name. `--missing` leaves out the branches that already have a worktree.

`path <branch>` prints the path of the worktree that has `<branch>` checked out. It prints nothing and exits `1` when no worktree has it. Use it to jump to a worktree only when it exists, and `add` to jump to it and create it when it does not.

### Create a worktree

`add <branch>` prints the path of the worktree for `<branch>`, and creates the worktree when there is none. The last line of the output is always the path, so `cd "$(gitmaster worktree add feature/login)"` works whether or not the worktree existed.

- When a worktree has the branch checked out, `add` prints its path and changes nothing.
- When the local branch exists, it is checked out in the new worktree. A `<base>` is ignored, with a note.
- When only a remote has the branch and there is no `<base>`, a local branch is created that tracks it. A branch on `origin` is preferred.
- Otherwise a new branch is created from `<base>`, or from `HEAD` without one.

The new folder must not exist. A `/` in the branch name is written as `-` in the folder name.

The folder comes from the first of these that is set:

| Source | The worktree goes to |
|---|---|
| `--root <dir>` | `<dir>/<repo>/<branch>` |
| The Git key `gitmaster.worktree.root` | `<dir>/<repo>/<branch>` |
| The environment variable `WORKTREES_HOME` | `<dir>/<repo>/<branch>` |
| None | `../<repo>-<branch>`, next to the main checkout |

`<repo>` is the name of the main checkout's folder, so the same branch of two repositories never collides. A leading `~` is the home directory. A relative `--root` is taken from the current directory and a relative key from the main checkout.

### Remove a worktree

`remove <branch>` removes the worktree that has `<branch>` checked out and prints its path. The branch is kept. It follows the rules of the **Remove Worktree** dialog and never deletes a folder by hand: Git does it, so the files the worktree shares through `.worktreeinclude` disappear as links and the files they point to stay in the main checkout.

- It refuses the main checkout, and the worktree that contains the current directory. `--force` does not lift either.
- It refuses a worktree that is locked, has staged, unstaged or untracked files, or has commits that no other local or remote branch has, or that are ahead of its upstream. It says which, and removes nothing. `--force` removes it anyway, with what it discards.
- A worktree whose folder is gone is not listed; clear its record with `git worktree prune`.
- When the worktree sat under a `--root`, `gitmaster.worktree.root` or `WORKTREES_HOME` folder and that `<repo>` folder is now empty, it is removed too.

### Share ignored files: `.worktreeinclude`

A new worktree has only the files Git tracks. Local files that Git ignores, such as `.env` or `node_modules/`, stay behind. A `.worktreeinclude` file at the root of the main checkout lists the ones to bring along, one pattern per line, with the syntax of `.gitignore`: comments, `!` to exclude, `/` to anchor and a trailing `/` for folders.

```gitignore
# .worktreeinclude
.env
.env.local
node_modules/
```

A path is brought along only when a pattern of the file matches it **and** Git ignores it. A tracked file is never touched. Nothing is copied: each path becomes a symbolic link to the file in the main checkout, so every worktree sees one file and no disk space is used. A pattern that matches a folder links the folder with one link. A file pattern such as `.env` also finds `.env` inside an ignored folder, which is then a real folder that holds the links.

`add` does this when it creates the worktree, and prints a line on the standard error for each path: `linked <path>`, `cloned <path>` or `skipped <path>: <why>`. A path that exists in the worktree is skipped, never replaced. A problem here, such as a pattern that does not compile, is a warning: the worktree is still created.

- `--include symlink` is the default.
- `--include reflink` makes a copy-on-write clone instead, with `cp --reflink=always` on Linux and `cp -c` on macOS. The clone takes no space until one side changes, and the two sides are independent afterwards. On a file system that cannot clone, the path is linked instead and the line says so.
- `--include none` shares nothing.
- The Git key `gitmaster.worktree.include` sets the default for the repository or for every repository.

A link to a folder does not match a folder pattern such as `node_modules/`. GitMaster lists linked folders in a marked block of `.git/info/exclude`, which every worktree reads, so they do not appear as untracked.

`include [<branch>]` shares the paths into a worktree that already exists: the one that has `<branch>`, or the current one. It skips what is there, so it is safe to repeat. `--dry-run` prints what it would do and writes nothing. It refuses the main checkout.

### Several repositories

Every worktree subcommand takes `--repo <folder>` to work on a repository other than the current one, from any directory. A relative folder is taken from the current directory, and a leading `~` is the home directory.

```sh
gitmaster worktree add feature/x --repo ~/src/billing    # create it in another repository
gitmaster worktree path feature/x --repo ~/src/app       # find its worktree there
```

`list` and `branches` can read more than one repository. The command never looks for a list of repositories itself: you pass it.

- `--repo <folder>`, more than once.
- `--repos-from <file>` reads one folder per line from the file, or from the standard input when the file is `-`. Blank lines are ignored.

```sh
ls -d ~/src/*/ | gitmaster worktree list --repos-from - --format tsv
gitmaster worktree branches --repos-from repos.txt
```

The other subcommands change or look up one thing, so they take `--repo` once. `--repos-from` or a second `--repo` is a wrong command line.

With a list, the output says which repository a line is from:

| Output | A line holds |
|---|---|
| `list --format paths` | The path, as always. A path belongs to one repository. |
| `list --format branches` | The project, a tab and the branch. |
| `list --format tsv` | The project, the branch and the path, separated by tabs. |
| `list --format json` | The same objects, each with `project` and `repo`, the path of the main checkout. |
| `branches` | The project, the branch and the path of the main checkout, separated by tabs. |

The project is the folder name of the main checkout. A list is more than one `--repo` or any `--repos-from`; with a single `--repo` the output is the one shown above. A repository is read once, however many of its folders the list holds: a linked worktree and its main checkout count as one. A folder in `--repos-from` that is not a repository is skipped, since the list may hold other folders, but a folder named with `--repo` that is not one is an error. A list that is empty, or has no repository, gives no output and does not fall back to the current directory.

A command that works on another repository reads that repository's own Git configuration, so its `gitmaster.worktree.root` and `gitmaster.worktree.include` apply to it, not the current one's.

### Example: a tmux binding

```sh
# pick a branch of any repository in a list; a line holds the project, the branch and the checkout
IFS=$'\t' read -r _ branch repo < <(my-repos | gitmaster worktree branches --repos-from - | fzf --delimiter='\t') &&
  tmux-sessionizer "$(gitmaster worktree add "$branch" --repo "$repo")"
```

## Workspaces

```sh
gitmaster workspace create <name> [--root <dir>] [--branch <branch> --repos-from <file|-> [--base <rev>] [--existing]]
gitmaster workspace add <repo|url> <branch> [<base>] [--workspace <name|dir>] [--root <dir>] [--as <member>] [--include symlink|reflink|none] [--clone-to <dir>]
gitmaster workspace add <repo|url> --mirror <remote>/<branch> [--workspace <name|dir>] [--root <dir>] [--as <member>] [--include symlink|reflink|none] [--clone-to <dir>]
gitmaster workspace remove-member <member> [--workspace <name|dir>] [--root <dir>] [--force]
gitmaster workspace update [--workspace <name|dir>] [--root <dir>] [--format tsv|json]
gitmaster workspace start-branch <member> <branch> [--workspace <name|dir>] [--root <dir>]
gitmaster workspace switch <member> <branch> [--create <base>] [--workspace <name|dir>] [--root <dir>]
gitmaster workspace mirror <member> <remote>/<branch> [--workspace <name|dir>] [--root <dir>]
gitmaster workspace list [--format paths|names|tsv|json] [--root <dir>]
gitmaster workspace path <name> [--root <dir>]
gitmaster workspace status [--workspace <name|dir>] [--root <dir>] [--format tsv|json]
gitmaster workspace remove <name> [--root <dir>] [--force]
```

These subcommands create and look after [workspaces](../guide/workspaces.md). They follow the rules of the worktree subcommands: the result is on the standard output, one item per line, messages are on the standard error, and the exit status is `0` on success, `1` when the work fails and `2` for a wrong command line.

A workspace is a folder `<root>/<name>` that holds a Git repository. The root comes from the first of these that is set:

| Source | Root |
|---|---|
| `--root <dir>` | `<dir>` |
| The Git key `gitmaster.workspace.root` | Its value |
| None | `~/workspaces` |

A leading `~` is the home directory, and a relative root is taken from the current directory. A workspace's repository has the Git key `gitmaster.workspace` set to `true` in its own `.git/config`; a folder without it is not a workspace.

`--workspace <name|dir>` chooses the workspace a command works on. A value with a `/` is a folder; any other value is a name under the root. `--root` chooses the root a name is looked up under, as for `create`. Without it, the command works on the workspace that contains the current directory, from its root or from inside a member.

### Create a workspace

`create <name>` creates the folder `<root>/<name>`, makes it a Git repository on a branch `main`, marks it as a workspace and prints its path. The folder must not exist. A name is a single folder name: it has no `/` and does not start with `.` or `-`.

`--branch <branch>` together with `--repos-from <file|->` adds every repository of the list as a member on `<branch>`, the way `add` does. Where a repository does not have the branch yet, it is created, so a workspace for a new change needs no branch made beforehand. The list is read like the one of `gitmaster worktree list`: a folder that is not a repository is skipped, with a note.

- A branch that exists only on a remote is created to track it, even when `--base` is given: a second branch with the same name is never started.
- A new branch starts from `--base <rev>` when it is given, in every repository of the list. Otherwise it starts from the repository's base branch: the local branch that `origin/HEAD` names, else the first of `main`, `master`, `trunk` and `develop`, else the current branch.
- The standard error says, for each member, whether its branch was checked out, created to track a remote branch, or created from a base, and which.
- `--existing` adds only the repositories that already have `<branch>`, as a local branch or on a remote, and skips the others with a note. Use it to find which repositories a change already touches.

Every repository of the list is checked before anything is created. When one of them cannot be added, for example because the branch is checked out in another worktree or two repositories have the same folder name, `create` says which, exits `1` and creates nothing. It also exits `1` and creates nothing when no repository would be added: an empty list, a list with no repository, or, with `--existing`, no repository that has the branch.

### Add a member

`add <repo> <branch>` adds the repository `<repo>` to the workspace as a member checked out on `<branch>`, commits the change in the workspace's repository and prints the member's path.

1. A worktree of `<repo>` is created in the workspace folder, at `<member>`, the folder name of the repository's main checkout unless `--as` names another. The branch is the local branch, else a new local branch that tracks the remote one, else a new branch from `<base>` or, without one, from the repository's base branch, as `create` chooses it. The `.worktreeinclude` paths are shared into it, as `--include` says.
2. The worktree is registered in the workspace's repository as a submodule that records `<branch>`, with the path of the main checkout as its URL.
3. The workspace's repository commits `.gitmodules` and the member.

`add` refuses a branch that is checked out in another worktree, and says which. It refuses a `<member>` folder that exists, and a repository that is already a member. When the commit fails, for example because Git has no user name, the member stays added and staged, the message says how to commit it, and the exit status is `1`. When registering the submodule fails, the new worktree is removed again.

`add <repo> --mirror <remote>/<branch>` adds the repository as a [mirror member](../guide/workspaces.md#share-a-repository-between-workspaces) instead: the worktree is checked out at the commit of the remote branch, such as `origin/main`, on a detached HEAD, and the submodule records `mirror = <remote>/<branch>` in place of a branch. GitMaster also reads `follow = <remote>/<branch>` as a mirror, and removes that key when the member changes what it mirrors or starts a branch. It takes no `<branch>` or `<base>`. The remote branch must exist in the repository; fetch first when it is new. Any number of workspaces can mirror the same remote branch of one repository.

`<repo>` can be the URL of a repository you have no clone of yet. A value that is not a folder and looks like a URL, such as `https://host/team/billing.git`, `ssh://host/billing` or `git@host:team/billing.git`, is cloned first, then added as above. The clone goes to `--clone-to <dir>` when given, else to `<root>/<name>`, where `<name>` is the last part of the URL without `.git` and the root is `gitmaster.clone.root`, else `~/src`. The folder must not exist. `add` prints `cloned <url> into <dir>` on the standard error when the clone is done. The clone is left on a detached HEAD, so its default branch is free for the member. When the clone fails, nothing is created and the exit status is `1`; when the clone succeeds and adding the member fails, the clone stays and the message names it.

### Remove a member

`remove-member <member>` removes the member `<member>`, its folder name in the workspace, and prints the member's former path.

1. The member's worktree is removed from its repository. The branch and its commits stay there.
2. The member is taken out of the workspace's `.gitmodules`, index and configuration, and the workspace no longer lists itself in the member's repository.
3. The workspace's repository commits the removal, `Remove <member>`.

It refuses a member that contains the current directory, even with `--force`. It refuses a member with staged, unstaged or untracked files, or on a detached `HEAD` that holds commits no local or remote branch has, and says which; `--force` removes it anyway, with what it discards. A member whose folder is gone is pruned from its repository's worktree records and removed from the workspace. A member whose repository is gone while its folder is there is refused, even with `--force`. When the commit fails, the removal stays staged, the message says how to commit it, and the exit status is `1`.

### Update a workspace

`update` fetches each repository the members belong to, once, from every remote, then moves each member to its target when that is a fast-forward and the member has no staged, unstaged or untracked files. The target of a member on a branch is the branch's upstream; the target of a mirror member is the remote branch it mirrors. The move is `git merge --ff-only` in both cases. Nothing else is done: no merge commit, rebase, stash or push, and no combination is recorded. See [Update every member](../guide/workspaces.md#update-every-member).

It prints one line per member, in the order of `.gitmodules`. A `tsv` line (the default) holds, separated by tabs, the member, the result and its detail:

| Result | Detail |
|---|---|
| `updated` | The old and the new commit, `<old>..<new>`. |
| `up-to-date` | The commit the member is on. |
| `skipped` | Why: `no upstream`, `changes`, `diverged`, `not on its branch` or `missing`. |
| `failed` | Git's message. |

`--format json` prints one line with a JSON array that has an object per member: `member`, `result`, `from`, `to` and `reason`. A skipped member is not a failure: the exit status is `0` unless a fetch or a move failed, then `1` after the last line.

### Change what a member mirrors

`start-branch <member> <branch>` creates `<branch>` in a mirror member, at the commit the member is on, and checks it out there; the files changed in the member stay changed, on the branch. The member becomes a member on `<branch>`: the workspace's `.gitmodules` records the branch in place of what it mirrored, and the workspace's repository commits the change, `Start <branch> in <member>`. It refuses a member that does not mirror, and a branch that exists in the repository already.

`mirror <member> <remote>/<branch>` makes a member mirror the remote branch: the member is checked out at its commit, on a detached HEAD, `.gitmodules` records `mirror = <remote>/<branch>` in place of a branch, and the workspace's repository commits the change, `Mirror <remote>/<branch> in <member>`. The branch the member was on stays in the repository. It refuses a member with staged, unstaged or untracked files, and a remote branch the repository does not have. It does not fetch: run `update` afterwards to bring the member to the newest commit.

`switch <member> <branch>` puts a member on another branch: Git switches the member's worktree to `<branch>`, the workspace's `.gitmodules` records `<branch>` as the member's branch, in place of the branch or the remote branch it had, and the workspace's repository commits the change, `Switch <member> to <branch>`. The branch is a local branch of the repository, or a branch of exactly one remote, which Git then creates locally to track. `--create <base>` creates `<branch>` at `<base>`, any revision, instead, and refuses a branch that exists. Files changed in the member go with the switch, as `git switch` carries them; when one of them would be overwritten, or another worktree has the branch checked out, Git refuses, its message is shown, and nothing changes. A member on a detached HEAD that holds commits no local or remote branch has is refused, as **Check Out Branch** refuses it.

All three print the member's path.

### List and find workspaces

`list` prints one line per workspace under the root, by name. `--format` chooses what a line holds:

| Format | A line holds |
|---|---|
| `paths` (the default) | The absolute path of the workspace. |
| `names` | The name of the workspace. |
| `tsv` | The name, the number of members and the path, separated by tabs. |
| `json` | One line with a JSON array that has an object per workspace: `name`, `path` and `members`, the number of members. |

`path <name>` prints the path of the workspace `<name>`. It prints nothing and exits `1` when there is none.

### Show a workspace

`status` prints one line per member, in the order of `.gitmodules`. A `tsv` line (the default) holds, separated by tabs:

| Field | Value |
|---|---|
| Member | The member's folder name. |
| Branch | The branch checked out in the member; `(mirrors <remote>/<branch>)` for a mirror member; `(detached)` for a member that should be on a branch and is not. |
| Changes | `dirty` when the member has staged, unstaged or untracked files, else `clean`. |
| New commits | How many commits the member's `HEAD` has that the commit recorded in the workspace does not. |
| Repository | The path of the main checkout the member belongs to. |

`--format json` prints one line with a JSON array that has an object per member: `member`, `branch` (`null` when detached), `detached`, `mirror` (the remote branch it mirrors, `null` for a member on a branch), `dirty`, `new_commits`, `recorded`, `head` and `repo`.

A member whose folder is gone prints `(missing)` as its branch, and the command exits `1` after the last line.

### Remove a workspace

`remove <name>` removes every member's worktree from its repository, then the workspace folder, and prints the folder's path. The branches stay in the repositories.

- It refuses a workspace that contains the current directory. `--force` does not lift that.
- It refuses when a member has staged, unstaged or untracked files, when a member is on a detached `HEAD` that holds commits no local or remote branch has, or when the workspace's repository has changes other than the commits its members point to. It says which, and removes nothing. `--force` removes it anyway, with what it discards.
- A member whose folder is gone is pruned from its repository's worktree records.
- It refuses a workspace whose member's repository is gone, even with `--force`, because Git cannot remove that member's worktree.
- Members are removed one at a time. When one fails, the ones before it stay removed, the message says which failed, and the workspace folder is kept.

## Review

```sh
gitmaster review list [--status open|handled|resolved|unresolved|all] [--path <path>] [--format csv|json]
gitmaster review show <id> [--format text|json]
gitmaster review add <path> <line>[-<line>] <text|-> [--severity high|medium|low]
gitmaster review reply <id> <text|->
gitmaster review handle <id> <summary|->
gitmaster review resolve <id>
gitmaster review reopen <id>
gitmaster review message [<text|->] [--branch <name>] [--clear]
gitmaster review change [--format json|text]
gitmaster review verdict pass|attention|risk <summary|-> [--reviewer <name>] [--change <base>..<tree>]
gitmaster review verdicts [--all] [--format csv|json]
gitmaster review reviewer list|show|add|remove ...
```

These subcommands read and write local review comments: notes on lines of code that you leave for yourself or for an agent, each the start of a thread of replies. An agent reads the open comments, works on the code, and marks each comment handled with a summary of what it did. You read the change and resolve the comment, or reopen it. The [window](../guide/diff-and-staging.md#review-comments) and the [terminal companion](../guide/terminal-companion.md#review-comments) write and read the same comments, under the lines they are on.

They follow the rules of the worktree subcommands: the result is on the standard output, messages are on the standard error, and the exit status is `0` on success, `1` when the work fails and `2` for a wrong command line. Every one takes `--repo <folder>` to work on a repository other than the one that contains the current directory. A text of `-` is read from the standard input, so a long comment can come from a file or a here-document.

### Where comments live

Comments belong to the repository, not to one checkout. They are kept inside the repository's `.git` folder, the one its main checkout and every one of its [worktrees](../guide/worktrees.md) share, and nothing is written into the working tree. So every worktree of the clone, and every [workspace](../guide/workspaces.md) member made from it, sees the same comments, and a comment written in one worktree shows in another.

A comment keeps the text of the lines it is on and a few lines around them, not only their numbers. Each checkout looks for that text in its own copy of the file, so a comment follows its lines when code above them is added or removed, and shows where those lines are in the checkout you read it from.

When its lines themselves changed, as they do once someone has done what the comment asked, the comment is **changed**: the lines that were around it are still in the file, once, and close together, and the comment sits on what is between them now. When nothing is left between them, it sits on the line above. When neither its lines nor the lines around it can be found, or its text is there more than once with nothing around it to tell the copies apart, the comment is **outdated**: it is kept and listed, with the lines it was written on, but it is not placed. Differences in trailing whitespace do not count.

Comments stay on this computer. A second clone of the same repository has its own.

### Comment states

| State | Meaning |
|---|---|
| `open` | Waiting for someone to work on it. A new comment is open. |
| `handled` | Someone worked on it and left a summary, which is the latest reply. Waiting for you to confirm. |
| `resolved` | You confirmed it. Nobody replies until it is reopened. |

### Agents and people

A command writes as you unless it says it is an agent: `--agent <name>`, or the environment variable `GITMASTER_AGENT`. A name is 1 to 40 letters, digits, `.`, `_`, `-` or `/`, such as `claude-code/billing`. What an agent writes is recorded as `agent:<name>`, what you write as `human`.

- Anyone writes a comment, replies, and marks a comment handled.
- Only you resolve or reopen a comment. An agent is refused, with the reason.
- Your reply on a handled comment opens it again, so the agent sees it the next time it lists the open comments. An agent's reply leaves the state as it is, so an agent can ask you a question without claiming the work done.
- Nobody replies to a resolved comment: reopen it first.

The name is a statement, not a proof: any process that can run `gitmaster` can claim to be you. Give agents the `GITMASTER_AGENT` variable in their environment so what they write is marked as theirs.

### Write a comment

`add <path> <line>` comments on one line of a file in the working tree, and `add <path> <first>-<last>` on a range of lines, at most 500. The path is taken from the current directory. The lines must hold some code. `add` prints the new comment's id.

```sh
gitmaster review add src/ledger.rs 42-45 "Return an error here instead of unwrapping."
gitmaster review add src/ledger.rs 42 - <<'TEXT'
This panics on an empty ledger.
Return an error the caller can show.
TEXT
```

The comment also records the commit and the branch of the checkout it was written in.

### List and read comments

`list` prints the comments that are not resolved, by file and by line. `--status` chooses others: `open`, `handled`, `resolved`, `unresolved` (the default) or `all`. `--path` keeps the comments of one file, or of every file in one folder.

The output is CSV (the default): a header line, then one row per comment, with these columns:

| Column | Value |
|---|---|
| `id` | The comment's id. |
| `status` | `open`, `handled` or `resolved`. |
| `path` | The file. |
| `start_line`, `end_line` | Where the comment is in this checkout, changed or not; empty when it is outdated. |
| `outdated` | `true` or `false`. |
| `author` | `human` or `agent:<name>`. |
| `replies` | How many replies the thread has. |
| `severity` | `high`, `medium` or `low` for a [finding](#findings), else empty. |
| `body` | The whole comment. |

A field that holds a comma, a double quote or a line break is put in double quotes, with each double quote inside it written twice, so a comment of several lines stays one row for a CSV reader. With no comment to list, the output is the header line alone.

`--format json` prints one line with a JSON array that has an object per comment: `id`, `path`, `status`, `outdated`, `changed` (`true` when its lines changed since it was written), `start_line` and `end_line` (where it is in this checkout; `null` when outdated), `anchor_text` (the lines as they were when the comment was written), `written_on` (`start_line`, `end_line`, `commit` and `branch` of the checkout it was written in), `author`, `severity`, `body`, `created_at` (Unix seconds) and `replies`, oldest first, each with `author`, `body` and `created_at`.

`show <id>` prints one comment: its state, its place (followed by `(changed)` when its lines changed), the lines it is on with their numbers in this checkout, or the lines as they were written when they changed or the comment is outdated, the comment and every reply. `--format json` prints the same object as `list`.

### Answer and decide

```sh
gitmaster review reply 7 "Which callers rely on the panic?"
GITMASTER_AGENT=claude-code gitmaster review handle 7 "Return LedgerError::Empty and show it in the summary."
gitmaster review resolve 7
gitmaster review reopen 7
```

`reply <id> <text>` adds a reply to the thread. `handle <id> <summary>` marks the comment handled and keeps the summary as a reply; marking it handled again adds another reply, so the thread keeps every answer. `resolve <id>` and `reopen <id>` are yours. Each prints the comment as `list` does, the header line and its row, with its new state.

### The Review message

A branch can have one **Review message**: what you say about the review as a whole, as when you submit a review of a pull request. It can point an agent to what matters first, or say what the review is about. It is optional.

```sh
gitmaster review message
gitmaster review message "Start with the rounding; the CSV quoting can wait."
gitmaster review message --clear
```

With no text, `message` prints the Review message of the branch checked out, or nothing when it has none. With a text, it sets it; `--clear` removes it. `--branch <name>` works on another branch than the one checked out, and is needed on a detached `HEAD`. Anyone reads the message; only you set or remove it. Like the comments, it is kept inside the repository's `.git` folder and every worktree of the clone reads it. The [Review tab](../guide/review.md) of the window writes and reads the same message.

### Reviewers and verdicts

```sh
gitmaster review change [--format json|text]
gitmaster review verdict pass|attention|risk <summary|-> [--reviewer <name>] [--change <base>..<tree>]
gitmaster review verdicts [--all] [--format csv|json]
gitmaster review reviewer list [--format csv|json]
gitmaster review reviewer show <name>
gitmaster review reviewer add <name> <text|-> [--replace]
gitmaster review reviewer remove <name>
```

A reviewer is an agent review with one narrow point of view on your code, written for your repository: "can this change make a job process the same payment twice?", "can this change make our totals disagree with the ledger?". Your coding agent runs the reviewers on the change you are working on. Each one writes what it finds as ordinary review comments with a severity, and ends with a verdict on the whole change from its point of view. GitMaster never starts an agent and never calls a model: the reviewers run in the coding agent you already use. The `create-reviewer` and `run-reviewers` [skills](#skills) teach an agent these commands, so you can ask it in your own words to create a reviewer, or to run the reviewers on this branch.

Verdicts only inform you. They never block a commit, a push or a merge.

#### Reviewers

A reviewer is a Markdown file of instructions: what its point of view checks, how the system runs, what counts as a risk and how severe, what is safe, and what is out of scope. Its front matter may give a `title` and a one-line `description`:

```markdown
---
title: Duplicate processing
description: Can this change make a job or message be processed more than once?
---
```

A name is 1 to 40 of `a-z`, `0-9` and `-`, not starting with `-`, such as `duplicate-processing`. Reviewers are kept inside the repository's `.git` folder, beside the comments, and nothing is written into the working tree. A reviewer's text is at most 64 KiB.

- `reviewer list` prints the reviewers, by name, with the columns `name`, `title` and `description`, or a JSON array of objects with those keys with `--format json`.
- `reviewer show <name>` prints a reviewer's text.
- `reviewer add <name> <text>` saves a reviewer and prints its name. An existing reviewer is replaced only with `--replace`.
- `reviewer remove <name>` removes a reviewer. Its comments and verdicts stay.

#### The change

`change` prints the change a review judges: the branch checked out against the commit where it left the default branch, the one the **Changes** page compares with, uncommitted changes included. The index and the working tree are left as they are. It prints JSON: `change` (a token `<base>..<tree>` that names it), `branch`, `head`, `base_ref` (the branch compared with), `base` (the commit where the branch left it, `null` when there is none), `tree` (the content judged), `diff` (a `git diff` command that prints the change) and `files` (each changed file's `status` letter and `path`). `--format text` prints the token, the command and the files, one per line.

#### Findings

A finding is a review comment written with `add`, as any comment is, with `--severity high|medium|low`. It shows under its lines like any other comment, and you resolve it when you are done with it. The `severity` column of `list`, and the `severity` key of its JSON, give the severity, empty or `null` for a comment written without one.

#### Verdicts

`verdict <status> <summary>` records the verdict of a review on the whole change, with a summary of at most 4,000 characters: `pass` when nothing in the change can cause the harm, `attention` when something deserves a look, `risk` for a risk to act on. `--reviewer <name>` names the reviewer that gives it, which must exist; without it, the verdict is the writer's own, under its author name. `--change <token>` names the change judged, as `change` printed it, so a verdict given after a long review is on the change the review read; without it, the verdict is on the change the working tree holds now. A new verdict from the same reviewer on the same branch replaces the old one. It prints the verdict as `verdicts` does.

`verdicts` prints the verdicts on the branch checked out; `--all` prints those on every branch. The CSV columns are:

| Column | Value |
|---|---|
| `reviewer` | The reviewer's name, or the author's for a verdict without one. |
| `status` | `pass`, `attention` or `risk`. |
| `current` | `true` when the verdict is on the change the working tree holds now, `false` when it is outdated. |
| `author` | `agent:<name>` or `human`. |
| `created_at` | Unix seconds. |
| `summary` | The summary. |

`--format json` prints a JSON array with an object per verdict: the same values, with `branch`, `head`, `base_ref`, `base`, `tree` and `change` of the change it judged.

A verdict is current while the working tree's content and the commit where the branch left its base are the ones it judged. A new commit of the same content keeps it current; an edit makes it outdated.

### In a workspace

From a workspace's root, `list` also reads every member that is checked out. A member's comments have ids and paths that start with the member's folder, such as `billing/3` and `billing/src/ledger.rs:42`, and `show`, `reply`, `handle`, `resolve` and `reopen` take those ids from the workspace's root. `add` on a file of a member stores the comment with the member's repository and prints the id in that form. Inside a member, ids and paths are the member's own, without the folder.

## Skills

```sh
gitmaster skill list
gitmaster skill show [<name>]
gitmaster skill install [<name>] [--to claude|agents|<dir>]... [--force]
```

A skill is a short guide that a coding agent reads when a task calls for it. GitMaster carries three:

| Skill | What it teaches an agent |
|---|---|
| `gitmaster` | To work through your [review comments](#review): list the open ones, change the code, mark each one handled with a summary, ask with a reply when a comment is unclear, and never resolve one. |
| `create-reviewer` | To write a [reviewer](#reviewers-and-verdicts) with you: ask how the system runs and where the value flows, read the code, and save instructions limited to one point of view. |
| `run-reviewers` | To run every reviewer on the change, one agent each, that only reads the code, writes its findings as comments with a severity and records its verdict. |

Install them once, and an agent that supports skills uses the `gitmaster` command line the way this page describes.

- `list` prints each skill's name and, after a tab, what it is for.
- `show` prints a skill's text, or every skill's without a name.
- `install` writes a skill, or every skill without a name, as `<folder>/<name>/SKILL.md`, and prints the path of each file it wrote.

The folder comes from `--to`, which can be given more than once:

| `--to` | Folder |
|---|---|
| `claude` | `~/.claude/skills` |
| `agents` | `~/.agents/skills` |
| any other value | That folder; a relative path is taken from the current directory, and a leading `~/` is the home directory. |

Without `--to`, `install` writes to `~/.claude/skills` and `~/.agents/skills`, each one only when its tool folder, `~/.claude` or `~/.agents`, already exists, and says on the standard error which one it skipped. When neither exists, it writes nothing and exits `1`.

Installing again replaces the files, so run it after you update GitMaster to bring the skills up to date. An installed `SKILL.md` has a line that says GitMaster wrote it and which version. A `SKILL.md` without that line, such as a skill of your own with the same name, is kept and reported, and the exit status is `1`; `--force` replaces it.

The exit status is `0` when every file was written, `1` when one was not, and `2` for a wrong command line.

## Terminal companion

```sh
gitmaster tui [PATH]
```

Runs GitMaster in the terminal, for reading, staging and committing changes, and for fetching, pulling and pushing the branch. With no path it works on the repository that contains the current directory; a path is resolved as for the app. It opens no window and needs no display. It runs until you press `q`, then restores the terminal. See [Terminal companion](../guide/terminal-companion.md).

The exit status is `0` after you quit, `1` when the repository cannot be opened or the terminal cannot be used (standard input or output is not a terminal), and `2` for a wrong command line.
