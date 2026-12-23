---
title: Release packaging
description: Package formats, platform requirements and validation for desktop releases.
nav_order: 20
---

The desktop release workflow builds packages for Linux, macOS and Windows.
See [Build Odea](../_guide/download.md) for availability and installation.

## Outputs and identities

| Output | Details |
| --- | --- |
| Linux | DEB, RPM and AppImage for amd64 and arm64. Packages install `odea`, `odea.desktop` and `odea.svg`; Linux release runners are pinned to Ubuntu 24.04 (glibc 2.39), and native packages target Ubuntu 24.04 / Debian 13 and newer and Fedora 41 and newer. |
| macOS | Universal DMG built with `packaging/macos/dmg.rb`; app ID `io.github.nizarcan.Odea`. |
| Windows | Unsigned portable ZIP and Inno Setup installer for x64 and ARM64; ARM64 still needs native testing. |
| Homebrew | `Casks/odea.rb` in `nizarcan/homebrew-tap`, generated from `packaging/homebrew/odea.rb.in`; publication requires the configured repository variable and secret. |
| Flatpak | Optional bundle from the release workflow using app ID `io.github.nizarcan.Odea` for launcher, icon and window class. There is no AUR package or Flathub listing. |

Odea [installs separately](renaming.md). Packages use only Odea binaries.
Historical packages serve as fixtures for coexistence tests.

## Release flow

1. Platform jobs build the binaries, Mac bundle, Windows installer and optional Flatpak.
   The `macos-universal` target defers Homebrew recipes until the DMG is available.
2. The [Mac signing mode](https://github.com/nizarcan/odea-desktop/blob/main/docs/maintainers/macos-signing.md)
   determines whether the job notarizes the DMG and validates Apple's ticket.
3. The release job signs and verifies the checksum manifest before publishing.
4. On stable releases, packaging verifies published checksums, builds Linux packages
   and attaches them with separate checksums and a recipe archive.

Pull requests run source checks only. The [package definitions](https://github.com/nizarcan/odea-desktop/blob/main/native-packages.yaml)
pin [native-packages](https://github.com/crmne/native-packages/tree/v0.8.1) and nFPM.
List runtime-loaded GUI libraries explicitly because ELF inspection sees only linked dependencies.

## Validation

- Linux: Ubuntu 24.04, Debian 13, Fedora 41 and current Fedora on amd64 and arm64.
  Each check installs an upstream 0.8.0 fixture alongside Odea and checks runtime libraries.
- macOS: install the generated Homebrew cask and verify the signature.
- Release installation checks run after attachment. Test rendering and Navidrome playback separately.

See the [maintainer packaging guide](https://github.com/nizarcan/odea-desktop/blob/main/docs/maintainers/packaging.md)
for local checks and the [release checklist](https://github.com/nizarcan/odea-desktop/blob/main/packaging/RELEASING.md)
for signing and publication.
