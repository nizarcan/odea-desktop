---
title: Player panels
parent: Design language
description: Queue panel, track details, lyrics and lyric image layouts.
nav_order: 34
---

Queue, track details, lyrics and lyric images share the side-panel and modal patterns. Keep the player bar fixed.

## Queue panel

- The player bar's Queue control shows or hides the queue.
- At widths of at least 1060 logical pixels, show a 320-pixel right-side panel when at least 340 pixels remain for main content.
- At narrower widths or with a wider library sidebar, the queue uses the main content area below the existing top bar.
- Keep navigation, player bar, browsing history and scroll position intact. Navigating from the compact queue returns to browsing.
- Layout A is approved for NAV-6. Reuse Palette colors, Inter, artwork sleeves and existing menu controls.
- Show Now playing separately, then Playing next with Clear for manual additions, and Next up for the collection.
- Virtualize upcoming rows: 42-pixel artwork, 14-pixel title and secondary artist text.
- Repeated songs are separate selectable occurrences. Pending albums use the same row with a spinner.
- The Autoplay switch sits below the Queue heading: shared settings switch, 13-pixel label and muted 12-pixel explanation. Loading or failure text stays inline.
- Automatic additions use a final Autoplay section with the same queue rows; Clear also cancels a waiting refill. Keep the responsive panel and player unchanged.
- Shuffle and Repeat icons keep their positions and hit areas. Enabled modes use the accent color and expose their checked state to assistive technology.
- Repeat One adds a small centered 1 inside the repeat glyph; its accessible name distinguishes Off, All and One. Collection Shuffle controls share the player control's state and behavior.
- Behavioral contract: [The Queue's Rules](queue.md).

## Track details

- Use **Track details** in the existing song and queue menus. Right-clicking the playing track opens the same song menu without another player-bar button.
- The inspector shares the playlist dialog's rounded overlay, padding, shadow, 20-pixel heading, scrolling body and Close pill.
- Keep the selected song's title and artist above quiet 13-pixel label/value rows.
- Group **Source file**, **Decoded audio**, **Processing** and **Device output** under 15-pixel headings. Use explicit units and Unknown for missing facts.
- Preserve keyboard dismissal, return focus to the originating control, and fit narrow windows without changing the shell or collection layout.

## Lyrics

- The player bar's microphone control opens Lyrics. It swaps with Queue in the same 320-pixel side panel and uses the same content-area fallback at narrow widths.
- Reuse the panel padding, heading, Close control, Palette and Inter. Closing returns to browsing without replacing the player.
- This carries forward the previous lyrics panel's ownership and the approved queue pattern.
- The heading is 28-pixel bold primary text at both window sizes. A subtle 1-pixel outline divider and breathing room separate it from content; the header stays fixed while lyrics scroll underneath.
- Lyrics use wrapping 19-pixel text. The active timed line uses bold accent text; other lines use the secondary color.
- Automatic follow brings the active line into view. Manual scrolling suspends following, with the existing pill **Follow** control to return. Plain lines are text; timed lines are accessible seek buttons.
- Do not reorder mixed-direction strings. Virtualize long documents.
- With genuine word timestamps, keep the active line bold and apply the accent only to currently timed UTF-8 ranges within the same shaped text element.
- Keep wrapping and bidi layout intact; do not split a line into separately laid-out words. Plain and line-only lyrics never simulate word timing.
- Put the source credit after the final lyric line inside scrolling content, in 11-pixel muted text.
- Keep provider controls in Settings; the lyrics panel has no provider-disable button.
- Use existing Settings section and switch components for provider opt-in, with the provider destination and metadata disclosure visible before enabling.

## Lyric images

- The image icon beside the Lyrics heading opens line selection in the same panel.
- Use existing checkbox, hover and selected surfaces. Freeze the selected song's words and metadata while editing.
- Selection order never changes the song's order. Keep Cancel and Preview below the scrolling list.
- Preview uses the existing rounded modal, border, shadow and pill buttons. Backgrounds: current Palette, dark or light.
- Artwork is optional; a missing cover leaves a clean text credit.
- The card separates a compact artwork/title/artist header from the larger lyric passage with space and an outline divider.
- Use Inter and Rune's wrapping and bidi layout without reordering strings.
- Show the rendered PNG itself in the preview so Copy and Save cannot differ. Keep editing and export actions visible below the scrolling preview.
