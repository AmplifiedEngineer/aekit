# aekit

The look the AE terminal tools share: color roles, themes and the contrast checks that guard them.

```toml
aekit = { git = "https://github.com/AmplifiedEngineer/aekit", tag = "v0.2.0" }
```

`ratatui` types cross the crate boundary. Use the same `ratatui` version as this crate.

## Themes

`default`, `spectrum`, `safe`, `dark`, `light` and `mono`. `ColorDepth::detect` picks true color, 256 or 16 colors from `COLORTERM` and `TERM`.

`light` draws white panels on a gray page and paints its own ground. With 16 colors it keeps the colors of the terminal, like `dark`.

Use `usage_ink` for a fill and `usage_text_ink` for a figure: a bright yellow reads well as a bar and badly as text. Paint a panel with `panel`, and a dotted fill over `wash_of` when it gives a color.

## License

Apache-2.0.
