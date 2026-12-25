# Architecture decision records

An ADR records one decision: its context, the decision, the alternatives rejected and the
consequences. Once accepted, only its status changes. To learn a topic's rule, read the one ADR whose
status starts with "Accepted"; a superseded one only tells how the rule came to be.

- A decision changed, even in part, is a new ADR that supersedes the old one and states the whole
  rule then in force on its topic: its status is `Accepted; supersedes NNNN`, the old one's
  `Superseded by NNNN`. One ADR is read for a topic, never a chain of amendments.
- An ADR that holds several topics and changes on one of them alone is superseded in part: the new
  one states that topic's rule whole, `Accepted; supersedes in part NNNN (the topic)`, the old one
  `…; superseded in part by NNNN (the topic)`, and stays in force for the rest.
- An ADR that adds a decision without changing one names the older in its context alone.
- A precision decided while a milestone runs goes in the milestone's plan or in a new ADR, never
  into an older ADR's status.

New ADRs copy [`0000-template.md`](0000-template.md) and take the next free number. The index
below is written by `scripts/adr-index.py --write`; `scripts/check.sh` checks it.

How the numbers came to be:

- 0001 to 0023 were written on 2026-11-04, when the project came under its method. They record
  decisions already taken, each dated from the history (`git log`) and checked against the code.
  Commits before the rename call the app "Music" ([ADR-0049](0049-the-apps-names-and-its-desktop-id.md)).
- Before 2026-12-24, an ADR could amend another, and 40 of them had to be read in chains. 0061 to
  0083, written that day, replace those chains with one ADR for each topic. They change no decision.
  0034, 0037 and 0038, which touched a dozen topics at once, are divided among them.
- Comments in the code may still name a superseded ADR: its status leads to the one in force.

| ADR | Title | Status |
|---|---|---|
| [0001](0001-gpl-3-0-or-later.md) | GPL-3.0-or-later | Superseded by 0061 |
| [0002](0002-apple-music-through-its-web-player.md) | Apple Music through its web player, as Kopuz does | Superseded by 0062 |
| [0003](0003-sign-in-through-the-users-browser.md) | Signing in through the user's browser, on a profile of Opium's own | Accepted |
| [0004](0004-the-widevine-cdm-borrowed-from-the-browser.md) | The Widevine CDM borrowed from the user's browser, through a C++ shim | Superseded by 0063 |
| [0005](0005-pipewire-at-each-tracks-own-rate.md) | PipeWire as the only output, at each track's own rate | Accepted |
| [0006](0006-egui-for-the-desktop-window.md) | egui for the desktop window | Superseded by 0065 |
| [0007](0007-one-library-and-the-best-copy.md) | One library, and the best copy of each song | Accepted |
| [0008](0008-the-lyrics-sources.md) | Lyrics: the song's own source first, then the sites, LRCLIB alone by default | Superseded by 0074 |
| [0009](0009-the-android-app-over-the-rust-core.md) | The Android app: Kotlin and Compose over the Rust core, through UniFFI | Superseded by 0075 |
| [0010](0010-opium-connect-on-the-local-network.md) | Opium Connect on the local network: mDNS, TCP 47820, SPAKE2 and Noise | Superseded by 0076 |
| [0011](0011-themes-as-toml-files-of-component-variants.md) | Themes as TOML files that choose a variant of each component | Superseded by 0071 |
| [0012](0012-soundcloud-changes-through-a-browser-seam.md) | SoundCloud's changes go through a browser seam | Accepted |
| [0013](0013-secrets-and-what-is-kept-on-disk.md) | Secrets, and what is kept on disk | Superseded by 0078 |
| [0014](0014-shared-state-merged-field-by-field.md) | What the devices share, merged field by field | Superseded by 0079 |
| [0015](0015-away-from-home-through-iroh.md) | Away from home, paired devices meet through iroh | Superseded by 0076 |
| [0016](0016-the-services.md) | The services: Apple Music, SoundCloud, Navidrome and the device's own files | Superseded by 0073 |
| [0017](0017-downloads-sealed-and-tied-to-the-subscription.md) | Downloads sealed with the app's key, and tied to the subscription | Superseded by 0080 |
| [0018](0018-one-instance-through-the-session-bus.md) | One instance, found through its MPRIS name on the session bus | Superseded by 0081 |
| [0019](0019-the-workings-apart-from-the-drawing.md) | The desktop's workings apart from its drawing, waking it through `Wake` | Accepted; superseded in part by 0095 |
| [0020](0020-d-bus-over-async-io.md) | D-Bus spoken over async-io, not tokio | Accepted |
| [0021](0021-the-exit-watch.md) | The exit watch | Superseded by 0082 |
| [0022](0022-gpui-tried-and-abandoned.md) | GPUI tried and abandoned; egui stays until SlimeEngine's UI framework runs applications | Superseded by 0065 and 0066 |
| [0023](0023-the-rename-to-opium.md) | The app is named Opium, everywhere, with no compatibility kept | Superseded by 0049 |
| [0024](0024-the-exit-watch-aborts-for-a-core-dump.md) | The exit watch aborts, for a core dump | Superseded by 0082 |
| [0025](0025-the-quality-bar.md) | The quality bar: tiers and budgets | Superseded by 0067 |
| [0026](0026-the-egui-window-frozen-until-the-move.md) | The egui window is frozen until the move to SlimeEngine's UI framework | Superseded by 0065; amended by 0060 |
| [0027](0027-macrobenchmark-for-the-phones-measurements-at-stage-3.md) | Macrobenchmark for the phone's measurements, at Stage 3 | Superseded by 0066 |
| [0028](0028-the-phones-compose-screens-frozen-until-measured.md) | The phone's Compose screens are frozen until slime-ui is measured on Android | Superseded by 0065 and 0066 |
| [0029](0029-opium-waits-for-slime-ui-then-moves-first.md) | Opium waits for slime-ui, then moves to it before anything else | Superseded by 0066 |
| [0030](0030-the-kopuz-code-rewritten-in-a-clean-room.md) | The code adapted from Kopuz is written again in a clean room | Superseded by 0061, 0063 and 0064 |
| [0031](0031-opium-moves-to-uwui-during-slimeengines-stage-6d.md) | Opium moves to uwui during SlimeEngine's Stage 6d, on the phone too | Superseded by 0065 and 0066 |
| [0032](0032-the-gpl-kept-and-kopuzs-code-still-written-again.md) | The GPL is kept, and Kopuz's code is still written again | Superseded by 0061 |
| [0033](0033-the-browser-sign-ins-pipe-kept-as-adapted-from-kopuz.md) | The browser sign-in's pipe is kept as adapted from Kopuz | Superseded by 0061 |
| [0034](0034-what-opium-is-to-become.md) | What Opium is to become | Superseded by 0067, 0068, 0069, 0070, 0071, 0072, 0073, 0074, 0075, 0076, 0078, 0079 and 0080 |
| [0035](0035-the-port-in-uwuis-first-stage-stage-1-finished-first.md) | The port in uwui's first stage, Stage 1 finished first | Superseded by 0066; superseded in part by 0051 |
| [0036](0036-the-phones-ci-job-blocks-even-when-google-fails.md) | The phone's CI job blocks, even when Google fails | Superseded by 0083 |
| [0037](0037-uwuis-decisions-of-2026-11-07-taken-into-opium.md) | uwui's decisions of 2026-11-07, taken into Opium | Superseded by 0067, 0068, 0071 and 0072 |
| [0038](0038-opium-measured-against-the-market.md) | Opium measured against the market | Superseded by 0067, 0068, 0069, 0070, 0072 and 0075; amended by 0041 |
| [0039](0039-the-exit-watch-leaves-no-core-dump-unless-asked.md) | The exit watch leaves no core dump unless asked | Superseded by 0082 |
| [0040](0040-away-from-home-only-while-a-device-is-paired.md) | Away from home only while a device is paired | Superseded by 0076 |
| [0041](0041-a-paused-protected-songs-session-closes-after-a-long-pause.md) | A paused protected song's session closes after a long pause | Accepted; amends 0038 |
| [0042](0042-ci-keeps-one-job-of-checks.md) | CI keeps one job of checks | Accepted |
| [0043](0043-one-instance-per-profile-held-by-a-lock.md) | One instance per profile, held by a lock | Superseded by 0081 |
| [0044](0044-navidromes-password-as-it-is-used.md) | Navidrome's password, as it is used | Superseded by 0078 |
| [0045](0045-no-core-dump-through-the-core-size-limit.md) | No core dump, through the core size limit | Superseded by 0082 |
| [0046](0046-the-shared-state-sent-in-parts.md) | The shared state sent in parts | Superseded by 0079 |
| [0047](0047-the-thirty-days-counted-on-the-clocks-forward-motion.md) | The thirty days counted on the clock's forward motion | Superseded by 0080 |
| [0048](0048-formats-and-connects-versions-before-the-port.md) | Formats and Connect's versions before the port | Superseded by 0051 |
| [0049](0049-the-apps-names-and-its-desktop-id.md) | The app's names, and its desktop id | Accepted; supersedes 0023 |
| [0050](0050-contributions-under-githubs-terms-alone.md) | Contributions under GitHub's terms alone | Accepted |
| [0051](0051-what-opium-builds-while-it-waits-for-uwui.md) | What Opium builds while it waits for uwui | Superseded by 0085; supersedes 0048; supersedes in part 0035; superseded in part by 0057 |
| [0052](0052-apples-licences-paced-in-one-place.md) | Apple's licences paced in one place | Accepted |
| [0053](0053-a-forgotten-device-forgotten-everywhere.md) | A forgotten device forgotten everywhere | Superseded by 0077 |
| [0054](0054-a-minimal-export-at-the-first-release.md) | A minimal export at the first release | Accepted |
| [0055](0055-rust-1-100-after-final-sign-outs.md) | Rust 1.100 after Final sign-outs | Accepted |
| [0056](0056-the-field-watched-every-two-months.md) | The field watched every two months | Accepted |
| [0057](0057-what-a-service-can-do-declared-by-the-service.md) | What a service can do, declared by the service | Accepted; supersedes in part 0051; superseded in part by 0100 |
| [0058](0058-sign-outs-made-final-by-one-count-per-service.md) | Sign-outs made final by one count per service | Superseded by 0096 |
| [0059](0059-the-devices-a-forgotten-device-introduced-forgotten-with-it.md) | The devices a forgotten device introduced, forgotten with it | Superseded by 0077 |
| [0060](0060-what-a-fetch-is-for-said-by-the-frozen-window.md) | What a fetch is for, said by the frozen window | Accepted; amends 0026 |
| [0061](0061-the-licence-and-the-code-from-kopuz.md) | GPL-3.0-or-later, and the code from Kopuz | Accepted; supersedes 0001, 0030, 0032 and 0033 |
| [0062](0062-apple-music-through-its-web-player.md) | Apple Music through its web player | Accepted; supersedes 0002 |
| [0063](0063-the-widevine-cdm-borrowed-and-driven-from-one-thread.md) | The Widevine CDM borrowed from the user's browser, driven from one thread | Accepted; supersedes 0004 and 0030 |
| [0064](0064-the-parsers-of-untrusted-data-fuzzed-two-ways.md) | The parsers of untrusted data fuzzed two ways | Accepted; supersedes 0030 |
| [0065](0065-todays-windows-frozen-until-uwui-replaces-them.md) | Today's windows, egui and Compose, frozen until uwui replaces them | Accepted; supersedes 0006, 0022, 0026, 0028 and 0031 |
| [0066](0066-opium-moves-to-uwui-before-anything-else.md) | Opium moves to uwui before anything else, on the phone too | Accepted; supersedes 0022, 0027, 0028, 0029, 0031 and 0035 |
| [0067](0067-the-quality-bar.md) | The quality bar: tiers, rivals, margins and budgets | Accepted; supersedes 0025, 0034, 0037 and 0038 |
| [0068](0068-what-opium-is-to-become.md) | What Opium is to become | Accepted; supersedes 0034, 0037 and 0038 |
| [0069](0069-discovery-the-library-and-notes.md) | Discovery, the library's tools and notes around the music | Accepted; supersedes 0034 and 0038 |
| [0070](0070-the-sound-unchanged-by-default.md) | The sound: unchanged by default, three treatments on demand | Accepted; supersedes 0034 and 0038 |
| [0071](0071-themes-and-the-interface.md) | Themes that choose a variant of each component, and the interface on uwui | Accepted; supersedes 0011, 0034 and 0037 |
| [0072](0072-actions-for-users-agents-and-the-opium-command.md) | Actions for users' agents and the `opium` command | Accepted; supersedes 0034, 0037 and 0038 |
| [0073](0073-the-services-and-their-sources.md) | The services: Apple Music, SoundCloud, Navidrome and the device's own files | Accepted; supersedes 0016 and 0034 |
| [0074](0074-the-lyrics.md) | Lyrics: the song's own source first, then the sites, LRCLIB alone by default | Superseded by 0084; supersedes 0008 and 0034 |
| [0075](0075-the-android-app.md) | The Android app: Kotlin over the Rust core, through UniFFI | Accepted; supersedes 0009, 0034 and 0038; superseded in part by 0095 |
| [0076](0076-opium-connect-at-home-and-away.md) | Opium Connect: on the local network, and through iroh away from home | Accepted; supersedes 0010, 0015, 0034 and 0040 |
| [0077](0077-a-forgotten-device-and-those-it-introduced.md) | A forgotten device, and those it introduced, forgotten everywhere | Accepted; supersedes 0053 and 0059 |
| [0078](0078-secrets-and-what-is-kept-on-disk.md) | Secrets, and what is kept on disk | Accepted; supersedes 0013, 0034 and 0044 |
| [0079](0079-the-shared-state-merged-and-sent-in-parts.md) | The shared state, merged field by field and sent in parts | Accepted; supersedes 0014, 0034 and 0046 |
| [0080](0080-downloads-sealed-for-thirty-days.md) | Downloads sealed with the app's key, and tied to the subscription for 30 days | Accepted; supersedes 0017, 0034 and 0047 |
| [0081](0081-one-instance-per-profile.md) | One instance per profile, held by a lock and reached through the session bus | Accepted; supersedes 0018 and 0043 |
| [0082](0082-the-exit-watch-without-a-core-dump.md) | The exit watch, and no core dump unless asked | Accepted; supersedes 0021, 0024, 0039 and 0045 |
| [0083](0083-the-phones-ci-job-blocks.md) | The phone's CI job blocks, even when a server it downloads from fails | Accepted; supersedes 0036 |
| [0084](0084-the-lyrics-word-by-word-from-apple-music-alone.md) | Lyrics: word by word from Apple Music alone, the song's own source first, LRCLIB alone by default | Accepted; supersedes 0074 |
| [0085](0085-opium-paused-until-uwuis-first-stage.md) | Opium paused until uwui's first stage | Superseded by 0086; supersedes 0051 |
| [0086](0086-the-five-milestones-left-built-while-opium-waits.md) | The five milestones left built while Opium waits for uwui | Accepted; supersedes 0085; superseded in part by 0087 |
| [0087](0087-the-files-formats-and-versions.md) | The files' formats and versions | Accepted; supersedes in part 0086; superseded in part by 0088 and 0089 |
| [0088](0088-what-an-older-opium-keeps-and-going-back-to-it.md) | What an older Opium keeps, and going back to one | Accepted; supersedes in part 0087 |
| [0089](0089-the-copies-of-what-the-user-clears-deleted.md) | The copies of what the user clears are deleted | Accepted; supersedes in part 0087 |
| [0090](0090-connects-versions.md) | Opium Connect's versions, and the greeting that settles them | Accepted |
| [0091](0091-how-the-news-of-a-forgotten-device-travels.md) | How the news of a forgotten device travels | Accepted |
| [0092](0092-the-errors-kinds.md) | The errors' kinds | Accepted |
| [0093](0093-the-log.md) | The log | Accepted |
| [0094](0094-todays-behaviour-recorded-before-the-port.md) | Today's behaviour recorded before the port | Accepted |
| [0095](0095-the-shared-layer-in-parts.md) | The shared layer: four parts, one owner each | Accepted; supersedes in part 0019 and 0075 |
| [0096](0096-an-account-ends-at-its-sign-out.md) | An account ends at its sign-out | Accepted; supersedes 0058 |
| [0097](0097-reads-called-off-changes-finished.md) | Reads are called off, changes are finished | Accepted |
| [0098](0098-one-rule-for-every-list.md) | One rule for every list | Accepted |
| [0099](0099-the-rules-both-apps-share.md) | The rules both apps share | Accepted |
| [0100](0100-the-record-of-what-a-service-offers.md) | The record of what a service offers | Accepted; supersedes in part 0057 |
| [0101](0101-the-shared-layer-built-one-service-first.md) | The shared layer built one service first, the phone in two steps | Accepted |
