---
title: Lyrics and images
description: Follow a song, find missing lyrics or export selected lines as a PNG.
nav_order: 6
---

Select **Lyrics** in the player bar to read the current song's lyrics from Navidrome.
Lyrics and Queue share the right panel. On narrow windows they fill the content area.

## Read and seek

| What you see | What you can do |
| --- | --- |
| Timed lines | Click a line to seek without changing the pause state. Scroll to read ahead, then select **Follow** to resume tracking. |
| Timed words | Follow the highlighted words. Word highlighting requires timestamps from the source. |
| Plain text or invalid timing | Read the words. Invalid timing shows a notice and disables seeking. |
| Missing or instrumental lyrics | Check which state the source reported. A failed request offers **Try again**. |

## Find missing lyrics

Enable **Settings → Lyrics → Use LRCLIB for missing lyrics** to let Odea
look up missing lyrics after trying Navidrome. The lookup sends the artist,
title, album and duration to LRCLIB. Odea skips mismatched recordings and credits
the source below the final line. Turn the switch off to stop external lookups.
See [Privacy](../_reference/privacy.md).

## Export a passage

1. Choose **Create lyric image** beside the Lyrics heading.
2. Select up to 32 lines (16 KiB). **Preview** puts them in song order and
   includes title, artist and optional cached cover. The passage stays selected
   even if playback advances.
3. Choose the current theme, a light background or a dark background.
   **Edit lines** returns to your selection.
4. Select **Copy image** for the clipboard or **Save image** to write a local PNG.
   Canceling the file chooser preserves the selection.

Export uses the preview and makes no network requests. Images are 1200 pixels
wide and up to 4096 pixels tall. If the passage is too long, select fewer lines.
