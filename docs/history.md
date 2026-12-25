# History

The stages that are done, and the milestones done between stages, newest first, with what each
milestone delivered, its figures and the decisions taken on the way. The current work is in
[`PLAN.md`](PLAN.md).

## While Opium waits for uwui (from 2026-11-17)

The milestones built while Opium waits for its port in uwui's first stage, chosen in
[ADR-0051](adr/0051-what-opium-builds-while-it-waits-for-uwui.md), then
[ADR-0086](adr/0086-the-five-milestones-left-built-while-opium-waits.md). All are done.

### The shared layer's design (done on 2026-12-25)

Audit ARC-1 to ARC-5, SEC-6. A design session, which built nothing: how one layer in Rust will hold the state and
the rules of both apps, from Stage 5 on.

- **Decided by the owner**: four parts, each owning its state
  ([ADR-0095](adr/0095-the-shared-layer-in-parts.md)); an account that ends at its sign-out, in place of the count of
  sign-outs ([ADR-0096](adr/0096-an-account-ends-at-its-sign-out.md)); reads called off, changes finished, the downloads
  waiting resumed ([ADR-0097](adr/0097-reads-called-off-changes-finished.md)); an empty answer believed the second time
  ([ADR-0098](adr/0098-one-rule-for-every-list.md)); the same rules on both apps
  ([ADR-0099](adr/0099-the-rules-both-apps-share.md)); the phone's playback at Stage 3, the rest at Stage 5
  ([ADR-0101](adr/0101-the-shared-layer-built-one-service-first.md)). The shape of what a service declares follows from
  [ADR-0057](adr/0057-what-a-service-can-do-declared-by-the-service.md)
  ([ADR-0100](adr/0100-the-record-of-what-a-service-offers.md)).
- **Studied**: matrix-rust-sdk and Element X, Crux, Delta Chat, Mozilla's application-services, Music Assistant,
  Supersonic, Mopidy, and why Dropbox and Slack gave up their shared code.
- **The proposal was attacked before it was put to the owner**, and changed: a token's renewal is never cut, lists are read
  by what changed, every action has an answer, an empty answer deletes nothing, and one service is built first.
- **Found on the way**, none fixed: a renewal of SoundCloud's token cut on the desktop, seen on the fake services, which
  the owner leaves to the layer; and what the two apps do differently ([debt](debt.md#waiting-for-stage-5-the-move-to-uwui)).
- **Not verified**: nothing of the design was built. Its figures come from throwaway programs on a loaded machine.

### Parity tests (done on 2026-12-25)

Audit ARC-1. What Opium does at the two boundaries the port replaces is recorded: 64 *scenarios* of the computer's
backend and 27 of the phone's session, over fake services, in the app's own words
([ADR-0094](adr/0094-todays-behaviour-recorded-before-the-port.md), [the parity tests](parity.md)).

- The `fake-services` crate: a small Apple Music, SoundCloud, Navidrome and browser on the machine, which hold an
  answer, fail or go out of reach when a scenario asks. `scripts/check.sh` proves that neither app is built with them.
- Among the scenarios, the computer's final sign-outs left untested on 2026-12-24; Kotlin's `Core` still is.
- One addition to the app's code, which only the tests call: `Backend::close`, to open Opium again in one process.
- The app broken on purpose in 25 ways: [each is seen](measurements.md#what-the-scenarios-notice-parity-tests-2026-12-25),
  after six that were not at first.
- Six defects found, two by the review; the owner chose to leave them to the new layer
  ([the list](parity.md#what-the-new-layer-must-do-better)).
- The closing review found one thing that blocks, since undone: Opium, closed, cut what had been asked just before, a
  favourite or a renewed sign-in. It also broke the app in ways of its own, about twenty of which no scenario saw:
  above all what comes back after a sign-out. Twenty scenarios more see them.
- Connect's tests no longer listen on the port of the Opium that runs.
- By hand: the release build on a throwaway profile in a headless Yuna, opened and quit.
- Not recorded: [the list](parity.md#what-is-not-recorded). Nothing here says what the real services do.

### Errors and the log (done on 2026-12-25)

Audit ERR-1 to ERR-3, but the desktop's replies, which still carry a text alone. One log on both apps that a user
can attach to an issue, and errors whose kind the core knows ([ADR-0092](adr/0092-the-errors-kinds.md),
[ADR-0093](adr/0093-the-log.md)).

- `opium_core::Error` has a variant for each kind, twelve in all, and `OpiumError` the same; each keeps the text it
  had, as the frozen windows show it. Each service maps its failures, tested on fake answers.
- The `logging` crate takes out what looks like a secret and writes two files of 1 MiB at most. What was printed, and
  the writes whose failure was dropped, go to it; the phone's Kotlin says there what fails in the vault and in playing.
- The errors of SoundCloud and Apple Music no longer name the client id, a signed address or the words searched.
  Only SoundCloud tells "subscription needed" and "not in the user's country".
- The closing review's first round found nothing that blocks and no secret in the log, nine things to fix and fifteen
  minor: failures the log missed, tests that could not fail, a log edited while Opium runs that was no longer written.
  The second, by another reviewer, nothing that blocks either and six small ones: songs the log did not name, a sign-in
  whose failed write was silent, three texts and four sentences of the ADRs. The third, nothing that blocks and five:
  lines that did not say what was being done with a song nor which service refused, and sentences of the ADRs.
- The owner's decisions: titles, folders and names stay in the log, to be read before it is shared; on the phone it is
  shared from a long press on Opium's icon.
- [No more wake-ups at rest, no slower start](measurements.md#the-log-errors-and-the-log-2026-12-25).
- Found on the way: a live station whose address failed was taken for a lost network, and waited for.
- By hand: the desktop on a throwaway profile with a file that does not read and a server that is off, both said in the
  log, and nothing written outside the profile.
- Installed on the phone, a Pixel 10, on 2026-12-25: Opium starts, and "Share log", by a long press on
  its icon, offers `opium-log.txt` to share.
- Not checked: the kinds on the real services; what the phone's log holds in real use.

### Connect's versions (done on 2026-12-24)

Audit DON-3, DON-4, SEC-4 and DON-9. Two devices one version apart pair and sync, and each says which one
is behind; a device forgotten on one is forgotten on all
([ADR-0090](adr/0090-connects-versions.md), [ADR-0091](adr/0091-how-the-news-of-a-forgotten-device-travels.md)).

- First, tests holding every message as the build before said it (`crates/connect/formats/`).
- The owner's decisions: version 2 does not talk with version 1, so the desktop and the phone are updated
  together this once; a version is accepted for a year after it is replaced, and always the one before;
  ADR-0077's rule on ties is kept, with its limit.
- The greetings are bound to the encryption: one changed on the way, or said again, fails.
- A message that does not read whole is read item by item, and the merge is tested in random orders.
- Digests no longer depend on the order of keys, so a part holding an unknown object is no longer sent
  again at each meeting. [Their cost](measurements.md#the-digests-over-sorted-keys-connects-versions-2026-12-24).
- Found on the way: a song borrowed away from home never came whole, its end lost as the lender hung up.
- A connection with a device just forgotten ends at once, and so does a song being lent to it.
- Challenged before the code, the design changed on five points, among them the replayed greeting and the
  device that was off when the news was given.
- The closing review, 2 blocking findings and 6 to fix, all fixed: what waited for a device just forgotten
  still reached it, a laptop back from a trip could trust a lost phone for good, one device taken over could
  keep the others apart, clocks years off, and 25 ways to break the code that no test noticed.
- By hand: the desktop and the APK of `2a854e2` installed together on 2026-12-25, on the owner's
  profiles, which the owner found working; the pairing was kept and no file was put aside on the desktop.
- Not checked: away from home through a relay, and forgetting a device on real ones.

### The files' formats and versions (done on 2026-12-24)

Audit DON-1, DON-2, DON-5, DON-6, DON-8, the files' part of DON-7 and the manifest's of DON-11. Every
file Opium keeps reads its older versions, keeps what it does not know, and is lost neither to a newer
build nor to an older one ([ADR-0087](adr/0087-the-files-formats-and-versions.md); the list is in the
[architecture](ARCHITECTURE.md#the-files-opium-keeps)).

- First, tests holding the JSON of the build before, in each crate's `formats/`; then a version in each
  file, a copy beside before a conversion, and a newer profile refused at start with nothing written:
  the desktop ends before its window, the phone's app stops, the reason in the log.
- The shared state's rows, the downloads' entries and the pairings have types of their own
  (`opium_core::kept`): a song of an unknown service, a field or a value goes through an older build,
  to its disk and to the other devices, unchanged. The services' names are spelt in the code.
- The closing review then found what an older build still dropped or replaced, and what going back to one
  cost; fixed before this build is the older one
  ([ADR-0088](adr/0088-what-an-older-opium-keeps-and-going-back-to-it.md)).
- A downloads' manifest put aside is read back at the next opening; removing many songs saves it once.
- Clearing the phone's recent searches deletes their copies too
  ([ADR-0089](adr/0089-the-copies-of-what-the-user-clears-deleted.md)).
- By hand: the desktop and the APK of `6e16a2d` installed together, on the owner's profiles, which
  the owner found working; no file was put aside on the desktop.
- The day each file joined the library moved from the cache to `files-added.json`.
- The phone plays, tags and reads the lyrics of a file of its own only: a `content://` id stamped by
  another phone is checked against Android's index first.

### Documentation under the method's new rules (done on 2026-12-24)

Each topic is read in one ADR, and a stranger finds how to start, how to report a flaw in private and
how to file an issue. No code of the app changed.

- Forty ADRs that amended one another are superseded by 23, ADR-0061 to ADR-0083, one per topic,
  each stating its rule whole; the owner chose to cut the direction's ADRs by topic too. A reviewer
  read each against those it replaces: 22 losses and rewordings, four of them important, put right.
  It also found the code short of two rules: on the addresses in
  errors ([debt](debt.md#not-waiting-for-a-stage)), and on lyrics word by word, which the owner then
  kept for Apple Music alone ([ADR-0084](adr/0084-the-lyrics-word-by-word-from-apple-music-alone.md)).
- `scripts/check.sh docs` also checks the ADRs' index, that no ADR in force is amended by another,
  and the changelog's fragments (`changelog.d/`), tools and rules from the method's templates.
- `ARCHITECTURE.md` opens with [one page](ARCHITECTURE.md#in-one-page); who owns the state, what
  only grows and what an exit loses are now said (audit CTB-7, DON-11, ARC-5).
- `AGENTS.md` follows the method's template, with room again under its 1,500 words (CTB-4). One
  rule changed with it: an abstraction needs a concrete benefit today, no longer a second use.
- [`SECURITY.md`](../SECURITY.md), GitHub's private reporting turned on, templates for issues and
  pull requests, a section of [`CONTRIBUTING.md`](../CONTRIBUTING.md#from-outside-the-project) for
  outside contributors, the README rewritten in order at the owner's request.
- The measuring scripts read Niri and Yuna where they read Umbriel, and record the machine and the
  load of other programs; a disturbed run says so.

`startup.py`, `rest.sh` (so `sample.py` and `memwatch.py`), `frames.py` and `power-compare.sh` were
each run in a headless Yuna, on throwaway profiles, the machine loaded by another session; no figure is kept. On
the owner's desktop, Niri's events were read but `startup.py … map` was not run.

### Rust 1.100 (done on 2026-12-24)

The desktop shell, the Nix package and the phone's shell moved together to Rust 1.100
([ADR-0055](adr/0055-rust-1-100-after-final-sign-outs.md)); nothing changes for the user.

- The desktop names nixpkgs' `rustPackages_1_100`, as nixpkgs' default was still 1.99; the phone
  takes rust-overlay's latest stable, 1.100.1. The fuzzing shell, moved by the same lock, still
  builds and runs its 12 targets.
- The new nixpkgs makes crates look for the system's AWS-LC and zstd: the package turns that off
  and builds them from the crates, as before.
- Cargo's new build folders broke the stage 1 audit's
  [harness](audits/2026-11-10-stage-1/correctness/nan_volume_harness/build.sh), which now asks
  Cargo where a library is. They also left two copies of two native libraries in the APK, which
  `build-core.sh` now prevents.
- Two unused dependencies removed, `url` in `soundcloud` and `tokio` in `local`. Cargo's warning
  misses a dependency that another crate of the tree also uses.
- At the owner's request, Weston's tools were removed: the headless runs are made in Yuna, the
  owner's compositor ([how](../CONTRIBUTING.md#a-headless-compositor)).

The [figures](measurements.md#rust-199-against-1100-rust-1100-2026-12-24), taken by both compilers on
the owner's new machine while other builds ran, show no loss and are no baseline. The packaged app
opened and quit on a throwaway profile. Not checked: the sound while playing, the frames on the
owner's display, the APK on the phone. CI compiles clippy and rustfmt at each run until the lock
moves again ([debt](debt.md#not-waiting-for-a-stage)).

### Final sign-outs (done on 2026-12-24)

Audit SEC-1 to SEC-5. Nothing started before a sign-out takes effect after it, on both apps: a
connect, a sign-in, a token, credential or cache write, a reply, a subscription confirmation.

- One count of sign-outs per service, in `services`, read by `desktop::backend` and `opium-ffi`:
  checked where a reply is sent, under the lock of each write, and before a service is installed;
  Kotlin's writes, the vault and the downloads' confirmation go through it; a service's library
  loads are called off at its sign-out
  ([ADR-0058](adr/0058-sign-outs-made-final-by-one-count-per-service.md)).
- A device forgotten here forgets here the chain of devices it introduced, but those paired with
  the code ([ADR-0059](adr/0059-the-devices-a-forgotten-device-introduced-forgotten-with-it.md)).
- Every Apple licence of both apps, live stations' included, waits its turn in `AppleMusic`, one a
  second ([ADR-0052](adr/0052-apples-licences-paced-in-one-place.md)); a warmed song asks for its
  licence only once played, and the frozen window says what each fetch is for
  ([ADR-0060](adr/0060-what-a-fetch-is-for-said-by-the-frozen-window.md)).

Tests with a fake service held during a sign-out, on both apps, find no reply, file, token or
confirmation after it; a fake Apple counts two licences at most over ten skips. The owner signed out
and in again with Apple Music and SoundCloud on 2026-12-24; Navidrome was not checked by hand. The
closing review's findings were fixed or left as [debt](debt.md#not-waiting-for-a-stage), where the
owner also left two tests unwritten.

### Kotlin's CI (done on 2026-11-18)

Audit CTB-1. CI's `android` job builds the phone's core, its Kotlin bindings, the Kotlin and the
release APK, and runs the 34 JVM tests, through `scripts/check.sh android`; it keeps no APK. A pull
request that renamed `copy_of`, an export `Playback.kt` calls, failed the job, as intended. The
first run on an empty Gradle cache failed on BOMs and parent POMs missing from Gradle's verification
file, written over a warm cache: 11 files in all; CONTRIBUTING now says to write it over an empty
one. The job takes 16 to 21 minutes cold and 12 warm, against 4 min 41 s warm before
([measured](measurements.md#cis-android-job-with-the-kotlin-and-the-apk-kotlins-ci-2026-11-18)).
The Nix package, CTB-1's other half, is left unbuilt by CI until Stage 2, by the owner's decision
of 2026-11-18. A red caused by the repositories Gradle downloads from blocks work as any other, by
the same decision, written into ADR-0036's status.

## Stage 1 — Under the method (done on 2026-11-12)

Opium came under the owner's project method on 2026-11-04: its memory moved from the owner's notes
into the repository, its checks became one command that CI runs, the rename to Opium landed
([ADR-0023](adr/0023-the-rename-to-opium.md)), its quality bar was measured, the code adapted from
Kopuz was written again in clean rooms, and the stage audit
([2026-11-10](audits/2026-11-10-stage-1.md)) found what M1.15 then fixed. No feature was built.

### Milestones done

#### M1.1 — The project's memory in the repository

`AGENTS.md`, `CONTRIBUTING.md`, the documents of `docs/` and `CHANGELOG.md`, with the owner's go on
the ROADMAP and the ADRs.

#### M1.2 — The checks green

The workspace formatted, dead variants removed, links fixed, and `synced`'s flaky test fixed
(`d1c8543`), passing 30 runs in a row.

#### M1.3 — CI green

The workflow on GitHub, in the same Nix shell; the runner's disk freed, tests built without debug
info, the cache kept on failure (since M1.5, on success only). On 2026-11-05: 24 minutes cold, 9 min
25 s warm, under the 20-minute budget ([measurements](measurements.md)).

#### M1.4 — The rename landed

The rename ([ADR-0023](adr/0023-the-rename-to-opium.md), `8e8784d`), the repository renamed
`HoneySlatt/Opium` (`8e82ab7`). On the computer, the owner's folders, keyring item, sealed files'
magic and the shared state's provider moved. On the phone, the new package installed on 2026-11-07,
a release build, then signed in and paired by the owner, whose history and playlists match the
computer's by the owner's report of 2026-11-07, not checked by an agent. The old
`io.github.honeyslatt.music` is still installed with its data, for the owner to remove.

#### M1.5 — The phone's core checked

The Android shell builds from an empty Nix store again, no SDK version changed: Google's 404s of
2026-11-04 and 2026-11-05 had passed. Built in 8 min 30 s, 11 GB, its six SDK archives downloaded
from Google and matching nixpkgs' hashes; `scripts/check.sh android` passes, the release APK builds.
CI's `android` job downloads the SDK at each run, so a version gone from Google fails it: 9 min 19 s
cold, 6 min 4 s warm, beside the `check` job
([measured](measurements.md#the-android-shell-and-cis-android-job-m15-2026-11-07)). `opium-ffi`'s
`unsafe` block and its `unsafe(no_mangle)` say why they are sound. The shell sets `ANDROID_SDK_ROOT`
and `ANDROID_NDK_ROOT` too, which a CI runner set to its own SDK. CI checks no Kotlin nor the APK
([debt](debt.md)). A red caused by Google blocks as any other
([ADR-0036](adr/0036-the-phones-ci-job-blocks-even-when-google-fails.md)).

#### M1.6 — What the window needs from a UI framework

[`ui-framework-needs.md`](ui-framework-needs.md): 113 needs, 108 indispensable, each citing the
code, the marks confirmed by the owner on 2026-11-05.

#### M1.7 — The quality bar measured

The desktop's baseline and the phone's figures of 2026-11-03 in
[`measurements.md`](measurements.md), the budgets decided by the owner
([ADR-0025](adr/0025-the-quality-bar.md)), the scripts in `scripts/measure/`. Frame times and input
to response stayed unmeasurable under egui until M1.14.

#### M1.9 — What stands between Opium and a permissive licence

[The licence audit](audits/2026-11-05-licence.md): the code adapted from Kopuz file by file,
everything else checked, what Kopuz does badly, indexing measured (0.37 ms for 7.2 MB).
[`specs/`](specs/README.md): the clean-room method and three specifications, attacked by a fresh
agent and corrected. [ADR-0030](adr/0030-the-kopuz-code-rewritten-in-a-clean-room.md), its four
questions decided by the owner, and
[ADR-0031](adr/0031-opium-moves-to-uwui-during-slimeengines-stage-6d.md) for uwui. A playlist
removal without an id refused (`2645376`).

#### M1.10 to M1.12 — Kopuz's code written again

One milestone each, in this order: `cenc`, then `widevine`, then `apple-music`.

- **Goal.** No line derived from Kopuz is left in the crate, and the crate does better than Kopuz
  where the [audit](audits/2026-11-05-licence.md#4-what-kopuz-does-badly-here-and-opium-with-it)
  found it lacking.
- **Delivers.** The new code, written by a clean agent from its specification alone, on an export of
  the files [the method](specs/README.md) allows. The code given is already on the specification's
  names; the dirty side moves the callers outside the export afterwards. The adapted files and their notices are deleted. Each
  milestone also delivers:
  - the tests its specification lists;
  - for `cenc`, the mutation tests and the `cargo fuzz` targets, with their nightly shell;
  - the token comparison's report, and the evidence, in `docs/audits/`.
- **Done when.**
  - Today's tests pass, plus the new ones.
  - The comparison finds no run above its threshold that is not forced by a standard.
  - `scripts/check.sh` passes.
  - Opium plays on a throwaway profile.
  - A reviewer has checked the milestone against this method.
- **By hand, with the owner.**
  - Before M1.11: the CDM's figures taken again (a licence needs the owner's account).
  - After M1.11 and M1.12: Apple Music and SoundCloud's protected songs played, Spatial Audio and
    the live radio included; after M1.12, a library song and a station's too. Fakes do not prove
    a service.
  - Re-taking Chromium's CDM header at a pinned revision needs a download, the owner's go.
- **Measured.** Before and after: indexing and the table's memory (`cenc`); a licence's time, the
  CDM's time per sample and its wake-ups at rest (`widevine`); the developer token, the library, a
  station's batch and a song's start, and the token's search (`apple-music`).
- **M1.10, done on 2026-11-05.** `cenc` written by two clean agents; mutation tests and four
  `cargo fuzz` targets, run weekly (`scripts/fuzz.sh`); indexing 0.45 → 0.33 ms
  ([measurements](measurements.md#indexing-an-encrypted-track-m110-2026-11-05),
  [evidence](audits/2026-11-05-cenc-clean-room.md)).
- **M1.11, done on 2026-11-05.** `widevine` written by two clean agents: one `cdm` thread, a thin
  C++ layer, Chromium's headers pinned; a decrypt's median +8.8 µs and p95 +25 µs, one wake-up a
  second with a session open, all accepted by the owner
  ([measurements](measurements.md#the-cdm-m111-2026-11-05),
  [evidence](audits/2026-11-05-widevine-clean-room.md)).
- **M1.12, done on 2026-11-06.** The specification checked against the code and
  Apple's public page, and corrected; `apple-music`'s derived items written by four clean agents
  in turn, the later three after the reviews. A station's batch 2 252 → 1 278 ms; a token read
  again before its `exp`, at most once in five minutes; a download without a length plays; the HTTP behaviours
  tested against a local server; eight `cargo fuzz` targets; `cenc`'s reservation bounded. The
  token's search 1.2 to 1.3 µs slower once warm, within the 4.5 µs the owner accepted; on round
  1's code, the developer token's reading 6.6 ms slower in median, within the network's spread
  ([measurements](measurements.md#apple-musics-steps-m112-2026-11-05-and-2026-11-06),
  [evidence](audits/2026-11-06-apple-music-clean-room.md)). Opium starts on a throwaway profile;
  played by the owner on the owner's profile, everything working by the owner's report.
- Each found nothing owed to Kopuz; what each left is in [debt.md](debt.md).

#### M1.13 — Nothing of Kopuz's left

- **Goal.** No code of Opium's derives from Kopuz, and every document says so. Opium stays under
  GPL-3.0-or-later ([ADR-0032](adr/0032-the-gpl-kept-and-kopuzs-code-still-written-again.md),
  decided on 2026-11-06 in place of MIT OR Apache-2.0).
- **Delivers.**
  - A token comparison of the whole tree with Kopuz at both revisions, recorded in
    [`audits/`](audits/README.md).
  - The credits that name Kopuz for code made true: the about screens on both apps (the desktop's
    says "Widevine and CENC code adapted from Kopuz"), the README, the third-party notices the
    [licence audit](audits/2026-11-05-licence.md) lists, the CHANGELOG. Kopuz stays credited for
    the facts about Apple's service it found.
- **Done when.**
  - M1.10 to M1.12 are done.
  - The comparison finds no run above its threshold owed to Kopuz.
  - No document or screen says that Opium holds Kopuz's code.
- **Measured.** Nothing.
- **Done on 2026-11-06.** The whole tree compared at both revisions, every run above the thresholds
  read by hand ([evidence](audits/2026-11-06-kopuz-whole-tree.md)). One part was found still
  adapted, `DevTools` in `browser-signin`; the owner kept it, named, so the second and third
  criteria hold for all but it
  ([ADR-0033](adr/0033-the-browser-sign-ins-pipe-kept-as-adapted-from-kopuz.md)). The about
  screens, the README and the CHANGELOG say so. The test helper `boxed`, still Kopuz's in two
  test files, took the form M1.10's clean side wrote.

#### M1.15 — The audit's fixes

- **Goal.** Stage 1 closes with no loss of data, flaw, crash or broken service left of those the
  [stage 1 audit](audits/2026-11-10-stage-1.md) found.
- **Done on 2026-11-12**, finding by finding in [the audit's "Fixed"](audits/2026-11-10-stage-1.md#fixed),
  each from its failing test where one could be written:
  - no download, setting, play, playlist or pairing lost to a file that does not read, a failed
    save, a power cut, a sign-out or two instances: one instance per profile
    ([ADR-0043](adr/0043-one-instance-per-profile-held-by-a-lock.md)), the files kept
    whole written through one function, files set aside under names of their own;
  - the flaws closed, as far as each holds: no core dump ([ADR-0045](adr/0045-no-core-dump-through-the-core-size-limit.md),
    which replaced ADR-0039's way when a search found it would break the file windows), Navidrome's
    password out of addresses and over HTTPS off the local network
    ([ADR-0044](adr/0044-navidromes-password-as-it-is-used.md)), SoundCloud's and a paired
    device's ids checked, the 30 days counted on the clock's forward motion
    ([ADR-0047](adr/0047-the-thirty-days-counted-on-the-clocks-forward-motion.md)) (a clock set back gains only the time between
    two readings: while the app is closed, or open with nothing downloaded played), the phone's
    dependencies verified by Gradle, three advisories updated;
  - Connect syncs a library of 100,000 songs and more, in parts
    ([ADR-0046](adr/0046-the-shared-state-sent-in-parts.md)); the files are served at once while the
    services connect (10.4 s to 0.4 s on a stalled network);
  - the phone's first tests, on the JVM; the nineteen tests the audit wrote for gaps; the documents
    it found wrong.
- **Measured** ([figures](measurements.md#the-audits-fixes-m115-2026-11-11)): rest and the window's
  frames no worse. A regression found on the way, Home left loading at rest in 12 runs of 40 by the
  new order of the start's answers, was fixed in the frozen window, with the owner's go.
- **By hand, with the owner**: a release APK built at `114fc3f` was installed on the phone on
  2026-11-11, not debuggable, and started with no crash in its log; the one built
  at `718816d`, M1.15's last change to the phone's core (its JVM tests and `scripts/check.sh
  android` passing there), was installed the same evening, not debuggable, and started with no
  crash and no error of the vault or of TLS in its log;
  the owner checked it and SoundCloud's changes after S3 and S8, and said all was well on
  2026-11-12. Five rounds of the closing review, a fresh reviewer each, each finding less than the
  one before; the fifth's six small defects were fixed.
- **Left**, each under its stage in [the debt](debt.md): S6 (until Stage 2), the frozen screens'
  findings, the work for no wake-up at rest, and what M1.15 found and did not fix.

#### M1.14 — The figures to beat on uwui

- **Goal.** The port to uwui is judged on figures, as SlimeEngine's ADR-0178 asks: uwui must run
  Opium at least as well as egui does, and later the phone as well as Compose.
- **Delivers.**
  - On the high desktop tier, under egui: start-up, frame times while scrolling and while animating,
    and memory.
  - The window gets a frame-time record and a scripted scroll, the one change allowed to it
    ([ADR-0031](adr/0031-opium-moves-to-uwui-during-slimeengines-stage-6d.md)).
  - On the owner's phone, under Compose, in a release build: start-up, frame times, memory.
- **Done when.** The figures are in [`measurements.md`](measurements.md), taken by scripts kept in
  `scripts/measure/`, before uwui's first stage ports Opium.
- **By hand.** The phone, with the owner.
- **Done on 2026-11-07.** [The figures](measurements.md#the-figures-to-beat-on-uwui-m114-2026-11-07):
  - The window's measuring mode (`measure.rs`, [how](../CONTRIBUTING.md#the-measuring-mode)):
    a record of every frame and four scenarios, run by `scripts/measure/frames.py` over a library
    `library.py` generates, the same every time.
  - On the owner's 4K display: 152 ms to the first useful frame; 10 frames late in 85,433 while
    scrolling, none while the drawer and Now Playing move; stalls of up to 57 ms when the Albums
    grid first shows; 199 to 232 MiB after start, 395 MiB at most.
  - On the phone under Compose (`phone.py`): cold start 543 ms, 99th percentile of frame time 7 to
    8 ms scrolling, 19 ms between tabs, 273 to 380 MiB.
  - A headless Weston proved unfit for frame times: it paced transitions badly where the owner's
    display did not ([pitfall](../CONTRIBUTING.md#known-pitfalls)).
  - Not measured: each frame's GPU time, a cold start of the desktop, the phone's first useful
    frame.

#### M1.8 — The stage audit

- **Goal.** Stage 1 closes on a project examined whole, so that the next stage starts from known
  facts.
- **Delivers.** A stage audit over every dimension of the method: correctness; edge cases;
  performance, every budget that can be checked today measured again; resources at rest; security
  and privacy; data safety; tests, with mutation testing (`cargo mutants`), none skipped or flaky;
  readability; documentation; dependencies; accessibility; debt. One fresh reviewer per dimension,
  each finding verified by a test, a measurement or the exact line. Two checks of reading: a fresh
  agent builds, runs and tests Opium from the README alone and answers a newcomer's questions from
  the documents; another explains a module from its links. Recorded in
  [`audits/`](audits/README.md); open items added to the [known debt](debt.md).
- **Done when.** The audit is recorded and the owner has decided on its findings; Stage 1 moves to
  [`history.md`](history.md).
- **Measured.** Every budget of the quality bar that can be checked today, again. The owner set the
  audit's scope on 2026-11-10: mutation testing leaves out `app-desktop` and `opium-ffi`, the rivals
  are not measured ([audit](audits/2026-11-10-stage-1.md#scope)).
- **By hand.** The owner decides the fixes that change direction.
- **Done on 2026-11-10.** [The audit](audits/2026-11-10-stage-1.md), its proofs kept beside it:
  13 losses of data, 9 flaws, 12 cases of wrong behaviour, the budgets measured again on the
  desktop, its 4K display and the phone, mutation testing run twice (the first run's shared target
  made it unreadable). Five rounds of closing review. The owner's decisions: M1.15 fixes the losses,
  flaws, crashes and broken services; ADR-0039 to ADR-0042; the examples that write decrypted
  audio kept until Stage 2; `probe` only with the owner's go; the rest given a stage in
  [the debt](debt.md).

### Decisions and events

- **Opium measured against the market**, decided by the owner on 2026-11-08 in a design session that
  built nothing ([ADR-0038](adr/0038-opium-measured-against-the-market.md)): rivals in two families,
  the native players for resources and sound, the giants for experience; at least as frugal as the
  best native, 2.5 times faster than the best giant on what depends on Opium alone; figures for
  frames, sound, battery, the library and a handoff; transitions at AutoMix's level, notes from
  Wikipedia, each song's quality shown, the library's tools, Android Auto complete. The ROADMAP
  follows it.
- **uwui's decisions of 2026-11-07**, SlimeEngine's ADR-0213 to ADR-0220, taken into Opium the same
  day by the owner, documents only
  ([ADR-0037](adr/0037-uwuis-decisions-of-2026-11-07-taken-into-opium.md)): Opium's song playing, in
  Stock with glass, is uwui's fifth screen of reference, its effects brought to Stage 5; M3E is
  built on uwui's official theme; Opium's actions for users' agents are declared at Stage 5, a
  change to an account confirmed each time; macOS's Stage 10 comes after uwui's 1.0; uwui's bars for
  applications join the quality bar, their figures set at Stage 5. The ROADMAP and
  [`ui-framework-needs.md`](ui-framework-needs.md#what-uwuis-decisions-of-2026-11-07-ask) follow it.
- **Fixed on 2026-11-07**, under the standby's rule on a loss of data: a song's tags are written
  on a copy (`local::tag_writes`), one write at a time. The desktop renames the copy over the
  file. The phone keeps the original aside while it writes the copy over the file, and puts back
  a file whose writing was cut short, at the next start or before that file's next write. Tested
  in `cargo test`, the phone's core checked and its APK built; neither app was used to edit a
  song, and the phone's way back was never cut short on a device.
- **Awake to finish Stage 1**, since 2026-11-07, by the owner's decision
  ([ADR-0035](adr/0035-the-port-in-uwuis-first-stage-stage-1-finished-first.md)): M1.14, done on
  2026-11-07, then the stage audit M1.8.
- **What Opium is to become**, decided by the owner on 2026-11-06 in a design session that built
  nothing ([ADR-0034](adr/0034-what-opium-is-to-become.md)): the general public, the platforms, the
  services, Connect, the library, the sound, the interface, the order of stages 6 to 10. The owner
  lifted the standby for it, documents only. The ROADMAP follows it, and
  [`ui-framework-needs.md`](ui-framework-needs.md#what-adr-0034-asks-of-uwui) lists what it asks of
  uwui; the owner carries that list to SlimeEngine's M6d.1b3b, which chooses how state changes an
  application's interface.
- Kopuz's code is written again but for part of the browser sign-in, which the owner kept, named
  ([ADR-0033](adr/0033-the-browser-sign-ins-pipe-kept-as-adapted-from-kopuz.md)); the GPL kept
  ([ADR-0032](adr/0032-the-gpl-kept-and-kopuzs-code-still-written-again.md)).
- Played with the owner on 2026-11-05, on the new `cenc` and `widevine`: Apple Music in stereo and
  Spatial Audio, the live radio (after a fix to `cenc`); on 2026-11-06, on M1.12's code, by the
  owner, who reported everything working.

<!-- ## Stage 1 — <title> → <release> (YYYY-MM-DD)

<what it delivered, in a few lines>. Decisions: [ADR-0001](adr/0001-title.md). -->
