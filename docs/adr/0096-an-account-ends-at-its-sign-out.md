# 0096. An account ends at its sign-out

- Status: Accepted; supersedes [0058](0058-sign-outs-made-final-by-one-count-per-service.md)
- Date: 2026-12-25

## Context

A sign-out must be final: nothing started before it may take effect after it.
[ADR-0058](0058-sign-outs-made-final-by-one-count-per-service.md) holds this by a count per service, checked
before each effect: some forty lines of `desktop::backend` name it, and Kotlin checks it for its vault, its
lists and its downloads. A check forgotten shows nowhere. That count was made to be adopted or replaced by
the design of the shared layer.

Two defects come from the same place. The desktop keeps every service's lists in one folder, so a sign-out
of one, or a sign-in to Apple Music, deletes them all. And a service's state is told by several loose flags,
so a connect begun before a service is turned off and on is still taken in.

## Decision

**A sign-in makes an account; a sign-out ends it.** The account owns its client, its tasks, its lists and
its *keeper*, the only way to its files and secrets. A task is given the client and a way to hand back what
it found. It can reach neither the state, nor the files, nor another account.

**The check is made in one place**: the part that owns the accounts drops what comes from one that has
ended. An account is never used again: signing in makes a new one, with a number that never comes back. A
search over several services hands back one answer for each account.

**A sign-out goes in this order:**

1. The account ends: its reads are called off, what waited on it is told so at once, and the browser of a
   sign-in still open is closed.
2. Its keeper lets the write under way finish and refuses the next ones.
3. The downloads end the subscription's confirmation, so that protected songs stop playing
   ([ADR-0080](0080-downloads-sealed-for-thirty-days.md)).
4. The secrets are deleted.
5. The rest goes: the lists, the browser's profile, the songs waiting to be downloaded and the notes of
   changes ([ADR-0097](0097-reads-called-off-changes-finished.md)).

**Deleting the secrets is what makes it final.** Cut before, the user is still signed in at the next start.
Cut after, the next start finishes it: for each service one signs in to that has no secret, steps 3 and 5
are done again. Nothing is deleted when the secrets cannot be read, nor for the device's own files, which
have none.

**Each service has a folder of its own** for its lists. Those kept today are moved there by renaming,
without the network, so that the library still shows offline after the update.

**Kotlin's vault is the keeper's store**, called by the core with no lock held. The count and
`while_signed_in` leave UniFFI.

**An account has one client for its whole life**, turned off included. A token's renewal is a task of the
account's own, never called off: other requests wait for it, and the new token is written before it is used.
One that cannot be written serves from memory, is tried again, and is said.

**Turned off is not signed out**: reads are called off, the keeper stays open, the lists stay on the disk,
unseen.

**A service is always in one state**, the same for all: off, signed out, signing in, connecting, ready, away
(why, and when it is tried again), sign in again, secrets unreadable for now, or impossible here (why). A
connect has 30 s, its token's renewal apart. What is asked while a service connects waits for the outcome.

**After a lapse, signing in again keeps the lists only if the service says it is the same person**; Apple
Music does not say, so its lists start empty.

**A song already playing goes on to its end after a sign-out**, but nothing more of that account's is
fetched.

**In that crate, tasks are started and files written in one module each.** Clippy's `disallowed-methods`
refuses them elsewhere.

## Alternatives considered

- **The count kept, given to each task by the one function that starts them**: it exists and passes its
  tests. But a task can still write a file without it, and Kotlin must go on checking it.
- **A database per account, closed at the sign-out**, as Delta Chat does: late work fails by itself. Opium
  keeps a few files, not a database.

## Consequences

- Forgetting the check takes going around the types and the lints, rather than omitting a line.
- **Until Stage 5, the count stays, and its rule holds**: work notes each service's count of sign-outs as it
  starts, and checks, before each effect (a service installed, a write, a reply, a confirmation), that it
  has not moved; a write runs under the count's lock, which a sign-out takes too. Only a sign-out raises the
  count. A Kotlin callback under that lock never calls `Session`.
- Protected downloads still play under any account of their service: tying them to theirs, decided on
  2026-11-11, stays a decision of its own ([debt](../debt.md#for-the-first-release-stage-2)).
- The desktop's defect found on 2026-12-25 stays until then, the owner's choice: SoundCloud turned off, or
  its library read again, while its token is renewed signs the user out ([debt](../debt.md)).

## Validation and reconsideration

The scenarios of `leaving.rs` pass ([parity](../parity.md)). To add: a token renewed while the service is
turned off, and while its library is read again; the app killed between each step of a sign-out; a sign-in's
browser still open at a sign-out; one service signed out of, the others' lists still kept. A throwaway
program showed only that the types can be arranged so; its tests did not order the sign-out against the
reads, so they prove nothing of the rest. Reconsidered if a client is found that must write by itself.
