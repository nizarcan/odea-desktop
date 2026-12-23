---
title: Shuffle and repeat
parent: Queue rules
description: How queue modes reorder and repeat the collection without losing manual additions.
nav_order: 36
---

Changing shuffle or repeat preserves the current entry, position, pause state and player generation.

## Shuffle

- Shuffle only reorders the remaining collection.
- Manual additions stay first, including albums still loading.
- Shuffled order remains stable as playback advances and the view redraws.
- Turning shuffle off sorts remaining collection occurrences back into original play order, without restoring consumed or removed occurrences.
- Starting a chosen song while shuffle is enabled puts it first, followed by every other occurrence in that collection once.
- Changing shuffle from any collection page affects the playing collection without starting the viewed one.

## Repeat

- Repeat cycles **Off**, **All** and **One**.
- Off stops after the last occurrence.
- One restarts the current occurrence on natural completion; explicit Next still consumes the visible head when one exists.
- All repeats the underlying collection, with explicit manual additions played once.
- Without an underlying collection, All repeats current and upcoming manual songs captured when mode is enabled, including later additions.
- Song data is shared across cycles.
- A future cycle appears in Next up when the current collection has no more upcoming tracks. Its entries have new occurrence IDs.
- Starting that cycle consumes its visible head.
- Turning All off discards only a cycle that has not started yet; a cycle already playing continues normally.
- Removal excludes that occurrence from subsequent cycles until a new collection starts.
- In a standalone manual loop, Clear retains only the current song in the loop.
- New explicit additions postpone the standalone loop preview until those additions play, so pending albums can resolve before the next cycle is prepared.

## Interfaces

- Existing command and media interfaces report and set the same modes as native controls.
- Control appearance: [Player panels](player-panels.md).
