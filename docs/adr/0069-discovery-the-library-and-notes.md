# 0069. Discovery, the library's tools and notes around the music

- Status: Accepted; supersedes [0034](0034-what-opium-is-to-become.md) and
  [0038](0038-opium-measured-against-the-market.md)
- Date: 2026-12-24

## Context

This ADR states whole, and unchanged, what two ADRs decided on 2026-11-06 and 2026-11-08 about what
surrounds playing a song. The survey of 2026-11-08 found Qobuz and Roon ahead on notes and credits;
Tidal, Qobuz and Apple Music showing each track's quality; MusicBee and foobar2000 ahead on the care of
a collection. Spotify, Amazon and YouTube Music build playlists from a request in words; Plexamp
removed its own as "not consistent or useful enough".

## Decision

**Discovery.** From the services' own stations and suggestions, and from radios computed on the device
over the user's history and files. ListenBrainz and Last.fm receive what is played (scrobbling), each
turned on by the user, with a queue that waits for the network; their suggestions may feed discovery.

**No AI built in.** Playlists asked for in words are made by the user's own agent, through Opium's
declared actions ([ADR-0072](0072-actions-for-users-agents-and-the-opium-command.md)).

**The library.** Smart playlists, by rules, with a visual editor; statistics and a year in review,
computed on the device from every play kept
([ADR-0079](0079-the-shared-state-merged-and-sent-in-parts.md)); favourites of Opium's own, shared
between devices, no star ratings. Everything exports at any time in open formats (JSON, M3U); a first,
minimal export comes with 0.1.0 ([ADR-0054](0054-a-minimal-export-at-the-first-release.md)). How large
a library may be is in [the quality bar](0067-the-quality-bar.md).

**The library's tools**, on the device's own files only:

- duplicates found between files and between sources;
- tags proposed by MusicBrainz, with covers from the Cover Art Archive and credits, when the user turns
  them on, reviewed album by album, every track shown;
- every tag write made aside and renamed, the old file kept a while, the change undone on demand.

No CD ripping. A fingerprint service (AcoustID) is decided apart, if ever.

**Notes around the music.** The services' editorial notes, MusicBrainz's credits, and Wikipedia's and
Wikidata's biographies and album notes. Wikipedia and Wikidata are one optional piece, off by default.
An article is found from the MusicBrainz identifier through Wikidata, never by name alone; its authors
and licence, CC BY-SA, are shown with it; what the option tells Wikimedia, the artists listened to, is
said where it is turned on.

**Quality shown everywhere, discreetly**: in the lists, the album pages and the song playing, in plain
text, of what is actually decoded (as "FLAC 24/96", "AAC 256", "Spatial"), and which copy of a song
plays ([ADR-0007](0007-one-library-and-the-best-copy.md)). No brand's logo. The signal path keeps the
detail.

**The queue, the shuffle and the timer.** A richer queue: saved queues, undo, no limit of 100, beside
today's play next and at the end. A shuffle that avoids repeats without slipping recommendations in. A
sleep timer on the desktop, as the phone has.

## Alternatives considered

- **A local model built in**: hundreds of MB, slow on the lowest laptop, where Plexamp failed. **No
  playlists in words**: below the giants.
- **Notes from the services and MusicBrainz alone**: no biography for files and Navidrome.
- **Quality on the song playing alone, or the signal path alone**: the copy that will play not seen
  beforehand.
- **CD ripping too**: a new service and a disc drive to test.
- **Star ratings**: weighed against their cost and left out.

## Consequences

- These functions go to the ROADMAP's Stages 6 and 7.
- The outside services named here are optional pieces, off by default
  ([ADR-0068](0068-what-opium-is-to-become.md)).
