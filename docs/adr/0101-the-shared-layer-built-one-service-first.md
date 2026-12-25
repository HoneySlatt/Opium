# 0101. The shared layer built one service first, the phone in two steps

- Status: Accepted
- Date: 2026-12-25

## Context

Stage 5 builds the [shared layer](0095-the-shared-layer-in-parts.md) with the move to uwui, the first
release following it. The [parity tests](../parity.md) hold the computer's behaviour well: 64 scenarios. The
phone's 27 stop where Kotlin calls the core: its playback (`playback/Playback.kt`, 1,109 lines), its media
session and its lists have hardly a test. Its Compose screens are frozen until Stage 3
([ADR-0065](0065-todays-windows-frozen-until-uwui-replaces-them.md)).

## Decision

**The layer is built beside the code it replaces**, which goes on working until each piece is taken over.
The order, at Stage 5:

1. **One slice through everything**: Navidrome, its songs, one favourite, one song played, one sign-out, as
   far as a uwui window and as far as Kotlin. It checks the reading of 100,000 rows by range, the actions'
   answers, and calling a read off from Kotlin, before the rest depends on them.
2. **The services, their lists and the searches, then the downloads**, on both apps. On the phone, `Core`
   and `Library` keep the face that the frozen screens know, over the layer.
3. **The computer's playback**, then its window over the layer.

**The phone's playback moves at Stage 3**, with its uwui screens, once scenarios hold what it does today.
Until then it takes from the layer the rules it can (a station's refill, the songs that fail in a row, the
copy that plays), as plain functions.

**Nothing old is deleted before its scenarios pass over the new**: `app.rs` of each parity suite is written
again, no scenario touched but where an ADR changes the behaviour, which
[`parity.md`](../parity.md#what-the-new-layer-must-do-better) lists.

## Alternatives considered

- **The whole phone at Stage 5**: one logic from the first release, but a playback hardly tested would move
  just before it, and Stage 5 would grow.
- **The whole phone at Stage 3**: no face to keep for the frozen screens, but 0.1.0 would ship two sets of
  rules and the phone's known defects.
- **Each service's part moved whole before any interface**: a mistake in how lists are read would show only
  at the end.

## Consequences

- `Core` and `Library` over the layer are written to be thrown away at Stage 3, a few hundred lines.
- 0.1.0 has the accounts, the lists and the downloads fixed on both apps; the phone's queue stays Kotlin's
  until Stage 3.
- Before each piece moves, what `parity.md` says is not recorded and the piece touches gets its scenarios.

## Validation and reconsideration

The slice meets the figures of ADR-0095, or the design comes back to the owner before step 2. Each step ends
with both parity suites green.
