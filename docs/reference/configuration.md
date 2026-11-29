---
title: Configuration
description: Where GitMaster keeps its data, the settings and Git configuration keys it reads, and the environment variables it uses.
status: implemented
order: 20
---

GitMaster keeps little configuration of its own. Git options and app preferences both live in Git's configuration files, as `gitmaster.*` keys, so they can be tracked with your dotfiles and overridden per repository. State about a repository stays in that repository's Git directory. GitMaster never writes into the working tree of a repository.

## Where GitMaster stores data

GitMaster keeps its files in two places: your user data directory and the Git directory of each repository. Its settings are in Git's configuration files. Nothing is written into a repository's working tree, so no `.gitignore` entry is needed and no file appears as changed.

### User data directory

| Path | What it holds |
|---|---|
| `~/.local/share/gitmaster/recent.json` | The recently opened repositories, newest first, up to 10. |

A repository whose folder no longer exists is dropped from the recent list.

### Inside each repository

GitMaster keeps its snapshots as private refs in the repository's Git directory. In a linked worktree, that is the common directory shared by all worktrees of the repository, so every worktree sees the same refs. To find it, run `git rev-parse --git-common-dir`.

| Path | What it holds |
|---|---|
| `refs/gitmaster/` (private refs in `.git`) | Snapshots of file moves. These refs are not branches, so `git branch` does not list them. |

The Git command log, the list of Git commands with side effects that the **Git commands** panel shows, is kept in memory only. It keeps the last 1000 commands and is lost when the app closes.

## Preferences

GitMaster keeps its own preferences as `gitmaster.*` keys in Git's configuration. Put your base values in `~/.gitconfig`, so they are tracked with the rest of your dotfiles, and override them in one repository with `git config` or by editing its `.git/config`. Git's rules apply: the system file, then `~/.gitconfig`, then the repository's `.git/config`, then the worktree's config, and each later layer wins. `include` and `includeIf` work too, so a work repository can take a different set from a personal one.

```gitconfig
# ~/.gitconfig
[gitmaster]
	diffLayout = split
	tips = false
```

```sh
git config --global gitmaster.diffLayout split   # for every repository
git config gitmaster.lineWrap false              # for this repository only
```

When you change a preference in the app, it is written to `~/.gitconfig` (`git config --global`). Only a value that differs from the default is stored, and a value that goes back to its default is removed, so the file holds only what you chose. The app never changes a repository's `.git/config`, so an override you wrote there stays and wins. A repository's preferences are read when its window opens.

| Key | Values | Default | Meaning |
|---|---|---|---|
| `gitmaster.diffLayout` | `unified`, `split` | `unified` | The layout of the diff, set by the **Unified** or **Split** selector. The choice applies to the Working Copy diff and to the commit diff, and is the layout the [terminal companion](../guide/terminal-companion.md) starts in. |
| `gitmaster.authorPictures` | boolean | `false` | Whether author pictures are looked up on Gravatar. |
| `gitmaster.lineWrap` | boolean | `true` | Whether the [terminal companion](../guide/terminal-companion.md) wraps long lines of code: on the **File** screen and in the diffs of **Status** and **Diff**. `false` cuts them at the edge of the terminal. `Space d w` switches it for the session without changing the setting. |
| `gitmaster.images` | `auto`, `kitty`, `off` | `auto` | Whether the [terminal companion](../guide/terminal-companion.md#diff-file-and-blame) draws images. `auto` draws them in kitty and Ghostty, which it recognizes by their environment; `kitty` draws them in any terminal; `off` names them in a caption only. |
| `gitmaster.tips` | boolean | `true` | Whether the [terminal companion](../guide/terminal-companion.md#tips) shows a tip each time it starts. `false` turns the tips off. |

## Git configuration keys

GitMaster reads Git's own configuration through `git`, so Git's scope rules apply. A key set in `~/.gitconfig` applies to every repository, and a key set in `.git/config` applies to one repository only. The **Scope** column says where a key can be set: **Any** means global or repository.

| Key | Scope | Default | Used for |
|---|---|---|---|
| `gitmaster-open.<extension>.command` | Any | Not set | The program the [terminal companion](../guide/terminal-companion.md#diff-file-and-blame) opens files ending in `.<extension>` with, in place of your editor, such as `pln` for `csv`. The extension is matched without regard to case. The path of the file is the last argument; no line number is passed. The command is split into words and is never passed to a shell. An empty value removes what a lower layer set. |
| `gitmaster.worktree.root` | Any | `../<repo>-<branch>` | The base folder for new worktrees. `gitmaster worktree add` reads it; see [Command line](cli.md#create-a-worktree). The worktree dialog suggests a folder next to the repository and does not read it. |
| `gitmaster.worktree.include` | Any | `symlink` | How `gitmaster worktree add` brings the paths of `.worktreeinclude` into a new worktree: `symlink`, `reflink` or `none`. See [Command line](cli.md#share-ignored-files-worktreeinclude). |
| `gitmaster.workspace.root` | Any | `~/workspaces` | The base folder for new [workspaces](../guide/workspaces.md). |
| `gitmaster.clone.root` | Any | `~/src` | The base folder of a repository cloned from a URL to be added to a workspace, as `<root>/<name>`. See [Workspaces](../guide/workspaces.md#add-a-repository-from-a-url). |

## Environment variables

| Variable | Values | Effect |
|---|---|---|
| `GITMASTER_THEME` | `dark`, `light`, `system` | Sets the theme when the app starts. The value is not case sensitive. When it is unset, or set to any other value, the theme is `system`, which follows the appearance of your operating system. |
| `SHELL` | Path to a shell | The shell that GitMaster asks for the PATH. See below. |
| `XDG_CONFIG_HOME` | Absolute path | The base of the user config directory. Defaults to `~/.config`. A relative or empty value is ignored. |
| `XDG_DATA_HOME` | Absolute path | The base of the user data directory. Defaults to `~/.local/share`. A relative or empty value is ignored. |
| `HOME` | Absolute path | The base of the default folders when the XDG variables are not set. The same folders are used on macOS and Linux. |

### Login-shell PATH

A window opened from a desktop launcher, the Finder or the Dock starts with a minimal PATH. Git and the tools your shell profile adds, such as Homebrew's, may then not be found. To avoid this, GitMaster reads the PATH of your login shell once, in the background, when the app starts:

1. GitMaster runs the shell named by `SHELL` as a login, interactive shell that prints its environment.
2. It waits up to 10 seconds. A shell that takes longer is stopped.
3. If the shell prints a PATH, Git and the other programs GitMaster starts after that point run with it.

Programs started before the PATH is read use the PATH the app started with. If `SHELL` is not set, the shell does not answer in time, or it prints no PATH, GitMaster keeps the PATH it started with. GitMaster does not change its own environment variables to do this.
