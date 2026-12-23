---
title: Stream cache
parent: How Odea connects
description: Bounded disk cache for streamed audio blocks, integrity and eviction.
nav_order: 26
---

**Audio cache** is a disposable local copy of streamed audio. It is not an offline library; use [explicit downloads](explicit-downloads.md) for dependable offline playback.

## Configuration and keys

- On by default with a 1 GiB budget, adjustable in Settings from 128 MiB to 8 GiB. A profile that saved it as off stays off.
- `navidrome::cache` stores 256 KiB blocks under `streams/` in the cache directory with an atomic versioned index.
- Keys hash the account/server scope, song ID, source format, size or duration, selected quality and converted source offset. They
  contain no credentials, authenticated URLs or transcoding tokens.
- The index records exact byte ranges, lengths and SHA-256 digests. Range gaps remain gaps; converted bodies become reusable only
  after EOF and complete coverage.
- Cache hits avoid audio requests. Streaming capability and transcoding negotiation may still contact the server.

## Workers and integrity

- Cache configuration runs on one control task; decoder and prefetch workers read and write bounded blocks and perform inline
  eviction. No cache I/O runs on the UI thread or audio callback.
- The manifest checkpoints are batched at 1 MiB and on completion or release. Ordinary usage updates are throttled to four per
  second; completion, lease-release and error updates are immediate. Incomplete files from interrupted writes are collected on
  restart.
- Read-time checks reject damaged blocks. Cache write failures leave fresh network streaming usable and expose Retry in Settings;
  a damaged complete converted cache entry reports an error instead of using partial data.
- Each entry holds at most 32,768 blocks, metadata is capped at 4,096 entries, and each entry's manifest is limited to 4 MiB.

## Eviction and retention

- Least recently used inactive entries leave first when space is needed or the limit shrinks. Clear and disabling retire all
  entries.
- Active leases keep their files readable for play and seek until released, and stop saving new bytes. Usage can temporarily
  exceed a reduced limit while leases remain.
- Entries older than seven days are discarded when the cache next opens or uses them. No timer or background download fills the
  cache.
- Sign-out retains cached bytes, but another account cannot reuse their keys. Explicit downloads are outside this budget.
- Cached files are unencrypted local media protected by the OS account. Offline mode uses only completed explicit downloads, never
  partial or cached stream data.
