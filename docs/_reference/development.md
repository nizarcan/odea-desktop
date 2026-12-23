---
title: Development and demo mode
description: Find the code for a feature, run a local demo and capture screenshots.
nav_order: 10
---

Odea uses Rune for the desktop interface and `odea-core` for the controller,
Navidrome requests and audio processing.

## Workspace

| Path | Responsibility |
| --- | --- |
| `src/odea.rs`, `src/entrypoint.rs` | Binary startup and command-line arguments |
| `src/ui/desktop/` | Rune screens and controls |
| `src/app/navidrome/` | Desktop actions and presentation |
| `crates/odea-core/src/app/` | Controller state and actions |
| `crates/odea-core/src/navidrome/` | OpenSubsonic, streaming, playback and downloads |
| `crates/odea-core/src/{eq,limiter,vis}.rs` | Equalizer, limiter and visualizers |
| `crates/odea-core/src/{settings.rs,theme/,i18n.rs}` | Preferences, palettes and translations |
| `tests/`, `examples/` | Regression coverage and utilities |
| `packaging/`, `.github/` | Installers, release automation and CI |

Keep `odea-core` independent of Rune and wgpu. Run network and decoding work
off the UI thread. Read the [connection](how-it-connects.md), [queue](queue.md)
and [interface](design-language.md) contracts before changing those behaviors.

## Run a demo

Install the [build prerequisites](https://github.com/nizarcan/odea-desktop#build-from-source).
These commands use local fixtures and isolated preferences in the same Rune
views as the installed player. They skip credential restoration.

```sh
cargo run --locked --features navidrome-demo --bin odea -- --demo
cargo run --locked --features navidrome-demo --bin odea -- \
  --demo --demo-page settings --demo-show light,about \
  --demo-size 1100x760 --demo-shot target/about.png
```

| Option | Example |
| --- | --- |
| `--demo-page` | `search`, `album:alb0`, `playlist:pl1`, `artist:art0`, `settings` |
| `--demo-show` | `signed-out`, `restoring`, `details`, `refreshing`, `light,equalizer` |
| `--demo-data` | `target/demo-profile` for a reusable test profile with `--demo` |
| `--demo-shot` | Write the PNG and exit. `--demo-size` sets the inner window size. |

Keep build output in `target/`, packages in `dist/` and screenshots out of Git.
See [Contributing](https://github.com/nizarcan/odea-desktop/blob/main/CONTRIBUTING.md)
for tests and visual review requirements.

## Preview the documentation

Run these commands from the repository root with Ruby 4.0 and Bundler installed:

```sh
cd docs
bundle config set --local path vendor/bundle
bundle install
bundle exec jekyll serve
```

Open `http://localhost:4000/odea-desktop/`. Edit pages in `_guide/` and `_reference/`.
Link to other pages by file path, for example `../_guide/playback.md` from this page.
Jekyll converts these links to site URLs. Keep filenames stable because each one
defines a public path. Use `bundle exec jekyll build` for a static build in `_site/`.
