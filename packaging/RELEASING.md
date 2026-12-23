# Publishing Odea

Odea is maintained independently from Spotifast. Its version
sequence, signatures, downloads, and app identity belong to this project. Keep
the original MIT notices and README attribution.

## One-time repository setup

1. In GitHub Actions, enable workflows for `nizarcan/odea-desktop` if necessary.
   Confirm that a push to `main` actually starts CI. All CI jobs, including
   Linux, Windows and macOS, must pass for the exact release commit.
2. Create the `release-signing` environment in Settings → Environments. Limit
   deployment tags to `v*`, and require maintainer approval when available.
3. Upload the project's Ed25519 private PEM key as the environment secret
   `ODEA_UPDATE_SIGNING_KEY`. Its public key is committed in
   `assets/update-public-key.hex`. Keep an encrypted backup in your secret
   manager. Never commit the private key or attach it to a release.
4. Configure the `macos-signing` environment as described in
   [PACKAGING.md](../PACKAGING.md#self-signed-macos-remote-builds). Current previews
   use `MACOS_SIGNING_MODE=self-signed` with the maintainer's certificate.
   This does not provide Developer ID recognition or notarization. Keep that
   limitation and the Mac installation guidance in preview release notes.
   For a notarized release, configure all six Apple secrets and switch to
   `MACOS_SIGNING_MODE=developer-id` before building the release.
5. Windows installers are currently unsigned. Authenticode signing is optional
   for a preview, but recipients may see an unrecognized-publisher warning.
   CI installs, launches and removes the x64 installer on Windows. The release
   job repeats that check with the release binary. Check the portable ZIP and
   playback on a Windows desktop too; ARM64 still needs native testing.

Use the existing key matching the committed public key. Set `KEY_FILE` to
the path of the private PEM outside the repository. After creating the
environment, upload it without displaying its contents:

```sh
gh auth login
gh secret set ODEA_UPDATE_SIGNING_KEY \
  --repo nizarcan/odea-desktop --env release-signing \
  < "$KEY_FILE"
```

GitHub Pages is optional for publishing binaries. To deploy the documentation,
set Settings → Pages → Source to GitHub Actions. Releases leave the website's
version selector on Development for now. A prerelease does not update Homebrew.

## Build and test the Mac candidate locally

Run these commands from the repository root on an Apple Silicon Mac. Use a
fresh output directory; the bundle script replaces its target app and the DMG
script refuses to replace an existing disk image.

```sh
cargo build --locked --release --bin odea
mkdir -p dist/v0.1.0-rc.1/macos-input
bash packaging/macos/bundle.sh target/release/odea \
  dist/v0.1.0-rc.1/macos-input/Odea.app 0.1.0-rc.1
cp README.md LICENSE dist/v0.1.0-rc.1/macos-input/
ruby packaging/macos/dmg.rb dist/v0.1.0-rc.1/macos-input \
  dist/v0.1.0-rc.1/odea-v0.1.0-rc.1-aarch64-apple-darwin.dmg
```

This local build contains only the host architecture. The release workflow
builds both Mac architectures, combines them, and publishes a universal DMG.
It also builds Linux and Windows x64/ARM64 downloads. Flatpak is optional;
its absence must not be described as a successful Flatpak release.

Test server sign-in, album browsing, original high-quality audio, seeking,
pause/resume, album progression, EQ, volume, and recovery from a short network
interruption. Test the packaged application, not only `cargo run`. Demo
screenshots and unit tests do not replace playback against a real server.

## Publish after verification

1. Choose an unused version. Update both Cargo manifests, the matching Flatpak
   release entry, and `Cargo.lock`. Write `packaging/release-notes/vVERSION.md`
   and capture `packaging/release-notes/vVERSION/library.png`.
2. Run the checks in CONTRIBUTING.md and `python3 packaging/check-release.py`.
   Commit and push the preparation to `main`. Wait for every CI job to pass.
   A release tag must point at that exact successful commit.
3. When the update-signing secret and native validation are ready, tag and push:

   ```sh
    git tag "v${VERSION:?set VERSION first}"
    git push origin "v$VERSION"
   ```

   If GitHub does not start the tag workflow, run it on that existing tag:
   `gh workflow run release.yml --repo nizarcan/odea-desktop --ref "v$VERSION"`.
   Do not move or recreate the published tag to retry a build.

4. Review the build results and approve `release-signing`. The release
   preflight refuses a tag/version mismatch or a commit without successful CI.
5. Check the published notes, screenshot, Mac/Windows/Linux downloads,
   `checksums.txt`, and `checksums.txt.sig`. Verify the manifest with
   `native-packages verify-checksums` and the committed public key. Confirm
   the documented Mac signing status and run the downloaded packages on their
   native systems. For a notarized release, also verify Apple's notarization.

Stop here for a prerelease. A stable release also needs Homebrew and native
package validation described in AGENTS.md and PACKAGING.md. Do not publish generated placeholder release notes.
