## Contributing to Ruststrap

1. Fork the repository and create a branch for your change.
2. Make sure `cargo clippy --all-targets -- -D warnings` and `cargo test` pass.
3. Open a pull request describing what changed and why.

Tests that talk to Roblox's real CDN are marked `#[ignore]`; run them with
`cargo test -- --ignored` when you touch downloading, extraction or deployment code.

To look at a window without installing anything (debug builds only):

```powershell
$env:RUSTSTRAP_PREVIEW = "settings"   # or "installer" / "bootstrapper"
$env:RUSTSTRAP_PREVIEW_PAGE = "Performance"
cargo run
```
