---
title: Getting started
description: Connect to Navidrome, play a first album and troubleshoot sign-in.
nav_order: 2
---

Use an existing Navidrome account to play your library on this computer.
Start with [Build Odea](download.md) if you need the app.

## Connect

1. Enter your server's final base URL. Use HTTPS for a remote server.
2. Enter your Navidrome username and password, then select **Connect**.
3. On **Home**, select an album or playlist to open it. On a new account,
   Odea offers selections from your library until you build a local history.

| Server address in your browser | Enter in Odea |
| --- | --- |
| `https://music.example.com/app` | `https://music.example.com` |
| `https://example.com/music/app` | `https://example.com/music` |

Keep any reverse proxy path prefix. Omit `/app`, `/rest`, credentials and query parameters.
Changing the server or username clears the password field.

## Start listening

1. Select **Discover → Albums** or search with **Ctrl+F** (**Cmd+F** on macOS).
2. Select **Play** on an album or double-click the song to start from.
3. Use **Space** outside text fields to pause or resume. Scroll over the volume slider
   to adjust it in five-point steps.

Odea saves the login in your system credential store. On the next launch,
the window opens while Odea connects. Your queue and position return paused
for the same server and username. Select **Play** to resume.

**Sign out** stops playback, forgets the login and clears the saved session.
Downloaded files stay on this computer. See [Offline listening](offline.md).

## Troubleshooting

| Symptom | What to check |
| --- | --- |
| No window opens | Look for display or graphics errors in `odea.log`. See [file locations](../_reference/settings-and-files.md). |
| Redirect error | Enter the destination URL directly, including its path prefix. |
| Temporary connection failure | Check connectivity, then select **Connect** again. Odea retains the saved login. |
| Login works but is forgotten | Unlock Keychain, Credential Manager or Secret Service. Odea can play music while the store is unavailable. |
| Original audio stalls or fails to seek | Check HTTP byte-range support on the server and proxy. See [streaming quality](playback.md). |

Next: [browse the library](using-odea.md), [edit a playlist](playlists.md)
or [control playback from a terminal](../_reference/command-line.md).
