# Contributing to Ruststrap

1. Fork the repository and create a branch for your change.
2. Make sure these pass:
   ```powershell
   cargo fmt --check
   cargo clippy --all-targets -- -D warnings
   cargo test
   ```
3. Open a pull request that says what changed and why.

Tests that talk to Roblox's CDN, Discord or the NVIDIA driver are marked `#[ignore]`. Run them
with `cargo test -- --ignored` when you change that part of the code.

## Looking at a window without installing

Debug builds can open any window directly:

```powershell
$env:RUSTSTRAP_PREVIEW = "settings"        # or menu, installer, bootstrapper
$env:RUSTSTRAP_PREVIEW_PAGE = "Performance" # settings page to open
$env:RUSTSTRAP_PREVIEW_STEP = "options"     # installer step: options or done
$env:RUSTSTRAP_PREVIEW_LANG = "de"          # pl, de, es, fr, pt-BR, ru
cargo run
```

## Translations

Every piece of UI text is looked up by its English wording in `assets/i18n/<language>.json`.
To fix a translation, edit the value. To add text to the UI, wrap it in `tr("...")` (most
theme helpers already do) and add the English text as a key to each language file.
