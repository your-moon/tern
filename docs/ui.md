# UI spec

tern's interface combines [Linear's](https://linear.app/now/behind-the-latest-design-refresh) calm warm-neutral craft, `sar`'s tactile capsule/chip geometry, and GPUI's native 120 FPS rendering (with foundational shell/motion plumbing adapted from [zeron](https://github.com/zeronsh/zeron), MIT).

All shared design primitives live in `crates/tern/src/ds.rs` and tokens in `crates/tern/src/theme.rs`.

## Craft & anti-slop rules

- **Recessed chrome, focused canvas.** Inactive sidebar navigation stays a few notches dimmer than the active workspace so the Connections Directory and live terminal lead visually.
- **Structure felt, not seen.** Soft hairlines frame primary surfaces; minor elements (property chips, tag chips, keycaps, standard active tabs) stay borderless unless High Contrast mode is enabled. Adjacent pill options use spacing rather than vertical dividers.
- **Typography with restraint.** Geist for UI, Geist Mono strictly for real technical values (terminal cells, SSH commands, `user@host:port` addresses, jump routes, port forwards). Never use all-caps muted eyebrow headings or decorative monospace on counts.
- **Smooth, consistent motion.** Controls use `hover_fade` (100 ms ease-out enter, 150 ms ease-out exit), never instant snap hovers. All looping animations and slides honor macOS Reduce Motion.
- **Keyboard-first, mouse-second.** Every context menu captures focus (`↑`/`↓`/`↵`/`Esc`) and teaches its shortcuts with right-aligned keycaps; titlebar and sidebar icon controls expose shortcuts in tooltips.
- **Verified by eye.** Every visual change is rendered with `--features dev-shots` and inspected on real screenshots in both light and dark modes before shipping.

## Palette & Contrast (`crates/tern/src/theme.rs`)

| Token | Dark (Standard) | Light (Standard) | High Contrast |
| --- | --- | --- | --- |
| `shell` (sidebar / chrome) | `#131314` | `#F4F4F3` | Same base, elevated ink & rims |
| `terminal_background` (canvas) | `#0E0E0F` | `#FDFDFC` | Same base |
| `popup` (sheets / pills / menus) | `#1C1C1E` | `#FFFFFF` | Same base |
| `chip` (tactile chips / keycaps) | `#212123` | `#EFEFEE` | Outlined with `hairline` |
| `text` / `muted` / `faint` | `#F1F1F2` / `#949498` / `#6E6E73` | `#1A1A1C` / `#5B5B60` / `#76767C` | Boosted muted (`#C4C4CC` / `#3A3A42`) & faint (`#A1A1AA` / `#52525B`) |
| `glass_rim` | `rgba(255,255,255,0.08)` | `rgba(0,0,0,0.11)` | Solid legibility rim (`0.44` dark / `0.42` light) |
| `accent` / `success` / `warning` / `danger` | `#7985FF` / `#4CB782` / `#F2C94C` / `#EB5757` | `#5E6AD2` / `#2E9E5B` / `#C78A00` / `#D93C3C` | Preserved (WCAG >= 4.5:1 text) |

## Geometry & Primitives (`crates/tern/src/ds.rs`)

- **Radii:** `RADIUS_SHEET = 16px` (modals, command palettes), `RADIUS_CARD = 12px` (settings cards, context menus), `RADIUS_FIELD = 10px` (form inputs), `RADIUS_ROW = 9px` (directory rows), `rounded_full()` (titlebar `glass_pill`, `circle_button`, `pill_button`, session tabs, floating capsule toasts, property/tag chips).
- **Window shell:** 1320×880 default (min 900×600), 40px custom titlebar with frosted left (`Sidebar / Back / Forward`) and right (`⌘K / SFTP / Snippets`) `glass_pill` clusters; macOS vibrancy behind `GLASS_ALPHA = 0.82` (opaque on 1x displays or OS Reduce Transparency).

## Fleet Scalability (100–500+ Hosts)

- **Virtualized lists (`gpui::uniform_list`):** Sidebar host tree (`27px` rows), Connections Directory (`42px` rows), `⌘K` host picker (`40px` rows), and SFTP browser (`27px` rows) render lazily so large fleets stay at 120 FPS.
- **Pinned Active dock:** Live sessions stay pinned at the top of the sidebar above the collapsible group tree (`Collapse all` / `Expand all`), with live status dots surfaced on collapsed group headers.
- **Connections Directory & Host Inspector:** Fixed header with inline count, pill filter bar + `All / Active / Recent` scope + `Sort` cycle, filtered group tabs, and a 304px docked Host Inspector showing copyable `ssh` command, open sessions, properties, tags, jump routes, and port forwards.
- **Unified faceted search:** `@active`, `#tag`, and `g:group` tokens work across the Connections Directory, `⌘K` palette, and sidebar search.

## Status Indicators (`crates/tern/src/indicator.rs`)

Every session state differs by colour, shape, motion, and text:
- **Connecting:** accent pulsing dot (`2.4s` sine breath, still under Reduce Motion)
- **Waiting for your answer:** hollow amber ring (host-key, password, passphrase, or connected-state vault prompts)
- **Connected:** solid green dot
- **Idle / Closed:** faint or danger dot
