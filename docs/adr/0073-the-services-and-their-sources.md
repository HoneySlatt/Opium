# 0073. The services: Apple Music, SoundCloud, Navidrome and the device's own files

- Status: Accepted; supersedes [0016](0016-the-services.md) and
  [0034](0034-what-opium-is-to-become.md)
- Date: 2026-12-24

## Context

This ADR states whole, and unchanged, what two ADRs decided on 2026-11-02 and 2026-11-06 about where
Opium's music comes from.

Opium began with Apple Music, then took in SoundCloud and Navidrome, then the device's own files. Each
service blends into the existing pages, at the best quality the user's plan allows
([ADR-0007](0007-one-library-and-the-best-copy.md)). A YouTube Music client was tried, on the computer
and the phone, and dropped.

## Decision

**Opium plays from four sources**, each a crate implementing `opium_core::Provider`:

- **Apple Music** (`crates/apple-music`), through its web player
  ([ADR-0062](0062-apple-music-through-its-web-player.md));
- **SoundCloud** (`crates/soundcloud`), through its web player's `api-v2`, its uploaders' original files
  when they allow downloads, else its HLS streams, encrypted or not
  ([ADR-0012](0012-soundcloud-changes-through-a-browser-seam.md));
- **Navidrome, or any server speaking the Subsonic API with OpenSubsonic's additions**
  (`crates/navidrome`), its files played as they are;
- **the device's own music files** (`crates/local` on the computer, Android's media index on the phone),
  with their tags and covers.

Each can be turned off in Settings while staying signed in.

**Jellyfin and Plex join them one day**, at Stage 9. A service stays a crate of Opium's, reviewed and
tested; no service comes through an extension. Each online service is to be an optional piece, which a
build can leave out, from Stage 2 ([ADR-0068](0068-what-opium-is-to-become.md)). What a service can do,
it will declare, from Stage 5 ([ADR-0057](0057-what-a-service-can-do-declared-by-the-service.md)).

**YouTube Music is not one of them**: its trial was removed whole.

## Alternatives considered

- **YouTube Music**: starting a song took several seconds, below the bar the other services set.
- **Qobuz, Tidal, Bandcamp**: true lossless for audiophiles, but unofficial access, possible DRM and
  blocking; Jellyfin is open and Plex's access official, neither with DRM.
- **Services through extensions**: more services without the project, but a stable API to keep, and
  extensions that could get around protections.

## Consequences

- A new service is a new `Provider` crate, a place in the best-copy order and in the services crate,
  and its own sign-in; it is the owner's decision, as every new dependency and host is.
- Removing a service later means wiping what it left on the user's devices, as commit `ff6ada9` did for
  YouTube Music on the phone.
