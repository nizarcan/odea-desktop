---
title: Privacy
description: Outbound requests, local data, retention and sign-out effects.
nav_order: 4
---

Odea has no analytics, telemetry, advertising or hosted service. It contacts your Navidrome server and, only when you enable it, LRCLIB.

## Outbound requests

| Destination | When | Data and rules |
| --- | --- | --- |
| Your Navidrome server | Sign-in and every server feature | [OpenSubsonic calls by task](how-it-connects.md#contracts-by-task) |
| Your server's external integrations | Controlled by your server administrator | Navidrome may forward metadata, artwork or scrobble reports to services configured on that server. Odea makes no direct connection to those services. |
| LRCLIB (`lrclib.net/api/get`) | Only when **Use LRCLIB for missing lyrics** is explicitly enabled and your server has no lyrics | Sends artist, title, album, duration, Odea name/version and project URL; LRCLIB also receives your IP address. No Navidrome URL, account, credentials, song IDs, audio or artwork are sent. |
| System proxy | When configured on your computer | Odea uses system proxy settings (environment variables, plus OS proxy settings on macOS and Windows) for server, stream, download and LRCLIB requests. Odea has no separate proxy screen. |

- Core calls include `ping`, `getAlbumList2`, `getAlbum`, `getSong`, `getCoverArt`, `stream`, `search3`, `getUser`, `getPlaylists`,
  `getPlaylist`, `getStarred2`, `star`/`unstar`, `getArtist`, `getArtistInfo2`, `setRating` and `scrobble`; requests carry IDs, search
  terms, ratings, scrobble timestamps and other operation parameters as needed.
- Subsonic authentication sends your username, a fresh random salt and a token derived from your password with every request. Odea accepts
  HTTP or HTTPS, but only HTTPS protects those parameters in transit; plain HTTP exposes them. Authenticated URLs are never stored in
  metadata, preferences, caches or media metadata.
- Playback quality negotiation sends the song ID, client decoder profile (including platform name) and requested bitrate to your server;
  converted streams receive an opaque token and source offset only from your server. Tokens and authenticated URLs are never persisted.
- Odea refuses HTTP redirects, including on streams and downloads, and app errors omit request URLs and untrusted server error text. Server
  and proxy access logs are controlled by their administrators and may record request URLs.
- Odea does not contact another music service, download web fonts, fetch external emoji or run an automatic update check. Local preferences,
  logs and queue files stay on this computer in the [settings and files](settings-and-files.md) profile.

## Local data

- **Saved login:** server URL, username and password as one grant in the system credential store (Keychain, Credential Manager or Secret Service).
  Sign-out deletes it; a non-secret revocation marker under state `credential-storage/` prevents restoration if deletion fails.
- **`navidrome.json`** in the config directory: server base URL, username, recent collections (up to 100), Home history (at most 24 collections and 24
  artists, each field up to 1 KiB), up to 10 submitted search terms per server and account, streaming quality, autoplay preference and
  account-keyed exclusions, audio-cache setting and mirrored legacy playback fields.
- **`settings.json`** in the config directory: interface, library/view, volume, EQ, scrobbling and LRCLIB opt-in settings. Preferences are written
  atomically by a backend worker. Current versions never write passwords, tokens or authenticated URLs to either preferences file; a legacy
  plaintext proxy password field is dropped on the next settings save.
- **Autoplay exclusions:** stored inside `navidrome.json`, keyed by a hash of server and username. At most 2,000 rules across 32 accounts, with 1 KiB IDs and 256-byte labels;
  over-limit rules are rejected without changing existing rules, and older profiles start with none.
- **Queue checkpoint:** `navidrome-session.json` in the state directory holds opaque song, album and playlist IDs, occurrence order, origin of automatic entries, position, modes
  and a hash of the normalized server and username. `navidrome-session.songs.json` beside it holds the queued songs' titles, credits, durations, ratings,
  cover IDs and formats. No passwords, signed URLs or audio. After sign-in the playing song is checked with `getSong`; sign-out deletes both.
- **Sync journal:** state `sync/<account hash>.json` and its `.json.favorites` sibling hold pending values, small item metadata, original listen timestamps, up to 10,000 cached favorites and
  10,000 recently confirmed ratings. Up to 10,000 pending entries; each file is capped at 16 MiB. Retained across sign-out and never reused
  by another account.
- **Stream buffers:** memory only. Up to 96 MiB of recently streamed audio, discarded on stop, sign-out and quit.
- **Stream cache:** cache directory `streams/` holds disposable 256 KiB audio blocks and a SHA-256 digest index under hashed account, server, song, format,
  quality and offset keys. On by default, unless your profile saved it as off; turning it off removes the stored audio. 1 GiB default limit, 128 MiB to 8 GiB. Entries older than seven days are discarded on startup or
  next use. Retained across sign-out but not reusable by another account.
- **Explicit downloads:** state `downloads/<account hash>/` holds selected metadata, ordered selections, completion records and audio files. Manifest limited to 16 MiB, 1,000
  selections and 10,000 tracks; each file is limited to 8 GiB. Persist until removed, including after sign-out.
- **Cover cache:** cache directory `covers/` holds up to 256 MiB of resized covers, each with its `ETag` and a digest, under hashed server,
  account, cover ID and size keys. No IDs, addresses, account names or URLs. Always on. Retained across sign-out but not reusable by another
  account; **Clear audio cache** deletes it. Original covers stay in memory, and exported files are written only to the path you choose.
- **Logs:** state `odea.log` holds startup diagnostics and errors without passwords or authentication responses and is replaced on each launch. Local
  development and QA artifacts are not part of distributed builds.

## Sign-out, offline and retention

- Sign-out disables automatic sign-in, deletes the saved login (or leaves the revocation marker if deletion fails and reports that failure),
  stops playback and clears the active account, library and artwork from memory.
- Queue restoration is deleted on sign-out. [Sync and scrobbling](sync-and-scrobbling.md) journal work, [autoplay](queue-autoplay.md) exclusions, [stream-cache](stream-cache.md) bytes, [saved covers](artwork-and-images.md#disk-cache) and [downloads](explicit-downloads.md) persist with account-scoping so another
  account cannot reuse them.
- Recent collections and Home history stay on this computer across restarts and reset when a different server or account signs in
  successfully. Home also merges the recently played albums your server reports for this account. Saved search terms stay separate per server and account, up to 10, until removed on the search page. Playback updates Home
  and recent history locally; this history is not sent as a listening report.
- Stopping and signing out end audio downloads immediately. **Use LRCLIB for missing lyrics** cancels pending lookups
  when disabled and removes provider lyrics immediately.
- Closing the track-details modal or signing out discards its in-memory snapshot. Closing a lyric-image preview returns to the selection;
  Cancel, closing the Lyrics panel or signing out discards the draft. Lyrics stay in memory until song change or sign-out, and Odea never
  uploads or publishes them.
- Explicit offline mode sends no requests. Offline playback uses only ready downloads, never partial downloads or stream-cache data, and
  artwork and lyrics are not downloaded; only covers already saved are shown. Reconnecting restores the saved sign-in flow.
- The [command line](command-line.md) reaches a running app only from this computer: a loopback socket on macOS and Windows or the session D-Bus on Linux. Local
  programs can read title, artist, album, position, volume, modes and starred state and send the same controls. On macOS and Windows this
  includes other local accounts. Replies contain no IDs, URLs, credentials or tokens. On Linux the MPRIS media interface also publishes the
  track URI containing the opaque song ID, never an authenticated URL.
- Your OS account protects locally stored audio, downloads and journal files. Odea leaves these files unencrypted.
  The sync journal and cache contain no credentials or signed URLs.
