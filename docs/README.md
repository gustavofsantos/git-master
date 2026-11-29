# Documentation authoring guide

This directory is the **official GitMaster documentation**. It is the source of the documentation website: `tools/docsite` turns every page here into a static site (see [The site](#the-site)). This file and `sections.toml` are the only files in `docs/` that are not published as pages.

## What the docs describe

`docs/` describes the product **as it works today**, in the present tense. Every sentence is something you can do in the current version. A feature that is planned, hidden, deprecated or removed is not in the docs: it is not described, not marked and not hinted at.

1. To change behavior, change the code, then change the page.
2. A page is added or extended in the same change that makes the feature work.
3. A feature that is removed is removed from the pages in the same change.

The docs never contain history, dates, slice names (`WF3`, `N4`), decision numbers (`D75`), "currently", "for now", "not yet" or "in a future version". Why a choice was made lives in [`design/decisions.md`](../design/decisions.md); in what order the work happens lives in [`design/roadmap.md`](../design/roadmap.md).

The window, the terminal companion and the command line drive the same engine, so an operation behaves the same way in each. A page says where an operation is available. When a front end does not offer an operation, the page names the front end that does, and does not apologize for the gap.

## Audience

The pages are for people who use GitMaster, and they are published at docs.gitmaster.dev. They say what the app does and how to use it. They do not explain how it is built: no architecture, crates, engine, registries, caches, threads, data structures or decision numbers. A detail of the implementation is noise for the reader and hides what they came to find. Mention how something works inside only when a user has to act on it, such as the folder where data is kept or the program Git needs. Design rationale and implementation notes live in [`design/`](../design/).

## Layout

| Directory | Content |
|---|---|
| `getting-started/` | Install, first run |
| `concepts/` | Principles, trust model |
| `guide/` | One page per area of the app |
| `reference/` | Keyboard shortcuts, configuration, command line |

`index.md` is the landing page. `sections.toml` gives the title and order of each directory.

## Page format

Every page starts with this front matter and nothing else before it:

```yaml
---
title: Working Copy
description: One sentence that says what the page covers.
status: implemented
order: 10
---
```

| Field | Rule |
|---|---|
| `title` | Short, sentence case. The site renders it as the page heading, so the body has **no H1**. |
| `description` | One sentence, used for search and link previews. |
| `status` | Always `implemented`. |
| `order` | Integer. Pages in a directory sort by `order`, then by title. |

Body rules:

- Start with a short lead paragraph, then `##` sections. Do not skip heading levels.
- Address the reader as "you". Short sentences, imperative for steps ("Open the palette").
- Write UI labels exactly as the app shows them, in **bold**: **Stage Chunk**.
- Keyboard shortcuts in code style: `Ctrl+K`. When the macOS key differs, add it once in parentheses: `Ctrl+K` (`⌘K` on macOS). The reference page [`reference/keyboard-shortcuts.md`](reference/keyboard-shortcuts.md) is the full table.
- Links to other pages are relative and keep the `.md` extension: `[Worktrees](worktrees.md)`, `[CLI](../reference/cli.md)`.
- Every code block has a language tag (`lua`, `sh`, `ini`, `json`, `text`).
- Callouts are blockquotes that start with a bold label: `> **Note.**`, `> **Warning.**`. Do not use other markup.
- American English. No emoji. No marketing language.
- Never name proprietary products (other Git clients, IDEs, hosted services) in the docs. Open source projects and libraries may be named.
- Do not describe behavior the app does not have. When you cannot run it to check, read the code.

## Checking the pages

```sh
make docs   # check the pages against the rules in this guide (the CI runs it)
```

## The site

`tools/docsite` is a small Rust program (its own Cargo workspace; it is not part of the app). It reads `docs/` and writes a static website that can be deployed anywhere: plain HTML, CSS and JavaScript, with relative links, no external requests and no server-side rewrites. It also opens straight from disk.

```sh
make docs-site                       # writes build/site
python3 -m http.server -d build/site # preview at http://localhost:8000
```

The program has three commands (`cargo run --manifest-path tools/docsite/Cargo.toml -- help`):

| Command | What it does |
|---|---|
| `docsite check [--strict]` | Enforces the rules of this guide. Errors: bad or missing front matter, status that disagrees with the markers, a planned page that does not start with its marker, an H1, a skipped heading level, a code block without a language, a link that does not resolve (page or heading), an absolute link. Warnings: history words and decision numbers in the prose, repeated `order`. `--strict` fails on warnings too. |
| `docsite status` | Lists every page with its status and the number of `Planned` markers. |
| `docsite build [--out DIR] [--base-url URL] [--version LABEL]` | Checks, then writes the site (default `build/site`). `--base-url` adds canonical links, `sitemap.xml` and `robots.txt`; leave it out for a site that may live at any URL. `--version` is shown in the footer. It refuses to replace a directory it did not write. |

What the site has: a sidebar built from `sections.toml` and each page's `order`, an "On this page" outline, previous and next links, search over all pages (press `/`), light and dark themes that follow the system and can be switched, syntax highlighting, copy buttons on code blocks, a status badge on each page that is not fully available, and an **Availability** page that lists every `Planned` marker by page. Pages are written to `build/site` with the same path as the source and an `.html` extension: `docs/guide/branches.md` becomes `guide/branches.html`.

Images and other files under `docs/` (anything that is not Markdown) are copied to the site at the same path. Link to them with a relative path.
