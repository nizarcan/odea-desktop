# Maintainer checks

Run the standard commands in [CONTRIBUTING.md](../../CONTRIBUTING.md#checks), then the conditional checks below when a change touches that area.

## Platform requirements

| Area | Requirements |
| --- | --- |
| Linux | Development packages from the README (`build-essential`, `pkg-config`, `libasound2-dev`, `libdbus-1-dev`, `libpulse-dev`, `libxkbcommon-dev`, `libwayland-dev`, `libgl1-mesa-dev`, `libvulkan1`), plus a Vulkan driver at runtime. The command compatibility test needs `dbus-run-session` for a private bus. |
| macOS | Pinned Rust toolchain, Xcode Command Line Tools, Python 3 and Bash. `make install` also uses `codesign`, `sips` and `iconutil`. |
| Windows | Pinned Rust toolchain, Visual Studio Build Tools with Desktop development with C++ and the Windows SDK, plus Inno Setup 6 for installer checks. |
| Documentation | Ruby 4.0 and Bundler. See [Preview the documentation](../_reference/development.md#preview-the-documentation). |
| Packaging | Ruby for YAML checks; Python 3; Docker and a C compiler for `packaging/test-install.sh`; Flatpak, Ruby and an installed Platform runtime for `packaging/flatpak/test-state.sh`; GNU gettext with Rust support for translations. |

CI runs the test suite on Linux, macOS and Windows. Record runtime checks separately
from builds and code review.

## Credential storage

With the desktop keyring unlocked, run:

```sh
cargo test --locked --lib credentials::tests::native_store_round_trip -- --ignored --exact
```

It uses temporary dummy grants and deletes them afterward. CI runs this on macOS and Windows; Linux requires an available Secret Service provider. The ordinary test suite uses an isolated fake store and never reads a real user credential. Demo mode also skips credential restoration.

## State-machine sequence models

The queue, stream cache, sync journal and downloads have `mod model` sequence models using [tear](https://github.com/anomalyco/tear)'s `tear-pbt`. Each drives the real code through generated action sequences, checks its rules after every step and shrinks a failure to the shortest sequence. The ordinary suite runs 100 sequences per model. After changing one of those state machines, run a deeper search:

```sh
PBT_MAX_RUNS=2000 cargo test --locked --lib model::
```

A failure prints a `PBT_REPLAY=tpbt1_…` command that reproduces it exactly.

## Streaming fixture

Use Docker and Cargo to test against a disposable Navidrome 0.64.2 server.
The fixture uses a synthetic 40-second WAV, dummy account and loopback-only
container with bounded storage. It leaves your library and credentials alone.

| Command | Purpose |
| --- | --- |
| `python3 tests/navidrome-fixture.py test` | Run ignored tests for Original and MP3 decoding, source-time seek and reopening streams |
| `python3 tests/navidrome-fixture.py start` | Keep the server for manual playback checks |
| `python3 tests/navidrome-fixture.py stop` | Remove this checkout's container and `.cache/navidrome-fixture` after recording results |

Check native output on each platform separately.

## Flatpak state persistence

`packaging/flatpak/test-state.sh` requires Flatpak, Ruby and an installed Platform runtime. It checks both Flatpak manifests using disposable dummy state. Pass a runtime and branch to reuse an installation:

```sh
packaging/flatpak/test-state.sh org.kde.Platform 6.9
```

## Translations

Translation changes also need `.github/scripts/update-translations.sh --check`, using GNU gettext tools with Rust support. Run the script without `--check` when translatable source strings change, and review fuzzy or missing entries in the updated PO files. Normal Cargo builds compile catalogs without gettext tools. See [Translating Odea](../_reference/translating.md) for scope and workflow.

## Documentation deployment

The Docs workflow uses the origin and base path from GitHub Pages. Set up DNS and
Pages before deploying a domain change. For renamed guides, use `redirect_from`
to preserve existing URLs. Check both GitHub Markdown and the built site for broken links.
