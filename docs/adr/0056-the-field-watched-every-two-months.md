# 0056. The field watched every two months

- Status: Accepted
- Date: 2026-12-13

## Context

The owner wants Opium to keep up with its field: platforms, services, rivals and dependencies move
fast, and a feature that makes sense for Opium should be known when it appears.

What held before:

- **One survey of the market**, on 2026-11-08
  ([ADR-0038](0038-opium-measured-against-the-market.md)), never repeated.
- **Dependencies updated at the end of each stage**, as the method asks. Opium waits for uwui
  ([ADR-0051](0051-what-opium-builds-while-it-waits-for-uwui.md)): no stage ends for months.
- **The weekly CI run** finds a broken build or a moved toolchain, not a new advisory against a
  dependency: nothing checks advisories before Stage 2's cargo-deny
  ([debt](../debt.md)).

## Decision

**A field watch at each stage audit, and every two months while no stage ends.** The first is due
by 2027-01-08, two months after ADR-0038's survey. `docs/PLAN.md`'s *Current* section gives the
date of the next one; each watch moves it.

**What a watch covers**, from public sources only, each finding with its source:

- the platforms: Android, Linux's audio and Wayland, and Windows and macOS for their stages;
- the services: what Apple Music, SoundCloud and OpenSubsonic add, change or retire, and the
  services of Stage 9;
- the rivals' features (those ADR-0038 names, and new ones);
- the hardware and formats a music player meets: codecs, spatial audio, Bluetooth, displays;
- Opium's dependencies: notable releases, deprecations, abandoned crates, and the advisories
  published against them until cargo-deny checks them.

**What it produces**: one dated file in `docs/audits/`, `YYYY-MM-DD-field-watch.md`; for each
finding, what it is, whether it makes sense for Opium, its rough cost and the stage it fits. The
findings worth doing go to the PLAN's *Ideas*; the owner picks which become milestones. A watch
builds nothing, signs in nowhere and downloads nothing but web pages.

## Alternatives considered

- **Only at each stage audit**: the method's own rhythm, but no watch at all for months while
  Opium waits for uwui.
- **At the end of each milestone**: closest to the news, but more often than the field changes, and
  taken from the milestones' time.

## Consequences

- One session every two months, on a lighter research model where the tool allows.
- A security advisory against a dependency can wait up to two months to be seen, until Stage 2's
  cargo-deny.
- New ideas reach the PLAN while the windows stay frozen
  ([ADR-0026](0026-the-egui-window-frozen-until-the-move.md)): most wait for uwui to be built.

## Validation and reconsideration

A watch is late when the PLAN's date has passed; the next session sees it. Propose a longer
interval to the owner if two watches in a row bring nothing worth an idea, a shorter one if a
change that mattered to Opium was missed between two watches.
