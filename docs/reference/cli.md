---
title: Command line
description: The gitmaster command, the arguments it accepts, the offline manual, the terminal companion, and the subcommands that list and create worktrees and workspaces.
order: 30
---

The `gitmaster` command opens the app. The manual, worktree and workspace subcommands run once and exit. They keep no process running and no state between runs. Only `gitmaster worktree add`, `remove` and `include`, and `gitmaster workspace create`, `add`, `remove-member` and `remove`, change a repository. The section Open a repository covers the arguments the app accepts. `gitmaster tui` runs GitMaster in the terminal until you quit it.

## Open a repository

`gitmaster` takes at most one argument, a path. Each window shows one repository.

```sh
gitmaster                 # open the repository that contains the current directory
gitmaster ~/src/project   # open the repository at this path
gitmaster --version       # print the version and exit
```

- With no argument, the app opens the repository that contains the current directory. Outside a repository, it opens the most recent repository that still exists.
- With a path, the app opens the repository at that path. A relative path is resolved from the current directory.
- `--version` prints `gitmaster` followed by the version number, then exits.
- Any other single argument is taken as a path, so `--help` is not a help option. The words `manual`, `worktree`, `workspace` and `tui` are the subcommands below; to open a folder with one of those names, write `./manual`, `./worktree`, `./workspace` or `./tui`.
- Two or more arguments print `usage: gitmaster [PATH]` to the standard error and exit with status `2`.

The theme is chosen with the `GITMASTER_THEME` environment variable, as described in [Configuration](configuration.md). Installation puts the command on your `PATH`, as described in [Installation](../getting-started/installation.md).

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
gitmaster workspace add <repo|url> --follow <remote>/<branch> [--workspace <name|dir>] [--root <dir>] [--as <member>] [--include symlink|reflink|none] [--clone-to <dir>]
gitmaster workspace remove-member <member> [--workspace <name|dir>] [--root <dir>] [--force]
gitmaster workspace update [--workspace <name|dir>] [--root <dir>] [--format tsv|json]
gitmaster workspace start-branch <member> <branch> [--workspace <name|dir>] [--root <dir>]
gitmaster workspace follow <member> <remote>/<branch> [--workspace <name|dir>] [--root <dir>]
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
2. The worktree is registered in the workspace's repository as a submodule that follows `<branch>`, with the path of the main checkout as its URL.
3. The workspace's repository commits `.gitmodules` and the member.

`add` refuses a branch that is checked out in another worktree, and says which. It refuses a `<member>` folder that exists, and a repository that is already a member. When the commit fails, for example because Git has no user name, the member stays added and staged, the message says how to commit it, and the exit status is `1`. When registering the submodule fails, the new worktree is removed again.

`add <repo> --follow <remote>/<branch>` adds the repository as a [following member](../guide/workspaces.md#share-a-repository-between-workspaces) instead: the worktree is checked out at the commit of the remote branch, such as `origin/main`, on a detached HEAD, and the submodule records `follow = <remote>/<branch>` in place of a branch. It takes no `<branch>` or `<base>`. The remote branch must exist in the repository; fetch first when it is new. Any number of workspaces can follow the same remote branch of one repository.

`<repo>` can be the URL of a repository you have no clone of yet. A value that is not a folder and looks like a URL, such as `https://host/team/billing.git`, `ssh://host/billing` or `git@host:team/billing.git`, is cloned first, then added as above. The clone goes to `--clone-to <dir>` when given, else to `<root>/<name>`, where `<name>` is the last part of the URL without `.git` and the root is `gitmaster.clone.root`, else `~/src`. The folder must not exist. `add` prints `cloned <url> into <dir>` on the standard error when the clone is done. The clone is left on a detached HEAD, so its default branch is free for the member. When the clone fails, nothing is created and the exit status is `1`; when the clone succeeds and adding the member fails, the clone stays and the message names it.

### Remove a member

`remove-member <member>` removes the member `<member>`, its folder name in the workspace, and prints the member's former path.

1. The member's worktree is removed from its repository. The branch and its commits stay there.
2. The member is taken out of the workspace's `.gitmodules`, index and configuration, and the workspace no longer lists itself in the member's repository.
3. The workspace's repository commits the removal, `Remove <member>`.

It refuses a member that contains the current directory, even with `--force`. It refuses a member with staged, unstaged or untracked files, or on a detached `HEAD` that holds commits no local or remote branch has, and says which; `--force` removes it anyway, with what it discards. A member whose folder is gone is pruned from its repository's worktree records and removed from the workspace. A member whose repository is gone while its folder is there is refused, even with `--force`. When the commit fails, the removal stays staged, the message says how to commit it, and the exit status is `1`.

### Update a workspace

`update` fetches each repository the members belong to, once, from every remote, then moves each member to its target when that is a fast-forward and the member has no staged, unstaged or untracked files. The target of a member on a branch is the branch's upstream; the target of a following member is the remote branch it follows. The move is `git merge --ff-only` in both cases. Nothing else is done: no merge commit, rebase, stash or push, and no combination is recorded. See [Update every member](../guide/workspaces.md#update-every-member).

It prints one line per member, in the order of `.gitmodules`. A `tsv` line (the default) holds, separated by tabs, the member, the result and its detail:

| Result | Detail |
|---|---|
| `updated` | The old and the new commit, `<old>..<new>`. |
| `up-to-date` | The commit the member is on. |
| `skipped` | Why: `no upstream`, `changes`, `diverged`, `not on its branch` or `missing`. |
| `failed` | Git's message. |

`--format json` prints one line with a JSON array that has an object per member: `member`, `result`, `from`, `to` and `reason`. A skipped member is not a failure: the exit status is `0` unless a fetch or a move failed, then `1` after the last line.

### Change what a member follows

`start-branch <member> <branch>` creates `<branch>` in a following member, at the commit the member is on, and checks it out there; the files changed in the member stay changed, on the branch. The member becomes a member on `<branch>`: the workspace's `.gitmodules` records the branch in place of what it followed, and the workspace's repository commits the change, `Start <branch> in <member>`. It refuses a member that does not follow, and a branch that exists in the repository already.

`follow <member> <remote>/<branch>` makes a member follow the remote branch: the member is checked out at its commit, on a detached HEAD, `.gitmodules` records `follow = <remote>/<branch>` in place of a branch, and the workspace's repository commits the change, `Follow <remote>/<branch> in <member>`. The branch the member was on stays in the repository. It refuses a member with staged, unstaged or untracked files, and a remote branch the repository does not have. It does not fetch: run `update` afterwards to bring the member to the newest commit.

Both print the member's path.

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
| Branch | The branch checked out in the member; `(follows <remote>/<branch>)` for a following member; `(detached)` for a member that should be on a branch and is not. |
| Changes | `dirty` when the member has staged, unstaged or untracked files, else `clean`. |
| New commits | How many commits the member's `HEAD` has that the commit recorded in the workspace does not. |
| Repository | The path of the main checkout the member belongs to. |

`--format json` prints one line with a JSON array that has an object per member: `member`, `branch` (`null` when detached), `detached`, `follow` (the remote branch it follows, `null` for a member on a branch), `dirty`, `new_commits`, `recorded`, `head` and `repo`.

A member whose folder is gone prints `(missing)` as its branch, and the command exits `1` after the last line.

### Remove a workspace

`remove <name>` removes every member's worktree from its repository, then the workspace folder, and prints the folder's path. The branches stay in the repositories.

- It refuses a workspace that contains the current directory. `--force` does not lift that.
- It refuses when a member has staged, unstaged or untracked files, when a member is on a detached `HEAD` that holds commits no local or remote branch has, or when the workspace's repository has changes other than the commits its members point to. It says which, and removes nothing. `--force` removes it anyway, with what it discards.
- A member whose folder is gone is pruned from its repository's worktree records.
- It refuses a workspace whose member's repository is gone, even with `--force`, because Git cannot remove that member's worktree.
- Members are removed one at a time. When one fails, the ones before it stay removed, the message says which failed, and the workspace folder is kept.

## Terminal companion

```sh
gitmaster tui [PATH]
```

Runs GitMaster in the terminal, for reading, staging and committing changes, and for fetching, pulling and pushing the branch. With no path it works on the repository that contains the current directory; a path is resolved as for the app. It opens no window and needs no display. It runs until you press `q`, then restores the terminal. See [Terminal companion](../guide/terminal-companion.md).

The exit status is `0` after you quit, `1` when the repository cannot be opened or the terminal cannot be used (standard input or output is not a terminal), and `2` for a wrong command line.
