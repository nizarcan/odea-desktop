---
title: Server connection
parent: How Odea connects
description: Authentication, proxy policy, request budgets, saved sign-ins and sign-out.
nav_order: 21
---

Odea sends OpenSubsonic requests only to the Navidrome base URL you enter. Redirects, query credentials and URL fragments are
rejected, and authenticated URLs are never persisted.

## Sign-in and transport

- The server URL accepts `http://` or `https://` with an optional path prefix, for example `https://example.com/music`; embedded credentials, queries and fragments are
  rejected. Use HTTPS: plain HTTP exposes the username, salted token and request parameters in transit.
- Each `/rest/<method>.view` request carries `u`, a fresh random salt `s`, token `t=md5(password+s)`, `v=1.16.1`, `c=Odea` and `f=json`. Tokens are never reused or stored.
- JSON requests use an 8-second connect timeout, 30-second total timeout, a 16 MiB body limit and no redirect following. Streams
  and downloads use an 8-second connect timeout, a 15-second request or read timeout and no redirects.
- Errors omit request URLs and untrusted server messages. Protocol errors 40 to 44 report sign-in failure; 50 reports missing
  permission; 70 is treated as a missing item.
- The desktop app uses your system proxy settings (environment variables, plus OS proxy settings on macOS and Windows) for server,
  stream, download and LRCLIB requests. There is no separate proxy screen in Odea.
- `getOpenSubsonicExtensions` is requested once per authenticated client. Servers that reject it are treated as having no optional extensions; transport
  failures remain retryable.
- Reconnecting to the same account keeps the extensions and the account's roles if `ping` reports the same `serverVersion`. Signing out drops them.

## Request budgets and cancellation

- `crates/odea-core/src/navidrome/backend.rs` runs a dedicated two-worker Tokio runtime. Blocking decode, file and credential-store work run on their own workers, never
  on the UI or audio thread.
- Four shared request slots serve ordinary library calls, playback plans, queue album reads, autoplay and scrobbles. Artwork has
  four dedicated fetch slots; listening stats, artist appearances, lyrics and queue restoration share two background slots. Sync
  and downloads use separate workers.
- Session, request, playback, account and preference generations reject stale results. Navigation, account changes, sign-out and
  obsolete playback plans cancel their request groups.

## Saved sign-in and sign-out

- After a successful `ping`, the server URL, username and password are saved together as one grant in the platform credential store:
  Keychain on macOS, Credential Manager on Windows, Secret Service on Linux (service `io.github.nizarcan.Odea`).
- Credential-store calls run on a dedicated worker with a 20-second timeout, so a locked store does not block playback or
  shutdown. There is no plaintext fallback. A save is read back; if the store is unavailable or locked, the password stays in
  memory for that session and Odea reports the failure.
- Startup reads the saved grant on a worker and checks `ping` before loading the library. The main window shows a loading
  indicator during both steps. The login form appears only when restoration or connection cannot complete. Demo
  mode never restores or saves a login.
- Sign-out first writes a non-secret revocation marker under `credential-storage/` in the state directory, then deletes the saved grant. Even if
  deletion fails, later launches do not restore the login and Odea reports the failure.
- Sign-out stops playback and clears the signed-in account, library and artwork from memory. In-flight requests are canceled,
  queue restoration is deleted, and account-scoped checkpoints are discarded where their page says so. The sync journal, autoplay
  exclusions, stream cache, saved covers and explicit downloads follow the retention rules in their pages.
