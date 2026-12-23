---
title: Collections
parent: Design language
description: Shared album and playlist browsers, collection pages, track rows and artwork viewer.
nav_order: 33
---

Albums and playlists share a layout. Adapt the metadata and actions to each collection.

## Collection browsers

- Albums and Playlists screens use the same artwork card grid. A playlist browser must not become a text list or reuse search-result rows.
- Share the card component and responsive column calculation with Albums: 172-pixel cards, 12-pixel padding, 148-pixel square artwork with 6-pixel corners, 7-pixel column gaps and 240-pixel rows.
- Keep the same title typography, secondary metadata, hover surface, focus behavior and circular playback overlay.
- Use server artwork when available and the existing cover fallback otherwise.
- Virtualize grid rows so a large playlist library does not build every card each frame.
- A card opens that collection's detail page. Its playback overlay starts the collection from the top. Metadata or action differences do not justify a separate card design.
- Reserve compact destination lists for search results and selection dialogs.

## Playable collection pages

Albums and playlists use the same header, action row and track table.

| Element | Existing album pattern |
| --- | --- |
| Artwork | Square sleeve, 6-pixel corner radius; existing fallback when absent |
| Header layout | Artwork beside a flexible text column, separated by 24 pixels |
| Responsive size | 212-pixel art and 56-pixel title when content exceeds 720 pixels; otherwise 160 and 40 |
| Collection type | 12.5-pixel, medium-weight label above the title |
| Title | Weight 700, wrapping in logical text order |
| Metadata | Secondary color, approximately 14 pixels; creator, applicable year, song count and duration |
| Action row | 56-pixel circular accent Play/Pause, then supported secondary icon controls; 18-pixel gaps |
| Track heading | Number, title and duration columns with existing divider and sorting behavior |
| Track rows | 56-pixel comfortable or artwork rows, 36-pixel compact rows; shared selection, hover, active-song and context-menu treatments |

- Use a playlist's artwork and owner only when the server supplies them. Song counts and duration describe loaded contents.
- Do not invent an artist, release year or album-favorite action for a playlist. Unsupported operations must not appear functional; disabled controls stay consistent until implemented.

## Track rows and menus

- Single-click selects a track; double-click plays it; the row number/play control starts direct playback. Enter plays the selected occurrence.
- The same keyboard, selection, sorting and context-menu code serves both collection types. Repeated song IDs remain separate occurrences.
- Playing a sorted view uses its displayed order; the active-row marker follows the occurrence.
- Song menus offer **Go to album** and **Go to artist** for the loaded track. Album menus offer **Go to artist** for the primary credit. The queue menu carries the same navigation.
- Hide a destination item when its page is already open; omit it when the menu has no loaded album or artist to name.
- Track rows follow the **Track list** setting: Comfortable shows the title over credits; Compact puts both on one line.
- Artwork rows keep the comfortable two lines and add a 40-pixel cover between number and title on playlists, song lists and downloads. Artwork-style album pages keep comfortable rows because every row would repeat the album cover.

## Artwork viewer

- The album header sleeve opens a centered native modal without changing the collection layout.
- Reuse overlay, outline, shadow, 12-pixel corners, 24-pixel padding and existing 32-pixel pill buttons.
- The panel is at most 900 pixels wide and leaves 8 pixels at each window edge.
- Show a single-line 20-pixel bold album title, complete aspect-fitted artwork, quiet inline status and Close/Save buttons.
- The thumbnail remains visible while larger artwork loads. Retry appears inline on failure; Save is disabled until validated image bytes are ready.
- Escape and Close return focus to the album sleeve. Portrait, landscape and square images retain complete bounds in narrow and normal windows.
