---
title: Translating Odea
description: Choose a language, edit a catalog and check the result.
nav_order: 6
---

Choose **Settings → Appearance → Language** to change the interface immediately.
**System** selects the first supported language in your OS preferences.

## Languages and coverage

English is the source and fallback language. Odea bundles these catalogs:

| Language | Tag | Language | Tag |
| --- | --- | --- | --- |
| Chinese, Simplified | `zh-Hans` | Chinese, Traditional | `zh-Hant` |
| Dutch | `nl` | French | `fr` |
| German | `de-DE` | Italian | `it` |
| Japanese | `ja` | Polish | `pl` |
| Portuguese, Brazil | `pt-BR` | Portuguese, Portugal | `pt-PT` |
| Russian | `ru` | Spanish | `es` |
| Swedish | `sv` | | |

Regional variants use the closest catalog. For example, `es-MX` uses Spanish
and `de-AT` uses German. `pt` and `pt-BR` use Brazilian Portuguese; `pt-PT`,
`pt-AO` and `pt-MZ` use European Portuguese. `zh-CN` and `zh-SG` use Simplified
Chinese; `zh-TW`, `zh-HK` and `zh-MO` use Traditional Chinese.

Catalogs ship with the app. Server metadata, lyrics and external errors keep their
original text. Some native OS controls use English. Generated playlist names
preserve song titles and dates in `YYYY-MM-DD` format.

## Edit and preview

1. Open `assets/i18n/<tag>.po` in a gettext editor such as Poedit.
2. Edit `msgstr` values. Keep `msgid`, `msgid_plural`, `msgctxt` and named
   placeholders such as `{count}` and `{track}` intact. Review fuzzy entries
   against the current source before clearing their flags.
3. Preview the language in [demo mode](development.md). Check narrow and normal
   windows, both themes, keyboard navigation and accessible names.

```sh
cargo run --locked --features navidrome-demo --bin odea -- --demo --demo-page settings
cargo test --locked --test localization
```

For repeatable screenshots, pass `--demo --demo-data target/demo-profile` and
set `language` in `target/demo-profile/config/settings.json` before capturing.

## Update the template and check catalogs

| Source phrase | Rust helper |
| --- | --- |
| Label | `gettext(locale, "English text")` |
| Counted phrase | `ngettext(locale, "Singular", "Plural", count)` |
| Context-specific label | `pgettext(locale, "lyrics", "Follow")` |
| Label stored in a table | `i18n::mark("English text")` |

Explain named placeholders in `// Translators:` comments. Add new source files to
`assets/i18n/POTFILES`. With GNU gettext tools that support Rust, run:

```sh
.github/scripts/update-translations.sh
.github/scripts/update-translations.sh --check
cargo test --locked --test localization
```

Commit the updated `assets/i18n/odea.pot` and PO files. Cargo compiles catalogs
without external gettext tools. Empty, fuzzy or incomplete entries fall back to
English. Each catalog's `Plural-Forms` header determines its plural choices.
The localization tests check placeholders and require all 13 listed catalogs to be complete.

## Another language or a correction

Create a PO from the template using `msginit` or your editor. Set the language
and plural rules, register the locale and regional mappings in the app, then
preview it. For corrections, include the language, version, control, current
wording and suggested replacement in your report or pull request.
