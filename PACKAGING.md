# Packaging

Odea builds native packages for Linux, macOS and Windows.

| Task | Guide |
| --- | --- |
| Compare artifacts and platform support | [Release packaging](docs/_reference/packaging.md) |
| Build Linux packages, update icons or publish Homebrew and Flatpak builds | [Maintainer packaging guide](docs/maintainers/packaging.md) |
| Configure Developer ID and notarization | [macOS signing](docs/maintainers/macos-signing.md) |
| Prepare, validate and publish a release | [Release checklist](packaging/RELEASING.md) |

## Local macOS installation

Install the [build prerequisites](README.md#build-from-source). Run from the repository root:

```sh
make install
make install-cli
```

| Target | Default | Override |
| --- | --- | --- |
| `install` | `/Applications/Odea.app` | `make install APPLICATIONS_DIR="$HOME/Applications"` |
| `install-cli` | `~/.local/bin/odea` | `make install-cli APPLICATIONS_DIR="$HOME/Applications" BINDIR="$HOME/bin"` |

- `make install` calls `bash packaging/macos/install.sh /Applications`. The script uses
  Cargo on `PATH` (including mise/mbx) and respects the configured target directory.
- It runs `cargo build --locked --release --bin odea` for the host architecture,
  creates a bundle with `packaging/macos/bundle.sh` and verifies its signature and version.
- The installer stages on the destination filesystem and restores the previous app if
  replacement fails. It cleans up staging files and leaves playback, preferences and caches intact.
  Quit and reopen Odea to use the new binary.
- Installation runs without automatic privilege escalation, notarization, publication or version changes.
- `make install-cli` links the [control command](docs/_reference/command-line.md) to the installed
  executable. It replaces only symlinks. The Homebrew cask creates this link with `binary`.

### Local signing

`make install` and `bundle.sh` choose the first applicable identity:

1. `CODESIGN_IDENTITY` selects an installed identity. Set it to `-` for ad-hoc signing.
2. `.release-secrets/macos-signing-identity` stores one 40-character SHA-1 fingerprint.
   Git and CI ignore this file. List fingerprints with `security find-identity -v -p codesigning`.
3. With neither setting, the bundle receives an ad-hoc signature.

An invalid configured identity fails the build. Keep the certificate and bundle ID stable across
builds. Keychain can also check the executable hash and may prompt again after updates.
Test saved logins when switching to Developer ID.

Run `python3 packaging/macos/test-install.py` for isolated replacement and failure tests.
Changes to the bundler also require a real Mac build and signature check.

## Self-signed macOS remote builds

Set `MACOS_SIGNING_MODE=self-signed` in the `macos-signing` GitHub environment.
Restrict deployments to protected `main` and `v*` refs. Review workflow changes before
granting access. Keep secrets unavailable to pull requests.

| Environment secret | Value |
| --- | --- |
| `MACOS_SIGNING_CERTIFICATE_P12` | Base64 PKCS#12 containing only the chosen certificate and private key |
| `MACOS_SIGNING_CERTIFICATE_PASSWORD` | PKCS#12 export password |
| `MACOS_SIGNING_IDENTITY` | 40-character SHA-1 fingerprint |

`packaging/macos/with-signing-keychain.sh` imports into a temporary Keychain on the
disposable GitHub Mac, checks the fingerprint and grants administrator-domain trust with
non-interactive `sudo`. Missing or mismatched secrets fail the job. The script signs with
that Keychain, clears trust and deletes the Keychain even on failure. An inert trust record
remains until VM disposal to avoid a hosted runner hang. Self-signed previews may require
[Open Anyway](docs/_guide/download.md#installing-the-mac-preview).

| Check | Coverage |
| --- | --- |
| `python3 packaging/macos/test-signing.py` | Isolated tests for import failure, missing secrets, isolation and cleanup |
| `gh workflow run macos-signing.yml --ref main` | Probe Keychain access, build with the preview certificate, verify signature, certificate and `--version`, retain a ZIP for seven days without publishing |
