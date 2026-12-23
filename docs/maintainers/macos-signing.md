# macOS signing and notarization

Odea uses ad-hoc signing for local defaults, a self-signed certificate for preview remote builds, or Developer ID signing and notarization for production releases. Local installation is in [PACKAGING.md](../../PACKAGING.md#local-macos-installation); self-signed remote setup is in [self-signed macOS remote builds](../../PACKAGING.md#self-signed-macos-remote-builds).

## Signing modes

| `MACOS_SIGNING_MODE` | Behavior |
| --- | --- |
| `self-signed` | Uses the `macos-signing` environment secrets (`MACOS_SIGNING_CERTIFICATE_P12`, `MACOS_SIGNING_CERTIFICATE_PASSWORD`, `MACOS_SIGNING_IDENTITY`) and ignores Apple credentials. No Developer ID recognition or notarization; macOS may require Open Anyway for downloaded previews. |
| `developer-id` | Requires all six Apple secrets below and bypasses the self-signed identity. |
| unset | Preserves automatic behavior: a complete Apple secret set enables notarization, an incomplete set fails, and no values retain builds without Developer ID signing. |

## Automatic notarization

- The macOS release job builds the app first, then selects `macos-universal` from `native-packages.yaml` and uses `packaging/macos/dmg.rb` to package it.
- Native Mac builds pass `--defer-recipes`, so they do not require Linux inputs or the not-yet-published DMG for Homebrew. The Linux packaging job selects `linux-amd64,linux-arm64` from the same configuration after the release assets exist and generates downstream recipes.
- The shared gem signs its owned input copy, notarizes the DMG, staples and validates Apple's ticket, and only then records final checksums.

Configure these repository secrets, which the job exposes as environment variables:

- `APPLE_CERTIFICATE_P12`: base64 PKCS#12 Developer ID Application certificate and private key.
- `APPLE_CERTIFICATE_PASSWORD`: the export password.
- `APPLE_SIGNING_IDENTITY`: exact `Developer ID Application: Name (TEAMID)` identity.
- `APPLE_ID`, `APPLE_TEAM_ID`, `APPLE_APP_PASSWORD`: Apple email, Team ID and app-specific password.

For a production release, configure all six Apple secrets and set `MACOS_SIGNING_MODE=developer-id` in the `macos-signing` environment. Application inputs and the user's normal keychains remain unchanged. See the shared [Apple setup and phase contract](https://github.com/crmne/native-packages/blob/v0.8.1/docs/apple-notarization.md).

After preparing `dist/macos-input` on a Mac, test packaging without publishing:

```sh
native-packages build \
  --version 1.2.3 --target macos-universal --defer-recipes --output dist/macos-packages-test
```

Secret configuration applies to future builds. Existing published DMGs retain their original signatures; this setup does not replace release assets.
