# 0090. Opium Connect's versions, and the greeting that settles them

- Status: Accepted
- Date: 2026-12-24

## Context

Two paired devices are updated apart. Until now they talked only if both spoke the same version of
Opium Connect ([ADR-0076](0076-opium-connect-at-home-and-away.md)), and one that did not said nothing of
it. That version stood in three places, and the *greeting*, the message each device sends in clear before
the encryption starts, was protected by nothing: anyone on the network could change a device's name in
it, or later the version ([audit](../audits/2026-11-17-architecture.md), DON-4). A challenge of the design
also showed that a greeting overheard once could be sent again, and take a live connection's place for
55 s.

The owner decided the first two points below on 2026-12-24.

## Decision

**This build speaks version 2 and not version 1**, which every build before it speaks. Pairings and what
the devices keep in common stay. The two do not see each other until both are updated.

**A build accepts every version replaced less than a year ago, and always at least the one before its
own.** The year counts from the first release that speaks the newer version. A security flaw in a version
ends it at once. One constant says the oldest accepted (`greeting::SPOKEN`).

**A version goes up only when an older build would get a message wrong**, or when the sender must know
that it was understood. A message, a field or a value added does not raise it: an older build passes over
what it does not know, as with the files ([ADR-0088](0088-what-an-older-opium-keeps-and-going-back-to-it.md)).

**The greeting never changes shape; it only gains fields.** It says the latest version the device speaks
and the oldest it accepts, 16 random bytes, the device, and what the connection is for. The version used
is the lower of the two latest, if both accept it. If not, the device called still answers with its
greeting, then both hang up, each knowing which one is behind.

**Both greetings are bound to what follows.** The Noise prologue is a fixed tag and the SHA-256 of the two
greetings, as sent and as received; the proofs of a pairing cover the same. One byte changed on the way,
or a greeting sent again, and the connection fails. The name given to iroh stays `opium-connect/1` for
ever: it names the greeting, not the version.

**The device that is behind is named in the log**, on both sides, once for each run. The windows show
nothing new; a pairing refused for this says it in the error it already shows.

**A message that does not read whole is read item by item**: a song, a play, a deletion that this build
cannot read costs only itself.

**Digests do not depend on the order of an object's keys**, and each part of the shared state has its own.
A device lists every part it knows; a part it does not list is not sent to it.

## Alternatives considered

- **Speaking version 1 too**: one device could be updated alone, but someone on the network could change
  two new greetings into old ones, and be back to a connection that protects neither. For two devices
  updated together, of an app never released, it bought nothing.
- **Only the version before**: less to keep, but two changes close together would cut off a device rarely
  updated.
- **Every version, for ever**: old code and its tests pile up, each a way in.
- **Only the version chosen in the prologue**: both ends would agree on a version lowered on the way.

## Consequences

- Each version accepted has to be tested against the latest, and its messages stay in
  `crates/connect/formats/`.
- A build that speaks two versions writes to an older device what that one reads.
- An item left out is sent again at each meeting, with the playlist that holds it, until the device that
  cannot read it is updated.
- A greeting is still read by anyone on the network: it holds the device's id, name and kind, which mDNS
  announces too.

## Validation and reconsideration

Tests: two builds a version apart pair, sync, and the older says it is behind; two too far apart each say
which; a greeting changed or sent again fails; one item that does not read leaves the rest merged; two
devices that hold the same thing written in another order send nothing. Reconsider the year if an old
version proves costly to keep, or if users are cut off by it.
