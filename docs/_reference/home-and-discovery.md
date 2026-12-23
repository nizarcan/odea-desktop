---
title: Home and discovery
parent: Design language
description: Home shortcuts, listening statistics, album orders and browse views.
nav_order: 32
---

Home, listening statistics and discovery views reuse the shared shell, cards and feedback.

## Home

**Quick return**, option A approved for NAV-33, is the startup page; Albums is reached through Discover.

- Preserve the sidebar, top bar, player and paused session restoration.
- Use the shared page heading for the welcome title and subtitle. Its refresh icon reloads recent plays, playlists and albums.
- Show up to six recently played collections as 72-pixel compact tiles, merging this computer's history with the account's server history.
- Use three columns when content is at least 720 pixels wide and two otherwise.
- Use existing surface/hover colors, 6-pixel corners, artwork and truncated collection labels.
- Clicking a tile opens its album or playlist; it does not start playback.
- Below shortcuts, use 20-pixel section headings for **Your playlists** and **Recently played artists**.
- Playlists reuse the exact album/playlist card grid; artists use the existing 148-pixel circular portrait treatment.
- Show one row initially; **See more** and **Show less** expand or collapse the section in place.
- Virtualize the entire Home list, including expanded sections.
- A first visit shows a brief welcome and **From your library** album cards instead of invented listening history.
- A refresh turns the refresh icon and leaves the cards in place. The Loading row appears only before the first answer; failures keep inline feedback above the retained cards.
- **Available offline** appears once downloads are read, and only when there are any or the read failed.
- Order both recent sections by play time. A server answer never moves a newer local play down. The sidebar's **Recently played** order follows the same list.
- A failed history read shows Retry under **Recently played** and keeps the saved tiles.

## Listening stats

- Use the Listening stats pill in Discover and the shared page heading, with the source as its subtitle.
- Put the last completed refresh in muted text, then quiet total-play and estimated-time metrics.
- Top songs, albums and artists use compact 58-pixel ranked rows with ordinary hover and keyboard focus.
- Show three columns when content is at least 780 pixels wide; otherwise stack sections.
- Preserve the shell, player and collection grids.
- Selecting a song opens its album and selects that track; ranking rows do not start playback.
- Show partial, unavailable, empty, first-load and failed-refresh states inline; retain a usable previous summary. A later refresh only turns the refresh icon.

## Album discovery

- Keep the Albums heading and shared sleeve grid. The shared page heading carries the order menu and the refresh icon.
- Offer recently added, name, frequently played, recently played on server, random selection and year range.
- Keep the selected order visible, with applied year bounds when relevant.
- Year inputs reuse existing 34-pixel text fields, muted labels and Apply button; the row wraps at narrow widths.
- Invalid input shows inline feedback while retaining the last applied range and its albums.
- Server-history modes explain their source in muted text; their results do not replace the sidebar's local listening history.

## Songs, artists and genres

- Use Discover pills and the shared page heading.
- Artists is a virtual grid of shared collection cards with the existing 148-pixel circular portrait and a muted release count, in server name order.
- An artist card opens the artist page and carries the artist context menu.
- Genres is a virtual list of the server's exact names with muted song counts and existing hover/chevron treatment. Do not invent artwork or colors for genres.
- Inside a genre, Songs and Albums use existing pill controls to switch views.
- Songs reuses the collection track table and its selection, sorting, playback, queue and playlist actions.
- Albums reuses the exact album card grid.
- Keep tabs independent: a compilation track can match a genre without its whole album matching.
- Keep loading, retry, empty and end-of-list feedback inline at the end of each list.
- Failed requests preserve loaded rows; back navigation keeps the cached page's scroll position.
