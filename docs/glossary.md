# Glossary

The terms this project defines, in alphabetical order. Each says what it means here, and links to
where it is decided or built.

**Account.** In the shared layer to come, what a sign-in to a service makes and its sign-out ends: the client, the tasks,
the lists, and the only way to write its files and secrets, its *keeper*
([ADR-0096](adr/0096-an-account-ends-at-its-sign-out.md)).

**Actions for agents.** What Opium does that a user's agent may ask of it, each declared once on
uwui's declaration, with its parameters, its family and its permission; the `opium` command runs
the same ones. Nothing answers an agent that the user has not accepted, and a change to an account
at a service is confirmed in the window each time
([ADR-0072](adr/0072-actions-for-users-agents-and-the-opium-command.md)).

**Away from home.** Paired devices that are not on the same network, reaching each other through
iroh, straight or through a relay ([ADR-0076](adr/0076-opium-connect-at-home-and-away.md)).

**Best copy.** Of the copies of one song or album that several sources have, the one the library
shows and plays: the device's own file, then the Navidrome server's, then Apple Music's, then
SoundCloud's ([ADR-0007](adr/0007-one-library-and-the-best-copy.md), `opium_core::dedupe`).

**Blank window.** A program that only clears its window and presents it, measured in the same run
as Opium so that Opium's *own cost*, what it adds above that window, is known (SlimeEngine's
ADR-0213, [ADR-0067](adr/0067-the-quality-bar.md)).

**Browser seam.** The way every change to SoundCloud (a like, a follow, a playlist edit) is sent:
through a `soundcloud::Browser` that sends it as the user's browser would, so that SoundCloud's bot
guard lets it through; on the desktop `desktop::soundcloud_browser::ChromeLike`, on the phone a
hidden WebView ([ADR-0012](adr/0012-soundcloud-changes-through-a-browser-seam.md)).

**CDM.** A Content Decryption Module: here Google's Widevine library, which decrypts Apple Music's
and SoundCloud's protected streams. The desktop borrows the user's browser's; the phone uses its
own through MediaDrm ([ADR-0063](adr/0063-the-widevine-cdm-borrowed-and-driven-from-one-thread.md)).

**CENC.** Common Encryption: the encrypted fragmented MP4 in which Apple Music and SoundCloud serve
their protected audio (`crates/cenc`).

**Clean room.** Code written again by an agent that never read the code it replaces, from a
specification only, so that the new code owes nothing to the old one's expression; its side that
read the old code, and wrote the specification, is the *dirty side*
([ADR-0061](adr/0061-the-licence-and-the-code-from-kopuz.md), [method](specs/README.md)).

**Exit watch.** The thread that ends the desktop app five seconds after everything is saved, when
its teardown hangs, after noting where it stood in `exit.log` (`desktop::exit`,
[ADR-0082](adr/0082-the-exit-watch-without-a-core-dump.md)).

**Expired.** The standing of a downloaded song that came through a service's DRM once that
service's subscription was not confirmed within the last 30 days of the clock's forward motion,
or the user signed out of it (`downloads::store::Standing`,
[ADR-0080](adr/0080-downloads-sealed-for-thirty-days.md)).

**Fence.** The sign-ins a piece of work started under, noted as each service's count of sign-outs
then: what the work does takes effect only while none of them has been signed out of since
(`services::Fence`), until the *account* replaces it at Stage 5
([ADR-0096](adr/0096-an-account-ends-at-its-sign-out.md)).

**First useful frame.** The first frame that shows the library, not only the window: on the
desktop, the first frame of Songs with its rows from the cached library, at the start of the page's
arrival (a fade of 0.28 s in Stock), as M1.14's measuring mode marks it (`measure.rs`). Start-up
is timed to the end of its work.

**Greeting.** The first thing each of two devices says as they connect, in clear: the versions of Opium
Connect it speaks, who it is and what it wants (`connect::greeting`, [ADR-0090](adr/0090-connects-versions.md)).

**Guest.** Someone on the local network who joins the queue by a code, without pairing and without
seeing the owner's data; planned at Stage 8, its trust decided by an ADR first
([ADR-0076](adr/0076-opium-connect-at-home-and-away.md)).

**Handoff.** A queue handed from one device to another, or kept for later: its songs, their order,
the song playing and where in it, shuffle and repeat (`opium_core::Handoff`). The *session* is the
last handoff kept.

**Lend, borrow.** A song one device downloads for another over a connection of their own: the
phone borrows from the computer the Apple Music and SoundCloud songs it cannot download itself,
and seals them (`connect::lend`, [ADR-0080](adr/0080-downloads-sealed-for-thirty-days.md)).

**M3E.** The built-in theme in Material 3 Expressive's style, with a fixed violet tonal scheme,
beside Stock and Spotify ([ADR-0071](adr/0071-themes-and-the-interface.md)). On
uwui, it is built on uwui's official Material 3 Expressive theme, the music player's parts in
Opium ([ADR-0071](adr/0071-themes-and-the-interface.md)).

**Mark (of a forgotten device).** Its id and when it was forgotten, which the user's devices pass on to
each other so that each forgets it ([ADR-0091](adr/0091-how-the-news-of-a-forgotten-device-travels.md)).

**Measuring mode.** The desktop window recording its frames and running a scripted scenario on its
own (`OPIUM_MEASURE`), so that uwui is held to the same figures; M1.14's, removed with egui
([how](../CONTRIBUTING.md#the-measuring-mode)).

**Official theme.** A look of uwui's that is not its core's, in a crate of its own in uwui's
repository, with its own version and its images of reference in uwui's CI: Glass, Material 3
Expressive and Pro (SlimeEngine's ADR-0213).

**Opium Connect.** How the user's devices find each other, pair, show what each plays, control
each other, hand the music over and keep their shared state in common, on the local network and
away from home (`crates/connect`, [ADR-0076](adr/0076-opium-connect-at-home-and-away.md)).

**Opium's own playlists.** Playlists made in Opium itself, of songs from any service, kept alike on
every paired device (`ProviderKind::Opium`, [ADR-0079](adr/0079-the-shared-state-merged-and-sent-in-parts.md)).

**Optional piece.** A part of Opium that a build can leave out whole, as a Cargo feature, planned at
Stage 2: each online service, the Widevine layer, and seven more pieces that talk beyond Opium,
which [ADR-0068](adr/0068-what-opium-is-to-become.md) lists. *Native* parts are always built,
perhaps off by default.

**Own cost.** What a program adds above a *blank window* on the same machine: memory, start,
processor, power, a frame's time, the package's size (SlimeEngine's ADR-0213).

**Pairing.** Making two devices trust each other once: one shows a six-digit code, the user types
it on the other, and the two derive a key of their own with SPAKE2
([ADR-0076](adr/0076-opium-connect-at-home-and-away.md)).

**Playable.** What the desktop's backend hands the player for a song: an Apple Music stream
decrypting ahead, a file still downloading, a file of the computer, a station's stream, or a sealed
download (`desktop::backend::Playable`).

**Player without a screen.** `opium-headless`, a program on the same core without uwui, playing in
a room on a Raspberry Pi and driven by the other devices through Opium Connect; planned at Stage 8
([ADR-0068](adr/0068-what-opium-is-to-become.md)).

**Provider.** A source of music as the core sees it: a crate implementing `opium_core::Provider`
(Apple Music, SoundCloud, Navidrome, the device's files), with the `ProviderKind` that names it.

**Rivals' families.** The two sets of players Opium is measured against: the *natives*, players
written in native code (DeaDBeeF, Strawberry, Poweramp…), for resources and sound; the *giants*,
the streaming services' apps and Roon, for experience and functions
([ADR-0067](adr/0067-the-quality-bar.md)).

**Scenario.** A test that says, in the app's words, what the user does and must then see, run over fake
services in a process of its own ([the parity tests](parity.md)).

**Screen of reference.** One of the five screens, chosen by the owner, on which uwui is measured
against its rivals and never tuned for: Opium's table of songs in M3E, and Opium's song playing in
Stock with glass, among them (SlimeEngine's ADR-0198 and ADR-0213,
[ADR-0071](adr/0071-themes-and-the-interface.md)).

**Sealed download.** A song kept for offline listening, encrypted with the app's key in chunks of
64 KiB, playable only by Opium on the device that holds the key
([ADR-0080](adr/0080-downloads-sealed-for-thirty-days.md), `downloads::sealed`).

**Shared layer.** The one crate, designed and not built yet, that will hold the state and the rules both apps share, in four
*parts* that each own theirs ([ADR-0095](adr/0095-the-shared-layer-in-parts.md)).

**Shared state.** What the user's devices keep in common: the history, Opium's own playlists, the
session, when new songs were first seen, the playlists last added to, and some settings; each
device keeps its own copy and merges the others' (`synced::Shared`, `synced::Kept`,
[ADR-0079](adr/0079-the-shared-state-merged-and-sent-in-parts.md)).

**Sign-out, final.** A sign-out after which nothing started before it takes effect: no
connection, sign-in, token, credential or cache written, reply or subscription confirmed
([ADR-0096](adr/0096-an-account-ends-at-its-sign-out.md)). Turning a service off is not one.

**Signal path.** What the app shows of the way a song reaches the ears: the source's format, the
rate the PipeWire graph runs at, the other programs mixed in and the device's volume on the
desktop (`player::OutputInfo`, `player::Mixing`); the phone's own chain on Android.

**Spatial Audio.** Apple's binaural rendering of a song's Dolby Atmos mix, for headphones, which
Opium plays from the song's enhanced HLS ([ADR-0062](adr/0062-apple-music-through-its-web-player.md)).

**Specification.** A file of [`docs/specs/`](specs/README.md) saying what a part of Opium must do
(formats, requests, steps, errors) apart from its code: the only input of a clean-room rewrite.

**Standby.** Opium's wait, from M1.6, for SlimeEngine's Stage 6d, with no work on it meanwhile;
ended for Stage 1's last milestones on 2026-11-07
([ADR-0066](adr/0066-opium-moves-to-uwui-before-anything-else.md)).

**Station.** A radio station: live (on air now), an episode (a show that aired, from its start), or
a station of songs that the service picks one after the other (`opium_core::model::Station`).

**Stock.** The built-in theme in Apple Music's look, in Carbonfox's black with Apple Music's pink;
what a theme file leaves out is Stock's ([ADR-0071](adr/0071-themes-and-the-interface.md)).
On uwui it gains glass, through the material of uwui's core
([ADR-0071](adr/0071-themes-and-the-interface.md)).

**Theme watch.** The desktop window's thread that looks every second at the theme files' times, to
take a changed theme in (`theme-watch`, `crates/app-desktop/src/app.rs`).

**Throwaway profile.** Config, cache and data folders of a test's own, with no session bus and no
network, on which an agent runs the app without touching the owner's data
([CONTRIBUTING.md](../CONTRIBUTING.md#a-throwaway-profile)).

**Token comparison.** The check after a clean-room rewrite: the new code's tokens compared with
the old code's and Kopuz's, raw and with identifiers made alike, every long shared run read by hand
([method](specs/README.md)).

**Transition.** The blend from one song into the next, computed from each song's tempo, beat and
energy, at the level of Apple's AutoMix; never inside an album without gaps
([ADR-0070](adr/0070-the-sound-unchanged-by-default.md)).

**uwui.** The owner's UI framework, formerly slime-ui, made in SlimeEngine's repository and then
in its own, under MIT OR Apache-2.0. Opium's desktop window and phone screens move to it in uwui's
first stage, Opium one of the programs that stage ports
([ADR-0066](adr/0066-opium-moves-to-uwui-before-anything-else.md)).

**Vault.** Where the phone keeps its sign-ins and the downloads' key, each sealed with a key of the
Android Keystore (`data/Vault.kt`, [ADR-0078](adr/0078-secrets-and-what-is-kept-on-disk.md)).

**Wake.** The callback through which the desktop's workings ask the window for a new frame when
something it shows has changed (`desktop::Wake`, [ADR-0019](adr/0019-the-workings-apart-from-the-drawing.md)).

**Warm.** A song the pointer rests on, fetched in case it is played; an Apple Music song is read
only up to its licence, asked once it is played
([ADR-0060](adr/0060-what-a-fetch-is-for-said-by-the-frozen-window.md)).

**Workings.** The desktop app apart from its drawing: the services, the player's sources, what is
kept on disk, the media controls and the devices, in `crates/desktop`
([ADR-0019](adr/0019-the-workings-apart-from-the-drawing.md)).
