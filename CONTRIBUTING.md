# Contributing to GitMaster

Thank you for helping. GitMaster is a native Rust and GPUI desktop app, and the only external program it needs at run time is `git`.

## Build and test

- Run `scripts/setup-dev.sh` once on a new machine. It installs the Rust toolchain from `rust-toolchain.toml` and the Linux development packages. The packages are listed under [Toolchain pitfalls](#toolchain-pitfalls).
- `make build` builds the app, and `make run` starts it on a repository.
- `make check` runs lint, audit, the documentation checks and the tests. Run it before you open a pull request. CI runs the same checks.

## Behavior is documented in `docs/`

The documentation in `docs/` describes the product as it works today. A change that alters behavior updates the page in the same change. Read `docs/README.md` for the authoring rules. How the app is built, and the rules every change must keep, are in [`ARCHITECTURE.md`](ARCHITECTURE.md). Working rules for the repository are in [`AGENTS.md`](AGENTS.md).

## Toolchain pitfalls

- **Linux packages.** Building needs `build-essential pkg-config libxcb1-dev libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libfontconfig-dev`. Running the window headless also needs `xvfb xdotool scrot imagemagick mesa-vulkan-drivers` (lavapipe). `scripts/setup-dev.sh` installs both sets.
- **`PATH`.** A distro `rustc` earlier on `PATH` than `~/.cargo/bin` breaks the build (E0514, clippy failing in dependencies). Put `~/.cargo/bin` first. A container may ship a `rustc` older than `rust-toolchain.toml` asks for: run `rustup update stable`. GPUI Kit needs Rust 1.100 or later (`std::mem::DropGuard`); an older stable fails with E0658 `drop_guard`.
- **macOS.** GPUI Kit builds GPUI with the `runtime_shaders` feature, so the Command Line Tools are enough; no full Xcode.
- **Lints.** Clippy pedantic is on for the workspace. Fix the warning instead of adding an `allow`; when a `match` grows past the line limit, move an arm into a method.

### Disk use of the build

A debug build of this workspace takes several GB, and every worktree has its own `target/`.

- `[profile.dev]` keeps line tables only, and dependencies build without debug info. Set `CARGO_PROFILE_DEV_DEBUG=2` for a session that needs a debugger to see locals.
- Share one target directory across worktrees: `export CARGO_TARGET_DIR=$HOME/.cache/gitmaster-target` in your shell profile. `make` honours it. Do not set it in the repository.
- `make sizes` lists each worktree's build output; `make prune` drops the incremental caches. Remove a worktree's `target/` with the worktree.
- Build `--release` only to look at the window or to measure; `cargo check` and `cargo clippy` need no object code.

### GPUI practice

- Virtualize every long list with `uniform_list`, and judge speed in a release build: the debug build looks slow.
- A malformed `KeyBinding` string panics at startup. After changing bindings, run the binary for a few seconds.
- `on_blur` fires only when focus moves to another focusable element; a click on a button leaves focus where it was. Commit pending text fields explicitly before tab changes and actions.
- A fixed-width column in a flex row can still shrink: pin `min_w` and `max_w` as well.
- Choose fonts from the installed families with a fallback; naming a font that is not installed gives a proportional font for code.
- A window started from a desktop launcher has no shell `PATH`; the app reads the login shell's environment once and gives it to every `git` process, since hooks call other tools.

### Testing pitfalls

- A fake `git` written as a shell script must `exec` its last command; otherwise a child outlives the kill and keeps the pipe open.
- A test that something is never reached needs a witness (a call that must not be recorded, a file that must not exist), not only an end status.

## Commits and pull requests

- Use conventional commit messages: `feat:`, `fix:`, `test:`, `docs:`, `build:`, `refactor:`, `ci:` or `chore:`.
- Keep each commit to one logical change.
- Describe the problem and why the change solves it in the pull request.

## License of contributions

GitMaster is licensed under the Apache License 2.0 (see [`LICENSE`](LICENSE)). Unless you state otherwise, any contribution you submit for inclusion in the work is licensed under the same terms, as set out in section 5 of the license.

## Reporting bugs

Open an issue on GitHub and use the bug report template. Include the output of `gitmaster --version`, your operating system and desktop (X11 or Wayland), the output of `git --version`, the steps to reproduce, what you expected and what happened. If the bug involves a Git operation, attach the Git command log.

For security issues, do not open a public issue. Follow [`SECURITY.md`](SECURITY.md).
