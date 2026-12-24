# 0084. Lyrics: word by word from Apple Music alone, the song's own source first, LRCLIB alone by default

- Status: Accepted; supersedes [0074](0074-the-lyrics.md)
- Date: 2026-12-24

## Context

[ADR-0074](0074-the-lyrics.md) had lyrics show word by word wherever the source gives it, while the code
does so for Apple Music alone. The owner settled it on 2026-12-24: the code is right. This ADR states
the whole rule on lyrics; the rest of it is unchanged.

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

**Lyrics show word by word from Apple Music alone.** Every other source's show line by line: the sites',
whose timing of words is too rough to follow, the files' and a server's, even where they time the words
(Navidrome does from its 0.63). The code already drops those timings (commits `6987da3`, `871ad2b`,
`5fd8b4c`).

**At Stage 6, lyrics are translated and transliterated where the service gives that**, and kept with
downloads for offline use.

## Alternatives considered

- **All three sites on by default**: more songs covered, but every song looked up told to two services
  in China without the user choosing it.
- **Word by word wherever the source gives it**, as ADR-0074 had it: more songs lit word by word, but by
  timings of uneven quality, and Navidrome's to read.
- **The service's lyrics only**: SoundCloud songs and most files would have none.

## Consequences

- Until they are kept with downloads, lyrics need the network, except a file's own.
- A site that changes its API breaks only its own source; the others stay.
- LRCLIB asks clients to say who they are: `crates/lyrics` sends a user agent naming the app.
