# 0070. The sound: unchanged by default, three treatments on demand

- Status: Accepted; supersedes [0034](0034-what-opium-is-to-become.md) and
  [0038](0038-opium-measured-against-the-market.md)
- Date: 2026-12-24

## Context

This ADR states whole, and unchanged, what two ADRs decided on 2026-11-06 and 2026-11-08 about the
sound's treatments. How the desktop plays is in
[ADR-0005](0005-pipewire-at-each-tracks-own-rate.md). Apple Music's AutoMix (iOS 26) blends songs on
their tempo and beat, and skips a blend that would not be clean: a simple crossfade is below it.

## Decision

**Gapless stays the default, and the sound reaches the card unchanged by default** where the platform
allows it, as the desktop does today.

**Three treatments are offered**, native, each off by default:

- **loudness levelled** by ReplayGain or EBU R128, by track or album, without clipping;
- **transitions at AutoMix's level**, below;
- **a parametric equaliser** with AutoEq's profiles, one per headphone or output.

**The signal path**, shown today, names each treatment in use; when none is, it proves the sound
unchanged.

**Transitions** are computed on the device from tempo, beat and energy. There is none inside an album
without gaps, none where it would not be clean, and none where the next song has not been analysed. The
next song is analysed while it preloads, in memory; only its tempo and markers are kept, never sound. A
transition turns the phone's offload off, and the signal path says so. They are judged blind by people
against AutoMix on the same songs, listened to live, never recorded, the owner's speakers used only
with the owner's consent at the time.

**On the phone, bit-perfect USB output is an explicit option**, off by default. It says that it
silences other sounds: it is the one exception decided so far to the principle that other programs keep
playing. Android 14 brought it, and Opium does not use it yet; below Android 14, everything works but
this option.

**The formats read today suffice** (FLAC, ALAC, WAV, AIFF, MP3, AAC, Ogg Vorbis, Opus): no DSD, CUE or
MQA, and no object-based Dolby Atmos, which nothing in the owner's chain renders. Apple Music's binaural
Spatial Audio stays. No visualiser, no voice removal.

## Alternatives considered

- **A simple crossfade that spares albums without gaps**, first chosen on 2026-11-06: below Apple Music
  today.
- **AutoMix with editable curves**: one more editor.
- **DSD, a visualiser, voice removal**: each weighed against its cost and left out.

## Consequences

- The treatments come at Stage 6. How a transition meets two tracks at different rates, against
  [ADR-0005](0005-pipewire-at-each-tracks-own-rate.md), is decided there.
- Each treatment gets a budget of its own on the phone's battery
  ([ADR-0067](0067-the-quality-bar.md)).
- The blind test against AutoMix needs an Apple device with Apple Music, lent, and the owner's speakers
  at the time; until then, transitions are judged blind on files only.
- Windows' exclusive mode is weighed at Stage 4.
