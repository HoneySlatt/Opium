# 0095. The shared layer: four parts, one owner each

- Status: Accepted; supersedes in part [0019](0019-the-workings-apart-from-the-drawing.md) (the window's
  `Request` and `Reply`) and [0075](0075-the-android-app.md) (where the logic both apps share lives)
- Date: 2026-12-25

## Context

The same logic is written twice. On the computer, `app-desktop/src/app.rs` (6,444 lines) holds the play
queue, the lists and the retries on egui's thread, over `desktop::backend::run`, one function of 1,171
lines. On the phone, Kotlin's `data/` and `playback/` hold them, with other values. A third program without
a window is planned ([ADR-0068](0068-what-opium-is-to-become.md)), and a command and users' agents that
drive the app ([ADR-0072](0072-actions-for-users-agents-and-the-opium-command.md)). The [architecture
audit](../audits/2026-11-17-architecture.md) names the lack of one layer as ARC-1.

What it must bear: 100,000 songs, a window's thread that never waits, Media3 on Android, which wants an
answer to each command, and services that answer late, out of order, or never.

Measured on 2026-12-25 on a machine under heavy load, so indicative only:

- handing 100,000 songs over UniFFI takes 51 ms and 31 MB each time, before Kotlin unpacks them;
- joining the services' songs into one library takes 77 ms;
- in a throwaway program, 100,000 titles added by pages of 100 took 2.9 s when each page copied the list, 22
  ms when the pages were shared.

## Decision

**One crate in Rust, free of any toolkit, holds the state and the rules that both apps share.** The
desktop's window, the phone, `opium-headless`, the `opium` command and users' agents all use it. It never
depends on uwui.

**It is made of four parts, and each alone changes its own state:**

| Part | Owns |
|---|---|
| Services | the accounts, their lists, the searches ([ADR-0096](0096-an-account-ends-at-its-sign-out.md), [ADR-0098](0098-one-rule-for-every-list.md)) |
| Downloads | the songs waiting, the one being fetched, the store |
| Playback | the queue, what plays next, on this device or on the one it drives |
| Opium's own | its playlists, the history, the shared settings: what `synced::Kept` holds, merged as [ADR-0079](0079-the-shared-state-merged-and-sent-in-parts.md) says |

A part asks another through its actions, never by touching its state. A new kind of state goes to the part
whose job it is, or to a new part, never to a common store. The devices paired and the songs they lend stay
`connect`'s; what a device asks comes in as the same actions as the window's.

**A part changes in short steps.** A step takes the state, what happened (an action, an answer, a fact) and
the time, given to it. It changes the state and says what to start. It never waits, reads a disk or a
network, or does heavy work: joining a library runs aside and comes back as an answer. A step runs behind
the part's own lock, held for that step alone, and nothing outside is called under it. What it starts is put
in line before the lock is let go, so that the order holds. This binds Opium's own state too, whose lock is
held today while it is written whole, the window's thread waiting (audit ARC-4): it is written from a copy,
the lock let go.

**Every action has an answer**: done, failed (with the error's kind), or something needed first (a password,
a sign-in, a confirmation). It says which revision of the state shows it. An answer meant for one asker,
such as a link to copy, goes to that asker alone.

**Lists are read by range and by what changed.** Each has a revision, a count, its rows by range, and its
rows inserted, removed, moved or updated since a revision, or "start again" when that is too old. Interfaces
hear that something changed, never a queue of events: one that was away asks for what it missed.

**What Opium says without being asked**, a service that answers with nothing or a song skipped, is state as
well: a short bounded list of notices in the part concerned, each there until it is shown.

**What the platform does comes through a few traits**, given at start: the sound, the secrets' store, the
browser that makes SoundCloud's changes ([ADR-0012](0012-soundcloud-changes-through-a-browser-seam.md)), the
facts (online, metered, on screen) and the clock. PipeWire and the media controls stay the desktop's;
ExoPlayer, MediaDrm, the media session and the foreground services stay Kotlin's. The rules' clock counts
the time asleep, as a phone sleeps between two events; what must outlast a restart is kept as a date, one in
the future counting as long ago.

**An error leaves the layer as its kind and its facts** ([ADR-0092](0092-the-errors-kinds.md)), never as a
sentence for the user: the words belong to the interfaces, for the translation. A kind gains the facts it
lacks (how long the service asks to wait); its English text is for the log.

**A panic is seen.** One in a task fails the action that asked for it. One in a step stops that part: the
log and the interface say so, the other parts go on, and `opium-headless` ends with an error so that the
system starts it again.

**Queues between parts and tasks are bounded**, and say what they do when full.

## Alternatives considered

- **One owner for everything**: a single place and a single order, simpler to start. One panic stops the
  music, the downloads and the lists together, and it grows with each feature. Bitwarden made such a central
  state and took it apart ([its ADR
  0004](https://github.com/bitwarden/contributing-docs/blob/main/docs/architecture/adr/0004-refactor-state-service.md)).
- **The services alone in common**, each app keeping its queue and its playback: less to build at Stage 5,
  but the rules of playback stay written twice, and a third time for `opium-headless`.
- **A task that owns each part, fed by messages**, rather than a lock: the same order, but an action's
  answer takes a round trip, and a dead task is one more failure to watch. As steps are the same either way,
  this can change later.
- **Crux**, a framework of this kind: tested well, but it serializes the whole view at each change, its
  bindings changed from UniFFI to BoltFFI in 0.19, and it is before its 1.0.

## Consequences

- What the two apps share goes to this crate, no longer to `opium-core`, which keeps the model. The rest of
  ADR-0075, and of ADR-0019 (workings that know no toolkit, and wake the window), stays.
- `desktop::backend`'s `Request` and `Reply`, and `opium-ffi`'s `Session` as it is, stay in force until
  Stage 5, and go once nothing uses them.
- Rules are tested by giving steps their events in any order, without a clock or a network.
- Sharing pays only if every interface uses the layer: Slack dropped its shared library, which its desktop
  app [never adopted](https://slack.engineering/client-consistency-at-slack-beyond-libslack/).
- **Left to Stage 5**, on uwui: how a list's changes reach its signals, and how the actions are declared
  (name, permission, undo). Left open too: a library kept in a database, which reading by range allows
  without changing the interfaces.

## Validation and reconsideration

The [parity tests](../parity.md) pass over the layer. At 100,000 songs, one favourite reaches the interface
at the cost of one row, and no step takes over 1 ms on the lowest machine supported, or this is brought back
to the owner. The first slice of [ADR-0101](0101-the-shared-layer-built-one-service-first.md) checks the
reading by range and the answers on uwui and in Kotlin before the rest is built.
