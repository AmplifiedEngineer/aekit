# ADR-0001: One UI crate, split by frontend

- **Status:** Accepted
- **Date created:** 2026-12-29
- **Date modified:** 2026-12-29

## Context

This crate, tagged as `ae-tui` at `v0.1.0`, holds the color themes and contrast checks of the AE terminal tools. Two tools use it: the aetop dashboard and the playbook CLI. The GitHub repo is already named `aekit`, and the package takes that name in `v0.2.0`.

The rest of the UI is still private to aetop, under `crates/aetop/src/tui/`: window frames, key hints, progress bars, charts, Markdown, code highlighting and images. A second tool would have to copy it. aetop has four progress bar functions of its own (`fmt.rs`, `panels.rs` and two in `budget.rs`).

Each tool also pins its own `ratatui`. The `README.md` tells them to match this crate's version by hand, because `ratatui` types cross the crate boundary.

Web and desktop (GPUI) tools may follow. The theme cannot serve them today: `Ink::Named` in `src/theme.rs` holds a `ratatui` color, so every user of the palette builds a terminal library.

## Decision Drivers

- aetop, playbook and later tools should share one look and one implementation.
- A tool should list one dependency for its terminal UI.
- aetop must draw exactly what it draws today. Its whole-screen tests in `snapshots.rs` prove it.
- A Web or GPUI tool must be able to use the palette without building `ratatui`.
- One person maintains three repos, so each extra package to version has a cost.

## Considered Alternatives

### Keep the crate to themes only (effort: S)
- Status quo. Each tool builds its own widgets on the shared palette.
- Trade-offs: no work now and a small crate. Every new tool copies aetop's UI, and the copies drift.

### One crate with modules per frontend (effort: L)
- Neutral modules (`theme`, `a11y`, `highlight`, `fmt`, `mailbox`) always build. A `tui` module, behind a feature that is on by default, holds everything that needs `ratatui`. `web` and `gpui` can be added beside it.
- Trade-offs: one version and one import. The boundary is a convention, so CI has to check it. All frontends share one release.

### A workspace of crates behind a facade (effort: XL)
- `aekit-core`, `aekit-tui` and later crates, re-exported by `aekit`.
- Trade-offs: the compiler enforces the boundary, and each part can be released alone. It needs several manifests and versions kept in step, for two consumers.

### A separate crate per frontend (effort: XL)
- An independent terminal library now, and separate Web and GPUI libraries later.
- Trade-offs: each stays small. The shared palette needs a further crate, and tools have to match versions across them, which is today's problem again.

## Decision

Use one crate with modules per frontend.

1. **Boundary.** A neutral module never imports from `tui`. CI builds the crate with no features and fails if `ratatui` is in the dependency tree. `Ink::Named` gets a color type of our own, and `tui` converts it.
2. **Growth.** `web` and `gpui` get a module and a feature when a real tool needs them. Code moves from `tui` to the neutral side when a second frontend uses it.
3. **Re-exports.** `ratatui` is the only third-party crate re-exported, as `aekit::tui::ratatui`, because its types are in the public API. The Markdown, chart, image and base64 crates stay private. The `ratatui-image` types are wrapped.
4. **Components.** They implement ratatui's `Widget` or `StatefulWidget`, take plain data and caller formatters, and know nothing about a tool's own data.
5. **Always-on limits.** A tool cannot turn off the removal of escape sequences from text or the limits on image decoding.
6. **Versions.** Before 1.0, a breaking change raises the minor version. A `ratatui` upgrade that breaks its API counts as one. Dependencies use caret ranges with a committed `Cargo.lock`.

Why not the others:

- **Themes only:** the copying it causes is the problem to solve.
- **Workspace behind a facade:** its release work buys nothing with two consumers. `aekit` can become a facade later and keep its public paths.
- **A crate per frontend:** it brings back version matching between tools.

## Consequences

- A tool gets themes, widgets, charts and `ratatui` from one dependency. aetop moves first. Playbook takes the new name now and the library later.
- Tools depend on `aekit` by git tag, because it is not on crates.io. A breaking change reaches a tool when it moves to a new tag.
- Breaking `ratatui` releases reach every tool as a new `aekit` minor version. A tool cannot upgrade `ratatui` alone.
- Moving the color conversion out of the palette breaks callers: code that calls `palette.color(..)` has to import a trait from `tui`.
- Cargo features add build combinations, so CI checks each feature alone.
- The `web` and `gpui` split is untested until one exists. The neutral modules may need changes then.
- Tools pinned to `v0.1.0` reach it through GitHub's redirect from the old repo name. A new repo named `ae-tui` would break them.
- `v0.2.0` holds only the rename. The library arrives in `v0.3.0`, once aetop's snapshots pass on it.

## Architecture Diagrams

Current state:

```mermaid
flowchart LR
    aetop["aetop: widgets, charts, Markdown, images"] --> themes["ae-tui v0.1.0: theme, a11y"]
    playbook["playbook CLI"] --> themes
    aetop --> ratatui
    playbook --> ratatui
    themes --> ratatui
```

Proposed state, with later parts dashed:

```mermaid
flowchart LR
    aetop["aetop: panels and data"] --> tui
    playbook["playbook CLI"] --> tui
    subgraph aekit
        tui["tui: widgets, charts, Markdown, images, keys"] --> neutral["neutral: theme, a11y, highlight, fmt, mailbox"]
        web["web"] -.-> neutral
        gpui["gpui"] -.-> neutral
    end
    tui --> ratatui
```
