# GitMaster

**A fast, native Git client, joined to the tools you need to work with code.**

GitMaster shows the changes in your repository, the history and the branches, and lets you move around the code itself, from the same window or from a terminal pane.

## What you get

### A Git client that is complete and fast

Everything you do in a repository every day, without waiting for the UI.

- **Changes**: your branch against the default branch and your uncommitted files on one page, with staging per file and per chunk, and a commit composer.
- **Review the diff** file by file: mark files **Viewed**, see which commit wrote each chunk, and leave review comments on lines.
- **History** as a commit graph, with the files and diff of every commit.
- **Branches, worktrees and workspaces**, each on its own page, plus fetch, pull and push from the palette.
- **Command palette** (`Ctrl+K`, `⌘K` on macOS): every action, reachable from the keyboard.

It is native and built for speed. Long lists stay smooth, and nothing blocks while Git works.

### A workspace for working with code, not only commits

Move around the repository where you stand, without opening another tool.

- **Quick Open** to jump to any file by name.
- **Text search** with case, whole-word and regex options, grouped by file.
- **A code viewer** with the folder tree, all local and instant.

### Review with coding agents

- **Review comments** that a coding agent reads and answers from its shell with `gitmaster review`.
- **Agent reviewers**: write a reviewer for one risk of your system, and your coding agent runs it on the change and gives a verdict. Verdicts inform, they never block. The skills are in [git-master-ai](https://github.com/gustavofsantos/git-master-ai).

## Built to be trusted

- **Only needs `git`.** No account, no server, no extra tools to install.
- **Local-first.** Your code and history stay on your machine.
- **Never touches your working tree.** No config files dropped into your repositories, which matters when you cannot edit a `.gitignore`.
- **Plain Git underneath.** What you see is your repository, not a proprietary layer.

## Try it

**Install** (Linux, x86_64 and arm64):

```sh
curl -fsSL https://gitmaster.dev/install.sh | sh
```

On macOS, build from source by following [the installation guide](docs/getting-started/installation.md).

The documentation is published at [gitmaster.dev](https://gitmaster.dev).

**Open a repository:**

```sh
gitmaster gui path/to/repo
```

## Learn more

- [Documentation](docs/index.md): start here for guides and reference.
- [Installation options](docs/getting-started/installation.md), including building from source.
- [First steps](docs/getting-started/first-steps.md).
- [Principles](docs/concepts/principles.md): why GitMaster works the way it does.

## License

GitMaster is licensed under the [Apache License 2.0](LICENSE). See [`NOTICE`](NOTICE) for third-party components.

## Contributing

See [`CONTRIBUTING.md`](CONTRIBUTING.md) to build, test and send changes. Coding rules for contributors and agents are in [`AGENTS.md`](AGENTS.md).
