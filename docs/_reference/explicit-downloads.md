---
title: Explicit downloads
parent: How Odea connects
description: Permission checks, transfer validation, local layout and offline playback for downloads.
nav_order: 29
---

**Download** in a song, album or playlist menu saves the original audio file through OpenSubsonic `download`. Downloads persist until removed and
are separate from the [stream cache](stream-cache.md).

## Starting downloads

- Before the first transfer, Odea checks the current user's `downloadRole`, from the playlist read's `getUser` answer if there was one, and caches permission until a failure. One download
  job runs at a time, handling both collection metadata lookups and transfers, so a slow collection lookup delays queued tracks.
- HTTP connects are limited to eight seconds and stalled reads to fifteen seconds. Files never use transcoding or the selected
  streaming quality.
- A failed track waits for explicit Retry. Completed tracks remain usable after a storage failure.

## Local layout and manifest

- Only explicitly selected song metadata and ordered membership are persisted; this is not a whole-library offline index. State
  lives under `downloads/<account hash>/`, scoped by normalized server URL and username.
- Song IDs become hashed filenames, never file paths or authenticated URLs. Overlapping selections share one Original file per
  song, while repeated playlist entries keep their play order.
- Selection intent is atomically written before work begins. Progress stays in memory and small completion records are written per
  track.
- The manifest is limited to 16 MiB, 1,000 selections and 10,000 unique tracks.

## Transfer validation and cleanup

- Transfers stream into an unpublished `.partial` file with no whole-file memory buffer.
- A completed download must match its declared length (or the original song size for a chunked response), stay within 8 GiB and
  pass an opening-audio decode through the shipping Symphonia decoder. A file that fails length or opening-audio validation, or is
  interrupted, is never advertised as ready.
- Transfer flushes and syncs the file; after validation the worker atomically publishes it. Restart requires the completion record
  and a matching file size; interrupted work restarts from zero.
- Cancel stops unfinished work; Retry preserves completed files; Remove deletes only files with no remaining selection owner.
  Downloading a cancelled song again, alone or in another collection, queues it.
- Unowned managed files from interrupted removals are collected after a valid list is loaded. Damaged or incompatible lists
  preserve their audio for recovery.

## Offline playback and retention

- Home's **Available offline** shelf opens downloaded collections. **Manage** shows unique bytes used and each selection's progress. The original track
  table and queue show local availability.
- The sign-in screen's **Open downloads offline** uses the entered server and username without requiring a password or contacting the network. Open a
  downloaded collection to resume listening after an offline launch.
- Local files use the same seek, EQ, visualizer and prepared playback path as streaming. A missing local file reports an error
  instead of silently contacting the server in offline mode. Reconnect restores the saved credential flow.
- Artwork and lyrics are not downloaded, but covers saved while browsing are shown; offline playback makes no server or LRCLIB requests.
- Downloads stay until removed, including across sign-out, and are not subject to stream-cache eviction. They are ordinary
  unencrypted media and metadata protected by your OS account. No credentials or signed URLs
  are stored.
