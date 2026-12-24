# 0085. Opium paused until uwui's first stage

- Status: Superseded by [0086](0086-the-five-milestones-left-built-while-opium-waits.md); supersedes
  [0051](0051-what-opium-builds-while-it-waits-for-uwui.md)
- Date: 2026-12-24

## Context

Opium waits for its port in uwui's first stage, after SlimeEngine's Stage 6d
([ADR-0066](0066-opium-moves-to-uwui-before-anything-else.md)).
[ADR-0051](0051-what-opium-builds-while-it-waits-for-uwui.md) filled the wait with eight milestones.
Three are done: Kotlin's CI, the final sign-outs and the documentation. Five are not started. Stage
6d still has many milestones ahead, and the owner decided on 2026-12-24 to pause Opium until uwui.

## Decision

**Opium is paused from 2026-12-24 until uwui's first stage starts.** No milestone is started
meanwhile. Only these are fixed: a loss of data, a crash, a security flaw, a service that stops
working. The owner may ask for anything else at any time.

**The field watch goes on**, every two months, as
[ADR-0056](0056-the-field-watched-every-two-months.md) has it: it builds nothing, and nothing else
reports an advisory against a dependency.

**When Opium resumes, the five milestones left come first**, in this order, before its port:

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

## Alternatives considered

- **Building the five milestones during the wait**, as ADR-0051 had it: the port could start the day
  uwui is ready, but Opium would take sessions all along a wait whose end is not known.
- **Dropping them**: a shorter way to the port, but the port would change formats without versions,
  and nothing would say whether the new layer still does what the old one did.

## Consequences

- The port starts later than uwui's first stage, by the time these milestones take.
- Until then, a profile opened by an older build can still lose what that build does not know, and
  two devices whose versions of Connect differ do not talk
  ([audit](../audits/2026-11-17-architecture.md), DON-2 and DON-4). While Opium is paused, neither
  its formats nor Connect's version change, unless a fix needs it.
- The owner installs the new desktop and APK together at the end of the first two milestones, so
  that both speak the same versions.
- GitHub stops the weekly CI run of a public repository after 60 days without activity; it is turned
  on again from the repository's *Actions* page.

## Validation and reconsideration

SlimeEngine's plan says when uwui's first stage starts; each field watch reads it. When it does, the
order above is put to the owner again before the first milestone starts, as uwui may have changed
what the port needs.
