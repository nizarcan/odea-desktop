# Contributing to Odea

Odea is a native Navidrome desktop client built with Rust and Rune.

## Scope

- Maintain Odea independently. Skip routine upstream merges and release synchronization. Preserve MIT notices and README attribution.
- Build views in `src/ui/desktop/`. Follow the [design language](docs/_reference/design-language.md) and preserve appearance during refactors.
- Reuse the player and DSP. Run decoding off the UI thread. Keep egui, Fastframe and Spotify dependencies out of normal and `navidrome-demo` builds.
- Use public [Subsonic/OpenSubsonic APIs](docs/_reference/how-it-connects.md). Discover optional capabilities and hide unsupported actions.
- Keep the client free of browser engines, telemetry and hosted backends.

## Design principles

| Principle | Rule |
| --- | --- |
| Native and fast | Startup, idle work, memory and binary size are product features; keep network and disk waits off the UI thread. |
| Focused | Prefer a complete workflow over extra settings, modes and speculative features. |
| Honest integrations | Use Navidrome's public API; do not scrape, impersonate capabilities, bypass technical protections or silently replace a service. |
| Cross-platform | Linux, macOS and Windows are supported; isolate platform code and keep the other targets compiling. |
| Small dependency surface | Reuse the standard library and existing crates; a new dependency needs a concrete benefit worth its build, size, maintenance and security cost. |
| Visible failure, private data | Make errors actionable, respect rate limits, never log credentials, and document network behaviour. |

## Before opening an issue

- When GitHub Issues is enabled, search open and closed issues first. For a bug, include the requested log and exact reproduction steps in the bug form.
- For a feature, explain the user problem. Discuss large changes in an issue before writing code; existing code does not guarantee the feature fits.
- Duplicate, out-of-scope or incomplete issues may be closed with a short explanation.
- A bug can be closed once its fix is on `main` and the relevant checks pass, stating the commit and release status. Reporter confirmation is welcome but not required; reopen if the problem persists after updating.
- Automated triage rules and commands are in [maintainer triage](docs/maintainers/triage.md).

## Pull requests

- Keep each pull request to one change. Explain why it belongs in Odea, what changed and how you tested it; avoid unrelated formatting, refactors, generated prose and large mechanical rewrites.
- Keep `main` linear. Squash outside pull requests with contributor credit. Maintainers commit directly on `main`, one topic per commit.
- Pull with `--ff-only` and rebase unpublished commits. Rewriting published history requires explicit maintainer approval.
- The same rules apply to hand-written and AI-assisted changes. The author must understand every line and answer review comments with specific reasoning.
- Add tests for behaviour that can regress. UI changes should include before/after screenshots or a short recording, using demo mode where possible. User-visible behaviour, settings, files or network access must be documented in the same pull request.

### Visual reviews

Obtain explicit maintainer approval before merging a redesign. Provide an HTML comparison:

| Include | Requirements |
| --- | --- |
| Captures | Identify the baseline, candidate and platforms. Match [demo data](docs/_reference/development.md), page, interaction, zoom and size. |
| Controls | Light/dark, narrow/normal and Before/After selectors or a comparison slider. |
| States | Include relevant menus, loading, errors and empty states. Describe visible changes and pending checks. |
| Multiple reviews | One index with PR numbers, titles, selector, Previous/Next and direct links. Load only the selected review. |

Record approval by PR number. Keep it across rebases that preserve the approved scope.
Implement requested adjustments and refresh the evidence. Ask again only for changes outside that scope.

### Checks

Run these checks before submitting. Use Linux for the launcher fixtures.

```sh
python3 packaging/flatpak/test-metainfo.py
python3 packaging/test-launchers.py
python3 packaging/macos/test-install.py
python3 packaging/macos/test-signing.py
python3 packaging/test-release-names.py
python3 packaging/check-release.py
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked --all-targets
cargo test --locked --all-targets --all-features
cargo test --locked --all-features --doc
RUSTDOCFLAGS='-D warnings' cargo doc --locked --all-features --no-deps
(cd docs && bundle exec jekyll build)
```

See [maintainer checks](docs/maintainers/checks.md) for dependencies and additional tests.
Merging requires passing CI and review for correctness, product fit, maintainability and security.

By contributing, you agree that your contribution is licensed under the project's MIT License.
