# Coldfox

Coldfox is a desktop web browser with its own look and feel: a smooth interface
and an icy-blue default theme. It is built for privacy and speed. Coldfox
itself never collects or sends anything about you. Private windows leave
nothing behind, and normal windows keep your history, bookmarks and settings
on your own PC.

Built with Rust and [Tauri](https://tauri.app); pages are rendered by Microsoft
WebView2. Windows 11 only for now.

## Develop

```
pnpm install
pnpm tauri dev
```

Tests: `cargo test --manifest-path src-tauri/Cargo.toml` and `pnpm test`.

Design and plans live in `docs/superpowers/`.
