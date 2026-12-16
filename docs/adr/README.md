# Architecture decision records

An ADR records one decision: its context, the decision, the alternatives rejected and the
consequences. Once accepted, only its status changes. A later decision that replaces it whole makes
it `Superseded by NNNN`; one that changes part of it makes it `Accepted; amended by NNNN`, and the
newer one `Accepted; amends NNNN (what)`. From 2026-11-17, as the method now asks, one that
restates a topic of it whole makes it `…; superseded in part by NNNN (the topic)`, and the newer one
`Accepted; supersedes in part NNNN (the topic)`.

New ADRs copy [`0000-template.md`](0000-template.md) and take the next free number.

ADRs 0001 to 0023 were written on 2026-11-04, when the project came under this method: they record
decisions already taken, each dated from the history (`git log`) and checked against the code. Where
an ADR rests on the owner's notes rather than on the history, it says so. Commits before the rename
call the app "Music" ([ADR-0023](0023-the-rename-to-opium.md)).

| ADR | Title | Status |
|---|---|---|
| [0001](0001-gpl-3-0-or-later.md) | GPL-3.0-or-later | Accepted; confirmed by 0032 |
| [0002](0002-apple-music-through-its-web-player.md) | Apple Music through its web player, as Kopuz does | Accepted; amended by 0030 |
| [0003](0003-sign-in-through-the-users-browser.md) | Signing in through the user's browser, on a profile of Opium's own | Accepted |
| [0004](0004-the-widevine-cdm-borrowed-from-the-browser.md) | The Widevine CDM borrowed from the user's browser, through a C++ shim | Accepted; amended by 0030 |
| [0005](0005-pipewire-at-each-tracks-own-rate.md) | PipeWire as the only output, at each track's own rate | Accepted |
| [0006](0006-egui-for-the-desktop-window.md) | egui for the desktop window | Accepted; amended by 0022 and 0026 |
| [0007](0007-one-library-and-the-best-copy.md) | One library, and the best copy of each song | Accepted |
| [0008](0008-the-lyrics-sources.md) | Lyrics: the song's own source first, then the sites, LRCLIB alone by default | Accepted; amended by 0034 |
| [0009](0009-the-android-app-over-the-rust-core.md) | The Android app: Kotlin and Compose over the Rust core, through UniFFI | Accepted; amended by 0034 |
| [0010](0010-opium-connect-on-the-local-network.md) | Opium Connect on the local network: mDNS, TCP 47820, SPAKE2 and Noise | Accepted; amended by 0015 and 0034; superseded in part by 0053 |
| [0011](0011-themes-as-toml-files-of-component-variants.md) | Themes as TOML files that choose a variant of each component | Accepted; amended by 0034 and 0037 |
| [0012](0012-soundcloud-changes-through-a-browser-seam.md) | SoundCloud's changes go through a browser seam | Accepted |
| [0013](0013-secrets-and-what-is-kept-on-disk.md) | Secrets, and what is kept on disk | Accepted; amended by 0034 and 0044 |
| [0014](0014-shared-state-merged-field-by-field.md) | What the devices share, merged field by field | Accepted; amended by 0034 and 0046 |
| [0015](0015-away-from-home-through-iroh.md) | Away from home, paired devices meet through iroh | Accepted; amends 0010 (away from home); amended by 0040 |
| [0016](0016-the-services.md) | The services: Apple Music, SoundCloud, Navidrome and the device's own files | Accepted; amended by 0034 |
| [0017](0017-downloads-sealed-and-tied-to-the-subscription.md) | Downloads sealed with the app's key, and tied to the subscription | Accepted; amended by 0034 and 0047 |
| [0018](0018-one-instance-through-the-session-bus.md) | One instance, found through its MPRIS name on the session bus | Accepted; amended by 0043 |
| [0019](0019-the-workings-apart-from-the-drawing.md) | The desktop's workings apart from its drawing, waking it through `Wake` | Accepted |
| [0020](0020-d-bus-over-async-io.md) | D-Bus spoken over async-io, not tokio | Accepted |
| [0021](0021-the-exit-watch.md) | The exit watch | Accepted; amended by 0024 |
| [0022](0022-gpui-tried-and-abandoned.md) | GPUI tried and abandoned; egui stays until SlimeEngine's UI framework runs applications | Accepted; amends 0006 (until the move); amended by 0026 and 0031 |
| [0023](0023-the-rename-to-opium.md) | The app is named Opium, everywhere, with no compatibility kept | Superseded by 0049 |
| [0024](0024-the-exit-watch-aborts-for-a-core-dump.md) | The exit watch aborts, for a core dump | Accepted; amends 0021; amended by 0039 |
| [0025](0025-the-quality-bar.md) | The quality bar: tiers and budgets | Accepted; amended by 0034, 0037 and 0038 |
| [0026](0026-the-egui-window-frozen-until-the-move.md) | The egui window is frozen until the move to SlimeEngine's UI framework | Accepted; amends 0006 and 0022; amended by 0029, 0031 and 0060 |
| [0027](0027-macrobenchmark-for-the-phones-measurements-at-stage-3.md) | Macrobenchmark for the phone's measurements, at Stage 3 | Accepted; amended by 0031 |
| [0028](0028-the-phones-compose-screens-frozen-until-measured.md) | The phone's Compose screens are frozen until slime-ui is measured on Android | Accepted; amended by 0031 |
| [0029](0029-opium-waits-for-slime-ui-then-moves-first.md) | Opium waits for slime-ui, then moves to it before anything else | Accepted; amends 0026 (no work meanwhile) and the ROADMAP's order; amended by 0030, 0031, 0034 and 0035 |
| [0030](0030-the-kopuz-code-rewritten-in-a-clean-room.md) | The code adapted from Kopuz is written again in a clean room | Accepted; amends 0002, 0004 (the host's shape) and 0029 (the standby lifted for these milestones); amended by 0032 and 0033 |
| [0031](0031-opium-moves-to-uwui-during-slimeengines-stage-6d.md) | Opium moves to uwui during SlimeEngine's Stage 6d, on the phone too | Accepted; amends 0022, 0026, 0027, 0028 and 0029; amended by 0032, 0034 and 0035 |
| [0032](0032-the-gpl-kept-and-kopuzs-code-still-written-again.md) | The GPL is kept, and Kopuz's code is still written again | Accepted; amends 0030 and 0031, confirms 0001; amended by 0033 |
| [0033](0033-the-browser-sign-ins-pipe-kept-as-adapted-from-kopuz.md) | The browser sign-in's pipe is kept as adapted from Kopuz | Accepted; amends 0030 and 0032 |
| [0034](0034-what-opium-is-to-become.md) | What Opium is to become | Accepted; amends 0008, 0009, 0010, 0011, 0013, 0014, 0016, 0017, 0025, 0029 and 0031; amended by 0037 and 0038 |
| [0035](0035-the-port-in-uwuis-first-stage-stage-1-finished-first.md) | The port in uwui's first stage, Stage 1 finished first | Accepted; amends 0031 and 0029; superseded in part by 0051 |
| [0036](0036-the-phones-ci-job-blocks-even-when-google-fails.md) | The phone's CI job blocks, even when Google fails | Accepted; its remedy narrowed in CONTRIBUTING.md; its cost measured again; extended to Gradle's repositories |
| [0037](0037-uwuis-decisions-of-2026-11-07-taken-into-opium.md) | uwui's decisions of 2026-11-07, taken into Opium | Accepted; amends 0011, 0025 and 0034; amended by 0038 |
| [0038](0038-opium-measured-against-the-market.md) | Opium measured against the market | Accepted; amends 0025, 0034 and 0037; amended by 0041 |
| [0039](0039-the-exit-watch-leaves-no-core-dump-unless-asked.md) | The exit watch leaves no core dump unless asked | Accepted; amends 0024; amended by 0045 |
| [0040](0040-away-from-home-only-while-a-device-is-paired.md) | Away from home only while a device is paired | Accepted; amends 0015 |
| [0041](0041-a-paused-protected-songs-session-closes-after-a-long-pause.md) | A paused protected song's session closes after a long pause | Accepted; amends 0038 |
| [0042](0042-ci-keeps-one-job-of-checks.md) | CI keeps one job of checks | Accepted |
| [0043](0043-one-instance-per-profile-held-by-a-lock.md) | One instance per profile, held by a lock | Accepted; amends 0018 |
| [0044](0044-navidromes-password-as-it-is-used.md) | Navidrome's password, as it is used | Accepted; amends 0013 |
| [0045](0045-no-core-dump-through-the-core-size-limit.md) | No core dump, through the core size limit | Accepted; amends 0039 |
| [0046](0046-the-shared-state-sent-in-parts.md) | The shared state sent in parts | Accepted; amends 0014 |
| [0047](0047-the-thirty-days-counted-on-the-clocks-forward-motion.md) | The thirty days counted on the clock's forward motion | Accepted; amends 0017 |
| [0048](0048-formats-and-connects-versions-before-the-port.md) | Formats and Connect's versions before the port | Superseded by 0051 |
| [0049](0049-the-apps-names-and-its-desktop-id.md) | The app's names, and its desktop id | Accepted; supersedes 0023 |
| [0050](0050-contributions-under-githubs-terms-alone.md) | Contributions under GitHub's terms alone | Accepted |
| [0051](0051-what-opium-builds-while-it-waits-for-uwui.md) | What Opium builds while it waits for uwui | Accepted; supersedes 0048; supersedes in part 0035; superseded in part by 0057 |
| [0052](0052-apples-licences-paced-in-one-place.md) | Apple's licences paced in one place | Accepted |
| [0053](0053-a-forgotten-device-forgotten-everywhere.md) | A forgotten device forgotten everywhere | Accepted; supersedes in part 0010; amended by 0059 |
| [0054](0054-a-minimal-export-at-the-first-release.md) | A minimal export at the first release | Accepted |
| [0055](0055-rust-1-100-after-final-sign-outs.md) | Rust 1.100 after Final sign-outs | Accepted |
| [0056](0056-the-field-watched-every-two-months.md) | The field watched every two months | Accepted |
| [0057](0057-what-a-service-can-do-declared-by-the-service.md) | What a service can do, declared by the service | Accepted; supersedes in part 0051 |
| [0058](0058-sign-outs-made-final-by-one-count-per-service.md) | Sign-outs made final by one count per service | Accepted |
| [0059](0059-the-devices-a-forgotten-device-introduced-forgotten-with-it.md) | The devices a forgotten device introduced, forgotten with it | Accepted; amends 0053 |
| [0060](0060-what-a-fetch-is-for-said-by-the-frozen-window.md) | What a fetch is for, said by the frozen window | Accepted; amends 0026 |
