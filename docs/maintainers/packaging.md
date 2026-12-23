# Maintainer packaging guide

[`native-packages.yaml`](../../native-packages.yaml) defines shared Debian/RPM/AppImage packaging; app assets and native recipes live in `packaging/`. See [PACKAGING.md](../../PACKAGING.md) for macOS install and signing, [RELEASING.md](../../packaging/RELEASING.md) for release steps, and [release packaging](../_reference/packaging.md) for the public overview.

## Configuration and identity

- `native-packages.yaml` pins the shared CLI and nFPM versions (0.8.1 and 2.47.0) and declares Linux amd64/arm64 inputs, DEB/RPM/AppImage contents, dependencies, recipe templates and downstream repositories.
- The app and Linux packages use the Odea dial in `packaging/icons/odea.svg`. After editing it, run `cargo run --locked --example app_icon` to regenerate the macOS PNG and Windows ICO; the macOS bundle converts the PNG to ICNS.
- The release workflow targets GitHub downloads and a Homebrew cask. There is no AUR package or Flathub listing. Recipes use Odea names and the application ID `io.github.nizarcan.Odea`.
- Odea installs separately. Current packages install `odea`, its launcher and its icon; earlier release notes and downloads keep their original names. Keep profiles and credentials separate. Historical fixtures remain only for installation and coexistence regressions; they are not Odea releases.

## Local native builds

Install nFPM 2.47.0, `bsdtar`, `readelf` and `mksquashfs` (squashfs-tools) for AppImage.
Replace `v1.2.3` below with a stable Odea tag. CI installs its own tooling.

```sh
gem install native-packages --version 0.8.1
native-packages validate
native-packages doctor --target linux-amd64 --target linux-arm64
native-packages build --release v1.2.3 --target linux-amd64 --target linux-arm64
```

For local archives, place target inputs and recipe assets under `dist/`.
Run `native-packages build --version 1.2.3 --target linux-amd64 --target linux-arm64`.
Output goes to `dist/packages/1.2.3`. Choose a fresh `--output` when rebuilding.

The macOS target, Windows and Flatpak build steps remain responsible for their native artifacts. Additional nFPM formats require suitable platform inputs and dependencies; adding a format does not port the application. See the [shared CLI documentation](https://github.com/crmne/native-packages/tree/v0.8.1) for commands and supported formats.

To upgrade the tool, change `tool.version` in `native-packages.yaml`, the matching immutable workflow reference and any release-job gem installation pin together. Applications need no packaging Gemfile, lockfile or Ruby wrapper.

## Linux runtime and validation

- Linux release runners are pinned to Ubuntu 24.04 (glibc 2.39). Native packages target Ubuntu 24.04 / Debian 13 and newer, and Fedora 41 and newer.
- Runtime-loaded GUI libraries must be declared explicitly in the YAML; ELF inspection only discovers linked dependencies. The ALSA library mapping uses the Debian/Ubuntu `libasound2t64` name for this baseline.
- `python3 packaging/test-launchers.py` exercises Flatpak installation commands using isolated payload fixtures and Ruby to read YAML. Flatpak uses its full application ID. Linux recipes also include the optional Omarchy hook, whose active-app integration is deferred to a later stage.
- Pushes and pull requests run packaging source tests. For [installation coverage](../_reference/packaging.md#validation), pass a real release tag to Packaging CI or let the release workflow call it.
- Confirm the upstream 0.8.0 fixture and its settings survive Odea installation and removal.
  Keep historical binaries out of Odea releases.
- These checks validate installation, signatures and library resolution. They do not validate a running desktop or Navidrome playback. Native package checks remain required before publishing the first release.

Repeat a check locally on the matching architecture, with Docker and a C compiler available:

```sh
bash packaging/test-install.sh ubuntu:24.04 dist/packages/1.2.3
bash packaging/test-install.sh fedora:latest dist/packages/1.2.3
```

## Publication and Homebrew

Stable tags run the existing native build jobs first. After binaries and `checksums.txt` are published, the shared workflow verifies their hashes, builds the configured packages and attaches them to the GitHub release. Configured recipes are attached as an archive. Package checksums are separate from the original binary checksums. PR validation never publishes.

Review or publish an existing build with the same installed CLI:

```sh
native-packages publish --from dist/packages/1.2.3 --to github --target linux-amd64 --target linux-arm64
native-packages repositories
native-packages status --offline
```

Homebrew uses an ignored Git clone of `nizarcan/homebrew-tap` configured in the YAML.
To update `Casks/odea.rb` manually:

1. Stage: `native-packages stage homebrew dist/packages/1.2.3/recipes`.
2. Inspect `native-packages diff homebrew` and run native package validation.
3. Publish with `native-packages publish homebrew`.

For automatic updates on stable releases, set `PUBLISH_HOMEBREW=true` and configure
`HOMEBREW_TAP_SSH_KEY` (write access to the tap alone) or `HOMEBREW_TAP_GITHUB_TOKEN`.

`packaging/release-names.py DIST TAG` writes checksums for files named `odea-vVERSION-*`. Keep release tags unique across the repository history; inputs with another identity or version fail before the manifest is written. Run `python3 packaging/test-release-names.py` when changing this step.

## Manual Flatpak rebuild

The manual **Flatpak from release** workflow checks the published Linux archive against
`checksums.txt` and reuses the release version, description and binaries with the Odea Flatpak ID.
It uploads a workflow artifact only. Validate the bundle before attaching it to the existing release.
Keep the tag and existing asset hashes intact. Any change to `checksums.txt` requires a fresh
signature and verification through the protected release process.
