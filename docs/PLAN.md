# Plan

This file says what is being worked on now: the milestones of the current stage, their status, how
each one is checked; the known debt is in [`debt.md`](debt.md). Direction beyond this stage is in
[`ROADMAP.md`](ROADMAP.md); decisions are in [`adr/`](adr/README.md). A *stage* is a step of the
roadmap; a *milestone* is a small, verifiable step of a stage.

Every milestone ends with the definition of done in [`AGENTS.md`](../AGENTS.md#definition-of-done).

## Current

- **Stage 1 — Under the method is done** (2026-11-12): every milestone, its audit and the audit's
  fixes, in [the history](history.md#stage-1--under-the-method-done-on-2026-11-12).
- **Opium waits for its port in uwui's first stage**, after SlimeEngine's Stage 6d. Meanwhile it
  fixes a loss of data, a crash, a security flaw or a service that stops working. The milestones it
  was to build are all done ([ADR-0086](adr/0086-the-five-milestones-left-built-while-opium-waits.md)).
- **Done: Kotlin's CI** (2026-11-18), in [the history](history.md#kotlins-ci-done-on-2026-11-18).
- **Done: Final sign-outs** (2026-12-24), in
  [the history](history.md#final-sign-outs-done-on-2026-12-24).
- **Done: Rust 1.100** (2026-12-24), in [the history](history.md#rust-1100-done-on-2026-12-24).
- **Done: Documentation under the method's new rules** (2026-12-24), in
  [the history](history.md#documentation-under-the-methods-new-rules-done-on-2026-12-24).
- **Done: The files' formats and versions** (2026-12-24), in
  [the history](history.md#the-files-formats-and-versions-done-on-2026-12-24); the new desktop and APK
  installed together that day, and found working by the owner.
- **Done: Connect's versions** (2026-12-24), in
  [the history](history.md#connects-versions-done-on-2026-12-24); the new desktop and APK installed
  together on 2026-12-25, and found working by the owner.
- **Done: Errors and the log** (2026-12-25), in
  [the history](history.md#errors-and-the-log-done-on-2026-12-25); the new desktop and APK ready on the
  owner's devices that day, "Share log" tried on the phone.
- **Done: Parity tests** (2026-12-25), in [the history](history.md#parity-tests-done-on-2026-12-25).
- **Done: The shared layer's design** (2026-12-25), in
  [the history](history.md#the-shared-layers-design-done-on-2026-12-25). It was the last milestone of the wait.
- **Next: Stage 5**, the move to uwui, once SlimeEngine's Stage 6d is done
  ([ROADMAP](ROADMAP.md#stage-5--on-uwui)). It opens with a design session for what depends on uwui, which cuts
  the stage into milestones. The stages after it follow in the [ROADMAP's order](ROADMAP.md#4-stages).
- **Next field watch: by 2027-01-08**, a session of its own beside the milestones
  ([ADR-0056](adr/0056-the-field-watched-every-two-months.md)); each watch moves this date two
  months on.
- **Still due with the owner**: a SoundCloud song served encrypted, not yet played after the
  clean-room rewrite.

## Ideas

For the owner to pick; none is planned.

- **CI's disk freed only when needed**: runners had 86 to 89 GB free on 2026-11-18 and the jobs use
  16 at most; freeing below about 40 GB free would save 1 to 6 minutes a job
  ([measured](measurements.md#cis-android-job-with-the-kotlin-and-the-apk-kotlins-ci-2026-11-18)).

- **The desktop's id after the repository's move**: it is at `Slime-Corp/Opium` since 2026-12-25, and Flathub
  ties an id to that address: `io.github.slime_corp.Opium` rather than the `io.github.honeyslatt.Opium` of
  [ADR-0049](adr/0049-the-apps-names-and-its-desktop-id.md). For the owner to decide before Stage 2 applies
  it; the phone's id stays, as another would be another app, without its data.

- **Connect's tests made lighter**: two of them send 100,000 songs between two devices in a build
  without optimisation, 2 minutes and 1 GB on 2026-12-25; `connect` and `synced` built with
  optimisation for the tests alone may cut it. To measure first.
- **A gallery of every component in each theme**, captured off screen: the look approved on
  captures, reference images for CI. On the desktop, with uwui.
- **A crash report of the app's own**: a panic hook writing what the user can attach to an issue;
  the phone's now, the desktop window's with uwui.
- **What Kopuz has and Opium lacks** ([licence audit](audits/2026-11-05-licence.md)): stations
  seeded by a playlist, and Apple's requests in the user's language (Opium asks in English).
- Driving Opium by an agent comes with uwui's MCP server
  ([ADR-0065](adr/0065-todays-windows-frozen-until-uwui-replaces-them.md)); a Macrobenchmark module for the
  phone comes with the phone's prototype, in Stage 5 ([ADR-0066](adr/0066-opium-moves-to-uwui-before-anything-else.md)).

## Known debt

In [`debt.md`](debt.md).

Finished stages and milestones move to [`history.md`](history.md), so that this file holds the
current stage only; `scripts/check.sh` fails if this file passes 2,000 words.
