---
title: Design foundations
parent: Design language
description: Identity, typography, color, controls, artwork, feedback and review rules.
nav_order: 30
---

Use the same colors, controls and feedback patterns across Odea views.

## Identity

- Sign-in and **Settings → About** use the Pocket Hi-Fi dial and Odea wordmark.
- Preserve the dial angle and orange needle (`#FF531E`) on light and dark surfaces.
- Keep the version visible in About.
- Application icon: orange field, dark dial, light needle.
- The selected theme still controls player, navigation and artwork accents.

## Type and color

- Use Inter and its real font weights through Rune's text layout.
- Keep logical Unicode text intact, including mixed right-to-left and left-to-right text.
- Read colors from `Palette`: `window` and `panel` for the shell; `surface` variants for controls and interaction; `text`, `secondary` and `dim` for hierarchy; `accent` for playback and selected states.
- Do not hard-code a dark or light palette inside a new component.

## Controls and icons

- Use the shared Lucide `Icon` set. Match neighboring icon sizes and hit areas.
- Reuse `Paint` helpers for labels, icon buttons, menus, artwork, loading and empty states.
- Text actions use the existing rounded button; a collection's main playback control uses the circular play button.
- Actions need accessible names, roles, focus and keyboard behavior. Hover-only controls still need a keyboard or accessibility path.

## Page and section headings

| Element | Rule | `Paint` helper |
| --- | --- | --- |
| Page heading | 28-pixel title, optional 14-pixel muted subtitle 8 pixels below, actions at the right edge | `page_header` |
| Refresh | One per page: the icon, always the last action in the page heading. It reloads the whole page | `refresh_button` |
| Section heading | 20-pixel title on every page, settings and search included | `section_header`, `section_title` |
| Section action | Quiet text at the right edge: **See all** opens a page, **See more** and **Show less** expand in place | `section_action`, `expand_action` |
| Failed page or list | The reason with a Retry pill beside it | `library::retry` |

- Page headings start at the same height on every page. Discover pages add only the pills above.
- Do not put a refresh control in a section heading or give one a text label.
- Dropdown arrows follow their label.
- Album, playlist and artist pages keep their artwork headers. Banners, dialogs and settings rows keep ordinary buttons.

## Artwork

- Resolution follows use: 128-pixel thumbnails for small rows when sufficient at current display scale; 300-pixel grid sleeves; 600-pixel collection-header and expanded-player images.
- Keep the cached image visible while a larger size loads, and keep mounted covers resident under cache pressure.
- The full-artwork viewer requests the original image.
- Artwork tint uses the existing palette-aware backdrop. Preserve text contrast and fallback behavior in both themes and custom themes.

## Lists and feedback

- Use the shared artwork card grid for album and playlist browsers; the collection track table for songs; compact rows for search results and destination pickers.
- Large collections use Rune virtual rows. Do not build or clone every row on every frame.
- Loading, empty, missing and failed content are distinct states. Reuse spinner, empty-state and inline retry patterns.
- A refresh never moves content already on screen. Turn the refresh icon in place; show the inline Loading row only when there is nothing to show yet, or at the end of a growing list.
- Preserve usable content on a failed refresh. A user action appears immediately; a lagging server response must not undo it.
- Keep requests, image decoding and persistence off the UI thread. Idle views should not schedule unnecessary work.

## Review before extending

- Find the nearest existing screen and share its components first. Capture the baseline before editing.
- Use `navidrome-demo` for matching before/after images at 760 × 800 and 1280 × 800 in light and dark themes.
- Also capture relevant empty, loading, error, menu and selection states.
- Include the HTML comparison required by `CONTRIBUTING.md`.
- A requested adjustment authorizes that scope. Broader changes to navigation, spacing, hierarchy or interaction still need maintainer approval.
- With no clear existing pattern, illustrate alternatives for a decision before establishing a new one.
