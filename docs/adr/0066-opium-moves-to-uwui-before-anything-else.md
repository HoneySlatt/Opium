# 0066. Opium moves to uwui before anything else, on the phone too

- Status: Accepted; supersedes [0022](0022-gpui-tried-and-abandoned.md),
  [0027](0027-macrobenchmark-for-the-phones-measurements-at-stage-3.md),
  [0028](0028-the-phones-compose-screens-frozen-until-measured.md),
  [0029](0029-opium-waits-for-slime-ui-then-moves-first.md),
  [0031](0031-opium-moves-to-uwui-during-slimeengines-stage-6d.md) and
  [0035](0035-the-port-in-uwuis-first-stage-stage-1-finished-first.md)
- Date: 2026-12-24

## Context

This ADR states whole, and unchanged, what six ADRs decided between 2026-11-04 and 2026-11-07 about
the move to uwui.

**uwui** (formerly slime-ui) is the owner's own UI framework, the base of the interfaces of all of
their projects: SlimeEngine's editor and games, the launcher Slatty, Pluto's client, Opium. It is
under MIT OR Apache-2.0, and is built in SlimeEngine's repository until its code moves to one of its
own, during SlimeEngine's Stage 6d. Its decisions are kept there. What of them shapes Opium's
move:

- **The programs of uwui's first stage come after Stage 6d**: Opium on the desktop and its Android
  prototype, Pluto's client, and Slatty (SlimeEngine's ADR-0194, ADR-0203 and ADR-0206).
- **uwui is embedded in a host, and never owns the event loop.** On the desktop, a host on winit,
  which uwui provides, runs the program. On Android the program stays a Kotlin program, which keeps
  its lifecycle, services, media session, Android Auto, MediaDrm and notifications; uwui draws, by
  Vulkan or GLES, in a surface that Kotlin gives it, so that screens move one at a time.
- **uwui's targets** are Linux, Windows, Android phones and the web in a canvas, then macOS at its 1.0
  ([ADR-0068](0068-what-opium-is-to-become.md)). Android TV, consoles, Android Auto and CarPlay stay
  interfaces the system imposes, fed by the core and the native layer.
- **Each port must run at least as well as on its present framework**, on figures measured first:
  start-up, frame times while scrolling and animating, memory (SlimeEngine's ADR-0178).

## Decision

**Opium waits for uwui, then moves to it before anything else.** The move is Stage 5; it comes right
after Stage 1, and before the first release, the phone on par and Windows. The stages keep their
numbers, as ADRs cite them. The order of the stages after it is in
[ADR-0068](0068-what-opium-is-to-become.md).

**The port comes in uwui's first stage**, after SlimeEngine's Stage 6d. Opium's Stage 5 starts when
that stage takes Opium's port. What Opium builds while it waits is in
[ADR-0051](0051-what-opium-builds-while-it-waits-for-uwui.md), and what stays frozen in
[ADR-0065](0065-todays-windows-frozen-until-uwui-replaces-them.md).

**On the desktop, egui is replaced whole.**

**On the phone, uwui replaces Compose without condition**, screen by screen. A prototype of the
phone's screens, made in Stage 5, is measured against the Compose screens in smoothness, start-up and
power, on the owner's phone. The measure does not choose the toolkit: it lists what uwui must fix
until it matches Compose. The Kotlin system layer stays.

**A Gradle module on Jetpack Macrobenchmark** (Google's, Apache-2.0) comes with that prototype. It
measures cold start, frame times and battery, with Perfetto traces, for the prototype and for the
phone's budgets. It is a development dependency, never in the APK. Until then the phone is measured
by hand with `adb` and Perfetto.

**Opium's logic never depends on uwui**, as it never depended on egui
([ADR-0019](0019-the-workings-apart-from-the-drawing.md)). Until uwui has its own repository, Opium
depends on it from SlimeEngine's, by path or git revision.

**A need the move finds missing in uwui goes to uwui**, under its own rules, when it is general: it
serves the editor, games or another application too, or costs them nothing. A need of Opium's alone
stays in Opium. Neither is worked around in the other.

**What uwui must match is measured before the port**: start-up, frame times and memory under egui on
the high desktop tier, and on the phone under Compose. Done in M1.14
([figures](../measurements.md#the-figures-to-beat-on-uwui-m114-2026-11-07)).

## Alternatives considered

- **Moving once uwui's API is declared stable**: nothing to follow, but Opium's needs would come too
  late to shape it.
- **Keeping the move last**, after the first release, the phone and Windows: the release would ship
  egui, and Windows' window would be ported twice.
- **Taking the interface's state out of `app.rs` first**, into a model shaped for uwui's signals: a
  faster port, but the frozen window changed before uwui's API is stable, at the risk of doing it
  twice.
- **The phone on uwui only if it matches Compose**: the phone never served worse than today, but it
  could stay on Compose for ever, with a second interface to maintain.
- **`adb` and Perfetto only, for the phone**: no new dependency, but runs neither repeatable nor
  scripted.

## Consequences

- Opium's port shapes uwui's API: what it lacks is added there. The needs are listed in
  [`ui-framework-needs.md`](../ui-framework-needs.md); those marked as indispensable gate the end of
  uwui's first stage.
- Until uwui matches Compose, the phone may be served less well for a time; the measure says by how
  much, and what to fix.
- Windows comes after the move and is ported once. The first release (0.1.0) ships on uwui; the move
  has no release of its own.
- The Macrobenchmark runs on a device, so it is checked by hand, not in CI.
- Where SlimeEngine's plan and Opium's disagree, SlimeEngine's decides when uwui is ready, and Opium
  records the change.
