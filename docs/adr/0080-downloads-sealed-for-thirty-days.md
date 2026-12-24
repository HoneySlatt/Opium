# 0080. Downloads sealed with the app's key, and tied to the subscription for 30 days

- Status: Accepted; supersedes [0017](0017-downloads-sealed-and-tied-to-the-subscription.md),
  [0034](0034-what-opium-is-to-become.md) and
  [0047](0047-the-thirty-days-counted-on-the-clocks-forward-motion.md)
- Date: 2026-12-24

## Context

This ADR states whole, and unchanged, what three ADRs decided between 2026-11-03 and 2026-11-11 about
songs kept for offline listening.

Navidrome's files and SoundCloud's original uploads come unencrypted. Apple Music's songs and
SoundCloud's encrypted streams come through Widevine, whose licences on the desktop are temporary
([ADR-0063](0063-the-widevine-cdm-borrowed-and-driven-from-one-thread.md)): keeping them playable
offline means keeping them decrypted in some form. On the phone (Widevine L1), a spike on 2026-11-03
found that Apple and SoundCloud refuse an offline licence. The [stage 1
audit](../audits/2026-11-10-stage-1.md) (S5) then found that a clock set back played an expired song
again.

## Decision

**Every downloaded song is kept sealed with the app's key** (`crates/downloads`):

- **The sealed format** (`sealed.rs`): AES-256-GCM in chunks of 64 KiB, each sealed on its own with a
  nonce made of a random prefix and the chunk's index, so that the player seeks anywhere; the last chunk
  is sealed as the last, so a file cut short does not read as whole. The header starts with a magic
  number naming the format.
- **The key** is made once and kept in the desktop's keyring, or in the phone's vault
  ([ADR-0078](0078-secrets-and-what-is-kept-on-disk.md)).
- **The store** (`store.rs`): a folder only the user can open, under the data folder
  (`opium/downloads`), each song a sealed file of an opaque name, and a manifest beside them, written
  whole and renamed into place. A manifest that does not read is put aside, without sweeping away the
  files it no longer names; a song sealed under a key the keyring no longer has plays from its service
  instead.

**A song that came through a service's DRM plays while that service's subscription was confirmed in the
last 30 days** (`store::PROTECTED_FOR`). Apple Music's is asked each time the app connects
(`AppleMusic::subscribed`); SoundCloud's counts as confirmed while signed in. An ended subscription, or a
sign-out, makes those songs `Expired`. Songs that came without DRM play always.

**The 30 days are counted on the clock's forward motion**: the store counts, per service, how far the
clock has moved forward since that service's last confirmation, and a protected song is `Expired` once
that count reaches 30 days. Each reading adds the time since the one before when the clock moved forward,
and nothing when it moved back; a confirmation starts the count again at 0. The clock is read at each
start, confirmation, download and song opened to play. The count is kept in the manifest (its `elapsed`
field, within version 1, which older builds ignore), saved at each start and confirmation, when it
reaches 30 days, and each time it grows by an hour.

**The phone downloads DRM songs through the computer**: it asks the paired desktop, which fetches and
decrypts the song with its CDM and lends it over an Opium Connect connection of its own; the phone seals
what comes, as it seals its own downloads (`connect::lend`). Unencrypted songs the phone downloads itself.

**The CDM's pace is accepted**: Apple's songs download no faster than the CDM decrypts; the next song's
licence and first bytes are fetched meanwhile.

**Downloads are made by hand**, an album or a playlist. At Stage 6 come the part of it that can be kept,
shown (as "23 of 30"), and **an offline mode turned on by hand**, which shows and plays only what is
available and tries no network.

## Alternatives considered

- **Encrypted bytes kept with a persistent licence**: the desktop's CDM sessions are temporary, and the
  phone's offline licence requests were refused by both services.
- **Decrypted files kept in the clear**: anyone could copy them out of the app, and they would outlive
  the subscription.
- **Capturing the decoded sound, a software CDM of one's own, or getting around the CDM's pace** (faking
  its clock, several CDMs at once): refused.
- **The latest time seen, for the 30 days**: a clock set back before the end gains without limit.
- **Reading the clock on a timer**: the time while the app is open with nothing played would count too,
  for a wake-up the quality bar refuses at rest.
- **The service's own time**: only online, which is when a confirmation already resets the count.

## Consequences

- Downloads play only in Opium, on the device that holds the key; losing the key loses them.
- Offline longer than 30 days, DRM songs stop until the app confirms again.
- The phone needs the computer, paired and reachable, to download Apple Music's songs.
- A clock set back hides the time between two readings, and the manifest is plain JSON that a user can
  edit ([debt](../debt.md)): the count guards against a clock moved, not against a user who sets out to
  defeat it.
- A clock that was behind and is put right counts the jump: protected songs may expire until the next
  confirmation, which is the safe side. A confirmation made with the clock far ahead holds 30 days of
  forward motion once the clock is right.
- How much of this the first public release exposes is the owner's decision (ROADMAP).
