---
title: Shell and navigation
parent: Design language
description: The fixed application shell, sidebar, Discover pills and Library shelf.
nav_order: 31
---

The application shell stays fixed while pages change. Navigation preserves playback, history and saved scroll positions.

## Shell

- Keep the left library sidebar, top navigation/search bar and bottom player in their existing positions. Page changes do not replace the player.
- The top bar is 56 logical pixels high and the player bar is 88. Respect the platform titlebar inset and the user's zoom and sidebar width.
- Ordinary page content has 24-pixel horizontal padding. Artist pages keep their deliberate full-width portrait treatment; do not copy it to albums or playlists.

## Primary sidebar

- Keep exactly **Home**, **Playlists**, **Favorites** and **Discover**, in that order.
- Reuse existing Lucide icons, navigation row, text, hover treatment and keyboard accessibility.
- Keep the Library shelf below. Do not add each discovery feature back to the primary sidebar.

## Discover

- Discover opens Albums and groups **Albums**, **Songs**, **Artists**, **Genres** and **Listening stats** in a shared top row of existing 32-pixel pills with 8-pixel gaps, wrapping at narrow widths.
- The active pill uses the accent treatment. Keep 20 pixels before the page heading and existing 24-pixel page padding.
- All five destinations retain pills; album-order and genre drilldowns keep their parent pill active. Album and playlist detail pages stay unchanged.
- Navigation preserves playback, back/forward history and saved scroll positions.

## Library shelf

- Use the approved **Quiet shelf** layout below the existing divider: muted 12-pixel Library heading with Search and Library options icons, 48-pixel header, label aligned with the navigation left inset.
- Search opens the existing search field above collection controls; closing search clears its filter.
- The next 36-pixel row has a quiet 13-pixel collection button and a right-aligned sort control.
- Click or keyboard-activate the collection label to cycle **Albums → Playlists → All** in place. Keep its text treatment, hover and focus feedback; accessible help names the next mode.
- Cycling retains the search term, returns the shelf to the top and leaves the main page and playback alone. The choice persists across restarts. Keep the selected sort's full accessible name when text truncates.
- All is one combined virtual list or grid, initially ordered by name. Each mode remembers its own order.
- Name and recent-listening order work for both collection types; Recently added is album-only.
- A played album has a row even when its page of the library is not loaded. The row comes from the play history: first in Recently played, in place by name, otherwise after the loaded albums.
- Starting an album or playlist scrolls the shelf to its row once: to the top in Recently played, and only when the row is out of view in other orders. Later songs, account history and server refreshes do not move the shelf.
- Use the existing album row and artwork treatment for playlists with a Playlist subtitle.
- Type and ID together identify each entry; matching names or IDs never merge different collections.
- Playlist loading, empty and failed refresh use shared inline feedback; cached rows stay usable, including during a failed refresh. Loading shows only while the shelf has no rows; a refresh behind existing rows is silent.
- Library options uses the shared anchored menu with checked **List view** and **Grid view** choices, then **Hide sidebar**. The existing top-bar control restores the sidebar.
- Keep four navigation rows, album rows and artwork, compact layout preference, resizing and sorting intact.
