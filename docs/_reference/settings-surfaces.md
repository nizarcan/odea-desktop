---
title: Settings and feedback
parent: Design language
description: Streaming quality, ratings, reports, downloads, sync, cache and exclusions.
nav_order: 35
---

Settings and library surfaces reuse existing sections, rows, switches, dropdowns and pills. Do not add navigation destinations.

## Streaming quality

- Use the existing Settings section, row and 200 × 30 dropdown for **Playback → Streaming quality**.
- Original is the default; MP3 choices state the bitrate.
- Capability loading, Retry, unavailable seeking and deferred changes appear as muted wrapping text below the row.
- The existing responsive Settings layout stacks the control when needed. Selected choices expose their checked state.
- Disable the player seek slider and timed lyric seek actions together when seeking is unavailable; do not change the player shell or lyric typography.

## Playlists

- Show the **Playlists** section only to Navidrome administrators, between Sync and Playback.
- Use the existing section, row and switch for **Show only my playlists**. It is on by default and applies immediately.

## Ratings

- Keep ratings inside existing item menus under a small secondary **Your rating** label.
- Use five labelled, keyboard-focusable numeric buttons; the selected value uses the accent color; provide a separate **Clear rating** action.
- An unrated item says **Not rated**. The existing star remains the Favorites control.
- Song menus in collections, search and queue share controls and account value; an album's rating is independent of its songs.
- Save failures use the existing inline notice and Retry pattern, naming the affected item.

## Listening reports

- Use the existing Settings section and switch for **Scrobble to Navidrome** under **Listening history**.
- Explain that the server may forward reports to configured services.
- Reporting errors reuse the bounded inline notice area with a named song, wrapped copy and Dismiss.
- Only definitely rejected completed submissions offer Retry; uncertain results explain why they are not automatically sent again.
- Playback remains usable while a notice is visible.

## Downloads

- Approved NAV-28 layout A: an **Available offline** shelf on Home using the same collection cards as Albums and Playlists.
- **Manage** opens Downloads within Home; keep exactly four sidebar destinations.
- The manager uses virtual compact rows with sleeve, title, completed-song count, bytes and existing Cancel, Retry and Remove pills.
- Selection details reuse the collection header, playback controls and virtual track table.
- Local availability uses a small accent check; queued, transferring and failed tracks use muted or error status icons with accessible labels and per-track Cancel/Retry.
- Preserve the collection's ordering and duplicate occurrences.
- Offline Home retains the shelf and Manage, with a quiet Working offline label and Reconnect pill.
- Empty, loading, transfer and storage failures remain distinct.
- Put Open downloads offline below the existing sign-in controls.
- Reuse Palette, Inter, spacing, artwork fallbacks, focus behavior and responsive collection sizes; no fifth navigation destination or new shell.

## Sync feedback

- Keep account sync inside Settings using the existing 18-pixel section heading, outlined panel, 15-pixel pending count and 13-pixel muted details.
- Show last sync in UTC and ordinary Retry, Reconnect and Dismiss buttons.
- Failure rows wrap at narrow widths and list the item name above the explanation.
- Uncertain listens explain why they will not be resent and offer only Dismiss.
- Render at most eight failures at once; resolving them reveals later entries.
- A compact inline banner below the top bar links to this section when attention is needed.
- Do not add a sidebar destination or change the collection layout.

## Audio cache

- Keep Audio cache in Settings after Playback with the existing outlined section, switch, size dropdown and ordinary Clear/Retry pills.
- Show usage in muted 13-pixel text. Explain retained active files and failures inline with wrapping text.
- Use the same controls and spacing at narrow widths; do not add a navigation destination.

## Autoplay exclusions

- Use **Exclude from autoplay** and **Include in autoplay** in the shared item menu, album More menu and queue song menu.
- The artist header supports the same right-click menu as artist cards, without another permanent header control.
- Keep exclusions in Settings with the existing section, muted explanatory copy, compact title/kind rows and Include pills.
- Render eight entries per page with ordinary Previous/Next controls.
- Explain that account-local rules are additive and leave direct playback available.
- Keep four sidebar destinations, collection grids and existing typography.
- Behavioral details: [Autoplay](queue-autoplay.md).
