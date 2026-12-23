---
title: Queue rules
description: Playback order, editing, handoff and album loading.
nav_order: 2
---

Odea plays manually queued songs before the remaining tracks in the active album or playlist.

## Playback order

- The queue belongs to the current local session; each occurrence has its own ID, including repeated copies of one song.
- The current occurrence is separate from upcoming entries.
- **Next** and natural completion play the first upcoming entry, except when Repeat One restarts a completed song.
- Player generations reject position and completion reports from older selections.
- Skipping, moving tracks or seeking while paused keeps playback paused.
- **Play next** inserts a song or ordered selection at the head of **Playing next**.
- **Add to queue** appends after earlier manual additions and before **Next up**, the remaining collection.
- An album is added in disc/track order, including duplicates.
- Starting a different collection keeps manual additions and replaces the collection remainder.
- Playlist playback keeps its displayed sort order.

## Continuous handoff

- The player prepares at most the next resolved occurrence without changing the shown queue.
- Natural handoff advances current track, position, visualization and listening occurrence at the output sample boundary.
- Repeat One gets a new listening occurrence while retaining the same queue entry.
- An unresolved album holds its position; preparation never jumps over it.
- Pause and queue edits invalidate prepared audio. Its downloaded bytes stay in the [shared buffers](playback-and-quality.md#stream-transport).
- Seek, explicit Next, new selection and sign-out invalidate the entire old output chain.
- A cancelled candidate cannot pop a newly edited queue head.
- If the next track is still buffering, the playback clock waits for audio.
- If preparation fails, the current track finishes before the next track shows its error.
- No overlapping or repeated samples conceal a delay.

## Editing

- Open **Queue** in the player. It sits beside browsing at normal widths and in the content area at narrow widths. Closing returns to the same browsing page.
- Single-click selects an occurrence; double-click, its Play control or Enter plays it and skips the entries above it.
- The menu offers **Move up**, **Move down** and **Remove from queue**.
- Arrow keys select, Alt+Up/Down move, and Delete removes.
- Moves stay within the manual or collection section, preserving explicit additions before the remaining collection.
- Selection follows the occurrence ID after a move or album load.
- **Clear** removes upcoming manual and automatic additions, including pending albums. It keeps the current song, position and remaining collection.
- Previous restarts the current song after three seconds; otherwise it returns to the prior occurrence.
- Recent playback history retains at most 128 occurrences, then falls back to the current collection's preceding track. This bounds memory for a continuously fed queue.

## Pending albums

- An album request immediately reserves one visible loading row.
- Later additions keep their order even if requests complete out of order.
- A successful read replaces the placeholder with the entire album in one update; the first occurrence inherits the placeholder ID.
- A failed or empty result removes only its reservation and shows an error; add again to retry.
- Next waits if its head is still loading. Pause/resume changes the intention while waiting.
- The resolved first song becomes current at position zero; failure advances to the following entry.
- Clear cancels the wait and restores the existing current song at its position.
- Removing, skipping, clearing or signing out prevents late replies from restoring removed entries.
- Album reads run on the backend worker and survive ordinary browsing navigation. Clear and sign-out cancel requests.

## Topics

| Topic | Scope |
| --- | --- |
| [Shuffle and repeat](queue-shuffle-and-repeat.md) | Reordering, loop cycles, mode interfaces |
| [Autoplay](queue-autoplay.md) | Refill, sampling, exclusions |
| [Queue history and restore](queue-history-and-restore.md) | Scrobbling, checkpoints, downloads |
| [Player panels](player-panels.md) | Queue panel layout, track details, lyrics |
| [Settings and feedback](settings-surfaces.md) | Autoplay exclusions and sync UI |
