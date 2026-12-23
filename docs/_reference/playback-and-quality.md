---
title: Playback and quality
parent: How Odea connects
description: Stream transport, transcoding fallbacks, continuous output, autoplay requests and audio details.
nav_order: 25
---

`crates/odea-core/src/navidrome/player.rs` owns local transport and decoding. Queue ordering and mode rules live in [The queue's rules](queue.md); collection-scoped behavior is in [Autoplay](queue-autoplay.md).

## Stream transport

- Two fixed decoder workers serve the playing occurrence and one prepared successor. At most the playing occurrence and one queued successor
  download.
- Original audio uses 256 KiB HTTP byte ranges with at most 4 MiB queued ahead, plus the current block and one in-flight request (4.5 MiB
  per occurrence). At most one resolved next occurrence is prepared; preparation never skips a pending album.
- Streamed audio stays in memory unless **Audio cache** is enabled. Pausing cancels the prepared successor while the playing track's bounded reserve
  fills. Queue edits cancel obsolete preparation; stop and sign-out discard buffered audio. Stream requests keep a 15-second deadline.
- Each read checks cancellation; cancellation interrupts decoder waits without waiting for an in-flight HTTP deadline. Blocked HTTP reads
  retain their 15-second request deadline. Only bounded PCM and HTTP buffers remain in memory.

## Quality and transcoding

- Streaming quality is one current-account value saved in `navidrome.json`, defaulting to Original and resetting to Original when a different server or
  account signs in. MP3 choices request up to 64, 128, 192 or 320 kbps. On sign-in, the shared `getOpenSubsonicExtensions` cache discovers `transcoding` and `transcodeOffset`.
- Original requests `stream(format=raw)`. An MP3 choice negotiates a JSON MP3-only client profile (including platform name) and song ID through `getTranscodeDecision` when
  supported, validating declared codec, protocol, channels and bitrate. `getTranscodeStream` receives the unchanged opaque token and source-time `offset`. Tokens
  and authenticated URLs are never persisted.
- With `transcoding` supported, an original MP3 already within the requested limit keeps the ranged `stream(format=raw)` path. Legacy servers receive `stream(format=mp3,maxBitRate=...)`, with `timeOffset`
  only when advertised.
- Decisions run on the bounded backend runtime and cancel when obsolete. Converted bodies use a forward reader, never fake lengths or byte
  ranges; the decoder verifies MP3 before delivering audio, and errors do not fall back to Original.
- Reopening a converted stream seeks with a fresh server offset. Seeking a converted stream requires server `transcoding` or `transcodeOffset`
  support; legacy `timeOffset` is sent only when advertised. Without server seek support, seek and lyric-seek actions are disabled and a
  mid-song quality change is saved for the next song while the current stream stays playable.
- Supported quality changes preserve position and paused intent; playback generations reject stale replies. Paused decoding errors surface
  without pressing Play. See the [transcoding contract](https://opensubsonic.netlify.app/docs/extensions/transcoding/) and [The queue's rules](queue.md).

## Continuous output and gapless handoff

- Decoders produce stereo 44.1 kHz PCM in 20 ms blocks through a 500 ms channel per occurrence. One continuous device source gathers a 200
  ms reserve at startup or after starvation and applies EQ and limiting across track boundaries.
- Limiter lookahead is removed at startup and across late-successor handoffs, and drained at the end. Metadata and listening counters follow
  valid samples through that delay. The visualizer taps consumed, shaped audio before output volume; preparing audio never moves its clock
  or picture. A short EOF tail drains below normal reserve.
- The next track becomes current when its first valid sample reaches the output source. Repeat One reserves a distinct listening occurrence.
  Pause and queue edits cancel prepared audio atomically; seek, skip and sign-out cancel the whole chain, and a new generation cannot reuse
  a reserved handoff token.
- Failed preparation finishes the current tail before showing the next track's error. Late preparation emits ordinary buffering silence
  without counting it or repeating samples.
- Gapless coverage uses synthetic 44.1 kHz WAV, FLAC and LAME-tagged MP3 references, plus rodio's 48 kHz stereo output conversion on macOS.
  Other source rates, codec/container pairs and physical device loopback are not certified. Symphonia's gapless option honors delay/padding
  in supported pairs; enabling a decoder alone does not certify gapless support.

## Track details

- The details modal reads already loaded `Song` metadata, including optional `bitRate`, `samplingRate`, `bitDepth`, `channelCount` and `replayGain` from [OpenSubsonic Child](https://opensubsonic.netlify.app/docs/responses/child/). No extra request,
  credentials, file path or authenticated URL is used.
- Missing or invalid positive measurements display Unknown; a real zero ReplayGain stays 0 dB. ReplayGain peaks are ratios to full scale.
  ReplayGain tags alone cannot establish whether processing is enabled.
- The decoder publishes codec, sample rate, channels and available bit depth from the first decoded packet and republishes when the observed
  sample rate or channel count changes, before resampling. This is independent of the server's source metadata and selected quality.
  Processing is stereo 44100 Hz f32. The output worker reports the configured rodio stream's rate, channels and sample format; the OS or
  hardware may convert further, so this is not a DAC or bit-perfect claim.
- Facts follow the playback generation: loading or seeking clears prior observations, stale results are rejected and prepared successor
  facts stay private until the sample-aligned handoff. Inspecting another song shows its source metadata without attaching the active song's
  playback facts. The modal's selected-song snapshot stays in memory while playback changes and is discarded on dismissal or sign-out.

## Autoplay requests

- Optional Autoplay uses `getRandomSongs` with `size=20`, one refill when the final occurrence starts, under the shared four-request limit in its own cancellation
  group. No external catalogue is contacted; a failed read is retried once in the song's last 15 seconds; empty samples are not retried.
- Navigation keeps the request; Clear, disabling Autoplay, replacing playback or changing accounts cancels it, and session/request
  generations reject late results. Samples are filtered against local song, album and artist exclusions before selection.
- Modern `artists` and `albumArtists` IDs are checked without extra lookups; legacy `artistId` applies only when modern track IDs are absent. Missing IDs never
  trigger name matching. Controller rule changes recheck results and invalidate older requests. See [Autoplay](queue-autoplay.md).
