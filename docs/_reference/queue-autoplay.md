---
title: Autoplay
parent: Queue rules
description: How the queue picks a suggestion after the collection ends and how exclusions apply.
nav_order: 37
---

Autoplay keeps one suggestion ready after the last queued song. It is off by default, saved in preferences and requires a server connection.

## Refill behavior

- With Autoplay enabled and Repeat Off, the final occurrence requests one random library song as soon as it becomes current, playing or paused. **Next** can then play it at any time.
- Each suggestion that starts playing requests the following one.
- **Next** while the request is pending keeps the current song playing with a loading indicator, then skips when the suggestion arrives. Seek, Previous or Clear cancels that skip; a failed or empty read leaves the current song playing.
- A separate **Autoplay** section shows the suggestion after manual additions and the collection remainder. Shuffle never changes that section.
- Manual additions always come first, including an album still loading.
- When playback has reached the end and a refill is pending, adding a song starts that manual occurrence immediately, preserving the pause intention.
- Clear, disabling Autoplay, starting a new collection, enabling Repeat or switching accounts cancels the request and discards the suggestion.
- A suggestion already playing keeps playing.
- With Repeat All on, Previous treats the suggestion as an explicit song, so the repeated cycle stays last.
- Removing a suggestion also suppresses another refill for that occurrence; no late response can restore it.
- A seek while waiting resumes the selected position; the suggestion stays upcoming instead of skipping the resumed song.
- A waiting read can be cleared beside its loading label.
- Empty or failed reads end playback normally and show an inline explanation. A read that failed earlier is tried once more in the song's last 15 seconds; there is no retry loop. Toggle Autoplay to retry sooner.

## Sampling

- One random sample of at most 20 songs prefers a playable candidate different from the current song.
- A one-song library may repeat it unless excluded.
- Skip obvious unsupported formats, video and zero-duration entries; the audio decoder validates the actual stream.
- Autoplay requires a server connection; explicit downloads do not form an offline discovery catalogue.
- Automatic occurrences are stored with their origin in the local checkpoint, share song data and use the same bounded 128-occurrence history. They never grow the original collection.

## Exclusions

- Right-click a song, album or artist and choose **Exclude from autoplay**. A direct rule changes the action to **Include in autoplay**.
- **Excluded from autoplay** in Settings lists eight rules per page with an **Include** action for each. See [Settings and feedback](settings-surfaces.md).
- Rules are additive: removing a song rule leaves any album or artist rule in effect.
- Artist matching uses modern track and album artist IDs, falling back to legacy `artistId` for tracks without modern IDs. Names alone never identify an artist.
- When the server omits an album or artist ID, only available IDs can be checked.
- Rules stay on this device separately for each server/account, survive restart and sign-out, and work while offline.
- Rules do not change Favorites or server metadata.
- The currently playing song and explicit queue entries keep their order.
- A newly excluded automatic suggestion disappears immediately and its prepared audio is cancelled.
- Pending requests use a new generation with current rules; late replies cannot restore an excluded suggestion. Restored upcoming automatic entries are checked too.
- If all 20 sampled songs are excluded or unplayable, playback ends normally with an explanation. There is no retry loop or claim that the full library has no eligible songs. Toggle Autoplay to try another sample.
