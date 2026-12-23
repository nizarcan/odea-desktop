---
title: Settings and files
description: Find preferences, logs, downloads and themes on each platform.
nav_order: 3
---

Odea stores preferences, playback state and cached audio in a [separate profile](renaming.md).

## File locations

| Platform | Configuration | State | Cache |
| --- | --- | --- | --- |
| Linux | `~/.config/odea` | `~/.local/state/odea` | `~/.cache/odea` |
| macOS | `~/Library/Application Support/io.github.nizarcan.odea` | Same as configuration | `~/Library/Caches/io.github.nizarcan.odea` |
| Windows | `%APPDATA%\nizarcan\odea\config` | `%LOCALAPPDATA%\nizarcan\odea\data` | `%LOCALAPPDATA%\nizarcan\odea\cache` |

Linux honors `XDG_CONFIG_HOME`, `XDG_STATE_HOME` and `XDG_CACHE_HOME`.
Flatpak uses its sandbox directories. Start with `odea.log` for window startup errors.

| Directory | File or folder | Contents |
| --- | --- | --- |
| Configuration | `settings.json` | Theme, language, zoom, sidebar, visualizer, volume, EQ and opt-in `lrclib_lyrics` |
| Configuration | `navidrome.json` | Server URL, username, recent activity, playback preferences and autoplay exclusions |
| Configuration | `themes/` | Bundled and custom JSON palettes |
| State | `odea.log`, `panic.log` | Current run and crash diagnostics |
| State | `navidrome-session.json` | [Queue, track position and modes](queue.md), scoped to the server and account |
| State | `navidrome-session.songs.json` | Metadata of the queued songs, so a restart does not request it |
| State | `downloads/`, `sync/` | [Saved music and pending changes](../_guide/offline.md) |
| Cache | `streams/` | Streamed audio cache, on by default |
| Cache | `covers/` | [Resized covers](artwork-and-images.md#disk-cache), up to 256 MiB |

Settings are written atomically in the background. `settings.json` takes precedence
over older volume, EQ and theme preferences in `navidrome.json`. The native shell
stores window geometry separately. Automatic update checks are disabled.

## Library and sign-in

- `library_content` selects `albums` (default), `playlists` or `all`. `library_sort`
  stores an order per mode. Grid, compact rows and sidebar width apply to every mode.
- `tracklist_style` selects `compact`, `comfortable` or `artwork`. The legacy
  `tracklist_compact` flag remains readable and is true only for Compact.
- `own_playlists_only` (default `true`) hides other accounts' playlists when you sign in
  as a Navidrome administrator. It has no effect for other accounts.
- Saved history includes up to 100 recent album IDs, 24 Home collections and
  24 Home artists with play times, and ten submitted searches per server and username.
- Keychain, Credential Manager or Secret Service stores the server URL, username
  and password together. There is no plaintext password fallback.
- **Sign out** clears the session and in-memory artwork and forgets the login.
  Markers in `credential-storage/` prevent automatic sign-in if credential removal
  fails. See [Privacy](privacy.md) for retained data.

## Custom themes

Open **Settings → Appearance → Theme**. Choose **Follow system** (default),
Light, Dark or a palette. **Open themes folder** shows the eight bundled palettes
alongside your custom files.
Create a UTF-8 file such as `gruvbox.json`:

```json
{
  "base": "dark",
  "colors": {
    "window": "#282828",
    "panel": "#1d2021",
    "surface": "#32302f",
    "text": "#ebdbb2",
    "accent": "#b8bb26"
  }
}
```

Omitted colors inherit `dark` or `light`. Values use `#RRGGBB` or `#RRGGBBAA`.
Other keys: `surface_hover`, `surface_active`, `outline`, `secondary`, `dim`,
`accent_hover`, `on_accent`, `danger`, `warning`, `overlay` and `shadow`.

Run `odea reload-themes` after edits. Linux also watches for changes.
Limits: 64 KiB per file, 128 JSON files and 512 folder entries. Odea skips
invalid files. If the selected palette disappears or fails validation, the Theme
row explains the problem and the last accepted colors remain visible.
Selecting a built-in theme clears the custom selection and its cached palette.
