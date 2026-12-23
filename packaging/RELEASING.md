# Publishing Odea

Odea releases use an independent version sequence, signing key and application identity.

## One-time repository setup

| Setting | Requirement |
| --- | --- |
| Actions | Confirm a push to `main` runs CI on Linux, Windows and macOS. |
| `release-signing` environment | Restrict to `v*` tags. Require maintainer approval where available. |
| `ODEA_UPDATE_SIGNING_KEY` | Ed25519 private PEM matching `assets/update-public-key.hex`. Keep an encrypted backup. |
| `macos-signing` environment | Use [self-signed previews](../PACKAGING.md#self-signed-macos-remote-builds) or configure all six Apple secrets for [Developer ID](../docs/maintainers/macos-signing.md). |
| Windows | Preview installers are unsigned. Warn users about unrecognized publishers. Authenticode is optional for previews. |
| Pages (optional) | Select GitHub Actions as the Pages source and enable the Docs workflow. Leave the version selector on Development. |

Set `KEY_FILE` to the path of the private PEM outside the checkout. Never commit or publish it.

```sh
gh auth login
gh secret set ODEA_UPDATE_SIGNING_KEY \
  --repo nizarcan/odea-desktop --env release-signing < "$KEY_FILE"
```

## Prepare an unused version

1. Check existing tags. The historical `v0.3.0` tag is already taken.
2. Update both Cargo manifests and the Flatpak metainfo. Run `cargo build` to refresh `Cargo.lock`.
3. Write `packaging/release-notes/vVERSION.md` and capture `packaging/release-notes/vVERSION/library.png`.
   Include preview signing limitations and [Mac installation steps](../docs/_guide/download.md#installing-the-mac-preview).
   Follow the [release notes policy](../AGENTS.md#releases) and preserve MIT notices and README attribution.

## Test the Mac candidate

From the repository root on Apple Silicon, use a fresh output directory. The bundle script
replaces its target app and the DMG script refuses to overwrite an existing disk image.

```sh
VERSION=$(python3 -c 'import tomllib; print(tomllib.load(open("Cargo.toml", "rb"))["package"]["version"])')
out="dist/v$VERSION"
cargo build --locked --release --bin odea
mkdir -p "$out/macos-input"
bash packaging/macos/bundle.sh target/release/odea "$out/macos-input/Odea.app" "$VERSION"
cp README.md LICENSE "$out/macos-input/"
ruby packaging/macos/dmg.rb "$out/macos-input" "$out/odea-v$VERSION-aarch64-apple-darwin.dmg"
```

Test the installed app against a real server: sign-in, album browsing, Original playback,
seek, pause/resume, track transitions, EQ, volume and recovery from a short interruption.
The local build covers the host architecture. CI combines both architectures into a universal DMG.

## Publish after verification

1. Run [all checks](../CONTRIBUTING.md#checks), including `python3 packaging/check-release.py`.
   Commit and push to `main`. Wait for every CI job on that exact commit.
2. Confirm native validation and the update-signing secret are ready. Set `VERSION` as above.
   Tag only the tested commit. Release preflight checks the version and successful CI.

   ```sh
   git tag "v${VERSION:?set VERSION first}"
   git push origin "v$VERSION"
   ```

3. If the push event goes missing, rerun the existing tag with
   `gh workflow run release.yml --repo nizarcan/odea-desktop --ref "v$VERSION"`. Never move a published tag.
4. Review the build results and approve `release-signing`. Verify the published notes, screenshot,
   download links, `checksums.txt` and `checksums.txt.sig`. Download both manifest files into `dist/` and run:

   ```sh
   native-packages verify-checksums dist/checksums.txt --public-key assets/update-public-key.hex
   ```

5. Test downloads on native systems. Verify Mac signing and, where applicable, notarization.
   CI installs, launches and removes the Windows x64 installer. Check the portable ZIP, ARM64
   and Windows playback separately. Report which Linux builds passed and whether Flatpak shipped.

Stop here for a prerelease. For stable releases, verify [native packages and Homebrew](../docs/maintainers/packaging.md).
