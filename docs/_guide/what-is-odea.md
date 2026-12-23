---
title: What is Odea?
description: What you need to play a Navidrome library on your desktop.
nav_order: 1
---

Odea is a native desktop player for music on your Navidrome server.
It runs on Linux, macOS and Windows and plays audio on this computer.

| You need | Why |
| --- | --- |
| A Navidrome server URL and account | Odea reads your library through the Subsonic and OpenSubsonic APIs. |
| A network connection for first use | Sign in and choose what to [download for offline use](offline.md). |
| A system credential store for automatic sign-in | You can still sign in manually if the store is locked. |

The Rust application uses Rune for its interface and Symphonia for audio decoding.
It runs without a browser engine, telemetry or an Odea account.
See [Privacy](../_reference/privacy.md) for optional external services.

[Get started](getting-started.md) with a server, or [try a local demo](../_reference/development.md)
with sample data.
