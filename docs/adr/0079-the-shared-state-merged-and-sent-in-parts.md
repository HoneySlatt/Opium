# 0079. The shared state, merged field by field and sent in parts

- Status: Accepted; supersedes [0014](0014-shared-state-merged-field-by-field.md),
  [0034](0034-what-opium-is-to-become.md) and [0046](0046-the-shared-state-sent-in-parts.md)
- Date: 2026-12-24

## Context

This ADR states whole, and unchanged, what three ADRs decided between 2026-10-31 and 2026-11-10 about
what the user's devices hold in common.

The play history and Opium's own playlists (of songs from any service) are to be the same on every
device, with no server of Opium's ([ADR-0076](0076-opium-connect-at-home-and-away.md)). Devices are
often off or away from each other; each must keep working alone and catch up when they meet, in whatever
order, however often, without one device's copy overwriting another's changes.

The [stage 1 audit](../audits/2026-11-10-stage-1.md) found that past about 43,900 songs in playlists the
whole state passes one message's cap of 32 MiB, and the link drops for ever (W3); that a device whose
`shared.json` does not read pushed every other device's real plays out (L4); and that a playlist id sent
by a paired device could name a file outside the covers' folder (S4).

## Decision

**Each device keeps its own copy of what is shared, and two devices that meet merge each other's**
(`crates/synced`), so that both come out the same whatever was changed where and in whatever order they
meet. The rules, by kind of data:

- **A change carries a stamp**, the time on a hybrid clock and the device: of two changes to the same
  thing the later wins, the device deciding a tie.
- **History**: each song once, at its last play; the latest 100 kept today. Clearing the history is a
  stamp of its own: everything played before it is gone on every device, however late a device hears of
  it. **Every play is to be kept and shared**, not only the latest 100 songs, in a format versioned and
  migrated, at Stage 7.
- **Opium's own playlists**: each song in a playlist is an entry of its own, so the same song added on
  two devices at once stays twice; an entry taken out stays out. Each entry has a place, a key that sorts
  it among the others and can always be found between two (`place.rs`), so moving one song changes only
  its own place. A name or description: the latest wins. A playlist deleted stays deleted.
- **Settings shared between devices** (the lyrics sites and their order, favourites and playlist songs
  joining the library, Recently Added by date, SoundCloud's originals, the relay): each a value whose
  latest wins. Spatial Audio and settings of the device itself are not shared.
- **Where the music last stopped** (the session): the latest stop wins; a device opens on it, and an idle
  one follows the one playing.
- **When each new library song was first seen** on any device (the earliest wins), which dates Recently
  Added where the service does not, and **the playlists songs were last added to** (the latest three):
  the only fields a device's own clock decides outright, so a time too far from now is not believed.

**They travel over Opium Connect**: as digests first, so that only what differs is sent, when two
devices connect; then each change as it is made. Playlists are kept in `playlists.json`, beside
`shared.json`.

**The state travels in parts** (`synced::Shared::into_parts`): the history, the session, the playlists
used last and the settings each whole; each first-seen time; each playlist's name, description, cover and
deletion; each of its songs. The parts are packed into messages of at most 4 MiB, an eighth of the cap.
Merging the parts in any order equals merging the whole; a device on an older build takes them as it is.

**What another device sends is written to disk once nothing more has come for 1 s, at most 5 s after it
came**; a change made on the device, a flush and the app's exit write at once.

**Plays from before the devices shared their history are seeded only on a true first run** (no
`shared.json` at all), stamped from 1 up, so that they rank below every real play; a clear made anywhere
removes them too. A `shared.json` that does not read is put aside, never taken for a first run.

**A playlist id from another device is 1 to 64 lowercase hexadecimal digits** (Opium makes 16): Connect
leaves out a playlist whose id is not, and a cover's file is never named after such an id.

**A long list played on another device is cut** to what its queue keeps (`opium_core::queue::LIMIT`), the
song asked for among it, following the device's shuffle; so are the songs to play next or to add to its
queue.

## Alternatives considered

- **The latest copy wins whole**: simpler, but a device that was off would wipe what the others did
  meanwhile.
- **A hosted server holding the one copy**: its cost would be Opium's to carry.
- **Raising the message's cap**: a phone would hold 60 MB and more in one message at 100,000 songs, and a
  larger library would pass the cap again.
- **A new message for parts**: older builds would not take it.
- **Writing at each part**: 19 full rewrites of `playlists.json` at 100,000 songs in one playlist, each
  holding the state's lock up to 2 s.

## Consequences

- Every change to the shared data must keep the merge the same whatever the order and however often it
  runs: tested in `crates/synced/src/tests.rs`, which a change extends.
- Deletions are final: there is no undo of a deleted playlist across devices.
- A device that dies within the seconds before a write loses only what the other device still holds and
  sends again.
- One playlist changed by one song while two devices were apart is still sent whole at their next
  meeting, in parts: 76 MB at 100,000 songs.
- A piece larger than the cap on its own is refused.
- The shuffle used to cut a long list is the device's last known one; a `Playing` already on its way can
  undo a shuffle just asked, so a list is then cut in order and shuffled there. No song is lost.
- A test window that shares the owner's device identity (a copied `connect.json`) merges into the owner's
  real state and can overwrite the phone's newer stop (CONTRIBUTING.md).
