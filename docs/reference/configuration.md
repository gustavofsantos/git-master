---
title: Configuration
description: Where GitMaster keeps its data, the settings and Git configuration keys it reads, the environment variables it uses, and the settings dialog.
status: partial
order: 20
---

GitMaster keeps little configuration of its own. Git options and app preferences both live in Git's configuration files, as `gitmaster.*` keys, so they can be tracked with your dotfiles and overridden per repository. State about a repository stays in that repository's Git directory. GitMaster never writes into the working tree of a repository.

## Where GitMaster stores data

GitMaster keeps its files in two places: your user data directory and the Git directory of each repository. Its settings are in Git's configuration files. Nothing is written into a repository's working tree, so no `.gitignore` entry is needed and no file appears as changed.

### User data directory

| Path | What it holds | Status |
|---|---|---|
| `~/.local/share/gitmaster/recent.json` | The recently opened repositories, newest first, up to 10. |  |

A repository whose folder no longer exists is dropped from the recent list.

### Inside each repository

GitMaster keeps its snapshots as private refs in the repository's Git directory. In a linked worktree, that is the common directory shared by all worktrees of the repository, so every worktree sees the same refs. To find it, run `git rev-parse --git-common-dir`.

| Path | What it holds | Status |
|---|---|---|
| `refs/gitmaster/` (private refs in `.git`) | Snapshots of file moves. These refs are not branches, so `git branch` does not list them. | |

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

| Key | Scope | Default | Used for | Status |
|---|---|---|---|---|
| `gitmaster-open.<extension>.command` | Any | Not set | The program the [terminal companion](../guide/terminal-companion.md#diff-file-and-blame) opens files ending in `.<extension>` with, in place of your editor, such as `pln` for `csv`. The extension is matched without regard to case. The path of the file is the last argument; no line number is passed. The command is split into words and is never passed to a shell. An empty value removes what a lower layer set. | |
| `merge.conflictStyle` | Any | `zdiff3` | The style of the conflict markers the conflict resolver shows. | Planned |
| `gitmaster.worktree.root` | Any | `../<repo>-<branch>` | The base folder for new worktrees. `gitmaster worktree add` reads it; see [Command line](cli.md#create-a-worktree). The worktree dialog does not read it yet. | Planned |
| `gitmaster.worktree.include` | Any | `symlink` | How `gitmaster worktree add` brings the paths of `.worktreeinclude` into a new worktree: `symlink`, `reflink` or `none`. See [Command line](cli.md#share-ignored-files-worktreeinclude). | |
| `gitmaster.workspace.root` | Any | `~/workspaces` | The base folder for new [workspaces](../guide/workspaces.md). | Planned |
| `gitmaster.clone.root` | Any | `~/src` | The base folder of a repository cloned from a URL to be added to a workspace, as `<root>/<name>`. See [Workspaces](../guide/workspaces.md#add-a-repository-from-a-url). | |

## Environment variables

| Variable | Values | Effect |
|---|---|---|
| `GITMASTER_THEME` | `dark`, `light`, `system` | Sets the theme when the app starts. The value is not case sensitive. When it is unset, or set to any other value, the theme is `system`, which follows the appearance of your operating system. |
| `SHELL` | Path to a shell | The shell that GitMaster asks for the PATH. See below. |
| `XDG_CONFIG_HOME` | Absolute path | The base of the user config directory. Defaults to `~/.config`. A relative or empty value is ignored. |
| `XDG_DATA_HOME` | Absolute path | The base of the user data directory. Defaults to `~/.local/share`. A relative or empty value is ignored. |
| `HOME` | Absolute path | The base of the default folders when the XDG variables are not set. The same folders are used on macOS and Linux. |
| `GITMASTER_ENABLE_CONFLICT_RESOLVER` | `1`, `0`, or unset | Turns the conflict resolver preview feature on or off. See [Preview features](#preview-features). |

### Login-shell PATH

A window opened from a desktop launcher, the Finder or the Dock starts with a minimal PATH. Git and the tools your shell profile adds, such as Homebrew's, may then not be found. To avoid this, GitMaster reads the PATH of your login shell once, in the background, when the app starts:

1. GitMaster runs the shell named by `SHELL` as a login, interactive shell that prints its environment.
2. It waits up to 10 seconds. A shell that takes longer is stopped.
3. If the shell prints a PATH, Git and the other programs GitMaster starts after that point run with it, such as the file watcher.

Programs started before the PATH is read use the PATH the app started with. If `SHELL` is not set, the shell does not answer in time, or it prints no PATH, GitMaster keeps the PATH it started with. GitMaster does not change its own environment variables to do this.

## Preview features

Some areas are finished in the code but not yet part of the release. A preview feature is hidden in the release build. Each one has its own environment variable, which turns it on or off when GitMaster starts:

| Variable | Feature | What it shows |
|---|---|---|
| `GITMASTER_ENABLE_CONFLICT_RESOLVER` | Conflict resolver | The conflict resolver, which resolves a file's conflicts by hand. See [Conflicts](../guide/conflicts.md). |

The name of the variable is the id of the feature in capitals, with `-` replaced by `_`.

### Values

| Value | Effect |
|---|---|
| `1`, `true`, `on` or `yes` | The feature is on. |
| `0`, `false`, `off` or `no` | The feature is off. |
| Unset, or empty | The default of the build applies. |

The value is not case sensitive, and spaces around it are ignored. A value that is not in this table prints a warning on stderr, and the default of the build applies. A variable that starts with `GITMASTER_ENABLE_` and names no feature prints a warning and has no effect. Each variable changes only its own feature.

### Build defaults

A release build has every preview feature off. A build made with `make build`, `make run` or `make install` has every preview feature on. The variables override these defaults.

### Examples

Turn the conflict resolver on in the release build:

```sh
GITMASTER_ENABLE_CONFLICT_RESOLVER=1 gitmaster
```

Turn the conflict resolver off in your own build, to see what users get:

```sh
GITMASTER_ENABLE_CONFLICT_RESOLVER=0 gitmaster
```

Check which preview features are on with `gitmaster --version`. When one or more are on, it prints a second line, `preview features:`, followed by their ids, such as `preview features: conflict-resolver`. See [Command line](cli.md#open-a-repository).

## Settings dialog

> **Planned.** The settings dialog is not available in the app yet.

Open the settings dialog with `Ctrl+,` (`⌘,` on macOS), with **Open Settings** in the command palette, or with the gear button at the bottom of the window. The dialog is centered over the window, and the rest of the window is dimmed. Close it with `Esc`, a click outside it, or its close button. The categories are on the left, and the form for the selected category is on the right.

Changes apply as you make them, and there is no **Save** button. A value is saved when you change it, and a text field is saved when it loses focus. A value that is not valid is flagged inline and is not saved. Each change goes to the right place:

- Git options go to Git's configuration. The scope selector sets where they go: **Global** writes to `~/.gitconfig`, and **This Repository** writes to `.git/config`.
- App preferences go to `~/.gitconfig` as `gitmaster.*` keys, whatever the scope selector says.
- Nothing is written to the working tree.

### General

| Field | What it does |
|---|---|
| **Appearance** | Sets the theme to **System**, **Dark** or **Light**. |
| **Typography** | Sets the font families for the interface and for code. Each choice shows a preview. |
| **Recent Repositories** | Lists the recently opened repositories. You can remove one entry or clear the list. |
| **File Watcher** | Sets the maximum number of directories the file watcher follows, and shows whether it has fallen back to refreshing on focus. |

### Git & Identity

| Field | What it does |
|---|---|
| **Scope Selector** | Chooses **Global** or **This Repository** for the fields below. |
| **Author Details** | Sets `user.name` and `user.email`. |
| **Default Branch** | Sets `init.defaultBranch`, the name for new branches and new repositories. |
| **Signing** | Shows whether commits are signed (`commit.gpgSign`) and which GPG or SSH key signs them. |

### Worktrees

| Field | What it does |
|---|---|
| **Default Location** | Sets the base folder for new worktrees (`gitmaster.worktree.root`). The default is `../<repo>-<branch>`. |
| **Safety Rules** | Shows the rules for removing worktrees that have unpushed commits, uncommitted changes or a lock. See [Worktrees](../guide/worktrees.md). |

### Diff & Files

| Field | What it does |
|---|---|
| **Algorithm** | Chooses the diff algorithm: `histogram` (the default), `myers` or `patience`. |
| **Context** | Sets the number of context lines around each hunk (`diff.context`). |
| **Display Options** | Ignores whitespace changes by default (`ignore-space-change`), and turns line wrap on or off. |

### Conflict Resolver

| Field | What it does |
|---|---|
| **Conflict Style** | Sets `merge.conflictStyle`, the style of the conflict markers. The default is `zdiff3`. |
| **Git rerere** | Turns the reuse of recorded conflict resolutions on or off. See [Conflicts](../guide/conflicts.md). |
