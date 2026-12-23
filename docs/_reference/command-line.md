---
title: Command line
description: Control Odea from a terminal, a status bar or a keyboard shortcut.
nav_order: 7
---

Run `odea` to start the player or raise its window. Subcommands control an open instance.

```sh
odea play-pause
odea seek -15
odea now-playing --raw | cut -f2,3
```

## Commands

Prefix each command with `odea`. Use `odea COMMAND --help` for argument details.

| Command | Effect |
| --- | --- |
| `play-pause`, `play`, `pause` | Toggle, resume or pause |
| `next`, `previous` | Move through the queue |
| `seek SECONDS`, `seek-to SECONDS` | Move by a signed offset or to an absolute position |
| `volume PERCENT` | Set volume from 0 to 100 |
| `volume-up [PERCENT]`, `volume-down [PERCENT]` | Adjust by 1 to 100 points, default 10 |
| `mute` | Mute or restore volume to 70% |
| `shuffle [STATE]` | Toggle shuffle or set `on` or `off` |
| `repeat [MODE]` | Cycle repeat or set `off`, `context` (album, playlist or queue) or `track` |
| `like` | Toggle the current song's star on Navidrome |
| `now-playing [--raw]` | Print the current track |
| `show` | Bring the window forward |
| `reload-themes` | Rescan [custom themes](settings-and-files.md#custom-themes) |

Exit status `0` means the player accepted the command. Status `1` means Odea
is closed or the running version could not handle the request.

## Now playing

`odea now-playing` prints a song summary or `Nothing playing`. With `--raw`,
an empty player prints `stopped`. Otherwise the output is one tab-separated line:

| Column | Field | Values |
| --- | --- | --- |
| 1 | `state` | `playing` or `paused` |
| 2, 3, 4 | `title`, `artists`, `album` | Tabs and newlines replaced with spaces |
| 5, 6 | `position_ms`, `duration_ms` | Milliseconds |
| 7 | `volume` | Percent |
| 8 | `shuffle` | `true` or `false` |
| 9 | `repeat` | `off`, `context` or `track` |
| 10 | `art_url` | Empty to keep the cover request token private |
| 11 | `saved` | `true` for a starred song, otherwise `false` |

Read fields by position. New fields are appended. Versions through 0.2.2
included a twelfth `device` field and always returned `false` for `saved`.

## Platforms

- **macOS:** the Homebrew cask links `odea`. For a bundle in `/Applications`,
  run `make install-cli` from the checkout or link the executable yourself:

  ```sh
  mkdir -p ~/.local/bin
  ln -s /Applications/Odea.app/Contents/MacOS/Odea ~/.local/bin/odea
  ```

- **Windows:** run `odea.exe` from the installation folder. Windows and macOS
  use loopback TCP port `47164`. Each request and reply is one line prefixed with `odea:`.
- **Linux:** the session bus method `io.github.nizarcan.Odea.Instance.Control`
  at `/io/github/nizarcan/Odea/Instance` accepts the same verb without the prefix.
  Media keys and `playerctl --player=odea` use MPRIS.
- **Flatpak:** use `flatpak run io.github.nizarcan.Odea now-playing`.
