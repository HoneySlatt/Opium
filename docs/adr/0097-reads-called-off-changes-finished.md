# 0097. Reads are called off, changes are finished

- Status: Accepted
- Date: 2026-12-25

## Context

Work started for the user outlives its use: a page left, a word typed since, a service turned off. On the
phone, Kotlin's cancellation never reaches the work in Rust (audit
[SEC-6](../audits/2026-11-17-architecture.md)). But some work must never be cut: a favourite just asked for,
or SoundCloud's token, whose predecessor serves only once. And the downloads still waiting are forgotten
when Opium closes (ARC-5).

Facts checked on 2026-12-25: UniFFI's guide says that it does not support cancellation and advises a
separate channel ([futures](https://mozilla.github.io/uniffi-rs/latest/futures.html)), though 0.32.2's
Kotlin does drop the Rust future; tokio cannot stop a `spawn_blocking` task once started.

## Decision

**Each task is a read or a change, said where it starts.**

- **A read** (a list, a search, a page, a song fetched ahead or to be kept) is called off when nobody wants
  it any more, when a newer one replaces it, when its account ends or is turned off, and when Opium closes.
  Who asks holds a handle: several may want the same read, and the last to let go calls it off. Kotlin calls
  it off by the handle's own method, not by a side effect of UniFFI's. Work on a blocking thread checks a
  flag, as a download's copy does today. The song that plays is not one of them: it goes on to its end.
- **A change** (a favourite, a playlist edited) is never called off by the app.
- **An account's own work**, such as a token's renewal, is neither: see
  [ADR-0096](0096-an-account-ends-at-its-sign-out.md).

**Closing.** The window goes at once. Reads are called off; changes, writes and the renewal of a token have
five seconds to end, before the five that the exit watch gives the teardown
([ADR-0082](0082-the-exit-watch-without-a-core-dump.md)). Opium opened again in the first five stays open:
the closing is called off. Opened during the teardown, it waits for its end, then starts.

**A change is noted on the disk before it is sent**, and the note goes once its outcome is known and, if it
failed, shown. One still there at the next start was refused with no window to say so, or cut by the five
seconds, a crash or Android: Opium tells the user that it was refused, or not confirmed. It never sends it
again by itself, as a song added twice would show twice. A sign-out deletes its account's notes.

**The songs waiting to be downloaded, the one being fetched included, are kept on the disk**, in a file with
its version ([ADR-0087](0087-the-files-formats-and-versions.md)), and go on by themselves at the next start.
On a metered connection, those left from before wait for one that is not, or for the user to start them. A
sign-out takes its service's songs out of the file. A song asked for before the downloads are open waits for
them.

**A download that fails stays in line, or leaves it and says so**, by the error's kind. It stays for what
may pass: `Network`, `Unavailable`, `RateLimited`, `NotSignedIn`, and `Encrypted` on a phone whose computer
is not there. Its service's other songs wait with it, not tried one after the other, until the service is
back ([ADR-0099](0099-the-rules-both-apps-share.md)); other services' songs go on. It leaves for any other
kind. A song cut half-way is fetched again from its start.

## Alternatives considered

- **Every task tracked and awaited alike at closing**: simplest, but a slow read would hold the app back for
  nothing.
- **Changes sent again at the next start**: nothing would be lost, but a service that had taken the first
  would get it twice, and what the user has changed elsewhere since would be undone.
- **The waiting downloads offered at start** ("resume 12 downloads?"): the user decides, at the cost of a
  question at each such start.
- **The waiting downloads resumed on any network**: simplest, and may spend a mobile plan by surprise.

## Consequences

- One small write to disk before each change, off the window's thread.
- The notes are the start of the journal that
  [ADR-0072](0072-actions-for-users-agents-and-the-opium-command.md) asks for, for undo; its form is decided
  with the actions, at Stage 5. Changes made offline and sent later stay unplanned.
- On Android, resuming needs a job the system lets run in the background, a user-initiated data transfer
  rather than today's foreground service: checked on the phone when it is built, as a car can be what starts
  Opium.

## Validation and reconsideration

To add to the [parity tests](../parity.md): the network cut in a download, which then stays in line with
those behind it and is kept once the network is back; Opium opened offline with songs waiting; Opium closed,
then killed, in a change and with songs waiting; a launch during a closing. Reconsidered if the notes are
measured to slow a change.
