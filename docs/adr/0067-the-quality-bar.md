# 0067. The quality bar: tiers, rivals, margins and budgets

- Status: Accepted; supersedes [0025](0025-the-quality-bar.md),
  [0034](0034-what-opium-is-to-become.md),
  [0037](0037-uwuis-decisions-of-2026-11-07-taken-into-opium.md) and
  [0038](0038-opium-measured-against-the-market.md)
- Date: 2026-12-24

## Context

This ADR states whole, and unchanged, what four ADRs decided between 2026-11-05 and 2026-11-08 about
Opium's quality bar. The budgets live in the [ROADMAP](../ROADMAP.md#quality-bar), each with how it
is measured; this ADR says how they were chosen.

The owner wants Opium to be the best music player on the market. The first bar, of 2026-11-05, was
absolute: beating a line by 1 % passed, and no rival was named but Spotify, for the phone's battery. A
survey of 2026-11-08 found that no player publishes reproducible figures on the time to first sound, the
gap between tracks, the battery or a handoff between devices; Spotify published a median playback
latency of 265 ms (Kreitz and Niemelä, IEEE P2P 2010). On the desktop, Opium under egui already did
better than Spotify and Cider on its start, memory, rest and a song playing; on the phone it used about
twice Spotify's processor time for an Apple Music song.

Limits that a review of the proposal found:

- A window drawn on the GPU costs its driver's memory, which a light GTK player does not pay.
- A cold Apple Music song needs at least four round trips to Apple before any sound: about 120 to
  240 ms. Searching Apple's catalogue goes through the API that Apple's own player uses.
- Timing a rival's first sound by recording its output would capture protected sound, against the DRM
  rules and the services' terms.
- On a display of fixed rate, a late frame shows one refresh later: a bound of 1.5 frames means none
  late.

## Decision

**The tiers.** Every feature works on the lowest tier, at the display's rate, answering at once; it
only loses detail.

| | Lowest | Highest |
|---|---|---|
| Desktop | The owner's HP Laptop 17-ca2xxx: AMD Athlon Silver 3050U, its Vega GPU, 4 GiB on one channel; the one uwui measures first; held at 60 Hz | The owner's desktop: 4K at 240 Hz, scale 1.5 |
| Phone | uwui's entry-level phone, today an Android 14 phone of the Helio G99's class (4 GB, 90 Hz) | The owner's Pixel (120 Hz) |
| Without a screen | A Raspberry Pi 5, bought when its stage comes | |

**The budgets the owner chose beyond the method's defaults:**

- **At rest, 0 wake-ups of Opium's own**, Opium Connect included: it wakes only when the network
  speaks to it. While a device is paired, the relay's ping gets a budget of its own
  ([ADR-0076](0076-opium-connect-at-home-and-away.md)).
- **A warm start of at most 100 ms** on the high tier, below the method's default of 150 ms.
- **At most 150 MiB resident at rest**, so that the 4 GB tier keeps room; the peak while scrolling no
  higher than on 2026-11-05.
- **Playing costs only playback**: nothing drawn while hidden; while shown, a frame only when the
  progress moves a pixel or the time a second.
- A warm CI run, whose cache hit, under 20 minutes ([ADR-0042](0042-ci-keeps-one-job-of-checks.md));
  full accessibility; HDR stated as unsupported; bad input never a crash.

**Rivals in two families**, each measured from outside on the owner's desktop and Pixel, each figure
with its rival's version, the client measured and its date; the lists are confirmed when measured:

- resources and sound, against native players: on the desktop DeaDBeeF, Strawberry, Elisa, Audacious,
  Amberol, Supersonic and foobar2000; on the phone Poweramp, Neutron, Symfonium and Gramophone;
- experience and functions, against Spotify, Apple Music, Tidal, Qobuz and Roon.

The best rival on each line sets the bar. A measure on the owner's accounts waits for the owner's
consent. foobar2000 is measured under Wine, or on Windows itself at Stage 4, never in a virtual
machine, whose timers and GPU falsify the figures. A rival's terms are checked before its figure is
committed; each figure comes with its method and its raw data.

**The margin, by family.**

- Against the natives, on memory, the processor while playing, wake-ups at rest, the battery with the
  screen off and the start: at least as frugal as the best, line by line, and equal to the floor where
  one exists, 0 at rest. Memory counts resident and video memory together; it is compared directly
  with the natives drawn on the GPU (Amberol, Elisa), and with the others above uwui's blank window.
- Against the giants, on what depends on Opium alone (a file's or a cached song's first sound, the
  next song, a seek, a page opened, a search of the library on the device): 2.5 times faster than the
  best.
- On the network, Opium adds next to nothing above the round trips it cannot avoid, which it measures
  and logs. The giants are timed by hand on a test account, their sound never recorded.

**Sound, proven on files.** On files and Navidrome, in a test graph of PipeWire, never the owner's
speakers, and in CI where it runs: no sample of gap or overlap between two tracks of an album, MP3's
and AAC's delay and padding read from their tags; the output identical to the file, sample by sample,
on the desktop up to 24 bits, at full volume, Opium the only stream, and a lossy file against Opium's
own reference decode; no underrun under load. On the phone, identical only through bit-perfect USB.
Protected songs are judged by the signal path and PipeWire's graph, never captured.

**Frames.** On every tier at its display's rate: 99.9 % of refreshes get a new frame, a late frame is
never more than one refresh late, and none is missed when a page first shows, everything it needs
prepared before. Measured in scripted phases of a stated length, with the work of each frame at the
99.9th percentile within a share of the frame set at Stage 5.

**The phone's battery, by source**, with the screen off. Files and Navidrome: at least as frugal as
the best native, the sound offloaded to the chip. Protected songs: at least as frugal as Apple Music's
own Android app on the same song, and as Spotify. Measured first by Perfetto's power rails, with a
stated margin of noise; hours on one charge checked from time to time. Connect's keepalives and each
treatment of the sound get a budget of their own.

**The library.** Every budget holds with 100,000 songs on every tier, and with 500,000 on the high tier,
which come from files and Navidrome, generated for the test. Apple states that its cloud library holds
up to 100,000 songs (not checked here). The first scan has a budget of its own, apart from the start.

**Handoff between devices.** The music resumes within 10 ms of where it was left, with at most 50 ms
of silence or overlap between the two devices. Measured on files from both devices' output
timestamps, on wired outputs or outputs of known latency, the clocks' error stated; no sound
captured. Bluetooth gets a bound of its own. The target device fetches a protected song's licence
before the handoff. Checked at Stage 8.

**uwui's bars for applications**, taken without a figure until Stage 5 sets them from the first
measures on uwui: Opium's own cost above a *blank window*, a program that only clears its window and
presents it; input to photon, through the owner's light sensor; blind tests by people; the budgets of
compiling; hours of use without a crash, counted on the machine and never sent. A *test of signature*
asks that Stock, Spotify and M3E read as Opium's, not as uwui's look.

## Alternatives considered

- **Budgets equal to the day's figures**: guards against regressions, sets no direction.
- **A 2015 laptop as the lowest desktop**: nobody owns one to measure. **A 2018 laptop with 8 GB and
  an SSD**: easier to meet, narrows who can run Opium.
- **An allowance of wake-ups for Opium Connect**: simpler, against the rule that nothing runs while
  there is nothing to do.
- **Spotify and Apple Music alone as rivals, or budgets kept absolute**: less to measure, but Opium
  already beats the giants on resources, and the natives beat them on sound and frugality. **The
  natives alone**: no bar for streaming and Connect. **One list for all**: a local player compared on
  lines that mean nothing to it.
- **1.5 times more frugal than the best native**: memory against players without a GPU, a debt no work
  would settle. **Beating each line, on the network too**: a lead of 1 % passes.
- **2.5 times everywhere, with preloading**: more network, battery and licences asked for songs never
  played.
- **Sound proven by hand only**: a regression slips between milestones. **The signal path alone**: a
  claim.
- **99 % of frames and up to two frames late**: one stutter in a hundred, visible at 240 Hz. **Every
  frame on time**: one hitch of the system fails it.
- **1.5 times the best battery**, from twice worse then; **no worse than Spotify**: the natives do
  better on files.
- **A million songs everywhere**: memory short on the 3.25 GiB laptop, and an index on disk to design
  early. **100,000 alone**: the largest collections left out.
- **A handoff to the sample**: nearly rooms played in sync, which Opium leaves out. **Words alone**:
  nothing measurable.
- **uwui's bars left to uwui**: Opium not knowing whether it holds them. **Their figures copied from
  SlimeEngine's editor**: made for another program.

## Consequences

- Opium misses several budgets today (wake-ups and memory at rest, the warm start, the phone's
  battery with Apple Music): each is work to plan, with its benchmark. Rest is measured with every
  session closed; each cause of a wake-up is fixed, or given a stated budget, when its code is
  touched.
- A tier is unmeasured until a machine of it is available, and never assumed.
- If the lowest Android goes below 14 at Stage 3, the reference phone changes with it.
- Measuring the rivals needs tools: a library of 500,000 generated files, a test graph of PipeWire in
  CI, timestamps on both devices, Perfetto's rails.
- Publishing a rival's figures waits for its terms to be read; SlimeEngine's ADR-0214 sends the same
  question to a lawyer.
