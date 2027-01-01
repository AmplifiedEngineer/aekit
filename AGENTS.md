# aekit agent instructions

## Cargo

- If `cargo-serial` is on your `PATH`, run cargo through it, for example `cargo-serial test`. It is a local wrapper that runs one compile at a time and shares one target directory between worktrees. Without it, run `cargo` as usual.
- Run tests with `cargo test`. `cargo nextest` showed no speedup on this suite.
- Some tests need optional features. Run the suite with default features and with `--all-features`.
- Do not run cargo as a detached background process.
- Do not retry timed-out tests automatically.

## Worktrees

- Delete a worktree's own `target/` folder when its branch is merged or abandoned. First check that no cargo process runs there.
- Do not delete the shared target directory that `cargo-serial` uses. Other worktrees need it.
