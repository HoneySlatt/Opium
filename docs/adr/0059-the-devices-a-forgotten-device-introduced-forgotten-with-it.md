# 0059. The devices a forgotten device introduced, forgotten with it

- Status: Accepted; amends [0053](0053-a-forgotten-device-forgotten-everywhere.md) (the devices it
  introduced)
- Date: 2026-12-13

## Context

[ADR-0053](0053-a-forgotten-device-forgotten-everywhere.md) unpairs, on the device where the user
forgets one, the devices the forgotten one introduced, unless the user paired them directly. Two
facts of `connect` make "unpaired" too weak:

- **Introductions repeat.** Each time a device connects, every paired device introduces all its
  other paired devices to it (`Inner::introduce`). A device that is only unpaired here comes back
  as soon as another paired device introduces it again, often within seconds.
- **Introductions chain.** A device that was introduced can introduce others. Each pairing keeps
  one introducer (`by`; when two devices introduce the same one, the smaller id wins). A pairing the
  user made with the code has none.

## Decision

**Forgetting a device here also forgets, here, every device it introduced, and every device those
introduced, along the whole chain.** Each of them is marked forgotten like the first, so it is
never introduced here again. A device the user paired with the code stays paired, wherever it sits
in the chain.

**The windows show nothing new**, as they are frozen
([ADR-0051](0051-what-opium-builds-while-it-waits-for-uwui.md)). The log names the devices that were
forgotten with the first.

## Alternatives considered

- **Only the devices the forgotten one introduced itself**: fewer devices to pair again, but a
  device introduced by an intruder that the lost device introduced stays paired.
- **Unpaired without being marked forgotten**: the gentlest option, but another paired device
  introduces them again at its next connection, so the protection is close to none.

## Consequences

- A device of the user's own that came through the forgotten one, a tablet introduced by a lost
  phone, must be paired again here with the code. ADR-0053 already accepts that for a device
  forgotten by mistake.
- The chain follows the one introducer each pairing keeps. A device that two devices introduced,
  where the forgotten one lost the tie, stays paired here.
- The milestone of Connect's versions carries the same rule to every paired device.

## Validation and reconsideration

A test of `connect::Store`: a chain of introduced devices and one paired with the code. Forgetting
the head forgets the whole chain, but not the device paired with the code, and none of them is
introduced again. Reconsidered with the guest's trust, at Stage 8, or if users lose devices they
meant to keep.
