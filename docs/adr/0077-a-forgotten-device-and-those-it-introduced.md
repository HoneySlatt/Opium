# 0077. A forgotten device, and those it introduced, forgotten everywhere

- Status: Accepted; supersedes [0053](0053-a-forgotten-device-forgotten-everywhere.md) and
  [0059](0059-the-devices-a-forgotten-device-introduced-forgotten-with-it.md)
- Date: 2026-12-24

## Context

This ADR states whole, and unchanged, what two ADRs decided on 2026-11-17 and 2026-12-13.

Opium Connect introduces a device paired with one to the others, with a key made for the two
([ADR-0076](0076-opium-connect-at-home-and-away.md)). The
[architecture audit of 2026-11-17](../audits/2026-11-17-architecture.md) (SEC-4) found that forgetting
was local only: a lost phone, forgotten on the computer, could still sync through a tablet, and a device
it introduced could still send commands and borrow songs. Two facts of `connect` make a mere unpairing
too weak:

- **Introductions repeat.** Each time a device connects, every paired device introduces all its other
  paired devices to it: a device only unpaired comes back within seconds.
- **Introductions chain.** A device that was introduced can introduce others. Each pairing keeps one
  introducer (`by`; when two devices introduce the same one, the smaller id wins). A pairing the user
  made with the code has none.

## Decision

**A device the user forgets is marked forgotten, for good**: it is never introduced again.

**Every device it introduced is forgotten with it, and every device those introduced, along the whole
chain**, each marked likewise. A device the user paired with the code stays paired, wherever it sits in
the chain.

**A device forgotten on one of the user's devices is forgotten on every paired device**, by the same
rule, as a deletion of the shared state is: whatever order the news comes in.

**The device where the user forgets one does so since *Final sign-outs*** (2026-12-24). The other paired
devices do once the milestone of Connect's versions, which changes the wire, carries the news to them.

**The windows show nothing new**, as they are frozen
([ADR-0065](0065-todays-windows-frozen-until-uwui-replaces-them.md)). The log names the devices
forgotten with the first.

## Alternatives considered

- **Local only, documented**, as "forget it on each device": no change to the wire, but a lost device
  stays trusted wherever the user forgets to.
- **The news sent at once, in *Final sign-outs***: sooner, but a change to the wire before Connect knows
  versions.
- **Only the devices the forgotten one introduced itself**: fewer devices to pair again, but a device
  introduced by an intruder that the lost device introduced stays paired.
- **Unpaired without being marked forgotten**: another paired device introduces them again at its next
  connection, so the protection is close to none.

## Consequences

- A device forgotten by mistake, or a device of the user's own that came through the forgotten one, must
  be paired again with the code, on every device once the news travels.
- A device that two devices introduced, where the forgotten one lost the tie, stays paired.
- A forgotten device that never hears of it keeps its own pairings, but no device of the user's answers
  it any more.
- The trust of a guest, open for Stage 8, starts from this rule.

## Validation and reconsideration

A test of `connect::Store`: a chain of introduced devices and one paired with the code; forgetting the
head forgets the whole chain but not the device paired with the code, and none is introduced again. A
test of three devices, with Connect's versions: the user forgets the third on the first; the second
unpairs it and the devices it introduced, whatever order the messages come in. Reconsidered with the
guest's trust, or if users lose devices they meant to keep.
