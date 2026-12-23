# <img src="packaging/icons/odea.svg" width="40" alt=""> Odea

Odea is a native music player for Linux, macOS and Windows that streams from your Navidrome server and plays downloaded music offline.

## Install

| Platform | Install |
| --- | --- |
| macOS | `brew install --cask nizarcan/tap/odea`, or the DMG |
| Windows | Installer or portable ZIP |
| Linux | DEB, RPM, AppImage, Flatpak bundle or archive |

Downloads are on [GitHub Releases](https://github.com/nizarcan/odea-desktop/releases).
Mac builds are not notarized: see [opening the app the first time](docs/_guide/download.md#installing-the-mac-preview).
Releases through v0.3.0 install the previous app, Navifast.

Odea [installs separately](docs/_reference/renaming.md). Sign in again and download
any music you need offline before removing the previous app.

## Build from source

Install [rustup](https://rustup.rs/) and the tools for your platform.
The checkout pins Rust in [`rust-toolchain.toml`](rust-toolchain.toml).

| Platform | Requirements |
| --- | --- |
| Linux (Debian/Ubuntu) | Packages below, plus a Vulkan driver for your GPU |
| macOS | Xcode Command Line Tools and Python 3 |
| Windows | Visual Studio Build Tools with Desktop development with C++ and the Windows SDK |

Debian/Ubuntu dependencies:

```sh
sudo apt install build-essential pkg-config libasound2-dev libdbus-1-dev \
  libpulse-dev libxkbcommon-dev libwayland-dev libgl1-mesa-dev libvulkan1
```

On all platforms:

```sh
git clone https://github.com/nizarcan/odea-desktop.git
cd odea-desktop
cargo run --locked --bin odea
```

For an optimized binary, run `cargo build --locked --release --bin odea`.
On macOS, `make install` builds and installs `Odea.app` in `/Applications`.
See [local installation](PACKAGING.md#local-macos-installation) for signing and user-only installs.

## Play music

1. Enter the final server URL, including any path prefix, such as `https://example.com/music`.
2. Enter your Navidrome username and password and select **Connect**.
3. Open **Discover → Albums**, pick an album and select **Play**. Press **Space** to pause.

To try the interface without an account, run `cargo run --locked --features navidrome-demo --bin odea -- --demo`.

## Documentation

| Guide | What it covers |
| --- | --- |
| [Getting started](docs/_guide/getting-started.md) | Sign-in, first playback and connection problems |
| [Library](docs/_guide/using-odea.md) | Browse, search, manage playlists and rate tracks |
| [Playback](docs/_guide/playback.md) | Streaming quality, equalizer, [queue](docs/_reference/queue.md) and [lyrics](docs/_guide/lyrics.md) |
| [Offline listening](docs/_guide/offline.md) | Downloads, cache and sync |
| [Command line](docs/_reference/command-line.md) | Control a running player and read track metadata |
| [Settings and files](docs/_reference/settings-and-files.md) | Profiles, themes and logs |
| [Privacy](docs/_reference/privacy.md) | [Server requests](docs/_reference/how-it-connects.md), credentials and local storage |
| [Translation](docs/_reference/translating.md) | Edit and test a language catalog |
| [Development](docs/_reference/development.md) | Rust workspace, demo scenes and screenshots |
| [Contributing](CONTRIBUTING.md) | Project scope, reviews and checks |
| [Packaging](PACKAGING.md) | Platform packages, signing and [release steps](packaging/RELEASING.md) |

## License

Odea is an independently maintained fork of [Spotifast](https://github.com/crmne/spotifast)
by Carmine Paolino. It retains the native interface, audio processing and platform integrations
under the [MIT license](LICENSE).
