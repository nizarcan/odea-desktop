---
title: How Odea connects
description: Server requests, playback and storage behavior by task.
nav_order: 1
---

Odea connects directly to your Navidrome server through the OpenSubsonic API.

## Contracts by task

| Task | Contract |
| --- | --- |
| Sign in, proxy, request budgets, credentials, restore and sign-out | [Server connection](server-connection.md) |
| Albums, songs, genres, artists, discovery, search and playlists | [Library requests](library-requests.md) |
| Playlist edits, favorites, ratings and listening statistics | [Library actions](library-actions.md) |
| Image sizes, artwork caches and saving original covers | [Artwork and images](artwork-and-images.md) |
| Requesting streams, transcoding, continuous output and track details | [Playback and quality](playback-and-quality.md) |
| Optional bounded disk cache for streamed audio | [Stream cache](stream-cache.md) |
| Server lyrics, optional LRCLIB fallback and lyric images | [Lyrics and LRCLIB](lyrics-and-lrclib.md) |
| Listening reports, offline journal and retry rules | [Sync and scrobbling](sync-and-scrobbling.md) |
| Explicit audio downloads and offline playback | [Explicit downloads](explicit-downloads.md) |

See [Getting started](../_guide/getting-started.md) for sign-in, [Queue rules](queue.md)
for playback order and [Settings and files](settings-and-files.md) for profiles and logs.

## Shared rules

- Rune views in `src/ui/desktop/` send actions through `src/app/navidrome/desktop.rs`
  to the controller in `crates/odea-core/src/app/navidrome.rs`.
- `crates/odea-core/src/navidrome/backend.rs` owns one dedicated library runtime. Network requests, decoding and disk writes stay off the UI thread.
- Requests are cancellable. Session, request, playback and account generations reject late replies so old work cannot overwrite
  current state.
- IDs are opaque strings. Authenticated URLs, tokens and credentials are never persisted in metadata, preferences, checkpoints or
  logs.
- Writes are optimistic: a control shows its result immediately, and server confirmations catch up behind it without letting
  lagging reads undo intent.
- Capability checks determine which optional server features to show or enable.
- Streaming data stays in memory unless Audio cache or explicit downloads are enabled. Neither disk cache data nor partial
  downloads is presented as reliable offline music.
- [Privacy](privacy.md) lists every outbound destination, stored data class, retention rule and sign-out effect.
