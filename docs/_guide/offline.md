---
title: Offline listening and sync
description: Download music, manage cache space and review pending changes.
nav_order: 7
---

Download songs, albums or playlists before disconnecting to play them offline.

## Download and play

1. Open the item's menu and choose **Download**. Odea saves the original audio.
2. Go to **Home → Available offline → Manage** to check progress, retry,
   cancel or remove a download. Wait for it to finish before disconnecting.
3. On the sign-in screen, use the same server URL and username and select
   **Open downloads offline**. Completed tracks support local playback and seeking.

Overlapping downloads share files. Removing one collection keeps tracks that
belong to another download. Sign-out keeps downloaded music on this computer.
Use **Manage** to remove it before giving up access to a shared computer.

## Choose how to store audio

| Property | Downloads | Audio cache |
| --- | --- | --- |
| Purpose | Offline playback | Reuse recently streamed bytes |
| Quality | Original | Selected stream quality |
| Retention | Until you remove the download | Seven days, subject to the size limit |
| Space | Separate from the cache | On by default: 1 GiB, adjustable from 128 MiB to 8 GiB |
| Management | **Home → Available offline → Manage** | **Settings → Audio cache → Clear audio cache** |

Turn off **Cache streamed audio** to keep streams in memory only. Expiry runs on access and
startup. Clearing the cache or reducing its limit preserves files in use until
the player releases them. Partial streams cannot be opened offline.
Both stores contain unencrypted audio protected by your OS account.

## Sync changes

Open **Settings → Sync** to check the last sync, retry an item or dismiss it.

- **Favorites and ratings:** Odea keeps the latest value for each item and
  sends pending edits when you reconnect.
- **Completed listens:** each play retains its original timestamp. If the server
  may already have counted it, Odea offers only **Dismiss** to avoid duplicate plays.
- **Now playing:** Odea sends these notices live. They expire when offline.

**Scrobble to Navidrome** is enabled by default. A track of at least 30 seconds
counts after you listen to half of it. Pauses, buffering and seek jumps do not count.
Repeat plays count separately. Turning scrobbling off pauses pending submissions.
See [Privacy](../_reference/privacy.md) for the data sent to your server.
