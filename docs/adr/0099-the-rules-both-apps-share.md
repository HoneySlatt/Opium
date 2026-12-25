# 0099. The rules both apps share

- Status: Accepted
- Date: 2026-12-25

## Context

The computer and the phone hold the same rules with different values, chosen at different times. The desktop
asks a failed service again every minute at most, for ever, offline included; the phone every thirty minutes
at most, and only when the network returns or the app shows. A search waits 160 ms on one, 300 ms on the
other. One waits for the user when the network returns in the middle of a song, the other plays on.

## Decision

**A rule depends on facts, never on the kind of device**: online or not, metered or not, on screen or not,
playing or not. Each is written once, in the [shared layer](0095-the-shared-layer-in-parts.md). A fact that
a platform cannot tell counts as online, not metered. *Online* means that the device has a network, not that
the internet answers: a server at home needs none. `opium-headless` counts as on screen while a device or an
agent is connected to it.

| Rule | Value |
|---|---|
| A service away (`Network`, `Unavailable`) | Tried again after 10 s, then twice as long each time, 5 min at most. Never while offline, nor off screen with nothing playing. At once when the network returns, the app shows or the user asks |
| Asked to slow down (`RateLimited`) | Tried again after the wait the service names, else 1 min, then twice as long each time, 30 min at most |
| Refused, or not understood (`Refused`, `Protocol`) | Never tried again by itself: at the next start, or when the user asks. `Protocol` asks for a newer Opium |
| Session lapsed (`NotSignedIn`) | Tried once at each start, then the user is asked to sign in again |
| The network cut during a song | The song goes on by itself if the network returns within 10 min; after that, it waits for the user |
| Songs that fail in a row | After 5, playback stops and says so. A song that fails is said, and skipped |
| A station | 20 songs asked for when fewer than 5 are left; a failure is said |
| A search as one types | Sent 160 ms after the last letter; the songs already on the device are searched at once |
| The library read again | At start and when the app comes back on screen, if it was read over 1 h ago, 12 h on a metered connection; and when the user asks |
| Which copy plays | The best one ([ADR-0007](0007-one-library-and-the-best-copy.md)): the server's file plays in place of a service's song, on the phone too. If it fails, the song asked for plays |

**A song put in a playlist joins the library of its service**, whichever the service, unless the user turned
that setting off. On SoundCloud, where the library is the likes, this likes the song on the user's account.
The songs of an album are sent one after the other, and the rest are left, and said, at the first `Refused`
or `RateLimited`. When an agent adds the song, joining the library is a change to an account, confirmed as
[ADR-0072](0072-actions-for-users-agents-and-the-opium-command.md) says, even when the playlist is Opium's
own.

**What follows an error is one table**, by its kind and by what was being done, in the layer. For a song to
play: `Network` waits, as above; `Unavailable` and `RateLimited` leave its service alone for the time given
above, and the queue goes to the next song of another service, or waits; `Encrypted` asks another device;
`NotSignedIn` asks to sign in; the others skip the song, but after two `Refused` in a row from one service,
its songs are asked for no more until the user asks, as each refusal can flag the session further
([ADR-0012](0012-soundcloud-changes-through-a-browser-seam.md)). For a change, a failure is said and the
change taken back, but for an answer that is lost ([ADR-0098](0098-one-rule-for-every-list.md)). For a
download, see [ADR-0097](0097-reads-called-off-changes-finished.md).

## Alternatives considered

- **Each app's values kept, by kind of device**: nothing changes for the user, but the differences stay, and
  the computer goes on waking offline, against the budget of [ADR-0067](0067-the-quality-bar.md).
- **A service away tried every 30 min at most**, as on the phone: fewer requests, but a home server that
  restarts gives no sign on the network, and half an hour is long in front of a screen.
- **A longer pause for searches on a metered connection**: one more value for a saving nobody measured.
- **SoundCloud's songs left out of the joining**, as the phone does, so that no like is sent unasked:
  recommended, and not chosen by the owner, who prefers the computer's rule everywhere.

## Consequences

- A visible change on each app: the computer plays on after a cut, and reads its library less often; the
  phone tries a failed service sooner, plays the server's copies, and likes the SoundCloud songs put in a
  playlist.
- Nothing in the desktop tells whether there is a network today. How it learns it is chosen at Stage 5, for
  Linux and Windows; `netwatch`, already in the tree through iroh, is the first to look at.
- The values are reasoned, not measured.

## Validation and reconsideration

Each rule is tested as a step, with its facts and its time given. At Stage 5, the
wake-ups at rest and the requests of an hour are measured. A value changes in one place; a rule that
changes is a new decision.
