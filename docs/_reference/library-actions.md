---
title: Library actions
parent: How Odea connects
description: Playlist edits, favorites, ratings and listening statistics.
nav_order: 23
---

Playlist editing, favorites and ratings write to your Navidrome account with optimistic UI and bounded confirmation work.
Listening statistics are read-only.

## Playlist edits

- `createPlaylist`, `updatePlaylist` and `deletePlaylist` run on backend workers. The destination list respects the server's `readonly` flag, falling back to ownership when the
  flag is absent.
- A removal goes by position, so it reads the playlist first and writes only when the server's ordered IDs still match.
- An append, creation or deletion sends one request and leaves permission to the server. An append or creation first reads what it needs to
  recognise a lost reply (the playlist's length or the existing IDs) only when no [fresh](library-requests.md#page-freshness) list or page has it.
  Appends preserve the selected order and duplicate IDs.
- An acknowledged edit is not read back. A read that started earlier cannot undo it; a read that starts later is accepted.
- The protocol has no conditional-write revision, so this cannot lock out another client changing the same playlist between the
  check and the write.
- Each destination has independent progress, confirmation and retry. An uncertain write keeps its checkpoint: Retry reads the
  server and never blindly repeats an append or creation.
- Creation reconciles a newly returned server ID and distinguishes pre-existing playlists with the same name. Local rows stay
  visible until reads observe the change; a rejected write restores prior rows and offers recovery.
- Sign-out cancels pending work and discards account-specific checkpoints.

## Favorites

- After sign-in, opening Favorites without a [fresh](library-requests.md#page-freshness) list or a manual refresh calls `getStarred2` for starred songs, albums and artists. The overview and full
  grids share one membership set, and visible cards load `coverArt` through the same artwork cache as Albums.
- Choosing star or unstar updates views immediately and queues an account-scoped journal job; one sync job runs at a time, so an
  item has at most one write in flight. The parameter is `id` for a song, `albumId` for an album and `artistId` for an artist.
- The first attempt sends only `star` or `unstar`. The sync worker reads the item with `getSong`, `getAlbum` or `getArtist` only after a
  reply was lost or the app closed while sending.
- An acknowledged change is applied to the held list without reading `getStarred2` again. A list requested before the acknowledgement
  cannot undo it; a list requested later is accepted, including edits from other clients.
- Sign-out cancels requests and clears the visible account, while the durable journal retains pending edits for that account. See
  [Sync and scrobbling](sync-and-scrobbling.md).

## Ratings

- Song and album `userRating` metadata supplies the account's initial rating. Opening a rating menu uses the metadata already
  held from this session, where an omitted rating means unrated, and sends no request.
- A menu reads `getSong` or `getAlbum` only when the value comes from an earlier session or a download, or was last read or written here more
  than five minutes ago.
- Choosing 1 to 5 or clearing to 0 updates all open menus immediately and queues a desired-state journal job. The sync worker
  calls `setRating` through the same authenticated client and proxy policy as library requests, and reads the item with `getSong` or `getAlbum`
  only after an uncertain acknowledgement. Favorites use their own endpoints and state.
- Writes serialize and coalesce rapid edits to the latest intention. A lagging menu read cannot undo an unsettled desired value;
  once confirmed, neither older metadata nor a menu opened in the next five minutes replaces it.
- Rejected changes keep the intended value and identify the item under Settings > Sync with Retry or Dismiss. A pending durable
  edit suppresses ordinary rating-menu refreshes; a later menu read can observe external edits once local intent is confirmed.

## Listening statistics

- **Listening stats** runs a sequential `search3` song scan requesting 500-song pages on first entry or explicit Refresh, on the library worker under
  the shared two-slot background budget. Leaving the page or signing out cancels it. It requires `openSubsonic: true`, as Songs browsing does.
- The summary is cached only for the account session, with no background refresh or persisted listening database. Failed scans
  retain the previous completed summary and timestamp.
- A page shorter than 500 songs ends the scan. Repeated full pages, more than one million songs or more than 64 MiB of scanned
  identifying metadata stop the scan with an error instead of reporting incomplete totals as complete.
- Each unique song's optional `playCount` contributes once to total plays. Missing counts differ from zero. Album and artist groups use
  stable IDs with duplicate artist credits removed per song; ties use ID order.
- Every credited artist receives the song's count, so artist totals must not be summed into account totals. Listening time is an
  estimate from known duration times play count. Missing metadata is labeled partial; when no song has a count, totals are labeled
  unavailable.
- Only ten entries per ranking reach the UI. The scan retains IDs and group counts.
  UTC timestamps show when the scan finished.
