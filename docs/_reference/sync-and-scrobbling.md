---
title: Sync and scrobbling
parent: How Odea connects
description: Listening reports, the offline journal, retries and uncertainty rules.
nav_order: 28
---

Scrobbling reports playback to your Navidrome server. Favorites, ratings and completed listens also pass through an account-scoped
durable journal so temporary failures do not discard intent.

## Listening reports

- **Scrobble to Navidrome** is enabled by default and saved in `settings.json`. The player sends `scrobble(submission=false)` after the first consumed audio, and `submission=true` once a track of at
  least 30 seconds reaches 50% of its metadata duration in consumed PCM.
- The counter excludes buffering silence, pauses and skipped-over positions. Seeking preserves the play's count; a natural repeat
  or playing again after completion starts another occurrence. Reports carry the original playback start time in Unix
  milliseconds, including after seeks.
- The output worker uses an atomic sample counter, checks at position updates and drains the last count on transitions without
  network work in the audio callback. At most one play's counters and metadata are retained.
- Now-playing requests are ephemeral, share the four-request limit and replace unsent older announcements. Failures wait for the
  next genuine start. Account and preference generations reject late audio events and responses.
- Disabling excludes subsequent samples; enabling again cannot count an already submitted occurrence twice. Closing, canceling or
  turning off during an in-flight listen records uncertainty instead of resending it. Odea contacts only the configured server,
  which may forward reports to services configured by its administrator.

## Offline sync journal

- Favorites, ratings and qualifying completed listens enter an account-scoped journal before their network mutation. Explicit
  offline mode sends nothing. Reconnect resumes the matching account's journal; signing out retains it and another account cannot
  replay it.
- **Settings > Sync** shows the pending count, last confirmed sync (UTC), storage errors and up to eight actionable failures at a time. While
  online, Retry is offered for retryable entries and Dismiss for failed, waiting or uncertain ones; uncertain listens never offer
  Retry. A quiet banner links there when attention is needed.
- State lives in `sync/<account hash>.json` with the favorites snapshot in the sibling `sync/<account hash>.json.favorites` file beneath the state directory. The journal contains pending
  values, small item metadata, original listen timestamps and up to 10,000 recently confirmed ratings (plus the favorites
  snapshot, 10,000 entries total), with no credentials or signed URLs. Each file is limited to 16 MiB.
- The journal allows 10,000 pending entries. Writes use an exclusive sibling temporary file, flush and sync it, then atomically
  replace the prior file. Disk work runs on the library runtime's blocking pool.
- A damaged or incompatible file is preserved and no new work is sent until storage is writable. A failed save keeps in-memory
  intent and asks you to keep the app open, fix storage and retry; the old durable file remains intact.
- One sync job runs at a time, independent of navigation. Favorite and rating keys coalesce by entity; each listening occurrence
  has a boot nonce, occurrence number and start time so two plays of one song remain separate. Now-playing notices never enter the
  journal.
- A sending checkpoint is persisted before the request. Desired-state jobs write directly, because repeating them is
  harmless, and read back after an uncertain acknowledgement. A retry after a lost reply or an interrupted send reads first and
  writes only if needed; a retry after a definitely unsent request writes directly. A stale result cannot retire a newer edit; a deleted item or
  permanent rejection fails only that entry and leaves other work free.
- Definitely unsent connection failures and desired-state verification failures back off for 2, 4 and 8 seconds, then wait for
  Retry or reconnect. A restarted sending desired-state edit is safe to reconcile.
- A sending listen becomes uncertain on interruption or an ambiguous response because OpenSubsonic supplies no scrobble
  idempotency key or occurrence lookup. It is never automatically or manually resent; Dismiss removes the local uncertainty record
  without changing server counts. Definite listen rejections can be retried with their original timestamp.
- Turning scrobbling off holds unsent listens; re-enabling resumes them. Storage and server failures never pause playback.
