# aekit

The look the AE terminal tools share: color roles, themes and the contrast checks that guard them.

```toml
aekit = { git = "https://github.com/AmplifiedEngineer/aekit", tag = "v0.2.0" }
```

`ratatui` types cross the crate boundary. Use the same `ratatui` version as this crate.

## Themes

`default`, `spectrum`, `safe`, `dark`, `light` and `mono`. `ColorDepth::detect` picks true color, 256 or 16 colors from `COLORTERM` and `TERM`.

## License

Apache-2.0.
