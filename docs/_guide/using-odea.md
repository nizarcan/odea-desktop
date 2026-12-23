---
title: Browse and search
description: Find albums, artists and tracks, and see recent plays and server statistics.
nav_order: 3
---

Use **Home** to revisit recently played music and **Discover** to explore the server library.

## Find music

| Starting point | Action |
| --- | --- |
| Home | Open an album, artist or playlist. The play overlay starts audio. **See more** expands a section and **Show less** collapses it. The refresh icon beside the page title reloads the page. |
| Library shelf | Click the heading to cycle **Albums → Playlists → All**. Filtering and sorting follow the selected mode. |
| Library options | Switch between list and grid or hide the sidebar. **Show sidebar** in the top bar restores it. |
| Discover → Songs | Scroll to load more songs. The server must advertise OpenSubsonic. |
| Discover → Genres | Switch between songs and albums to find tracks on compilations. |
| Discover → Artists | Browse in server order. Select an artist or a linked credit to open their page. |
| Favorites and Playlists | [Manage collections, stars and ratings](playlists.md). |

**Settings → Appearance → Track list** offers compact, comfortable and artwork rows.
Album pages use comfortable rows when the artwork style is selected.

## Search

1. Focus the top bar with **Ctrl+F** (**Cmd+F** on macOS). Type a title or name.
2. Select a result with **Up** or **Down**. **Enter** plays a song or opens an
   album, artist or playlist. **Retry** reloads only a failed section.
3. Clear the box to see the last ten submitted searches for this server and
   username. Choosing a result or reusing a term moves it to the top. Select **×** to remove it.

## Albums and artists

- The Library shelf remembers a separate sort order per mode. **All** starts in
  name order. **Recently added** applies only to albums.
- Playing an album or playlist scrolls the shelf to it. In **Recently played** order it
  moves to the top.
- In **Discover → Albums**, choose **Year range** for inclusive dates,
  **Frequently played** or **Recently played on server** for account history,
  or **Random selection** for up to 60 albums until refresh or sign-out.
- Select **See more** in **Discography** to browse every release. **Albums** and
  **Singles & EPs** filters appear when both types are available.
- **About** shows the biography. **Similar artists** links to your library.
  **Appears on** lists guest credits, newest first. **Back** restores your place.
- Open a song's menu for **Go to album** or **Go to artist** when the server
  supplies a matching ID. The current page is omitted from the menu.
- Click an album cover to fit it to the window. **Save image** saves a JPEG or PNG.
  **Escape** closes the viewer and returns focus to the cover.

## Listening history

**Home** and the sidebar's **Recently played** order combine plays on this computer with
the albums your account recently played in any Navidrome client. Home checks the
server each time you open it. Playlists count only when played on this computer.
**Discover → Listening stats** uses account-wide server counts. **Refresh** scans
the library for total plays, estimated listening time and the top ten songs,
albums and artists. Odea marks missing counts or incomplete metadata.
Selecting a song opens its album and highlights the track without starting it.
