---
title: Design language
description: The existing Rune interface and the rules for extending it.
nav_order: 9
---

Use the closest existing Rune view as the starting point for a new feature.

## Contract

- Base playable collections, including playlists, on the album page. Reserve compact result rows for search and selection dialogs.
- Implementation lives in `src/ui/desktop/`; shared colors, icons and dimensions live in `crates/odea-core/src/theme.rs`.
- Share components so that changes to their styling apply consistently.
- Update this guide when an approved change establishes a new pattern.

## Restored playback

- A restored listening session uses the existing paused player and queue.
- Preserve the saved occurrence, position and visible order.
- Do not add a separate resume screen or start audio automatically.
- Normal playback actions take precedence over a restoration still in flight.
- Restoration persistence and validation: [Queue history and restore](queue-history-and-restore.md).

## Topics

| Topic | Scope |
| --- | --- |
| [Design foundations](design-foundations.md) | Identity, type, color, controls, artwork, lists, feedback, review |
| [Shell and navigation](shell-and-navigation.md) | Sidebar, top bar, Discover pills, Library shelf |
| [Home and discovery](home-and-discovery.md) | Home, listening stats, album orders, artists, genres, songs |
| [Collections](collections.md) | Album and playlist grids, collection pages, track rows, menus, artwork viewer |
| [Player panels](player-panels.md) | Queue panel, track details, lyrics, lyric images |
| [Settings and feedback](settings-surfaces.md) | Streaming quality, ratings, reports, downloads, sync, cache, exclusions |

## Queue

| Topic | Scope |
| --- | --- |
| [Queue rules](queue.md) | Playback order, editing and pending albums |
| [Shuffle and repeat](queue-shuffle-and-repeat.md) | Collection reordering, loop cycles, mode interfaces |
| [Autoplay](queue-autoplay.md) | Refill, sampling, exclusions |
| [Queue history and restore](queue-history-and-restore.md) | Scrobbling, checkpoints, downloads |
