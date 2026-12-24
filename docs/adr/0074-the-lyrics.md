# 0074. Lyrics: the song's own source first, then the sites, LRCLIB alone by default

- Status: Superseded by [0084](0084-the-lyrics-word-by-word-from-apple-music-alone.md); supersedes
  [0008](0008-the-lyrics-sources.md) and [0034](0034-what-opium-is-to-become.md)
- Date: 2026-12-24

## Context

This ADR states whole, and unchanged, what two ADRs decided between 2026-10-30 and 2026-11-06 about
lyrics.

Synced lyrics are a large part of Now Playing. Apple Music has them for most songs; SoundCloud has none;
a Navidrome server and the user's files have them only when someone put them there. Sites share synced
lyrics for any song: LRCLIB (open, made for this), NetEase Cloud Music and KuGou. Each site asked is
told every song the user looks up, and NetEase and KuGou are asked from China.

## Decision

**A song's lyrics come from its own source first**: Apple Music's TTML, word by word or line by line
(`crates/apple-music/src/lyrics.rs`); a Navidrome server's (`getLyricsBySongId`); a file's `.lrc` of the
same name beside it, else the lyrics in its tags (`crates/local`).

**Otherwise the sites are asked** (`crates/lyrics`), matched by title, artist and length within three
seconds so that another version's lyrics are not taken.

**Only LRCLIB is on unless the user turns the others on** (setting `lyrics_on`). LRCLIB is native;
NetEase and KuGou are to be an optional piece, which a build can leave out, from Stage 2
([ADR-0068](0068-what-opium-is-to-become.md)). The order the sites are asked in, and whether they come
before the song's own source, are settings too, shared between the user's devices.

**Lyrics show word by word where the source gives it.** Today only Apple Music's do, though ADR-0034
said that the files' and the sites' did too: since 2026-11-04 the code drops the words' timing of the
sites, too rough to follow (commits `6987da3`, `871ad2b`), and of the files (commit `5fd8b4c`). Navidrome
gives words from its 0.63, which Opium does not read yet.

**At Stage 6, lyrics are translated and transliterated where the service gives that**, and kept with
downloads for offline use.

## Alternatives considered

- **All three sites on by default**: more songs covered, but every song looked up told to two services
  in China without the user choosing it.
- **The service's lyrics only**: SoundCloud songs and most files would have none.

## Consequences

- Until they are kept with downloads, lyrics need the network, except a file's own.
- A site that changes its API breaks only its own source; the others stay.
- LRCLIB asks clients to say who they are: `crates/lyrics` sends a user agent naming the app.
