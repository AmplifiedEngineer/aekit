# aekit

aekit is the UI library for the AE terminal tools. It holds the color roles and themes they share, the ratatui widgets they draw with, the charts, the Markdown renderer and the inline image cache, so each tool looks and behaves the same.

```toml
aekit = { git = "https://github.com/AmplifiedEngineer/aekit", tag = "v0.6.0" }
```

## Features

| Feature | What it adds | Default |
|---|---|---|
| `tui` | The `aekit::tui` module: widgets, charts, glyphs and color helpers on ratatui. | yes |
| `crossterm` | The crossterm backend of ratatui and `aekit::tui::keys`. Implies `tui`. | yes |
| `markdown` | `aekit::tui::markdown`, Markdown cut into styled rows. Implies `tui`. | no |
| `mermaid` | Mermaid fences in Markdown drawn as text charts. Implies `markdown`. | no |
| `images` | `aekit::tui::images`, a picker and a cache for inline images. Implies `tui`. | no |
| `clipboard` | `aekit::clipboard`, which copies text locally, over SSH and in tmux. | no |

The neutral modules need no feature and never depend on ratatui: `theme`, `a11y`, `highlight`, `fmt`, `mailbox`, `text`, `selection`, `notify`, `pace`, `type_ahead`, and on Unix `completion` and `paste`. With `--no-default-features` the crate pulls no ratatui at all.

`aekit::tui::ratatui` is a re-export of ratatui, so a tool can use it without pinning its own version.

## Theme and colors

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/themes-dark.svg">
  <img alt="The main color roles of the six themes" src="docs/images/themes-light.svg">
</picture>

A `Theme` makes a `Palette` of color roles for a `ColorDepth`. `PaletteExt` turns a role into a ratatui color.

```rust
use aekit::theme::{ColorDepth, Theme};
use aekit::tui::PaletteExt;
use aekit::tui::ratatui::style::Style;

let depth = ColorDepth::detect(std::env::var("COLORTERM").ok().as_deref(), std::env::var("TERM").ok().as_deref());
let palette = Theme::Standard.palette(depth);
let accent = Style::default().fg(palette.color(palette.hi));
```

The themes are `default`, `spectrum`, `safe`, `dark`, `light`, `contrast` and `mono`.

Every full color theme meets WCAG 2.2 level AA: 4.5:1 for text (SC 1.4.3) and 3:1 for chart colors (SC 1.4.11). The `contrast` theme meets level AAA for text, 7:1 on the screen, on a window and on a panel (SC 1.4.6). Non-text contrast has no AAA level, so its chart colors stay at 3:1. With 16 colors it keeps the colors of the terminal, like `dark`, and so makes no contrast promise. `aekit::a11y::meets` checks a pair of colors against either level.

`light` draws white panels on a gray page and paints its own ground. With 16 colors it keeps the colors of the terminal, like `dark`.

Use `usage_ink` for a fill and `usage_text_ink` for a figure: a bright yellow reads well as a bar and badly as text. Paint a panel with `panel`, and a dotted fill over `wash_of` when it gives a color.

## Widgets

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/panel-dark.svg">
  <img alt="A panel with a window over it and key hints" src="docs/images/panel-light.svg">
</picture>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/progress-dark.svg">
  <img alt="Progress bars that turn from calm to alarming" src="docs/images/progress-light.svg">
</picture>

`Panel`, `KeyHints`, `Progress`, `Window` and `checklist` live in `aekit::tui::widgets`. With the `crossterm` feature it also has three that take keys: `Input`, a text field with several lines and recall, `Picker`, a list that narrows as the user types (a `PickerRow` adds a colored state and a right-hand column), and `DiffView`, a diff that scrolls and can be searched.

```rust
use aekit::tui::widgets::{Fill, KeyHints, Panel, Progress};

let block = Panel::new("Usage").focused(true).block(&palette, area);
let bar = Progress::new(0.62).width(40).fill(Fill::ByLevel).line(&palette);
let hints = KeyHints::new(&[("q", "quit")]).line(&palette);
```

```rust
use aekit::tui::widgets::{Picker, PickerAction};

let mut picker = Picker::new("Sessions").item(7, "fix the build", "main branch");
picker.render(frame, frame.area(), &palette);
if let PickerAction::Chosen(id) = picker.handle_key(key) {
    resume(*id);
}
```

## Terminal

`aekit::tui::terminal` takes the terminal over and gives it back. `TerminalGuard` restores it on exit and on an error, `install_panic_hook` restores it before a panic prints, and `FrameWriter` sends each frame as one update.

Run the UI through `run_until` and send it a message on `SIGHUP` and `SIGTERM`. crossterm 0.29 loops forever when its terminal closes, and `run_until` lets the process exit anyway.

## Charts

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/bar-chart-dark.svg">
  <img alt="A stacked bar chart with today marked" src="docs/images/bar-chart-light.svg">
</picture>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/burn-up-dark.svg">
  <img alt="A burn-up chart with a limit and thresholds" src="docs/images/burn-up-light.svg">
</picture>

`BarChart` and `BurnUp` in `aekit::tui::charts` draw into the area of a panel through `Widget` on a reference.

```rust
use aekit::tui::charts::{BarChart, BarPoint};

let points = [BarPoint::new(4.0).stack(0, 0, 2.5).stack(1, 1, 1.5)];
let chart = BarChart::new(&points).stacked(true).palette(palette);
frame.render_widget(&chart, area);
```

## Markdown

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/markdown-dark.svg">
  <img alt="Markdown rows with a highlighted code block" src="docs/images/markdown-light.svg">
</picture>

With the `markdown` feature, `rows` cuts Markdown into rows of styled pieces that fit a width, and `style` gives each piece its look.

```rust
use aekit::tui::markdown::{rows, style};

for row in rows("# Title\n\nSome **bold** text.", 80) {
    for (kind, text) in row {
        let look = style(kind, &palette);
    }
}
```

## Images

With the `images` feature, an `ImageCache` prepares base64 images once and draws them with half blocks or the graphics protocol the terminal supports.

```rust
use aekit::tui::images::{ImageCache, Picker};

let mut cache = ImageCache::new(Picker::query());
```

`Picker::query` reads the terminal answer from the input, so call it in raw mode before the event loop. `Picker::halfblocks` never asks the terminal.

## Safety

These rules are always on and have no switch. Highlighted and Markdown text has control characters, escape sequences and bidirectional format characters removed, so text from a model or a file cannot move the cursor or reorder the line. Images over 8192 pixels on a side, or that need more than 128 MB to decode, are refused.

## Examples

`cargo run --example panel --all-features` and `cargo run --example charts --all-features` print a panel and two charts to stdout, with no terminal needed. `cargo bench --bench render --features markdown` times the hot paths.

The pictures in this file are drawn from the real widgets in the `dark` and `light` themes. Run `cargo run --example screenshots --all-features` to draw them again, and `cargo test --examples --all-features` fails when a picture is out of date.

## License

Apache-2.0.
