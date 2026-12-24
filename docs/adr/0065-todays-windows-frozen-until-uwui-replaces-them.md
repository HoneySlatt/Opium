# 0065. Today's windows, egui and Compose, frozen until uwui replaces them

- Status: Accepted; supersedes [0006](0006-egui-for-the-desktop-window.md),
  [0022](0022-gpui-tried-and-abandoned.md), [0026](0026-the-egui-window-frozen-until-the-move.md),
  [0028](0028-the-phones-compose-screens-frozen-until-measured.md) and
  [0031](0031-opium-moves-to-uwui-during-slimeengines-stage-6d.md)
- Date: 2026-12-24

## Context

This ADR states whole, and unchanged, what five ADRs decided between 2026-10-29 and 2026-11-05 about
the two interfaces Opium has today, with the exception that ADR-0060 added on 2026-12-13.

The desktop app was to look like Apple Music on the Mac, in the spirit of Cider: a sidebar, a
floating player bar, a queue drawer, Now Playing, pages tinted by their cover. It is written in Rust
beside the services' crates, and draws nothing while nothing moves. The phone's screens are in
Jetpack Compose ([ADR-0075](0075-the-android-app.md)).

GPUI, the Zed editor's framework, was tried on 2026-11-04. The spike measured M3E's Now Playing drawn
by both on the owner's 240 Hz display:

| Case | egui, CPU | GPUI, CPU | Frames/s, egui / GPUI |
|---|---|---|---|
| Playing, window in use | 29.5 % | 51.8 % | 240 / 240 |
| Paused, window in use | 0.00 % | 0.07 % | 0 / 0 |
| Playing, window in the background | 0.00 % | 6.5 % | 0 / 28 |
| Animated cover, 25 fps | 9.1 % | 12.4 % | 25 / 25 |

GPUI drew at scale 2 on this 1.5× monitor, 1.78 times egui's pixels, and could not update a texture in
place (0.80 ms per animated-cover frame against egui's 0.002 ms).

The owner chose to migrate anyway, about 20,000 lines were ported on a patched fork, and the same day
set GPUI aside for all of their applications: they move onto uwui, the UI framework of their own
engine ([ADR-0066](0066-opium-moves-to-uwui-before-anything-else.md)). Work on egui or Compose now
would be done again there.

## Decision

**The desktop window is drawn with egui, run by eframe on wgpu** (`crates/app-desktop`), until uwui
replaces it, and no other toolkit is started:

- one system window; menus, dialogs, the drawer, popovers and tooltips are drawn inside it;
- the app draws its own controls from egui's painter, its own springs, icons and fonts, and uses
  almost none of egui's widgets;
- what must go on while the window is hidden runs in eframe's `logic()`, apart from `ui()`;
- frames are drawn only when something changes: the workings wake the window
  ([ADR-0019](0019-the-workings-apart-from-the-drawing.md)), and animations ask for their next frame
  at a capped rate.

**`crates/app-desktop` is frozen until the move.** It changes only:

- to fix a loss of data, a crash or a security flaw;
- for the measure of its frames before the port: a frame-time record and a scripted scroll, removed
  with egui;
- for the messages of [ADR-0060](0060-what-a-fetch-is-for-said-by-the-frozen-window.md), which show
  nothing new;
- mechanically, where a milestone of the wait changes what the window calls, showing nothing new
  ([ADR-0051](0051-what-opium-builds-while-it-waits-for-uwui.md)).

**The phone's Compose screens (`ui/`) are frozen likewise**, until uwui replaces them, screen by
screen. They change only to fix a loss of data, a crash or a security flaw, or mechanically, as the
desktop window does.

**What is not frozen**: the shared workings (`crates/desktop`, `player`, `connect`, `synced`,
`opium-core`, the services), the documents, and the phone's Kotlin system layer: playback (ExoPlayer,
MediaDrm, the audio chip's offload), the media session and its notification, Android Auto, the
foreground services, downloads, the battery. What of it is built, and when, is in
[ADR-0051](0051-what-opium-builds-while-it-waits-for-uwui.md).

**Driving Opium by an agent comes with uwui's MCP server.**

**The GPUI window is removed** (commit `9d784f5`). It is kept under the tag `gpui-window`, its spike
on the branch `spike/gpui`.

## Alternatives considered

- **Finishing the GPUI port**: a fork to maintain against Zed's churn, more processor time while
  animating at a fractional scale, and a second interface stack among the owner's applications.
- **Staying on egui for good**: no identity for agents to read and drive, no screen-reader names, and
  a framework apart from the owner's other applications.
- **Working on the windows as before**: sooner better, and each fix done again on uwui.
- **A scripted screenshot mode** that scrolls, clicks and types: chosen, then dropped the same day, as
  code in egui thrown away at the move. **An MCP server inside the egui window**: rejected, as more
  code thrown away likewise.
- **Freezing the whole Android app**: the system layer, which survives any toolkit, would stop too.

## Consequences

- Until the move, the windows' debt waits: smoothness, the desktop window's memory and start-up,
  fonts, animations, accessibility, the theme watch's poll, the exit hang inside eframe's teardown;
  on the phone, recompositions, accessibility labels, touch targets, the M3E screens.
- egui lays everything out again at each frame and keeps no identity for its elements: agents cannot
  read or drive the window, and screen readers get no names.
- Until the move, input to response stays unmeasurable.
- Fixes to the workings go to `crates/desktop`. The interface's state and logic are taken out of
  `app.rs` as part of the move, not before.
- Text needs the system's fonts for scripts Geist lacks, found through `fc-list`.
