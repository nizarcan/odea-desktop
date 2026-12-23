---
title: Lyrics and LRCLIB
parent: How Odea connects
description: Server lyric lookup, optional LRCLIB fallback, parsing rules and lyric image export.
nav_order: 27
---

The Lyrics panel reads timed or plain lyrics from your server first. **Use LRCLIB for missing lyrics** is a separate, off-by-default lookup for missing server
results.

## Server lyrics

- `crates/odea-core/src/navidrome/lyrics.rs` discovers the [songLyrics extension](https://opensubsonic.netlify.app/docs/extensions/songlyrics/) through the client's shared capability cache. Opening the panel starts a lookup only when needed.
- Version 1 calls `getLyricsBySongId` with the opaque song ID. Version 2 adds `enhanced=true` and validates cue byte ranges against the unchanged UTF-8 text.
  Unusable cues keep parent line timing; entries marked as non-main translations or pronunciations are skipped instead of mixing
  into the main lyric track.
- A legacy server that rejects capability discovery falls back to `getLyrics` with artist and title. Transport failures remain retryable.
- Responses are scoped to the account, request generation and playing song ID. Changing songs clears the previous text
  immediately; seeks and pause changes keep the current document. Closing the panel cancels an in-flight lookup and leaves loaded
  lyrics in memory until the song changes or you sign out. Sign-out also clears the capability cache.
- The first usable timed document is used, falling back to the first readable plain version. Malformed entries are skipped when
  another usable document exists; oversized entries return an error. Positive server offsets make lines appear sooner. Missing,
  invalid or out-of-order timestamps disable seek and highlight actions for that document while preserving logical text order.
- Empty responses mean missing lyrics; an explicit instrumental flag or musical-note-only document has its own state. Line text is
  limited to 10,000 lines and 1 MiB; cue data stays within the 16 MiB JSON response limit and 512 words per line. Rune virtualizes
  the lines and binary-searches timestamps to update the active line from audible position.
- Timed lyrics highlight the current line; clicking seeks while keeping the current pause state. Scrolling suspends automatic
  following and **Follow** returns to the current line. Plain lyrics have no seek actions; invalid timing stays readable with a notice.
  Failed lookups offer **Try again**.

## LRCLIB fallback

- The optional [LRCLIB API](https://lrclib.net/docs.txt) runs on the library backend worker after a missing server result only with explicit Settings opt-in (`lrclib_lyrics` in
  `settings.json`). Server errors never trigger an external lookup.
- It uses a separate credential-free HTTPS client with the configured proxy policy, no redirects, a 10-second timeout, a 4 MiB
  response limit and sequential requests spaced by at least 500 ms. It sends only the recording's artist, title, album and
  duration plus Odea's name/version and project URL as client identifier. LRCLIB also receives the connection's IP address.
- No Navidrome URL, account, credentials, song IDs, audio or artwork are sent. Disabling the setting cancels pending lookups and
  removes external lyrics immediately. Account changes, song changes, closing the panel and opting out cancel work; request
  generations reject late responses.
- HTTP 429/503 responses honor integer `Retry-After` seconds (60 when absent or invalid) with jitter; there is no automatic retry. One
  shared gate pauses all later LRCLIB lookups for that interval.
- Artist, title and album must match after case and whitespace normalization; duration must differ by no more than two seconds.
  Qualifiers such as Live and Remastered are preserved. Missing or over-512-byte identifying metadata, duration outside 1 to 3600
  seconds or a mismatch produces no match.
- [Lyricsfile 1.0](https://github.com/tranxuanthang/lyricsfile/blob/main/SPECIFICATION.md) is parsed with bounded YAML depth, events and scalar bytes, without aliases or includes. Unknown versions and undefined
  nonzero offsets fall back to legacy LRC or plain text. Valid word text must reconstruct its line exactly; invalid word ranges or
  timing fall back to line timing. A missing final word end inherits its
  parent line end.
- Logical text goes to one Rune text element with colored byte ranges, preserving wrapping and bidi shaping. The view repaints
  when the active line or word changes, including while Follow is suspended. Provider lyrics stay in memory only and are never
  uploaded or published by Odea.

## Lyric images

- **Create lyric image** holds the selected song's chosen text lines, title, artist and cached cover pixels in memory while you edit; timing and word
  cues are not kept. Rendering uses native text layout and makes no network requests.
- Select up to 32 lines (16 KiB of text). The PNG is 1200 pixels wide, grows to fit the passage up to 4096 pixels tall, and never
  clips or shrinks text to fit.
- **Copy image** writes the PNG to the system clipboard and reads it back to verify the copy. **Save image** writes a PNG only to the path you choose
  through the native picker.
- Closing the preview returns to the selection and keeps the draft. Cancel, closing the Lyrics panel or signing out discards the
  draft. Exported files and copied images remain under your control.
