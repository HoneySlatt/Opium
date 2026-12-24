# 0086. The five milestones left built while Opium waits for uwui

- Status: Accepted; supersedes [0085](0085-opium-paused-until-uwuis-first-stage.md); superseded in
  part by [0087](0087-the-files-formats-and-versions.md) (the formats' conventions)
- Date: 2026-12-24

## Context

Opium waits for its port in uwui's first stage, after SlimeEngine's Stage 6d
([ADR-0066](0066-opium-moves-to-uwui-before-anything-else.md)).
[ADR-0085](0085-opium-paused-until-uwuis-first-stage.md) paused it that long and kept five
milestones for its return, before the port. The same day, the owner chose to build them during the
wait, so that the work on uwui can start as soon as uwui is there.

## Decision

**While it waits, Opium builds these milestones, in this order**, beside fixes for a loss of data, a
crash, a security flaw or a broken service:

1. **The files' formats and versions.**
2. **Connect's versions**, with a forgotten device forgotten everywhere
   ([ADR-0077](0077-a-forgotten-device-and-those-it-introduced.md)).
3. **Errors and the log.**
4. **Parity tests**: what the app does at `desktop::backend`'s `Request`/`Reply` and at
   `opium-ffi`'s `Session`, recorded over fake services, for the port to match.
5. **The design of the shared layer** that needs no toolkit: the services' lifecycle, who owns and
   calls off each task, the policies both apps share, the errors' kinds, and what each service can
   do ([ADR-0057](0057-what-a-service-can-do-declared-by-the-service.md)). How state binds to the
   interface and how actions are declared wait for uwui's, at Stage 5. Nothing of the layer is built
   before then but the fence of the sign-outs
   ([ADR-0058](0058-sign-outs-made-final-by-one-count-per-service.md)).

**The formats' conventions** stay as the owner decided on 2026-11-16: each kept file carries its own
version; a build that finds a profile written by a newer one refuses it and writes nothing, going
back meaning a backup restored; a cache of another version is thrown away and rebuilt; "this profile
comes from a newer Opium" and "this other device must be updated" are said by the core only, to the
log and the terminal, as the frozen windows show nothing new until uwui.

**The frozen windows change only mechanically**: none of these milestones gives the egui window or
the Compose screens anything new to show.

**The field watch goes on** every two months
([ADR-0056](0056-the-field-watched-every-two-months.md)).

## Alternatives considered

- **The pause of ADR-0085**: no session spent on Opium during the wait, but the port held back by
  five milestones once uwui is ready.
- **Dropping the five milestones**: a shorter way to the port, but the port would change formats
  without versions, and nothing would say whether the new layer still does what the old one did.

## Consequences

- The PLAN holds these milestones; the ROADMAP's Stage 5 starts from the design instead of a session
  of its own.
- The owner installs the new desktop and APK together at the end of the first two milestones, so
  that both speak the same versions.
- If the five end before uwui's first stage starts, Opium only waits, with the fixes and the field
  watch.

## Validation and reconsideration

Each milestone is checked by its tests: the formats by files written by today's build kept in the
tests; Connect by two versions of the wire, an edited hello refused; the parity by the tests
themselves, run again at the port. To be put to the owner again if uwui's first stage starts before
these milestones end, or if one of them grows past what can be checked at once.
