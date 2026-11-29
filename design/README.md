# Design records

This directory is for people who build GitMaster. It is not part of the documentation website.

The product is specified in [`docs/`](../docs/README.md): the official documentation, written as the **desired state** of the product. The code converges on it. This directory holds what the docs deliberately leave out: why choices were made, how things are built, and in what order the work happens.

| File | Content |
|---|---|
| [`decisions.md`](decisions.md) | Decision log with status, open questions and implementation notes. Decisions marked Decided bind the code. |
| [`history.md`](history.md) | Features that were removed, the commit that still has their code, and the decisions behind them. |
| [`roadmap.md`](roadmap.md) | The order of the work: slices, what is done, known gaps, what comes next. |
| [`release-readiness.md`](release-readiness.md) | What the first public release needs: done, steps for the author, and open items. |
| [`architecture.md`](architecture.md) | Hexagonal architecture, engine rules, persistence, crates, risks. |
| [`screens.md`](screens.md) | Screen-level design decisions behind the user guide. |
| [`code-navigation.md`](code-navigation.md) | Engineering design for Quick Open, the viewer and text search: engines, ranking, risks (symbols removed, D163). |
| [`../DESIGN.md`](../DESIGN.md) | The design guide: palette and roles, type, spacing, components, interaction and writing rules, mockup rules. One file, for Claude Design and for anyone building a screen. |
| [`visual-identity.md`](visual-identity.md) | Palette, icon, files in `assets/icons/`. |
| [`lessons.md`](lessons.md) | Toolchain pitfalls, GPUI practice, how agents are used on this codebase. |

## Design canvas

The screens and the visual identity are drawn in a design canvas, "GitMaster: o todo": https://claude.ai/artifact/Qb4Ht2rnfEC8HueFR5Gtqx#play-15dd8cd198dd

The canvas is the source for mockups; `docs/` is the source for behavior. The canvas labels are in Portuguese: translate them in the UI.

## Old numbering

Earlier versions of the design documents were numbered `00` to `11` and written in Portuguese. They were replaced by the files above and by `docs/`. Code comments written before the change that cite a `docs/NN` file now point to the renamed file. The last commit that has the old Portuguese files is `5f88889` (`git show 5f88889:docs/10-workflows.md`).
