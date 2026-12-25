# Architecture

How the code is organised now, for a developer who has never seen it. Decisions and their reasons
are in [`adr/`](adr/README.md); the contracts of each item are in the code's documentation; the
words the project gives a meaning of its own, in the [glossary](glossary.md).

## In one page

Opium is two programs over one Rust core: a desktop app for Linux, drawn with egui, and an Android
app in Kotlin with Jetpack Compose, which calls the core through UniFFI, a generator of Kotlin
bindings for Rust ([ADR-0075](adr/0075-the-android-app.md)). Everything is one Cargo workspace
(`Cargo.toml`, edition 2024, GPL-3.0-or-later) and one Gradle project (`android/`).

**The parts**, each layer using only those above it in the table, but where
[Dependencies](#dependencies) says otherwise:

| Layer | Crates | What it does |
|---|---|---|
| Model | `opium-core` | What a song, an album, a service, its errors and a queue are; no network, no window |
| Tools | `cenc`, `widevine`, `browser-signin`, `lyrics`, `logging` | Protected files, the browser's CDM (the module that decrypts them), the sign-in through a browser, the lyrics sites, the log |
| Services | `apple-music`, `soundcloud`, `navidrome`, `local`, joined by `services` | Each implements `opium_core::Provider`; `services` makes them one library |
| Kept and shared | `downloads`, `synced`, `connect` | Downloads sealed (encrypted with the app's own key), what the user's devices share, and how they talk |
| Desktop | `player`, `motion`, `desktop`, then `app-desktop`, the window | The sound through PipeWire, the workings without a toolkit, the drawing |
| Phone | `opium-ffi`, then `android/` | The core exported to Kotlin; Kotlin plays, keeps the secrets and draws |

**The main flows**, each told in full [below](#main-flows):

- **Start**: the desktop takes its profile's lock (one Opium runs per set of folders), opens the
  window, then connects each service and shows the library as last read before reading it again.
- **A song**: a double click asks the backend, the thread that talks to the services, for the song;
  its service makes it playable; the player decodes it and gives it to PipeWire at its own rate. On
  the phone, ExoPlayer, Android's media player library, plays it.
- **A reply**: what the window asks for is answered on a channel, which wakes it.
- **Opium Connect**: paired devices compare what they share, then send each other what differs.
- **A download**: fetched as for playing, sealed on disk, and opened again only by the player.

**The rules**: only `app-desktop` names the toolkit; a service never knows another; the window's
thread never waits (the [debt](debt.md) names where it still does); protected audio is never kept in
the clear. The rest is in [Invariants and ownership](#invariants-and-ownership) and [Limits and
recovery](#limits-and-recovery).

## Parts

### The core, shared by both apps

- **`crates/opium-core`**: the model (`model.rs`: tracks, albums, artists, playlists, stations,
  `ItemId` with its `ProviderKind`), the `Provider` trait every service implements and the kinds of
  its errors (`provider.rs`, [ADR-0092](adr/0092-the-errors-kinds.md)), the play queue and its `Handoff` (`queue.rs`), the best-copy matching
  (`dedupe.rs`, [ADR-0007](adr/0007-one-library-and-the-best-copy.md)), themes
  (`theme.rs` and `assets/themes/`, [ADR-0071](adr/0071-themes-and-the-interface.md)),
  cover palettes and colour maths, `Growing`, a reader of a file still downloading, and `files`:
  `write_whole`, the one way the apps write a file they keep whole (whole or not at all, flushed but
  for caches; the downloaded songs are streamed, the tag writes keep their own journal, and the
  phone's Kotlin writes its vault and themes itself), `put_aside` for a file that does not read, and
  `sweep_partials`. `kept` holds what every kept file shares: its version read, a newer one refused,
  the copy made before a file changes version, and the rows (a song, an id, a session) that carry
  what this build does not know ([ADR-0087](adr/0087-the-files-formats-and-versions.md)). No
  network, no UI. Its `ffi` feature derives the types for UniFFI.
- **`crates/apple-music`**: Apple Music through its web player's private API: the developer
  token from the web player (`auth.rs`), the sign-in (`signin`), library, catalog, search, radio,
  lyrics, animated covers, a station's next songs (`station.rs`), and playback through
  `webPlayback`, a Widevine licence and CENC (`playback.rs`)
  ([ADR-0062](adr/0062-apple-music-through-its-web-player.md)). Its HTTP behaviours are tested
  against a local server (`test_support.rs`); what Apple sends is fuzzed by mutation tests and by
  `cargo fuzz` (`crates/apple-music/fuzz`, through the `fuzzing` feature).
- **`crates/soundcloud`**: SoundCloud through `api-v2`: the client id read from soundcloud.com,
  tokens and their renewal, originals, HLS streams clear or encrypted (`stream.rs`), and the
  `Browser` seam through which every change goes ([ADR-0012](adr/0012-soundcloud-changes-through-a-browser-seam.md)).
- **`crates/navidrome`**: any Subsonic/OpenSubsonic server, with salted-token requests; files
  streamed as they are.
- **`crates/local`**: the device's own music files as a service: scanning and watching folders, tags
  read and written (`lofty`), always on a copy, renamed over the file on the desktop and written
  over it on the phone with the original kept aside (`tag_writes.rs`), covers, `.lrc` lyrics. On the
  phone, Android's media index fills it instead of a scan. On the desktop, the day each file joined
  the library is in a file of its own (`added.rs`), as no scan finds it again.
- **`crates/lyrics`**: LRCLIB, NetEase Cloud Music and KuGou, and the LRC format
  ([ADR-0084](adr/0084-the-lyrics-word-by-word-from-apple-music-alone.md)).
- **`crates/logging`**: the log ([ADR-0093](adr/0093-the-log.md)). The crates say their lines through
  `tracing`, and know nothing of it; it takes out of each what looks like a secret (`clean.rs`) and
  writes it in two files of bounded size (`files.rs`).
- **`crates/services`**: the services and files as one: an item goes to its own service, a search
  to all, and what several have shows once; and each service's count of sign-outs (`SignOuts`).
- **`crates/cenc`**: encrypted fragmented MP4 (ISO BMFF and CENC), written from
  [its specification](specs/fmp4-cenc.md): the movie box (`Movie`), every sample's place and
  decryption inputs in a compact table (`Indexer`, `SampleTable`), the file made to read as a plain
  MP4 (`make_clear`); and `AudioStream`, which reads as the plain MP4 while a CDM decrypts ahead in
  the background. Fuzzed by mutation tests and by `cargo fuzz` (`crates/cenc/fuzz`).
- **`crates/widevine`**: a browser's Widevine CDM found, loaded and driven, written from
  [its specification](specs/widevine-host.md): one thread named `cdm` owns the instance, fires its
  timers in time and serves requests by priority (licences before decrypts), each decrypt one
  sample in place; a thin C++ layer (`shim/cdm_11.cc`) only passes interface 11's calls across a C
  boundary (`shim/boundary.h`). Without C++ on Android, where loading fails
  ([ADR-0063](adr/0063-the-widevine-cdm-borrowed-and-driven-from-one-thread.md)).
- **`crates/browser-signin`**: signing in through a Chromium-family browser on a profile of the
  app's own, its cookies read over DevTools pipes ([ADR-0003](adr/0003-sign-in-through-the-users-browser.md)).
- **`crates/synced`**: what the user's devices keep in common (history, Opium's own playlists, the
  session, when new songs were first seen, the playlists last added to, shared settings), kept on
  disk and merged field by field ([ADR-0079](adr/0079-the-shared-state-merged-and-sent-in-parts.md)).
  Each change carries a stamp (`synced::Stamp`: milliseconds on a clock that never goes back,
  `max(now, last + 1)`, and the device's id; the plays from before the devices shared their history
  count from 1 up, below any real one; the later stamp wins, the device's id breaks a tie).
  Devices compare digests (`synced::Digest`, one for each part and each playlist, whatever the order
  of an object's keys) before sending what differs. On disk: `shared.json` (the device's id and its copy, but for the playlists),
  `playlists.json`, and the playlists' chosen covers under `covers/`. A row of a service this build
  does not know, or a field, is kept, merged and sent on, and not shown
  ([ADR-0088](adr/0088-what-an-older-opium-keeps-and-going-back-to-it.md)); a file that does not read is
  put aside as `<name>.bad`, then `.bad.1`, `.bad.2`…, never written over.
- **`crates/connect`**: Opium Connect: finding, pairing, encrypted connections, control, handoffs,
  sharing `synced`'s state, lending songs; on the local network and through iroh
  ([ADR-0076](adr/0076-opium-connect-at-home-and-away.md)). `greeting` settles the version two devices
  speak, `reading` reads a message item by item when it does not read whole, `store` keeps the paired
  devices and the marks of those forgotten. Its `ffi` feature exposes it to Kotlin.
- **`crates/downloads`**: the sealed format, the store and its manifest (one put aside is read back
  at the next opening, but for its subscriptions' confirmations), the download queue, and
  (feature `keyring`) the key in the desktop's keyring
  ([ADR-0080](adr/0080-downloads-sealed-for-thirty-days.md)).

### The desktop app

- **`crates/player`**: decoding (symphonia, libopus for Opus) on an engine thread into a ring of
  `f32` frames, and a PipeWire stream that plays it at the source's rate; gapless queueing; a watch
  on the PipeWire graph for the signal path ([ADR-0005](adr/0005-pipewire-at-each-tracks-own-rate.md)).
  Linux only.
- **`crates/motion`**: animated covers, short videos decoded in a loop by FFmpeg into RGBA frames.
- **`crates/desktop`**: the desktop app's workings, apart from how they are drawn
  ([ADR-0019](adr/0019-the-workings-apart-from-the-drawing.md)): `backend` (the services and the
  player's sources on a tokio runtime, `Request`/`Reply`, and `backend/downloading.rs`), `settings`,
  `cache` (the library as last read), `covers` (covers on disk, their signing and fetch queue),
  `folders` (the config, cache, data and state folders, as XDG says), `log` (starts the log), `instance` (the file lock that keeps
  one Opium per profile) and `mpris` (media controls, and what a second start hands to the running
  one, over the session bus; [ADR-0081](adr/0081-one-instance-per-profile.md) for both),
  `devices` (Opium Connect on the desktop), `soundcloud_browser`, `palette`, `exit`
  ([ADR-0082](adr/0082-the-exit-watch-without-a-core-dump.md)). It knows no toolkit: it wakes the
  window through `desktop::Wake`.
- **`crates/app-desktop`** (binary `opium`): the window, drawn with egui on eframe
  ([ADR-0065](adr/0065-todays-windows-frozen-until-uwui-replaces-them.md)): `main.rs` (core dumps
  off, the instance's lock, the window), `app.rs` (the interface's state and much of its logic,
  about 6 400 lines), `ui/` (one module per page or part: songs, grids, album and playlist pages,
  Now Playing, lyrics, settings, the M3E toolbar and panes…), `theme.rs`, `fonts.rs`, `icons.rs`,
  `covers.rs` (egui's cover loader), `screenshot.rs` (the screenshot mode), `measure.rs` (M1.14's
  frame record and scripted scenarios, removed with egui). About 30 000 lines.

### For the tests

- **`crates/fake-services`**: Apple Music, SoundCloud and Navidrome as small servers on the machine, a fake
  browser, and `scenario!`, which runs a test in a process and folders of its own. `apple-music`, `soundcloud`,
  `widevine`, `downloads` and `connect` each have a `fake` feature that turns them to it, which only the
  `[dev-dependencies]` of tests enable; `scripts/check.sh` fails if an app is built with one
  ([ADR-0094](adr/0094-todays-behaviour-recorded-before-the-port.md), [the parity tests](parity.md)).

### The Android app

- **`crates/opium-ffi`**: the one library the phone loads (`libopium_ffi.so`), exporting the
  services, the library, search, downloads (`downloading.rs`), Connect and the shared state as
  UniFFI objects and suspending functions; and the `uniffi-bindgen` binary that writes their Kotlin
  bindings.
- **`android/`**: the Kotlin app (`android/app/src/main/java/io/github/honeyslatt/opium/`):
  `data/` (the core's session, the library, settings, downloads, the vault, the SoundCloud WebView
  seam), `playback/` (ExoPlayer, the media session service, Apple's source with MediaDrm, Android
  Auto's library), `ui/` (Compose screens per theme), `core/Tls.kt` (the platform verifier's setup).
  `android/build-core.sh` builds the core and its bindings into `android/app/build/generated/`.

## Dependencies

Arrows read "depends on". No cycles; development-only dependencies, `fake-services` among them, are left out.

```
opium-core, cenc, widevine, browser-signin, player, motion, logging    (none in the workspace)
lyrics, synced, navidrome, downloads ──► opium-core
local                                ──► opium-core, lyrics
apple-music, soundcloud              ──► opium-core, browser-signin, cenc, widevine
connect                              ──► opium-core, synced
services                             ──► opium-core, apple-music, soundcloud, navidrome, local

desktop     ──► opium-core, apple-music, soundcloud, navidrome, local, lyrics, services,
                browser-signin, widevine, player, connect, synced, downloads (keyring), logging
app-desktop ──► desktop, and the same crates directly
opium-ffi   ──► opium-core (ffi), apple-music, soundcloud, navidrome, local, lyrics, services,
                connect (ffi), synced, downloads, logging
```

Rules that keep it so:

- Only `app-desktop` names egui types; `desktop` and everything below it know no toolkit.
- Nothing `opium-ffi` depends on may need the desktop: `player`, `motion`, `desktop` and
  `app-desktop` stay out of the phone's build, and `widevine` builds no C++ for Android.
- Only the two programs' crates, `desktop` and `opium-ffi`, start the log, and the examples of the others,
  which otherwise name `tracing` alone.
- The service crates (`apple-music`, `soundcloud`, `navidrome`, `local`) depend on `opium-core`,
  the leaf crates and `lyrics` only (`local` reads `.lrc` files through it), never on each other
  nor on `services`.

## Main flows

### Start-up of the desktop app

1. `main` turns core dumps off ([ADR-0082](adr/0082-the-exit-watch-without-a-core-dump.md))
   and takes the profile's lock (`desktop::instance`, a lock on a file,
   [ADR-0081](adr/0081-one-instance-per-profile.md)): held by a running Opium, it hands that one the
   files named on the command line, or raises it, over the session bus (`desktop::mpris`), and
   exits. Then it starts the log (`desktop::log`) and sweeps the partial files a crash left (`backend::sweep_partials`).
2. eframe opens the window; `App::new` loads the settings, resolves the theme, opens the shared
   state (`synced::Kept`), starts Opium Connect (`devices::Devices::start`), starts the backend
   with a `Wake` made from egui's context, then the player and the MPRIS server.
3. The backend's thread starts its tokio runtime, makes the private folders private, connects each
   service from what is kept on disk (Apple's token, SoundCloud's tokens, the Navidrome credentials,
   the music folders), and answers with the library as last read (`cache`) before reading it again.

### A song, from a click to PipeWire

1. A double click on a row sets the queue (`opium_core::Queue`) and sends `Request::Fetch` with a
   token for the song.
2. The backend checks the downloads first (`backend/downloading.rs`); otherwise the song's service
   makes it playable: for Apple Music, `webPlayback`, the Widevine licence through the CDM, and a
   `cenc::AudioStream` that decrypts ahead; for Navidrome and SoundCloud's originals, a `Growing`
   reader that plays while the file downloads; for files, the file.
3. It answers `Reply::Fetched` with a `Playable` and wakes the window.
4. The window's `logic()` takes the reply and calls `Player::play` with a `player::Source`.
5. The player's engine decodes into a ring of `f32` frames; its PipeWire stream, which asked the
   graph for the source's rate (`node.force-rate`), plays from the ring.
6. The next song is fetched ahead (`Request::Fetch` with `next`) and handed over with
   `Player::set_next`, which follows without a gap when the rate and channels match.
7. A song the pointer rests on is warmed (`Request::Warm`). An Apple Music song is read up to its
   licence, which it asks for only once `Request::Play` says it is played. A newer Apple Music
   fetch to play calls off the Apple fetches to play before it, a newer next one the next ones;
   other services' fetches and downloaded songs call off none. Every licence of both apps, live
   stations' included, waits its turn in `AppleMusic`, one a second
   ([ADR-0052](adr/0052-apples-licences-paced-in-one-place.md),
   [ADR-0060](adr/0060-what-a-fetch-is-for-said-by-the-frozen-window.md)).

### A reply waking the window

Everything off the window's thread (the backend, MPRIS, Opium Connect, the covers' fetches, the
file portals, the theme watch) sends on a channel, then calls its `Wake`. eframe then runs
`App::logic`, which drains each channel (`pump`, `media_controls`, `other_devices`) and updates the
state; `ui()` draws if the window shows. `logic()` runs even while the window is hidden. The player
has no wake: while music plays, `logic()` asks for a frame every 250 ms to read its state.

### Opium Connect

The node (`connect::Node`, on a one-thread tokio runtime of its own) listens on TCP 47820,
announces itself and browses over mDNS, and redials paired devices; away from home it uses iroh.
A connection opens with a *greeting* from each side, in clear, which settles the version they speak and
which the encryption then protects ([ADR-0090](adr/0090-connects-versions.md)). It proves pairing
through Noise with the pairing key. Two devices connected first tell each other the devices forgotten
([ADR-0091](adr/0091-how-the-news-of-a-forgotten-device-travels.md)), then exchange digests, then whatever of `synced::Shared` differs, which the sender cuts into messages of
at most 4 MiB (`Shared::into_parts`,
[ADR-0079](adr/0079-the-shared-state-merged-and-sent-in-parts.md)); afterwards each change made by
`synced::Kept` goes out as it is made. What another device sends is written to disk once it stops
coming, within 5 s. A list played or queued on another device is cut to what its queue keeps.
Events (a device seen, a command, a change received) come back to the window through a channel and
its `Wake`. A handoff carries the queue (`Handoff`) to the device that takes over.

### A download, sealed and played back

1. Download from a menu: the song joins the queue of `downloads::queue`, which keeps one song at a
   time through the app's `Fetcher` (on the desktop, as playing would, the CDM decrypting), the next
   one's fetch (its licence, its first bytes) under way meanwhile.
2. The bytes are written through `sealed::Writer` into a `.part` file of an opaque name, then kept:
   the manifest is written aside and renamed into place.
3. Played back: the backend finds the song in the store (`Downloads::open`), `Store::judge` checks its standing
   (a DRM song plays until the clock has moved 30 days forward since its service last confirmed
   its subscription, [ADR-0080](adr/0080-downloads-sealed-for-thirty-days.md)), and the
   player reads it through `sealed::Reader`, which decrypts chunk by chunk and seeks anywhere.
4. Each time Apple Music connects, `AppleMusic::subscribed` confirms the subscription again;
   SoundCloud's counts as confirmed at each connection, while signed in.

### The Android side

Kotlin creates the core's `Session` (`data/Core.kt`), which holds the services, and calls its
suspending functions; UniFFI runs them on the core's multi-thread runtime. The core answers with
the model's records. ExoPlayer plays: Apple's songs as HLS with the phone's Widevine through
MediaDrm, the licence asked through the core (`playback/AppleSource.kt`); Navidrome's and
SoundCloud's from their addresses; the phone's files from Android's media index. Downloads use the
same `downloads` crate through `opium-ffi`, sealed with a key the vault keeps; Apple's and
SoundCloud's encrypted songs are borrowed from the paired computer (`connect::lend`).

## The files Opium keeps

A *version* is the first key of a structured file; without one, a file is at version 1. When it goes
up, what a newer profile meets and which files carry none are decided in
[ADR-0087](adr/0087-the-files-formats-and-versions.md). *Rebuilt* says whether Opium can make the file
again without losing anything of the user's.

**On the computer**, in the [four folders](../CONTRIBUTING.md#environment):

| File | Holds | Owner | Rebuilt | Version |
|---|---|---|---|---|
| Config: `settings.toml` | The settings | `desktop::settings` | No | 1 |
| Config: `shared.json` | What the devices keep in common, but the playlists; this device's id | `synced` | No | 1 |
| Config: `playlists.json` | Opium's own playlists | `synced` | No | 1 |
| Config: `covers/` | The playlists' chosen covers, as files | `synced` | Yes, from `playlists.json` | none: pictures |
| Config: `connect.json` | This device's key, the paired devices, the marks of those forgotten | `connect` | No | 1 |
| Config: `files-added.json` | The day each file joined the library | `local` | No | 1 |
| Config: `apple-seen.json` | When Apple's songs were first seen | `apple-music` | No | 2 |
| Config: `soundcloud/tokens.json`, `navidrome/credentials.json` | Sign-ins, written anew each time | `desktop::backend` | By signing in | 1 |
| Config: `apple-music/media-user-token`, `soundcloud/datadome` | Sign-ins | `desktop::backend` | By signing in | none: a raw value |
| Config: `apple-music/browser-profile/`, `soundcloud/browser-profile/` | The sign-in browser's own profiles, cookies among them | The browser | By signing in | none: the browser's |
| Config: `themes/*.toml`, `theme.toml` | The user's themes, the desktop's | The user, the desktop | No | none: written outside Opium |
| Config: `instance.lock`; data: `downloads/store.lock` | Nothing: they are locked | `desktop::instance`, `downloads` | Yes | none |
| Cache: `library/*.json` | The library as last read | `desktop::cache` | Yes | 1 |
| Cache: `local/index.json` | The files' tags | `local` | Yes | 1 |
| Cache: covers, animated covers | Pictures and videos | `desktop::covers`, `local` | Yes | none |
| Cache: `exit.log` | The exits that hung | `desktop::exit` | No use after | none: text |
| Data: `downloads/manifest.json` | What is downloaded | `downloads` | No | 1 |
| Data: `downloads/*.sealed`, `*.part` | The songs; one on its way | `downloads` | By downloading | Its own, in its header |
| State: `opium.log`, `opium.1.log` | What went wrong, for a report; the older file | `logging` | No use after | none: text |

A song whose tags are being written has its new copy beside it, `.opium-tags-<id>`, until it is
renamed over it.

**On the phone**, in the app's private folder:

| File | Holds | Owner | Rebuilt | Version |
|---|---|---|---|---|
| `shared.json`, `playlists.json`, `covers/`, `connect.json`, `apple-seen.json`, `downloads/` | As on the computer | The same crates | As above | As above |
| `recently-searched.json` | The recent searches | `opium-ffi` | No | 2 |
| `library/downloaded-playlist-*.json` | A downloaded playlist's songs, read offline | `opium-ffi` | Online only | 2 |
| Other `library/*.json` | The library as last read | `opium-ffi` | Yes | 1 |
| `vault/` | Sign-ins and the downloads' key, sealed | `data/Vault.kt` | The sign-ins only: without the key, the downloads are lost | none: raw values |
| `themes/*.toml` | The user's themes, imported or shared by the desktop | `data/Themes.kt` | No | none: the user's own files |
| Android's preferences, "opium" | The settings | `data/` | No | none: Android's, key by key |
| `tag-writes/`, out of Android's backup | A tag's write under way; an original that could not be put back, `<id>.kept`, which stays | `local::tag_writes` | No | In its first line |
| `log/opium.log`, `log/opium.1.log`; cache: `shared/opium-log.txt` | As on the computer; the copy last shared | `logging`; `ShareLog.kt` | No use after | none: text |
| The web view's data | SoundCloud's and Apple's pages, cookies among them | Android | By signing in | none: Android's |
| Cache: covers, the car's covers, covers' colours | Pictures and colours | `playback/`, `ui/`, Coil | Yes | none |

Beside them stand the copies Opium makes, and deletes only when the user clears the list they hold
([ADR-0089](adr/0089-the-copies-of-what-the-user-clears-deleted.md)): `<name>.v<version>` before a file
changes version, `<name>.bad` (`manifest.corrupt.json`, then `manifest.read-back.json`, for the
downloads) when one does not read; a
sign-in that does not read is asked for again. Both apps still read `history.json` and
`session.json`, which `shared.json` replaced, and the phone the sign-in in `apple-token`, moved to
its vault.

## Invariants and ownership

Who owns what, as the code is now. The rules are in [`AGENTS.md`](../AGENTS.md#architecture-rules);
where the code falls short of them is in the [known debt](debt.md).

- **The services** belong to the backend's thread and its tokio runtime on the desktop, to the
  core's `Session` on the phone. The window and Kotlin only send requests to them.
- **What plays, and what the interface shows**, belong to the apps, each in its own way. On the
  desktop the window's `App` (`app-desktop/src/app.rs`) owns the play queue, the `Player`, the media
  controls, Opium Connect's `Devices`, the settings, the lists as shown and the retries, all on its
  own thread; it only holds a handle to the backend. On the phone the Kotlin system layer does:
  `playback/` the queue and ExoPlayer, `data/` the lists, the settings and the vault. No layer is
  shared between them (audit [ARC-1](audits/2026-11-17-architecture.md#the-applications-layer)):
  one is designed, not built ([ADR-0095](adr/0095-the-shared-layer-in-parts.md)), and comes at Stage 5.
- **A sign-out** is counted in `services::SignOuts`, one count per service, shared by the
  desktop's backend and `opium-ffi`. Work notes the count as it starts (a `Fence`) and checks it,
  under the count's lock, before installing a service, writing a token, credentials or a cache,
  sending a reply or confirming a subscription; on the phone, Kotlin's vault, library lists and
  downloads' confirmations go through `Session::while_signed_in`; a big write is made aside and
  only renamed under the lock, and the count is read without it. At a desktop sign-out, Apple's
  warm and fetches are called off, every fetch of the service under way is answered as failed,
  and its lists are sent empty, after anything it sent before. Turning a service off counts
  nothing ([ADR-0058](adr/0058-sign-outs-made-final-by-one-count-per-service.md), until Stage 5 replaces
  the count: [ADR-0096](adr/0096-an-account-ends-at-its-sign-out.md)).
- **The log** belongs to `logging`, behind one lock: a line is written whole by the thread that says it.
  Its folder belongs to the process that holds the profile.
- **The CDM** belongs to its one thread, `cdm`; everything else sends it requests.
- **The shared state** belongs to `synced::Kept`, behind its lock; its merge ignores order and
  repetition, and a deletion is final (`crates/synced/src/tests.rs`).
- **The downloads' store** owns its manifest and takes its own lock. **The songs waiting to be
  downloaded** belong to `downloads::queue`, in memory only.
- **The profile** belongs to the instance that holds its lock
  ([ADR-0081](adr/0081-one-instance-per-profile.md)).
- **Opium Connect's node** owns its one-thread runtime and its connections. Its lock on the paired
  devices is taken before the one on the devices seen, never after.
- **A file kept whole** is written only through `opium_core::files::write_whole`; one that says its
  version and is no cache or sign-in, through `opium_core::kept::write`, which copies an older
  version aside first and never writes over a newer one.
- **A profile a newer Opium wrote** is refused before anything is written in it: on the desktop by
  `desktop::instance`, once it holds the lock; on the phone by `opium-ffi`'s `Session::keep_in`.

## Limits and recovery

- **Bounded**: the log keeps two files of 1 MiB, a line 4 KiB (`crates/logging`); the history keeps 100 songs (`KEPT` in `crates/synced/src/history.rs`); a Connect
  device sends the shared state in messages of at most 4 MiB, and takes in one of at most 32 MiB
  once encrypted, 64 KiB before (`crates/connect/src/wire.rs`); the downloads' queue keeps one song
  at a time, one more being fetched; what another device sends is written to disk within 5 s of its
  last part.
- **Only grows**: the day each file joined the library, kept for a file not found, as a drive
  unplugged looks like songs deleted (about 93 bytes a song); in the shared state, when each new song was first seen (`seen`) and the marks of
  playlists deleted and of songs taken out of one, never pruned; in `connect.json`, the marks of the
  devices forgotten, the keys of those that went with one, and those made to introduce two devices. `shared.json`, which holds the
  first, is written whole and flushed at each song played, a cost not measured
  (audit [DON-11](audits/2026-11-17-architecture.md#data-formats-compatibility)).
- **Lost at exit**: the songs still waiting to be downloaded, with no word to the user
  (audit [ARC-5](audits/2026-11-17-architecture.md#the-applications-layer)).
- **Not bounded yet**: Connect's sender queues a whole sync before writing it; one thread per cover
  file; a failed service retried every minute; a connect kept alive by a server with no overall
  deadline ([debt](debt.md)).
- **A write that fails** is said in the log, and Opium goes on with what it holds in memory; but for a
  cover, a cache read again when it is needed. The log's own are said nowhere, but
  for a folder it can't open, on standard error.
- **After a crash**: partial files are swept at start; a file that does not read is put aside as
  `<name>.bad` (`manifest.corrupt.json` for the downloads' manifest, whose songs still on disk
  return to the list at the next opening; it is then renamed `manifest.read-back.json`), never written over; the exit watch ends a hung exit ([ADR-0082](adr/0082-the-exit-watch-without-a-core-dump.md)).
- **Versions**: two devices speak the latest Connect version both accept (`greeting::SPOKEN`), or
  hang up, the log of each naming the one behind; what a message holds that this build cannot read is
  left out, the rest taken in ([ADR-0090](adr/0090-connects-versions.md)). Each kept file says
  its own ([the files](#the-files-opium-keeps)); an older one is read and converted at its next
  write, a cache at another version is read again from its service.

## Evolution constraints

What makes a realistic change costly today. Each is weighed in the
[architecture audit of 2026-11-16](audits/2026-11-16-architecture.md).

- **A new service** adds a variant to `ProviderKind`, named in some 560 lines of 59 Rust files and 150 lines of 23 Kotlin
  files. An older device keeps its songs, and passes them on, without showing them; from
  a queue or a command that names one, the songs it cannot read are left out.
- **A new interface** (uwui, `opium-headless`, the `opium` command) finds the interface's logic
  inside `app-desktop/src/app.rs`, mixed with egui, and the phone's inside its Compose screens; the
  desktop's backend and `opium-ffi` orchestrate the services each their own way.
- **Another platform** replaces code that is Linux-only today: PipeWire in `player`, D-Bus in
  `desktop::mpris`, the Secret Service in `downloads`, XDG folders in `desktop::folders`, and
  smaller pieces across the crates
  (audit [PLT-1](audits/2026-11-17-architecture.md#platforms)).

## Where to start reading

1. `crates/opium-core/src/model.rs` and `provider.rs`: what a song, an album and a service are.
2. `crates/desktop/src/backend.rs`: the `Request` and `Reply` enums, then `Backend::start` and
   `playable`.
3. `crates/app-desktop/src/app.rs`: `App::new`, then `logic()` near the end of the file.
4. `crates/player/src/lib.rs` and `output.rs`: what reaches the sound card, and how.
5. For the phone: `crates/opium-ffi/src/lib.rs` and `android/app/src/main/java/io/github/honeyslatt/opium/data/Core.kt`.
