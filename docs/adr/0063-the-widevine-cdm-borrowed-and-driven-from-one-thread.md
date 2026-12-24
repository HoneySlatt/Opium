# 0063. The Widevine CDM borrowed from the user's browser, driven from one thread

- Status: Accepted; supersedes [0004](0004-the-widevine-cdm-borrowed-from-the-browser.md) and
  [0030](0030-the-kopuz-code-rewritten-in-a-clean-room.md)
- Date: 2026-12-24

## Context

This ADR states whole, and unchanged, what ADR-0004 decided on 2026-10-29 and what ADR-0030 changed
of it on 2026-11-05.

Apple Music's songs and SoundCloud's encrypted tracks are Widevine-protected CENC
([ADR-0062](0062-apple-music-through-its-web-player.md)). Decrypting them needs a Widevine Content
Decryption Module (CDM): Google's proprietary library, which can be neither shipped with a GPL
program nor rewritten. Every Chromium-family browser and Firefox downloads one into the user's
profile, and loads it through the interface published in Chromium's sources
(`content_decryption_module.h`).

## Decision

**On the desktop, Opium loads the CDM the user's browser installed** (`crates/widevine`):
`widevine::find_cdm` takes the highest version among the CDMs of the Chromium-family browsers (Brave,
Chromium, Chrome, Edge, Opera, Vivaldi, most under Flatpak too) and of Firefox's profiles;
`WIDEVINE_CDM` names another one.

**The host is thin C++, with the logic in Rust, on one thread.** A C++ layer, specific to one version
of the interface (`cdm::ContentDecryptionModule_11`), implements the interface's classes and only
passes calls and callbacks to Rust. One Rust thread owns the CDM, as Chromium's host does: it serves
requests from a queue by priority (licences before decrypts), fires the CDM's timers in time, sleeps
when nothing is due, and destroys the instance at shutdown. It is written from
[its specification](../specs/widevine-host.md).

**Sessions are temporary and nothing persists**: no distinctive identifier, no persistent state, no
file storage given to the CDM, `SessionType::kTemporary`. No licence is
kept: one is asked for each time a song is opened. Apple Music's are paced, and a song read ahead
because the pointer rests on it asks for its own only once it is played
([ADR-0052](0052-apples-licences-paced-in-one-place.md),
[ADR-0060](0060-what-a-fetch-is-for-said-by-the-frozen-window.md)). When a paused song's session closes is in
[ADR-0041](0041-a-paused-protected-songs-session-closes-after-a-long-pause.md).

**On Android the crate is a stub**: the phone's own MediaDrm decrypts, inside ExoPlayer
([ADR-0075](0075-the-android-app.md)), and no C++ is compiled there.

## Alternatives considered

- **Shipping a CDM**: not allowed by its licence, and incompatible with the GPL.
- **A software CDM of one's own, or keys extracted from a device**: refused; Opium decrypts only
  through a CDM that Google licenses to the user's browser.
- **Capturing the decoded audio of the web player (PCM)**: refused for the same reason, and it would
  lose the stream's own quality.
- **The host's logic in C++**, as at first: fewer crossings between languages, but logic in a second
  language that cannot be tested without the real CDM.
- **No C++, the interface's tables of virtual functions built by hand in Rust**: no C++ compiler, but
  the layout of C++ objects, which differs under Windows (Stage 4), and far more `unsafe` code.
- **A lock per call instead of a thread**: callbacks entering Rust under the lock invite deadlocks
  and aliasing, and no timer fires between calls.

## Consequences

- A browser that installed the CDM, and played a DRM video once so that the CDM has its device
  certificate, is a requirement for Apple Music and SoundCloud's protected tracks (README). An
  unprovisioned CDM gives an error that says so.
- The CDM is Widevine L3, software: what it decrypts is limited by what the licence allows it, and it
  decrypts at its own pace (about 11.6 times real time, measured in commit `33a995e`, before the
  rewrite). Opium works around neither.
- `widevine::find_cdm` reads `XDG_CONFIG_HOME`, and looks under `HOME` and in `/opt/google/chrome` too:
  what a test run must set is in [CONTRIBUTING.md](../../CONTRIBUTING.md#what-the-folders-do-not-redirect).
- A Windows port needs the CDM's host verification, which this host does not do yet (ROADMAP).
