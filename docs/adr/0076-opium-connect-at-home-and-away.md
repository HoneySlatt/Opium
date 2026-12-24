# 0076. Opium Connect: on the local network, and through iroh away from home

- Status: Accepted; supersedes [0010](0010-opium-connect-on-the-local-network.md),
  [0015](0015-away-from-home-through-iroh.md), [0034](0034-what-opium-is-to-become.md) and
  [0040](0040-away-from-home-only-while-a-device-is-paired.md)
- Date: 2026-12-24

## Context

This ADR states whole, and unchanged, what four ADRs decided between 2026-10-30 and 2026-11-10 about how
the user's devices reach each other.

The user listens on the computer and the phone and wants them to work together, as Spotify's devices
do, at home and away, with the phone behind a VPN of its own. There is no Opium server, and none is
wanted: each device has its own sign-ins and plays with them. Anything else on the home network must
neither control a device nor read what passes.

The [stage 1 audit](../audits/2026-11-10-stage-1.md) found that iroh, bound from the first start
whatever is paired, is the main cause of Opium waking at rest (a network report every 20 to 26 s, a
relay ping every 15 s, an endless redial offline), and contacts n0 before any device is paired.

## Decision

**Opium Connect** (`crates/connect`): devices find each other, show what each plays, control it, and
hand the queue over (a *handoff*).

**At home:**

- **Found over mDNS** as `_opium-connect._tcp`, **reached over TCP on port 47820**, or another free port
  if that one is taken.
- **Paired once, with a code**: one device shows six digits, the user types them on the other. The two
  run SPAKE2 over the code and confirm the key with an HMAC (`pair.rs`): the code is good for one guess,
  and what passes on the network gives an onlooker nothing to try codes against. A failed pairing
  doubles the wait before the next, up to an hour.
- **Only paired devices are listened to**, and **everything after the greeting is encrypted with Noise
  `NNpsk0_25519_ChaChaPoly_SHA256`**, the pairing key as the pre-shared key (`wire.rs`): each connection
  has new keys, so what was said stays unreadable should the pairing key leak later.
- **No server**: each device plays with its own sign-ins and tells the others only what it plays.
- **A device paired with one is introduced to the others** with a key made for the two. What forgetting
  one does is in [ADR-0077](0077-a-forgotten-device-and-those-it-introduced.md).
- **What a device keeps** (its id, its paired devices and their keys, its iroh key) is `connect.json` in
  the config folder, readable by the user only.

**Away from home, paired devices connect through iroh** (`away.rs`), which finds a way between them:
straight through the routers when it can, through a relay otherwise, n0's public relays unless the user
sets another in Settings → Devices.

- **iroh is the transport only**: the same Noise connection as at home runs over it. Opium speaks its
  own protocol name on it (`opium-connect/1`).
- **Pairing stays on the local network**: devices exchange their iroh ids encrypted, over a connection
  at home, then reach each other anywhere.
- **What iroh publishes of a device is the relay it uses, not its address**, and only paired devices
  know its id.
- **iroh is bound only while a paired device has an iroh id**, and closed when the last one is
  forgotten: with nothing paired, Opium contacts no relay. This is built in Stage 5, with the rest of
  the work for no wake-up at rest; until then iroh is always bound.
- **The phone is reachable away from home only while the app shows and a minute after**, so that the
  relay does not keep its radio awake; the desktop is while it runs, within the rule above.

**Resuming and handing over, which Connect does today, are at their best at Stage 8**: playback resumed
on whichever device is opened next, at the song and the position left, without a gesture; a song handed
over live without a gap the ear notices, to [the quality bar](0067-the-quality-bar.md)'s figures.

**A guest on the local network** may join the queue by a code, without being paired and without seeing
the owner's data, off by default. Its trust model, the code included, is designed first, in an ADR at
Stage 8; until then the rule that Connect hears only paired devices holds.

**Sound may go to UPnP and DLNA renderers**, an optional piece. A protected song sent there leaves the
app decrypted, so whether it may is decided against its licence's output rules when UPnP is built, at
Stage 8. No Chromecast, AirPlay or rooms played in sync.

What the devices keep in common goes over the same connections
([ADR-0079](0079-the-shared-state-merged-and-sent-in-parts.md)), and so do songs one device downloads
for another ([ADR-0080](0080-downloads-sealed-for-thirty-days.md)).

## Alternatives considered

- **A VPN such as Tailscale**: Android allows one VPN at a time, and the phone already runs its own.
- **Port forwarding on the home router**: a burden on every user, and not always possible.
- **A hosted mailbox for everyone**: its cost would be Opium's to carry. A relay that cannot read what
  passes is possible later.
- **iroh always bound, Connect given a budget of wake-ups of its own**: the bar's 0 at rest never met,
  and n0 contacted with nothing paired.
- **iroh bound on demand at once, in M1.15**: the gain sooner, but neither a loss of data nor a flaw,
  which was all that was let through before uwui.
- **Chromecast, AirPlay, rooms in sync, a guest mode whose plays leave the owner's history untouched**:
  each weighed against its cost and left out.

## Consequences

- The desktop's firewall must let in 47820/tcp and 5353/udp (README).
- With a device paired, the relay's ping every 15 s remains: "wakes only when the network speaks to it"
  cannot hold then, and Stage 5 gives it a budget.
- With n0's relays, a third party carries the encrypted traffic and sees which relay a device uses; a
  user can set a relay of their own. Whether being reachable away from home can be turned off is open
  (ROADMAP).
- iroh grew the APK from about 22 to about 34 MB, and the phone reconnects in about two seconds when the
  app comes back to the front over mobile data (both noted when it was added, on 2026-11-01).
- A test run of the desktop goes on the network like the real one: a fresh profile shows as a new device
  on the owner's phone, and a copy of `connect.json` would *be* the owner's computer (CONTRIBUTING.md).
- Builds from before the rename do not talk to today's: no compatibility was kept
  ([ADR-0049](0049-the-apps-names-and-its-desktop-id.md)).
