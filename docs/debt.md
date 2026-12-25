# Known debt

What is known to fall short, each item short: why it stays, and where it is tracked. The current
work is in [`PLAN.md`](PLAN.md); a stage's audit adds what it leaves open. Triaged whole by the
[stage 1 audit](audits/2026-11-10-stage-1.md) on 2026-11-10; its findings are named by their
number there (L1, S2, W3…), and their failing tests are kept beside it.

## Not waiting for a stage

- **No baseline of the desktop comes from the high tier's machine**, the owner's since 2026-12-18:
  those in the [measurements](measurements.md) come from the one before it. The figures uwui must
  beat are to be taken again under egui on this machine before the port replaces it, with the owner's
  go for the frame times; and whether the window draws there through OpenGL, as before, or through
  Vulkan, as it did in a headless Yuna on 2026-12-24, is to be read then.
- **The code's comments name superseded ADRs** (ADR-0014, ADR-0017, ADR-0044…): the milestone that
  gave each topic one ADR changed no code. Each opens on the one in force, by its status; a change
  that touches such a comment names that one.

- **Left by *Errors and the log*** ([its review](history.md#errors-and-the-log-done-on-2026-12-25)):
  - a panic goes to standard error alone, so nowhere on the phone: for the crash report, an idea in the
    [PLAN](PLAN.md#ideas);
  - the kinds "subscription needed", "not in the user's country" and "refused" were seen on fakes only,
    never on the real services, and Apple Music never gives the first two;
  - `soundcloud`'s own tests have no local server to stand for its API, as `apple-music`'s have, though
    `fake-services` has one since 2026-12-25: the kinds of a failed renewal, of a licence and of an original
    file are untested;
  - an error of the desktop's player names no song in the log: only the frozen window knows which one plays;
  - of the writes whose failure is said, tests hold only those of SoundCloud's and Navidrome's sign-ins: the
    pairings', the shared state's, the settings' and the caches' could fall silent again;
  - two tests older than the milestone's can fail on a machine under a heavy load:
    `a_launch_while_another_starts_finds_it` (`crates/desktop/tests/single_instance.rs`), which waits a fixed
    100 ms, and those of `synced` that read a file after `flush`, which waits 3 s at most;
  - the phone's Kotlin says in the log what fails in the vault, in playing and in opening the downloads;
    what else it catches and drops (`runCatching`, in `data/` and `playback/`) stays unsaid.

- **CI compiles clippy and rustfmt at every run**, 9 to 10 minutes of the warm `check` job's
  [19, for a budget of 20](measurements.md#rust-199-against-1100-rust-1100-2026-12-24): nixpkgs'
  binary cache has them
  for its default Rust only, still 1.99 in `nixos-unstable` on 2026-12-24 (`master` has 1.100). To
  do once `nixos-unstable` has it: move the lock again
  ([how](../CONTRIBUTING.md#environment)).

- **Left by *Final sign-outs*** ([its review](history.md#final-sign-outs-done-on-2026-12-24)):
  - a lend to the phone under way at a desktop sign-out streams the song to its end;
  - a click's Apple licence waits its turn behind the downloads' and the phone's borrowing, a
    second for each ahead of it (ADR-0052 promised a second at most); not measured;
  - the phone's browser sign-ins note the count of sign-outs as the token arrives, not as the page
    opens, which only the frozen `ui/` could say;
  - a device forgotten before that milestone keeps, where it was forgotten, the devices it introduced;
  - not checked: a sign-out while the desktop's browser sign-in is still open, whose browser may
    write its profile back after the deletion.
  - a test not written, the owner's choice of 2026-12-24: Kotlin's `Core` under a sign-out on the JVM, which
    needs Android's classes and the core's native library.

## Waiting for Stage 5, the move to uwui

- **Opium wakes at rest**: 7.4 times a second online, 27 to 33 offline, its window's threads aside.
  iroh, bound even with nothing paired, wakes most
  ([ADR-0076](adr/0076-opium-connect-at-home-and-away.md) binds it only while a device
  is paired); the idle `blocking` thread (1.6.2 does not keep one); the player's idle timeout;
  mDNS's address check; the theme watch's poll, in `app-desktop`.
- **Paused after playing**, the PipeWire stream runs on silence, keeping the device awake and the
  graph at the song's rate; a protected song's session and decrypt thread keep waking
  ([ADR-0041](adr/0041-a-paused-protected-songs-session-closes-after-a-long-pause.md)). **Playing**,
  the engine wakes every 10 ms. Neither measured: they need sound.
- **The player cannot wake the window**: the window asks it for its state every 250 ms while music
  plays, or while a paired device plays.
- **The desktop's backend in one function** (`desktop::backend::run`, about 1,170 lines), which
  routes items by hand where `services::Services` does; the resuming reader in three service crates; `connect` on `rand` 0.8 for one call; `desktop`'s
  second HTTP client for one cover, fetched with a blocking call in the media controls' loop;
  820 public items or fields without documentation.
- **Memory at rest**: 202 to 208 MiB, where the budget is 150.
- **Requests while a service connects** (M1.15's fix of W7): a connect that a server keeps alive
  by trickling bytes holds what waits on it with no overall deadline; a search typed while
  services connect is run again whole as each arrives, and an older, partial answer can replace a
  later one; SoundCloud's likes can be fetched twice at a reconnect; during a stall, Apple's kept
  albums show only once its connect ends; a connect started before a service is turned off and on
  again is still taken in.
- **SoundCloud signs the user out if its token's renewal is cut** (found on 2026-12-25, on the fake services): on the
  desktop, turning the service off, or its library read again, at that instant. Rare, a renewal taking one request about once a
  day. The owner leaves it to the shared layer
  ([ADR-0096](adr/0096-an-account-ends-at-its-sign-out.md)).
- **What the two apps do differently** (read in the code on 2026-12-25), settled by the shared layer
  ([ADR-0099](adr/0099-the-rules-both-apps-share.md), [ADR-0100](adr/0100-the-record-of-what-a-service-offers.md)):
  - the desktop does not offer to take a Navidrome song, or a file, out of a playlist; the phone does;
  - the desktop offers a new playlist among the device's files, which cannot be made;
  - the phone's Settings say that a server's file plays first, but no code does so;
  - a SoundCloud song put in a playlist is liked on the account from the desktop, not from the phone;
  - a playlist read again, asked for before an edit, may show it as it was before (not reproduced).
- **A file set aside is said only in the log** (L5): neither app tells the user; with uwui, and at
  Stage 3 on the phone.
- **A second launch on a second profile's Opium**, on a bus where another profile's Opium holds
  the media controls' name, hands its files to that other Opium and raises it: the name tells no
  profile apart.
- **The instance lock covers the config folder** (and the downloads' store takes its own): two
  instances given other config folders but one cache folder could lose a cache write. A launch
  during a start or a teardown longer than 2 s (a cold start on a slow machine) exits without
  handing its files over (`main.rs`, frozen).
- **The window's thread waits on the shared state** at 100,000 songs: the writer serializes every
  playlist under the state's lock (up to 77 ms measured), and each sync's part makes the window
  read every playlist again (91 ms), up to 19 times for a playlist of 100,000 songs, which W3's fix
  made reachable; the same holds when a playlist's cover is asked of the shared state.
- **The settings are saved on the window's thread** (`Settings::save`, frozen callers), flushed to
  disk with their folder since M1.15: a few milliseconds a change on a slow disk.
- **`frames.py` checks Songs' scroll only**: the record does not give the Albums grid's length
  (W12).
- **Frozen with `app-desktop`** ([ADR-0065](adr/0065-todays-windows-frozen-until-uwui-replaces-them.md)):
  - "Add Folder…" does nothing and says nothing when the desktop's folder window cannot open, as
    without a session bus (`app.rs`);
  - Space toggles playback again on each key repeat while held (`ui/mod.rs:922`);
  - files dropped on the window do nothing under Wayland, where winit 0.30 has no drag and drop;
  - Opium cannot be driven by an agent: nothing scrolls, clicks or types, but for M1.14's scripted
    scenarios (`measure.rs`), which only measure;
  - animations that go on without the focus (`ui/lyrics.rs`, `ui/loading.rs`), animated covers too;
  - one thread per cover file, unbounded, a refused one panicking the window's thread
    (`ui/thumbs.rs`); WebP and GIF covers not decoded; a file's cover read on the window's thread;
  - the window's thread checking every visible file on disk at each frame; the Songs page's costs
    at 100,000 songs and its search cache keyed by the song count;
  - no Korean among the fallback fonts (`fonts.rs`); no colour emoji;
  - no screen-reader names, focus ring or Tab order, no text reaching a screen reader; 50 pairs of
    colours under WCAG AA, in both apps; no reduced motion, transparency or contrast read;
  - favourites on a Navidrome song or a file showing an error;
  - a failed service retried every minute for ever, offline included;
  - the exit hang inside eframe's teardown ([ADR-0082](adr/0082-the-exit-watch-without-a-core-dump.md));
  - the interface's state and logic mixed with egui in `app.rs`, taken out as part of the move;
  - 22 lints silenced (`#[allow(…)]`), one hiding four unused icons;
  - the theme's own lookup of `XDG_CONFIG_HOME` (`theme.rs:217`) takes an empty variable for a
    relative folder, where `desktop::folders` no longer does; it only reads.
- **The screenshot mode may never save**: on 2026-11-05 the release build saved in one of nine
  runs; on 2026-11-07 twice in two, in a headless Weston at 3840x2160 under its kiosk shell; on
  2026-11-10 once in two, the packaged build never; on 2026-12-24, 16 times in 16 in a headless
  Yuna, 8 with each of two builds, and the packaged build once in one. The cause elsewhere is not
  known. Frozen with `app-desktop` ([pitfall](../CONTRIBUTING.md#known-pitfalls)).
- **Text in decomposed Unicode** does not fold for search; `file://localhost/` is read as a
  relative path; a file opened with a name that is not UTF-8 will not open; when mDNS fails to
  start, discovery is never tried again.

- **Found by the [architecture audit](audits/2026-11-16-architecture.md)**, for the port: the
  interface's logic written twice, in `app.rs` and in the phone's Compose screens, over two ways of
  orchestrating the services (B1); the Linux-only code not yet kept in modules named by platform
  (B2); local songs known by their path (B3); no test that runs for hours and checks that memory,
  threads and files come back (C3).

## Waiting for Stage 3, the phone on uwui

- **The phone's screens** (frozen, [ADR-0065](adr/0065-todays-windows-frozen-until-uwui-replaces-them.md)):
  TalkBack can neither read nor set the position or a device's volume; 69 of 145 tap targets hold
  no text, 44 are under 48 dp; M3E's queue and carousel only by dragging; contrast; "Remove
  animations" honoured in two places; the account button always "H"; frames when moving between
  tabs; the position read four times a second while paused; the page tint recomposing for 450 ms
  and the whole app recomposing.
- **Android Auto** names Repeat "Repeat" in its three states.
- **Opium Connect's node** is built on the main thread, which is system work; paused in the
  background, Connect's timers keep running.
- **The phone cannot play an Apple Music upload**, which the computer plays.
- **The phone's system layer**: a theme imported is written in place, so a write cut short loses an
  older theme of that id; a desktop theme kept beside the user's of the same id (`<id>-desktop`)
  shows the same name; the phone's lends fail at once while the computer's services connect.

## Waiting for Stage 7, the library

- **A downloads' folder whose manifest was once put aside, or an older copy put back**, never sweeps a
  leftover sealed file again: a sealed file that no manifest names stays on the disk. A leftover newer
  than the manifest passes for such a copy
  ([ADR-0088](adr/0088-what-an-older-opium-keeps-and-going-back-to-it.md)).
- **What an older build still loses of a newer one's**: a whole number past 64 bits, in a field it does
  not know, becomes a fraction; a codec it does not know, in a row made of a song whose other rows it
  no longer holds, is written `{"Other": name}`, which a build that knows the codec should read as it;
  what was said of a play goes when the song is played again; a song copied from one playlist to
  another keeps only what the history and the last session say of it.
- **A playlist holding only songs of a service this build does not know** looks empty; deleting it
  deletes them on every device.
- **A file whose `version` is no longer its first key**, sorted by some tool, is taken for version 1.
  Once a file reaches version 2, it would be written over with no copy.
- **Copies of an older version would outlive what the user clears** once `shared.json` or
  `playlists.json` change version: the history of songs played, and the passwords named
  [above](#not-waiting-for-a-stage). To settle at that change, by the rule of
  [ADR-0089](adr/0089-the-copies-of-what-the-user-clears-deleted.md).
- **A file moved or renamed** loses the day it joined the library, kept by its path: it takes the
  file's own date. A content key would find it.
- **A `content://` song of another phone** is never played nor changed here, but shows the cover this
  phone's file of that number has, and offers its *Get Info*; and this phone's own file does not play
  from a playlist made before its title, artist and album were all changed. A content key again.
- **Some choices of the phone's are kept by the name of a Kotlin type** (the service a list shows,
  the appearance, the covers' quality, the sort orders): renaming one forgets the choice.
- **Builds from before 2026-12-24** check no version: given a newer profile, they lose what they do
  not know ([ADR-0087](adr/0087-the-files-formats-and-versions.md)). None was released.
- **Paging**: Apple's page-by-page reader ends quietly a list whose next page does not move on,
  where the reader of whole lists says so with an error; SoundCloud's and Navidrome's end quietly
  too; a server that ignores Navidrome's offset sends the same page for ever; Apple's lists
  paged by cursors that never repeat but come empty are followed; a list whose `meta.total` is huge
  with a page of one is asked that many times.
- **A library of 100,000 songs**: 606 bytes of the window's heap a song; the files' search folding
  every song again (27 to 36 ms); a Navidrome file or a SoundCloud original held whole in memory
  while it plays.
- **What a tag write leaves**, beyond M1.15's zeros: on the desktop, the file replaced by its copy
  loses its extended attributes, ACLs and owner, and a second hard link to it keeps the old tags; a
  folder the user can't write refuses the copy; a crash during a write leaves a hidden copy of the
  song (`.opium-tags-…`) that nothing removes. On the phone, a write cut short is put back only once
  Android lets Opium open the file again; copies of a file deleted meanwhile stay in the app's own
  folder, and so does the original of a file changed since some other way (`<id>.kept`), which
  nothing shows the user. An undo that fails at a start says nothing. Neither app was used to edit
  a song; the phone's way back was never cut short on a device. Stage 7 reworks tag edits (old
  copies kept, undo).

## For the first release, Stage 2

- **Dependencies**: no `deny.toml`, so CI learns of no advisory, though the weekly run is meant to
  let a project at rest learn of its dependencies' changes (a proposal passes today:
  [`deny.toml`](audits/2026-11-10-stage-1/dependencies/deny.toml)); six unmaintained crates, three of
  them under zbus 5; two TLS providers in both apps, a third on the desktop; the phone's build
  compiling UniFFI's generator, which [ADR-0075](adr/0075-the-android-app.md)
  names (moving it out needs an ADR).
- **Licences shipped**: no list of third-party licences, the Material icons of Android Auto's
  buttons, the logos' CC0 and Apache-2.0 and UniFFI's bindings among them
  ([licence audit](audits/2026-11-05-licence.md)); neither package ships Opium's own GPL text; the
  Nix package ships no licence file; `btls-sys` declares MIT but links BoringSSL, under Apache-2.0.
- **The APK**: signed with Android's debug key; it lets cleartext HTTP go to any host; it ships
  2.25 MiB of iroh libraries that nothing loads; the Gradle project has no wrapper; AGP cannot
  strip its native libraries, which ship as built; the Kotlin compiles with 7 warnings, two of
  them Media3's deprecated `AcceptedResultBuilder(session)` in `playback/CarLibrary.kt`, which a
  later Media3 may remove.
- **Dependencies, beside advisories**: 55 crates behind their latest compatible version, four held
  back by a breaking one (`aes-gcm`, `ashpd`, `oo7`, `rand` 0.8), `generic-array` 0.14.9 not taken,
  46 crates in several versions; the phone uses OkHttp without declaring it (`ui/detail/Tint.kt`,
  reached through Media3's and Coil's).
- **Untested**: the default that keeps lyrics sites other than LRCLIB off
  ([ADR-0084](adr/0084-the-lyrics-word-by-word-from-apple-music-alone.md)), in both apps; the migrations of the session and of
  the recent playlists.
- **Tests**, besides the stage 1 audit's (its *Tests* section): `synced`'s tests set a fixed time
  against the real clock; the downloads queue's tests wait on
  `busy()` with no deadline; Opium Connect's wire tests have no deadline; a test of file times
  passes falsely on coarse clocks; one times the fake CDM; `synced-settings-<pid>` is never cleared
  first; fuzz targets built only on the weekly run; 88 documented functions that return a `Result`
  without an *Errors* section; `rfc3339` written twice.
- **Tests**: the phone's JVM tests cover only the vault's reads, the desktop's themes, the
  downloads' orders, the names it keeps and the files taken as its own;
  `connect`'s two tests of 100,000 songs take one to three minutes in a debug build; borrowing is
  tested through iroh on one machine only, without a relay; Navidrome's
  test of the year fails on a clock behind 2026; the player's engine and Apple Music's live radio reader
  untested; SoundCloud's bounded retries untested; no test in release mode; Miri never runs; most parsers of untrusted input
  not fuzzed (only `cenc`'s and `apple-music`'s are).
- **The examples `am fetch`, `am live` and `sc fetch` write decrypted protected audio to a file**,
  against the DRM rules; the owner keeps them until the first release (2026-11-10).
- **A Navidrome server at home reached by a bare name** (`nas:4533`, `nas.lan`) or a Tailscale
  address (100.64/10), typed without a scheme, is reached over HTTPS (ADR-0078's list) and fails
  until the user types `http://`.
- **Navidrome addresses kept as `http://` before M1.15**, when an address typed without a scheme
  became one even for a server on the internet, stay so (ADR-0078 migrates nothing): the salted
  token and the password typed again at a session's lapse go in clear until the user signs in
  again. A migration is the owner's call.
- **Addresses kept before M1.15** with a Navidrome user and password in them (S2): the password
  stays in `navidrome/credentials.json` until the user signs in again (`connect` now refuses such
  credentials), and in the covers' addresses kept in the caches, the history, the session and
  Opium's playlists, which go to every paired device at each sync (`scrub_kept` strips the signed
  query, not `user:password@`). A one-time scrub is the owner's call.
- **The downloads' manifest is written on the backend's thread and, on the phone, the main thread**
  at a confirmation or a sign-out (`Downloads.kt`'s `confirm`, Settings' sign-out), and on an async
  worker once a start: a flush of the file and its folder each time; not measured on the phone.
- **The sweep of partial files at start** runs in the config folder, where Amane writes Opium's
  `theme.toml`: an Amane write in flight at Opium's start, if it names its partial file `*.part`,
  would be removed; how Amane names it is not known.
- **The 30 days count the clock's forward motion** (`downloads::store`), read at each start,
  confirmation, download and song opened to play: a clock set back hides the time between two
  readings, while the app is closed or open with nothing downloaded played, and up to an hour
  counted since the last save; the manifest is plain JSON, which a user can edit; a clock behind then put right counts the jump, which may expire
  protected songs until the next confirmation.
- **A cache file a power cut left cut short** (a scan's cover, a fetched or animated cover) is taken
  as made, as only an empty one is written again; a playlist's chosen cover is compared with its
  length.
- **A protected download plays under any account of its service**: the subscription is confirmed by
  service, so songs one account downloaded play again under another account signed in later. The
  owner decided on 2026-11-11 to tie each protected download to its account (`Expired` under
  another, never deleted), with an ADR superseding ADR-0080 when it is built.
- **The examples** (`am`, `sc`, `spike`, `am_cost`, `cdm_cost`) still take an empty
  `XDG_CONFIG_HOME` for a relative folder, where the apps no longer do (W8).
- **Gradle's verification file** lists what `assembleRelease` and `testDebugUnitTest` resolve;
  another task may need it written again (CONTRIBUTING).
- **FFmpeg**: the shell's is built with GPL parts, GPL-3.0-or-later as a whole, which Opium's
  licence can take; which FFmpeg the packages link is decided at Stage 2.

- **Found by the [architecture audit](audits/2026-11-16-architecture.md#before-the-first-release)**,
  before 0.1.0 makes them permanent. Left for Stage 2: the desktop's id set in the code and
  the packages ([ADR-0049](adr/0049-the-apps-names-and-its-desktop-id.md), A4); the code of conduct
  and SPDX headers (A7); CONTRIBUTING split between what every contributor needs and the owner's
  machine (D3); what a contributor proves with fakes and what the owner checks (D6).

- **Found by the [architecture audit of 2026-11-17](audits/2026-11-17-architecture.md)**, each
  placed in a milestone ([ADR-0086](adr/0086-the-five-milestones-left-built-while-opium-waits.md)) or a
  stage:
  - at Stage 5: Kotlin's cancellations that never reach Rust (SEC-6), answered by
    [ADR-0097](adr/0097-reads-called-off-changes-finished.md): until then a sign-out voids their effects, but
    their work runs on to its end; the desktop's replies, which carry an error's text and not its kind (what is left of ERR-3), and no
    application layer and services' abilities by matches (ARC-1, ARC-2): designed
    ([ADR-0095](adr/0095-the-shared-layer-in-parts.md) to ADR-0101), built at Stage 5;
  - at Stage 5, with the shared layer: replies applied as they arrive (ARC-3), a dead backend unseen
    (ERR-4), downloads waiting lost at exit (ARC-5), the collision points (CTB-6), the window's
    nine unused dependencies (CTB-7), of which Cargo 1.100's new warning says nothing: it is silent
    on a dependency that another one in the tree also uses; the three enums for a search's
    scope (CTB-7);
  - at Stage 2: the supported machines and the lowest Rust (CTB-2), what a contributor checks on
    fakes (CTB-5), the keyring's key made again silently, under Flatpak too (DON-10), and the Nix
    package, which CI does not build, so that `nix build` can fail on a green `main` (CTB-1's other
    half, the owner's decision of 2026-11-18);
  - at Stage 3: the phone's open files closed by the JVM (PLT-2); at Stage 4: the Linux-only code
    beyond the 2026-11-16 list, `Mode::Private` doing nothing on Windows (PLT-1); at Stage 7: ids
    qualified by their server and a content key for the files (DON-7), what only grows (DON-11).

## Waiting for Stage 8, Connect

- **A paired device names any local file**: a local song's id is its path, so a play list, a
  handoff or the history sent by a paired device can name a file the local scan never found, which
  the player opens; not checked.
- **Connect's sender holds every part at once**: each message stays under 4 MiB, but all of a
  sync's parts are queued before the first is written, 19 messages and 76 MB at 100,000 songs; a
  bounded queue with backpressure would bound it.
- **A session from before the queue had a limit** (`session.json`) goes whole in one part, over
  Connect's cap if it is long, until the next handoff replaces it.

- **A forgotten device can leave one behind**: a device that two others introduced stays paired when the
  forgotten one lost the tie, 31 % of the cases with three devices and 45 % with four in a simulation;
  and any paired device's word is taken ([ADR-0091](adr/0091-how-the-news-of-a-forgotten-device-travels.md)).
  With the guest's trust.
- **The phone cannot forget a device**, and shows a paired one only while it is connected: a computer lost is
  forgotten on another computer, which tells the phone. With the port, at Stage 5.
- **Left by *Connect's versions***: a device forgotten, paired again, then forgotten in a build from before
  the marks stays paired elsewhere; a song borrowed from a device just forgotten goes on to its end;
  an older connection, already replaced, to a device then forgotten stays open up to 45 s, unheard.
- **The shared state's digests are computed twice at each meeting**, under the lock the window's thread
  takes too: [167 ms each](measurements.md#the-digests-over-sorted-keys-connects-versions-2026-12-24) at
  100,000 songs.
- **A device of a kind this build does not know** is shown as a computer, and may be asked for a song it
  does not lend.
- **A part of the shared state that a build does not know** is kept on its disk, neither merged nor
  passed on: two newer devices share it only when they meet
  ([ADR-0087](adr/0087-the-files-formats-and-versions.md)).

- **Away from home cannot be turned off** while a device is paired: the desktop always asks for
  it, and the phone while on screen and for 60 s after; Settings only changes the relay. Whether it
  may be turned off is open in the [ROADMAP](ROADMAP.md#open).

## Left by the clean rooms of M1.10 to M1.13

Watched or decided; each is taken up when its crate is next opened for a reason of its own.

- **`cenc`** ([evidence](audits/2026-11-05-cenc-clean-room.md)): the new parser is stricter than
  the old (a `tenc` whose `default_isProtected` is 0, or stray bytes after a sample entry's boxes,
  are errors); Apple's songs, Spatial Audio and the radio played, other files may still meet them.
  A downloading stream makes the file clear again over every fragment indexed, time in the square
  of the fragments: 0.76 s over a four-hour download
  ([measured](measurements.md#indexing-an-encrypted-track-m110-2026-11-05)); Stage 6.
- **`widevine`** ([evidence](audits/2026-11-05-widevine-clean-room.md)):
  - SoundCloud's protected stream is not played yet: the album tried was served as previews only,
    the account having no Go+ (still due with the owner, in the PLAN).
  - A licence waits for the exact key id its decrypts use: a wrong one costs ten seconds before
    "the CDM did not take the licence".
  - Whether Apple's stations rotate keys is not known: none rotated while the radio played.
  - A buffer the CDM sets on a failed decrypt is not destroyed: the clean side chose a rare leak
    over a possible double free.
  - Quitting right after the CDM is loaded takes up to 0.85 s more: kept, the owner's choice.
  - What to tell the user when the CDM is not provisioned is not known: the error says only "not
    provisioned"; the words are the owner's to choose.
  - The C++ is compiled with warnings as errors: a newer compiler could stop the build on a new
    warning; Stage 2, with Flathub's compiler.
  - Opening a session and giving a licence block the tokio worker that calls them, 75 to 340 ms,
    and ten seconds when a licence never gives the key wanted; with the time to sound, Stage 5.
- **`apple-music`** ([evidence](audits/2026-11-06-apple-music-clean-room.md)):
  - `take_licence` and `fetch_track`'s check of a song's id have no direct test: they need a CDM,
    which tests never load; with a fake CDM, when one exists.
  - On a 401 while Apple's web player cannot be reached, each request reads it again and may wait
    the ten-second timeout in turn; with the time to sound, Stage 5.
  - Station ids are checked as one path segment; other forms Apple may use were not met. A string
    `songId` of `"0"` counts as a catalog id.
  - A test counts readings in flight, the second started by `join`'s order of polling; another, a
    station's budget of calls, failed once on a loaded machine (its server counts a call in flight
    until after its reply).
  - A station's calls still in flight when enough songs came are dropped, their songs lost; Stage 6.
- **`browser-signin`**: `DevTools` is still adapted from Kopuz, under the EUPL's compatibility clause
  ([ADR-0061](adr/0061-the-licence-and-the-code-from-kopuz.md)).

## Left on purpose by the 2026-10-31 audit

SoundCloud's clear HLS joined whole before it plays; the player's real-time scratch buffer
reallocated past 8,192 frames; no stream cache on the phone (addresses signed per
request, live playlists, a wrong key would play the wrong song). Stage 6, where the sound is
checked.
