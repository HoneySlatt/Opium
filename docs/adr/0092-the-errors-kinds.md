# 0092. The errors' kinds

- Status: Accepted
- Date: 2026-12-25

## Context

Each service's failure reached the apps as a text, under four kinds: not signed in, network, not
understood, playback. The architecture audits ([A5](../audits/2026-11-16-architecture.md),
[ERR-3](../audits/2026-11-17-architecture.md)) found what this costs: a server that is down and an answer
Opium can't read both said "unexpected response"; the phone looked for the word "encrypted" in a text to know
that a song had to come from the desktop; a log could not say what went wrong without the reader guessing.

The windows are frozen until uwui ([ADR-0065](0065-todays-windows-frozen-until-uwui-replaces-them.md)): they
show these texts, and nothing they show may change.

## Decision

**One variant of `opium_core::Error` a kind.** Code goes by the kind, never by the text; but for the frozen
desktop window, which gets a text alone and knows a lost network by its first words, held by a test.

| Kind | When |
|---|---|
| `NotSignedIn` | the session lapsed, or there is none |
| `Network` | the service wasn't reached |
| `Unavailable` | it can't answer now (HTTP 5xx) |
| `RateLimited` | it asks for fewer requests (HTTP 429) |
| `NotFound` | what was asked for isn't there (HTTP 404, 410) |
| `Refused` | it won't, for this account, or takes Opium for a robot (HTTP 403) |
| `SubscriptionNeeded` | it plays only with a subscription the account lacks |
| `NotInCountry` | it doesn't play in the user's country |
| `NotOffered` | the service doesn't do this |
| `Encrypted` | it comes encrypted, with nothing here to open it: another device may bring it |
| `Protocol` | the answer isn't understood |
| `Playback` | the sound couldn't be made ready, for another reason |

**Each keeps its English text**, first words included ("unexpected response: …"), so that the windows show
what they showed. These alone change, the first four for what
[ADR-0078](0078-secrets-and-what-is-kept-on-disk.md) keeps out:

- an address loses its query, and one that wasn't reached is no longer repeated whole. ADR-0078 says that
  SoundCloud's errors carry no address asked: they carry it without its query, which held the client id and
  the words searched;
- a signed address of SoundCloud's becomes "an address SoundCloud gave";
- its web player's page becomes "SoundCloud's web player";
- the radio's two errors no longer quote Apple's answer, which may hold a licence;
- a live station's address that answers with an error is told by its status ("playback failed: station: HTTP
  404 Not Found"), no longer as a network error;
- an HTTP 410, or Subsonic's own "not found", at Navidrome's sign-in gets the advice of an HTTP 404.

**A 403 of Apple Music's API stays `NotSignedIn`** where the user's token is sent: Apple documents it as that
token refused ([handling
responses](https://developer.apple.com/documentation/applemusicapi/handling-requests-and-responses)). The
radio's licence server is another one, undocumented: its 403 is `Refused`.

**On the phone, one variant of `OpiumException` a kind too**, each holding `reason` alone: UniFFI makes an
exception's message from its fields' names, and the Compose screens show that message.

**The desktop's replies still hold a text.** The backend logs the kind as it makes one
([ADR-0093](0093-the-log.md)). Replies that carry the kind come with the shared layer, whose design is a
milestone of its own.

## Alternatives considered

- **The kinds the audit named, and no more** (offline, session lapsed, subscription ended, not in the user's
  country, rate limited), with the old two, not understood and playback: a 5xx, a 404, a 403 and a missing
  Widevine module would have stayed "not understood", or been forced into a kind that misleads.
- **A `kind` field beside the text**, in one variant: simpler to add to, but a `match` would no longer be
  checked by the compiler, and the phone's screens would show the field's name.
- **Texts written anew from the kinds**, in plainer words: better for the user, and against the freeze.
  Left to the uwui windows.

## Consequences

- An error added to a service must choose a kind; tests in each service hold the mapping.
- A station whose address answers a failure is no longer said to be offline: the window skips it, where it
  waited for a network that was there.
- Only SoundCloud gives `SubscriptionNeeded`, for a track that has a preview alone, and `NotInCountry`, for
  one whose `policy` is `BLOCK`, as yt-dlp reads it; both tested against fakes only. What Apple answers in
  these cases isn't known here: a licence it refuses is `Playback`, its text as before.

## Validation and reconsideration

The kinds are tested in `apple-music`, `soundcloud`, `navidrome` and `local`, over fake answers. A real
answer that lands in the wrong kind is fixed in its service. The design of the shared layer may group the
kinds by what the app does next (wait, sign in, skip, say): that is its decision.
