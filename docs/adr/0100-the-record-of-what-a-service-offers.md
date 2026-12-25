# 0100. The record of what a service offers

- Status: Accepted; supersedes in part [0057](0057-what-a-service-can-do-declared-by-the-service.md) (the
  declaration's shape, and its surviving an older build)
- Date: 2026-12-25

## Context

[ADR-0057](0057-what-a-service-can-do-declared-by-the-service.md) decides that each service declares what it
can do, and leaves the shape of the declaration to the design of the shared layer. Counted on 2026-12-25,
104 lines of both apps still name a service to decide what to offer, and the two apps disagree on ten
abilities. For example, the computer offers a new playlist among the device's files, which `local` cannot
make, and does not offer to take a Navidrome song out of a playlist, which `navidrome` can.

Two facts narrow the shape. Menus must be right on a kept song before any service connects. And
`opium_core::Provider`'s defaults hide an absence: eight of its methods, the radio's and the lyrics' among
them, answer with nothing, as a success, where the service has none of the kind.

## Decision

**Each service's crate gives one record, `Offers`**, with a field for each ability: which kinds of item can
be favourites, the library's additions and removals, playlists made, edited, given a cover, suggesting less,
stations, radio, home, new music, lyrics, share links, the original file, downloads. It has no default: a
new ability does not compile until every service answers for it.

**The record is known without signing in**, and is a ceiling. A connection can take abilities away (a server
too old, no subscription), and so can an item (a playlist the user does not own). None adds one. An
interface asks the layer what can be done with *this item now*, and gets the answer with the reason when it
is no.

**A match on `ProviderKind` stays only where the kind is the fact**: an item's identity, which service plays
it, its name and logo. What a song plays from is told by its form (an address, a protected stream, a file, a
live station), not by its service.

**`Provider`'s methods for an ability answer `NotOffered` by default**, never an empty success. A test
shared by all the services checks the record against the methods: an ability declared is never `NotOffered`,
one not declared always is. Abilities outside `Provider`, such as a playlist's cover, join it.

**The record is neither written to a file nor sent to another device**, so it has no version, and need not
survive an older build meeting a newer service, as ADR-0057 asked: Kotlin and the core ship in one APK, and
each device asks its own build.

## Alternatives considered

- **An optional trait for each ability**, as Supersonic has: the compiler holds the declaration to the code,
  but it needs a connected client, so it says nothing at start, and it cannot tell why an ability is
  missing.
- **A list of flags** each service fills in, as Music Assistant has: close to the record, but a service
  forgotten for a new flag is silent.
- **Calling and seeing `NotOffered`**: nothing to declare, and buttons that fail.

## Consequences

- Adding Jellyfin touches its crate, `ProviderKind`, `services` and the interfaces' list of services, as the
  ROADMAP asks.
- Where the two apps disagree today, the record decides: an ability the service has is offered on both.

## Validation and reconsideration

The shared test, over the fake services; then the ROADMAP's scenario "A service added", traced at Stages 5
and 9. Reconsidered if two servers of one service differ in a way that a ceiling cannot hold.
