---
title: Library requests
parent: How Odea connects
description: Page freshness, paged library reads, discovery orders, search, playlist lists, artist pages and Home lookups.
nav_order: 22
---

Library reads share request slots and a navigation cancellation group. Paged queries share a cache and reject stale responses.

## Page freshness

| Opening a page | Request |
| --- | --- |
| Answered in the last 5 minutes | none |
| Answered earlier this session | the held page shows at once and refreshes behind |
| Never answered, or the last read failed | the page loads |
| Refresh, Reload or Retry | always |

- This covers Home's recent plays, Favorites, the playlist list (including **Add to playlist**), and playlist, artist and album pages.
- The 64 most recently left playlist, artist and album pages stay in memory. Signing out or reconnecting drops them.
- A failed refresh keeps the held page, and the next visit asks again. A playlist or artist deleted on the server is reported as unavailable.
- A confirmed playlist edit updates the held page and list. An append to a playlist that is not open, or an edit without a known outcome,
  makes the next visit read that playlist.
- A biography, similar artists and appearances last the session unless the page is reloaded.

## Albums, songs, genres and artists

- Album lists, songs and genres load 200 items per page. A page shorter than that is the last; album lists also end where the server's
  `x-total-count` header says.
- Album pages use `getAlbumList2` and `getAlbum`. Songs enumerates `search3` with an empty query and zero artist/album counts. This follows the
  OpenSubsonic empty-query contract and requires the response's `openSubsonic: true` declaration; legacy servers show an unsupported message instead of an
  apparently empty library.
- Genres uses `getGenres`, then independent `getSongsByGenre` and `getAlbumList2(type=byGenre)` pages. Genre names are passed unchanged, including whitespace, punctuation and Unicode.
- Artists uses one `getArtists` request and flattens its alphabetical index in server order. The endpoint has no paging: the whole list arrives at once.
- Eight cached query slots share a 20,000-item inactive-page allowance. The active page grows only through demand paging; leaving an oversized
  page evicts it. IDs are deduplicated in server order, and a repeated page stops automatic loading.
- Session, query, request and offset guards reject late pages. Failed pages retain loaded rows; Retry repeats the failed offset, including a
  failed refresh.
- Tables and grids virtualize their rows. Back navigation restores cached selection and scroll position. No browse index is persisted to disk.

## Album discovery orders

- The Albums order menu extends `getAlbumList2` with `frequent`, `recent`, `random` and `byYear`. Year bounds are inclusive integers from 1 to 9999 with `fromYear` no later than `toYear`;
  invalid input never starts a request.
- Frequent and recent use account history from all clients. The sidebar uses the merged [Home history](#home-history-and-artist-covers). Discovery
  views share the paged-query cache and stale guards while leaving the sidebar library available.
- Random fetches one selection of up to 60 albums and disables further paging because independent random requests do not define a stable
  continuation. This sample stays cached for the account session even when other query caches expire.
- Only explicit Refresh requests a new sample; failures and cancelled refreshes keep the prior selection.

## Search and playlist lists

- Search waits for a 300 ms pause in typing or an explicit submission. It sends `search3` and resolves playlist matches locally, requesting `getPlaylists` only
  when the shared playlist list is not loaded or no longer [fresh](#page-freshness), and that answer becomes the shared list. Editing or clearing the term cancels both requests; responses must match the session and
  current query generation. Retry repeats only the failed request.
- Opening a playlist loads its ordered songs with `getPlaylist`. The Playlists page requests the full accessible list with `getPlaylists`, independently of search;
  Refresh keeps existing rows if it fails.
- The first playlist read of a session also calls `getUser` to read the account's `adminRole`, and waits for both answers. For administrators,
  **Show only my playlists** filters the page, Home, the shelf, search matches and Add to playlists by `owner`. Playlists without an owner stay
  visible. The full list stays in memory, so changing the setting needs no request. If the role read fails, all playlists are shown and the
  next playlist read tries again.
- Home, **Add to playlist** and the visible Library shelf in Playlists or All mode share this list and its cancellation group. Navigating between consumers retains
  the request; leaving the last consumer cancels it and rejects late results. Cycling to Albums or hiding the sidebar cancels only when neither
  Home nor Playlists still needs it.
- The shelf uses the same optimistic playlist overlays as the page, so pending creations and deletions cannot flicker back to stale server state.
  Switching modes reuses cached rows immediately and requests a refresh only when the list gains a consumer and is no longer fresh. Search filters that shared list
  locally.

## Artist pages

- Artist links use OpenSubsonic individual credit IDs where present, with the older `artistId` field as fallback for older tracks; album headers and the
  player bar link the legacy field, and names alone never create a link. The artist page uses album-artist IDs from `getArtist` to separate the
  discography from guest appearances.
- When the server returns only the discography, a paginated song-only `search3` lookup of up to 1,200 songs checks performer IDs and groups
  appearances by album ID, stopping at that cap. Both lists are shown newest first by release year, with undated releases last. Opening a release
  loads its songs with `getAlbum`.
- Artist portraits and visible release covers use the same bounded artwork cache as the library. The artist header requests a 1200-pixel portrait
  with `getCoverArt`; sleeves and portraits otherwise request 300 pixels, reduced to the 128-pixel tier when rendered small enough.
- A separate `getArtistInfo2` request asks for a biography and library-only similar artists. Navigating away cancels these reads and discards late responses.

## Home history and artist covers

- Opening Home without a [fresh](#page-freshness) answer, signing in on Home and reloading Home read one `getAlbumList2(type=recent)` page of 60 albums. Its `played` times merge with local plays, keeping the
  newer time for each item. Albums without `played` follow the dated ones in server order. A failed read keeps the saved history.
- OpenSubsonic has no recent-artists list, so server-side artists are the album artists of those albums. **Various Artists** is skipped. Local plays
  record the performers of each song.
- OpenSubsonic does not report playlist plays. Playlists appear only when played on this computer and stay ahead of their songs' albums while playing.
- Startup restores Home while authentication is pending; visible artwork requests re-arm when the client becomes available. Recent collections
  and artist metadata live in bounded, account-scoped preferences and reuse playback metadata.
- A visible recent artist whose credits omitted `coverArt` resolves it through `getArtist` on the backend's shared four-request limit. Only the opaque artwork
  ID is retained. Odea tracks up to 24 recent artists.
- Duplicate lookups and successful responses without artwork are suppressed for the session. A failed lookup can retry when the card becomes
  visible again. Signing out cancels requests and rejects late replies.
- Resolved IDs survive restarts and later playback with sparse credits, and their images use the existing artwork cache. Old album-only history
  is filled from already loaded albums. Home uses virtual rows, including expanded playlist and artist sections.

## Saved queue reads

- Queue additions are local. A whole album that is not already loaded reserves a queue position and reads `getAlbum` on the backend worker within the
  shared four-request budget, in its own cancellation group independent of navigation. Clear cancels pending album reads, and sign-out discards
  the queue and its checkpoint. No server play queue is read or written.
- After sign-in, the matching account's `navidrome-session.json` and its song file are read on a worker, and `getSong` checks the playing song. If
  that song is gone, the next one is checked instead.
- Songs without saved metadata, such as in a queue saved by an older version, are read from the server. For more than one of them, a saved album or
  playlist batch-loads with `getAlbum` or `getPlaylist` first; the rest use `getSong`.
- Song lookups keep up to four futures ready but acquire permits from the shared two-slot background request budget, so at most two restore
  requests run concurrently with other background work. Pending album additions resolve separately with `getAlbum`.
- Only the protocol's missing-item response removes saved entries; transport failures keep the checkpoint for another launch. New playback or
  queue edits cancel restoration, and the restored player is paused. No server play queue is read or written. See [Queue History and Restore](queue-history-and-restore.md).
