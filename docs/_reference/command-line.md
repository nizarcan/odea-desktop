---
title: Command Line
description: Control the running Odea and read what is playing.
nav_order: 7
---

The `odea` command controls a running instance of Odea. It does
not start a second player: each command reaches the open app, prints a reply
when there is one, and exits. Use it from a terminal, a launcher such as
Raycast, a status bar or a keyboard shortcut.

Without a command, `odea` starts the app, or brings the running one
forward.

## Commands

| Command | Effect |
| --- | --- |
| `play-pause` | Toggle playback |
| `play`, `pause` | Resume or pause; does nothing if already in that state |
| `next`, `previous` | Skip forward or back in the queue |
| `seek SECONDS` | Seek relative to the current position; negative seeks back |
| `seek-to SECONDS` | Seek to a position from the start of the song |
| `volume PERCENT` | Set the volume, 0 to 100 |
| `volume-up [PERCENT]`, `volume-down [PERCENT]` | Change the volume, by 10 unless given |
| `mute` | Mute, or restore 70% when muted |
| `shuffle [on\|off]` | Toggle shuffle, or set it |
| `repeat [off\|context\|track]` | Cycle repeat, or set it. `context` repeats the album, playlist or queue |
| `like` | Star the playing song on your Navidrome account, or unstar it |
| `now-playing [--raw]` | Print the playing song |
| `show` | Bring the window forward |

`odea --help` and `odea COMMAND --help` list the same commands.

A command exits with status 0 once the app has accepted it, and 1 when no
Odea is running or the running one is too old to understand it. The app
carries the command out as if you had used the matching control, so the window
and media controls update at once.

## Now playing

```console
$ odea now-playing
▶ Dracula — Tame Impala  [0:11 / 3:25]
```

It prints `Nothing playing` when the queue is empty. For scripts, `--raw`
prints one line of tab-separated fields, or `stopped` when nothing is loaded:

| # | Field | Example |
| --- | --- | --- |
| 1 | state | `playing` or `paused` |
| 2 | title | `Dracula` |
| 3 | artists | `Tame Impala` |
| 4 | album | `Deadbeat` |
| 5 | position_ms | `12093` |
| 6 | duration_ms | `205000` |
| 7 | volume | `46`, percent |
| 8 | shuffle | `true` or `false` |
| 9 | repeat | `off`, `context` or `track` |
| 10 | art_url | always empty |
| 11 | saved | `true` when the song is starred |

Tabs and newlines inside names are replaced with spaces, so each field is
safe to split on tabs. New fields are only ever added at the end. `art_url`
stays empty because a Navidrome cover link carries your account's request
token. Versions through 0.2.2 printed a twelfth `device` field, always
`This computer`, and always reported `saved` as `false`.

```sh
odea now-playing --raw | cut -f2,3
```

## Platforms

**macOS and Windows.** The app listens on loopback port 47164 for control
commands; nothing outside this computer can reach it. Every request and reply
is a single line that starts with `odea:`. This is also how a second
launch brings the first window forward. On Windows, use `odea.exe` from
the folder Odea was installed in.

On macOS the command is the app's own executable,
`/Applications/Odea.app/Contents/MacOS/Odea`. The Homebrew cask links
it as `odea` on your PATH. With the app from the disk image or
`make install`, run `make install-cli` from a checkout to link it into
`~/.local/bin`, or link it yourself:

```sh
ln -s /Applications/Odea.app/Contents/MacOS/Odea ~/.local/bin/odea
```

The link follows the app through updates, since they replace the bundle in
place.

**Linux.** The command reaches the app on the session bus, through the
`Control` method of `io.github.nizarcan.Odea.Instance` at
`/io/github/nizarcan/Odea/Instance`. It takes the same verb a socket
request carries, without the `odea:` prefix, and returns the same reply
line. The app is also the MPRIS player `odea`, so desktop media keys and
`playerctl --player=odea` work alongside it. In the Flatpak, run
`flatpak run io.github.nizarcan.Odea now-playing`.
