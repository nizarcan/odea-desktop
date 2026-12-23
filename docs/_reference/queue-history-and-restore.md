---
title: Queue history and restore
parent: Queue rules
description: Scrobbling, saved session checkpoints, validation and downloaded queue entries.
nav_order: 38
---

Odea restores the last queue paused after the same server and account reconnect.

## Listening history

- With scrobbling enabled, audio consumed within one play accumulates across seeks and pause/resume.
- Seeking backward does not create another completed submission.
- A natural repeat, a different queue occurrence or playing again after completion starts a new play.
- Restored paused audio sends no report until it actually starts.
- Reporting failures do not change the playing song, queue, position or pause state.

## Restarting

- `navidrome-session.json` in the state directory stores the playing occurrence, position, ordered upcoming entries, collection order, manual additions, bounded history, shuffle order and repeat state.
- Each manual occurrence keeps its own identity even when another occurrence has the same song ID.
- Pending album reservations are resolved during restoration.
- The snapshot contains opaque IDs and a hash of the normalized server URL and username, never stream URLs or secrets.
- After sign-in, [queue restoration](library-requests.md#saved-queue-reads) loads saved collections first.
  Remaining unique songs use `getSong` within the two shared background request slots.
- Only the protocol's missing item response removes a song. Other failures keep the checkpoint for another launch.
- Valid entries keep their order. A removed playing song advances to the next available occurrence at zero; a shorter song clamps the saved position.
- Restoration always pauses.
- New playback or queue edits cancel restoration; session/token checks discard late results.
- Signing out deletes the saved session; a different account never restores it.
- Writes use a same-directory temporary file, flush it, then atomically replace the checkpoint on the backend worker.
- Edits are coalesced over 500 ms. Position-only updates are limited to one every ten seconds; pause/exit checkpoint immediately.
- Interrupted temporary files are ignored. Invalid, oversized or unsupported-version snapshots are ignored without blocking login.
- Existing preferences and historical `session.json` files are unchanged. This is local restoration only; no server play queue is read or written.
- Interface rules: [Design Language](design-language.md).

## Downloaded music

- Downloaded selections use the same occurrence IDs, ordered queue, seek and prepared handoff as server music.
- Each ready Original file is opened locally.
- Removing a selection does not remove its playing or queued occurrences.
- An already open file can finish; a later play or seek reports unavailable if its last local owner was removed while offline.
- Availability icons show whether a local file is ready.
- Downloaded metadata preserves duplicate playlist occurrences while storing the audio once.

## Code and tests

- Queue model and regression tests: `crates/odea-core/src/navidrome/queue.rs`.
- Controller and transport coverage: `crates/odea-core/src/app/navidrome/queue.rs` and `crates/odea-core/src/app/navidrome.rs`.
- Rune interaction tests: `src/app/navidrome/desktop/regression.rs`.
- Related: [How It Connects](how-it-connects.md), [Settings and Files](settings-and-files.md).
