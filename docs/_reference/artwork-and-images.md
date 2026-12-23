---
title: Artwork and images
parent: How Odea connects
description: Requested image sizes, memory budgets, mounted leases and saving original covers.
nav_order: 24
---

Artwork is fetched and decoded off the UI thread and held in memory under opaque, session-scoped keys. Authenticated image URLs
never enter the interface or preferences.

## Requested sizes and decoding

| Use | `getCoverArt` parameter |
| --- | --- |
| Small rows and sleeves rendered at 128 device pixels or less | `size=128` |
| Album grids, sleeves and artist portraits | `size=300` |
| Collection headers and expanded player | `size=600` |
| Artist header portraits and backdrops | `size=1200` |
| Album cover viewer and Save | no `size`; validated original bytes |

- Each size has its own session-scoped key. Four dedicated request slots fetch cover bytes; decoded previews and display images
  are produced on blocking workers.
- `getCoverArt` responses are limited to 8 MiB. Decoding accepts JPEG or PNG up to 4096 pixels per dimension and 64 MiB of decoder
  allocation, enforces the requested maximum edge while preserving aspect ratio, and rejects unsupported or oversized images.
- Display textures are capped at 2048 pixels on the longest edge (16 MiB RGBA) for original artwork. The complete image is
  retained without cropping.
- Server-supplied artwork stays opaque: Odea requests IDs through the configured server and does not fetch external artist image
  URLs.

## Memory caches and leases

- Decoded covers have a 32 MiB budget. A separate 64 MiB cache retains downloaded bytes and 64-pixel previews, so scrolling back
  paints a preview immediately while a worker restores the full cover without another server request.
- Both caches evict the least recently viewed inactive artwork. Only a cover lost from the bytes-and-preview cache needs
  downloading again.
- Mounted tiles hold leases on the image they requested and any fallback they paint. Leased images cannot be demoted or evicted
  under cache pressure, including the stationary player cover.
- If the mounted working set exceeds its budget it takes priority until views release it; later polling trims the excess. While
  larger artwork loads, the best cached thumbnail stays visible.
- Rune manages the GPU atlas separately. Sign-out clears both memory caches. Artwork remains in memory unless you explicitly save
  a copy; explicit downloads do not download artwork.

## Original cover viewer and Save

- Opening an album cover requests `getCoverArt` without `size` under its own session-scoped Original cache key. The existing sleeve paints
  while it loads.
- The viewer texture is reduced to a maximum 2048-pixel edge (16 MiB RGBA), fits the complete image and shares the artwork cache
  budgets.
- **Save** uses the validated original bytes for PNG or JPEG artwork, a matching file extension and a native file picker. One
  background export runs at a time, writes an exclusive sibling temporary file, syncs it and atomically replaces the selected
  path. Canceling the picker writes nothing.
- This is not an automatic disk artwork cache. Offline mode fetches no artwork; sign-out clears what is held in memory.
