# The parity tests

What Opium does today at the two boundaries that the move to uwui replaces, recorded as tests, so that the
layer built in their place does the same ([ADR-0094](adr/0094-todays-behaviour-recorded-before-the-port.md)).

- **The computer**: `Request` and `Reply` of `desktop::backend`, in
  [`crates/desktop/tests/parity/`](../crates/desktop/tests/parity/main.rs).
- **The phone**: `Session` and `Downloads` of `opium-ffi`, in
  [`crates/opium-ffi/tests/parity/`](../crates/opium-ffi/tests/parity/main.rs).

Each has the same files: `signing.rs`, `library.rs`, `playing.rs`, `downloading.rs` and `searching.rs` hold the
*scenarios*, each named by what it shows; `app.rs` says how a scenario's words are carried out today;
`services.rs` starts the fake services. The computer's `leaving.rs` holds what a sign-out, a service turned off and a
window closed do to what was under way.

```sh
cargo test -p desktop -p opium-ffi --test parity          # all of them, a few seconds once built
cargo test -p desktop --test parity signing               # one file's
```

## Writing one

- A scenario says what the user does and what they then see: no `Request`, `Reply` nor `Session` in it, only the
  words of `app.rs`.
- It opens with `scenario!()`, which runs it in a process of its own with empty folders, no network, no session
  bus, no keyring, and a fake browser and CDM. A `Machine` says what is missing.
- It never waits for a fixed time. It waits for what it expects (`until`), or for what a service was asked
  (`wait_for`, `wait_answered`). To order two things, it *holds* a service's answer, then releases it.
- To say that something does **not** happen, let something that comes after it happen first: Ben's library shown,
  nothing of Ana's was.
- [`fake-services`](../crates/fake-services/src/lib.rs) answers what Opium expects of the services. It proves
  nothing of the real ones.

## At the port

1. Write `app.rs` again over the new layer, words and all, and touch no scenario but those an ADR changes,
   [listed below](#what-the-new-layer-must-do-better).
2. A scenario that fails is a behaviour lost: the new layer changes, not the scenario.
3. A scenario that only the old layer's insides could pass is badly written: change it, and say why here.
4. Where both apps then share one layer, a scenario that both lists have is kept once.

## What the new layer must do better

Defects of today's app, which no scenario requires and which the owner chose on 2026-12-25 to leave to the new
layer. Each names the decision that answers it. A scenario that comes near one avoids it, and names this file.

- **An older list can replace a newer one**: the window takes the lists in the order they arrive
  ([ARC-3](audits/2026-11-17-architecture.md)). Seen here: at start, the playlists kept from the last time shown
  after those the service had just sent; on a first read, a library asked for again while its pages still come,
  whose songs can show twice. The newest read alone applies ([ADR-0098](adr/0098-one-rule-for-every-list.md)).
- **The downloads waiting are forgotten when Opium closes**, with no word
  ([ARC-5](audits/2026-11-17-architecture.md)). They are kept and go on ([ADR-0097](adr/0097-reads-called-off-changes-finished.md)).
- **An older search, partial, can replace the complete one** while services connect. It no longer does ([ADR-0098](adr/0098-one-rule-for-every-list.md)).
- **On the computer, signing out of one service, or in to Apple Music, deletes the lists kept of every service**:
  until each answers again, their libraries are empty. The phone deletes only the service's own. Each service gets its folder ([ADR-0096](adr/0096-an-account-ends-at-its-sign-out.md)).
- **On the computer, a song to download asked for before the downloads are open fails** ("the downloads aren't
  open yet"): for an instant at start, or as long as the keyring waits for its password. It should wait. It will ([ADR-0097](adr/0097-reads-called-off-changes-finished.md)).
- **On the computer, Apple's playlists that fail to load as Opium opens take those kept off the window**, until they
  load again. The songs, and the two other services' playlists, stay. A failure leaves every list ([ADR-0098](adr/0098-one-rule-for-every-list.md)).
- **An empty answer is not doubted for every list**: a service that says it has no song leaves those shown; one that
  says it has no playlist empties them, on the window and the disk. Every list believes it the
  second time ([ADR-0098](adr/0098-one-rule-for-every-list.md)).
- **On the phone, a wrong Navidrome password says "not signed in"**, where the computer says that the server did
  not take this user and password; **a search that fails tells the app a text alone**, without the error's kind. Every action answers with it ([ADR-0095](adr/0095-the-shared-layer-in-parts.md)).

- **SoundCloud turned off, or its library read again, while its token is renewed signs the user out** of it, on the
  computer: the renewal is cut with the read it is part of. It becomes the account's own work, never cut
  ([ADR-0096](adr/0096-an-account-ends-at-its-sign-out.md)).

**What a scenario may expect otherwise then**, the two apps' rules having become one
([ADR-0099](adr/0099-the-rules-both-apps-share.md)): when a service away is tried again and when a library is read again
(`closing_the_window_cuts_nothing_asked_before` waits for a read made after the window has gone, which is called off then:
the token kept is what it must see). `a_service_that_answers_with_nothing_doesnt_empty_the_library` holds for the first
answer, and expects the list empty after the second ([ADR-0098](adr/0098-one-rule-for-every-list.md)). What
the network cut during a song does, which no scenario holds, becomes the phone's rule on both.

## What is not recorded

- **Changes to an account**: favourites, ratings, the library's and the playlists' edits, tags. One scenario adds a
  favourite, to see that closing the window doesn't cut it.
- **The pages that are only read**: home, charts, radio, artists, lyrics, a song's links; Spatial Audio and live
  stations. Of a search, only the songs are looked at, not the albums, artists and playlists.
- **Pictures**: covers, which Navidrome wants signed, their colours, the animated ones, the profile's.
- **Files opened from another program.**
- **What a connect brings beside the library**: the favourites told, SoundCloud's downloads confirmed, its recent likes.
- **What each app adds to what these boundaries give**: SoundCloud's likes in a search of the library, the songs of a
  service just turned off ignored.
- **Between devices**: Opium Connect, and the songs that the computer lends the phone, so the phone's downloads
  that a subscription protects.
- **Kotlin's half**: `Core.kt`, the vault, the library's loading, MediaDrm, the player. It needs Android's
  classes; the scenarios of the phone start where it calls the core.
- **The windows**: what is drawn, and the player's sound.
- **Speed.**

Of these, what the port touches gets its scenarios then, before the code it replaces is deleted.

Some scenarios hold a limit of today that the new layer may lift, their expectation changed then: Apple's songs come
whole or not at all, and a SoundCloud playlist doesn't open offline.
