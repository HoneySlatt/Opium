# 0060. What a fetch is for, said by the frozen window

- Status: Accepted; amends [0026](0026-the-egui-window-frozen-until-the-move.md) (what may change
  in the frozen window)
- Date: 2026-12-13

## Context

[ADR-0052](0052-apples-licences-paced-in-one-place.md) decides that a warm stops before the licence
and asks for it only once the song is played, and that a fetch to play that a newer one supersedes
is called off. The window is frozen until the move to uwui
([ADR-0026](0026-the-egui-window-frozen-until-the-move.md)): it changes only for a loss of data, a
crash, a security flaw or M1.14's measuring. As it stands, the backend cannot do either:

- **A warmed song played**: the window sends nothing to the backend. It waits for the warm's own
  reply (`Reply::Fetched` with the warm's token), so the backend cannot tell when to ask for the
  licence.
- **A fetch superseded**: the window sends the same `Request::Fetch` for the song to play now and
  for the next one lined up behind it. The next one's token can later become the song to play
  without a new request, when the song playing ends or the user skips to it. Calling off every
  older fetch would call off a song the window still waits for, and it would never start.

## Decision

**The frozen window says what each fetch is for**, through two mechanical changes that show
nothing new:

- `Request::Fetch` carries `next`: the song lined up after the one playing, or the song to play now.
- `Request::Play(token)` says that the warm or fetch of `token` is now the song to play: a warmed
  song played before it is ready, or a lined-up song that becomes the one to play before its fetch
  has ended.

The backend then calls off, for Apple Music, a fetch to play when a newer one to play comes, and a
next fetch when a newer next one comes. A warm of an Apple Music song reads the song, then waits for
`Play` before it asks for the licence.

## Alternatives considered

- **The licence asked by the stream when the player first reads it**: the window stays untouched for
  the warm, but the streaming decryption in `apple-music` must be reworked, and a refused licence
  shows up as a read error once the song has started.
- **No warm for Apple Music's songs**: the simplest, but every Apple song would start more slowly
  after a click (by an amount not measured), and ADR-0052 would change.
- **Fetches paced but never called off**: the window would change only for the warm. But ten quick
  skips would still send ten licences, one a second, against ADR-0052's two at most.

## Consequences

- `app-desktop` changes in the few places that fetch a song or play one fetched ahead. The port to
  uwui carries the same two facts over.
- A warm of an Apple Music song never asks for a licence if the song is not played.
- A warm the user plays becomes the backend's fetch to play: a later warm no longer calls it off.
- A next fetch the user skips past runs to its end, unless a newer next one replaces it: at most one
  more licence.

## Validation and reconsideration

Tests: ten quick skips ask a fake Apple for two licences at most; reading a song asks for no
licence; the backend's fetches of each kind call off only the older ones of the same kind, and a
warm asks for its licence only after `Play`. Reconsidered at the port, where the window and the
backend's requests are designed again.
