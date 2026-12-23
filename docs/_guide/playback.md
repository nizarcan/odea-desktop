---
title: Playback and sound
description: Control playback, manage the queue and choose streaming quality.
nav_order: 5
---

Start a song from an album, playlist or search result, then use the player bar or
[command line](../_reference/command-line.md) to control it.

## Player controls

| Control | Result |
| --- | --- |
| **Space** | Toggle play and pause outside text fields. Seeking while paused keeps the song paused. |
| **Previous** | Restart after three seconds of playback; otherwise return to the previous song. |
| **Next** | Skip to the next available song, even during Repeat One. |
| Cover | Open the album. Use the up arrow on hover to expand the cover into the sidebar, or the down arrow to collapse it. |
| Volume | Scroll over the slider to adjust by 5%. **M** mutes or restores 70% volume outside text fields. |
| **Lyrics** | [Follow timed lines, seek or export a passage](lyrics.md). |
| **Track details** | Right-click the playing track or open a song or queue menu to compare file, decoder, processing and output formats. |

## Choose what plays next

- Use **Play next** or **Add to queue** on a song, selection or album.
  Selected rows keep their displayed order. **Queue** lets you move, play or remove individual entries.
- **Shuffle** reorders remaining collection tracks. Manual additions stay first.
  **Repeat** cycles through Off, All and One.
- Turn on **Autoplay** in Queue to keep a suggestion from your library ready after the last song.
  It appears in Queue when that song starts, so **Next** can play it right away.
  Right-click a song, album or artist to **Exclude from autoplay**. Review exclusions
  in Settings. You can still play and queue excluded music yourself.
- **Clear** removes additions and suggestions while keeping the current song and collection.
  See [queue rules](../_reference/queue.md) for ordering, keyboard controls and restoration.

## Streaming quality

Choose **Settings → Streaming quality**. [Downloads](offline.md) always use Original.

| Mode | Requirements and limits |
| --- | --- |
| Original | Server and proxy must honor HTTP byte ranges. Odea reads up to 20 MiB ahead for the current song and about 20 seconds of the next one. Seeking inside that audio is immediate. |
| MP3 | Choose a ceiling of 64, 128, 192 or 320 kbps. The server must support conversion. Streams can have unknown lengths. |

Switching quality preserves position and pause state when the server supports seeking.
Otherwise the change takes effect on the next track. Conversion errors appear in
the player; Odea will not switch to a larger original file automatically.

## Audio output

Symphonia decodes MP3, FLAC, WAV, AAC, ALAC, AIFF and Vorbis. Support depends on
the container and codec. Opus is unavailable. Processing uses 44.1 kHz stereo.
The ten-band equalizer affects the visualizers before volume adjustment, so
they remain active when muted.

Playback buffers 200 ms before starting or recovering. A sustained slow connection
can still interrupt playback. [Gapless tests](https://github.com/nizarcan/odea-desktop/tree/main/tests/fixtures/gapless)
cover 44.1 kHz WAV, FLAC and LAME-tagged MP3 in software, including 48 kHz stereo
conversion. Hardware loopback, multichannel and bit-perfect output are unverified.
