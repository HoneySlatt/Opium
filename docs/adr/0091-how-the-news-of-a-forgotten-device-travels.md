# 0091. How the news of a forgotten device travels

- Status: Accepted
- Date: 2026-12-24

## Context

[ADR-0077](0077-a-forgotten-device-and-those-it-introduced.md) decides that a device forgotten on one of
the user's devices is forgotten on all of them, with those it introduced, whatever order the news comes
in. It does not say how. Three things make it harder than a list of ids:

- the user may pair a forgotten device again: an old piece of news must not undo it;
- the devices' clocks may be wrong;
- forgetting a phone also cuts off the devices it introduced. One of these may still trust the phone, and
  is no longer listened to by the device that knows.

## Decision

**A forgotten device has a mark: its id and a time.** Two kinds are kept apart: the user forgot it
(`by_hand`), or it went with one that introduced it (`with_one`). Marks are never deleted. Two devices
that compare theirs keep the later time of each.

**What a mark does on a device that hears of it:**

- a device that was introduced is unpaired by any mark, whatever its time;
- a device paired with the code is unpaired only by a `by_hand` mark no earlier than its pairing;
- the devices that the forgotten one introduced there go with it, along the whole chain, as when the user
  forgets it; even if it stays itself, paired again since.

A device that hears of a mark on itself drops, by the same rule, those that drop it: the two ends of a
pairing made with the code always agree.

**A marked device is introduced to nobody, and introduces nobody**, even once it is paired again: the
code is asked on each device, as ADR-0077 says.

**Times follow the shared state's clock rule** ([ADR-0079](0079-the-shared-state-merged-and-sent-in-parts.md)):
a new time is later than every time heard of, whatever the device's clock says. Devices send the latest
one they know with their marks, and the two ends of a pairing agree on its time. A time more than a
thousand years ahead, which no clock says, counts as a thousand years ahead, so that no device can use up
the clock.

**The marks go first when two devices connect**, and to every device connected when they change. A device
that learns something passes it on; one that learns nothing does not.

**A device that went with another is told so.** Its key is kept aside: when it calls, it gets the marks,
its own among them, and nothing else, each time it calls. When another introduction has replaced the key
two devices share, each still tries the one before until the new one has worked, as the other may know no
other. The device the user forgot is told nothing.

**What is under way stops**: the connection ends, what waited to be sent on it is dropped, and so is a song
being lent.

**What a device can add is bounded**: only ids as Opium makes them are taken, 10,000 marks at most on devices
not known otherwise, and 64 KiB of what a newer build adds. The marks are the first thing two devices say:
past the longest message, they would keep the two apart for good.

**`connect.json` stays at version 1**, as this only adds to it. The list of ids an older build reads is
still written.

## Alternatives considered

- **A counter for each device instead of a time**: no clock, but a device forgotten on a tablet after a
  re-pairing the tablet had not heard of would stay paired.
- **The news lifted by a new pairing, everywhere**: one code instead of one for each device, but any
  paired device could then bring back a forgotten one.
- **Telling nothing to the devices cut off**: in a simulation, one of them that was off then kept
  trusting a lost phone in every order of ids.
- **Following the first device to introduce another**, rather than the one whose id is smallest: it closes
  the limit below. The owner kept ADR-0077's rule on 2026-12-24.

## Consequences

- ADR-0077's limit stands: a device introduced by two others stays paired when the forgotten one lost the
  tie. In the challenge's simulation, a device added by a thief through a stolen phone outlived the
  forgetting in 31 % of the cases with three devices, 45 % with four. Forgetting it by hand on one device
  then forgets it on all.
- By the same rule on ties, two devices that introduced a third to each other may keep it in their list
  once it no longer knows them. It answers neither, so nothing passes; pairing it again, or forgetting
  it, settles it. On the phone neither is possible until its new interface: it has no button to forget a
  device, and shows a paired one only while it is connected.
- Two devices that forgot each other: the one that hears it was forgotten drops the devices it had paired
  with the code before then. To bring back a device forgotten by mistake without that, pair it again from
  the device that forgot it, rather than forgetting on the other too.
- The forgotten device made the keys of those it introduced: at home, it can call in the name of one of them,
  and learn the marks, ids and times alone.
- A device forgotten by mistake, then paired again, introduces no other any more: those paired with it are
  paired with each other with the code.
- Any paired device's word is taken: whoever holds a paired phone, unlocked, can make the others forget
  each other. The others then have to be paired again, and the phone forgotten on each.
- With clocks that disagree, and devices that have not met since, what the user did last is not always known:
  in 900 random lives of four devices with wrong clocks, 32 kept a device forgotten since, and 48 lost one
  paired since. Forgetting it again, or pairing it again, settles it.
- A device forgotten before this ADR is marked at the first start after it, so the others forget it too.
- Marks only grow: about 40 bytes for each device ever forgotten.

## Validation and reconsideration

Tests of the store in random orders, with devices paired again: they always settle, and with right clocks
none keeps a device forgotten since, nor loses one paired since. Tests of three connected devices, codes typed on each in turn,
one of them off when the news is given. Reconsider with the guest's trust, at Stage 8.
