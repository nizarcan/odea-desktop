---
title: Build Odea
description: Run the current development version from source.
nav_order: 0
---

Install [rustup](https://rustup.rs/) and the [platform build tools](https://github.com/nizarcan/odea-desktop#build-from-source).
The repository pins the Rust toolchain.

```sh
git clone https://github.com/nizarcan/odea-desktop.git
cd odea-desktop
cargo run --locked --bin odea
```

[Connect to your server](getting-started.md) or [try the demo](../_reference/development.md).
For an optimized build, run `cargo build --locked --release --bin odea`.

## Downloads

Check [GitHub Releases](https://github.com/nizarcan/odea-desktop/releases)
for downloads starting with `odea-v`. Older releases install
[the previous application](../_reference/renaming.md).

## Installing the Mac preview

The preview lacks Apple notarization and a Developer ID signature. When available,
download the Odea DMG from GitHub Releases, open it and drag Odea to Applications.
Try opening the installed app once.

If macOS blocks it because the developer cannot be verified, open **System
Settings → Privacy & Security**, choose **Open Anyway** for Odea, then
confirm **Open**. Use this exception only for a download you trust.
[Apple's instructions](https://support.apple.com/en-us/102445) explain the
warning and the app-specific exception.
