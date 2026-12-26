# Measurements

What the benchmarks and the measurements by hand found, against the budgets of the quality bar in
[`ROADMAP.md`](ROADMAP.md#quality-bar). One section per milestone or machine, newest first. A
section names the machine, the build, the command, and the figures with their spread.

Unless a section says otherwise, the builds measured are release builds (`nix build` or
`cargo build --release -p app-desktop` on the desktop, `gradle assembleRelease` on the phone), and
the desktop runs on a [throwaway profile](../CONTRIBUTING.md#a-throwaway-profile). The scripts
cited live in [`scripts/measure/`](../scripts/measure/), each described at its head
([CONTRIBUTING.md](../CONTRIBUTING.md#measuring)), but `weston.sh`, the headless Weston of the
figures before 2026-12-24, removed for [Yuna](../CONTRIBUTING.md#a-headless-compositor).

## What the scenarios notice, *Parity tests* (2026-12-25)

A test that cannot fail records nothing. So the app was broken on purpose, one behaviour at a time, and
[the parity tests](parity.md) run on each break. Each is seen by a scenario at least; "computer" and "phone" say
whose list. The breaks were not kept.

| Broken on purpose | Seen by |
|---|---|
| A sign-out leaves what was under way free to write | 6 scenarios, computer and phone |
| A sign-out leaves the lists shown | 4, computer |
| A sign-out leaves the sign-in on the disk | 2, computer |
| The kept library is not shown before the services answer | 4, computer |
| An empty answer empties the library | 1, computer |
| A library read in part is kept as whole | 1, computer |
| A song only pointed at asks for its licence | 1, computer |
| Songs skipped go on being fetched | 1, computer |
| A song asked for while its service connects is not waited for | 1, computer |
| A song that left Apple's catalogue is not played from the library, at once or once pointed at (2 breaks) | 1, computer |
| A service turned off while it connects is connected all the same | 1, computer |
| Renewed SoundCloud tokens are not kept (2 breaks) | 1, computer; 1, phone |
| A download removed while it comes goes on | 1, computer |
| A sign-out leaves its songs waiting to download | 1, computer |
| A subscription that ends leaves its downloads playable | 2, computer |
| A download that fails is said to be gone | 3, computer and phone |
| A search says nothing of the services that answered | 3, computer |
| A search in one service asks them all | 1, computer |
| A service turned off is still used | 1, phone |
| The newest songs come in another order | 1, phone |
| Opium's own playlists are read empty | 1, phone |
| The kept lists are never read | 1, phone |
| The uploader's own file is never offered | 1, phone |
| After a sign-out, one thing under way comes back: a list (6 breaks), a search, a song, the account, the subscription, a sign-in | 1 each, computer |
| A sign-out leaves one thing on the disk: a sign-in browser's profile (2 breaks), SoundCloud's bot-guard cookie, the albums and the artists | 1 each, computer |
| Signed in to Apple Music as someone else, the former library shows | 1, computer |
| A song waiting for a service signed out of, or turned off, waits for ever (2 breaks) | 1, computer |
| A library still comes once its service is turned off | 1, computer |
| The song lined up next calls off the one to play, or never comes once played (2 breaks) | 2, computer |
| A song removed while its service connects downloads; one waiting so stays after a sign-out (2 breaks) | 1 each, computer |
| Closing the window cuts what was asked before | 1, computer |
| An album doesn't open | 1, phone |

Those from "After a sign-out, one thing" on come from the closing review, which found that no scenario saw them; each was
run three times and seen three times. Six of the first ones went unseen too, until one scenario was added and five made
stricter.

One break stays unseen, alone: a library that comes in spite of the sign-out's fence, as the sign-out also stops its
loading. With both gone, several scenarios see it.

**What they add to `cargo test`**: 2.1 s for the computer's 64 scenarios and 0.6 s for the phone's 27, on the machine
[below](#rust-199-against-1100-rust-1100-2026-12-24), once built. **Disturbed**: other projects were being built, a load
of 27 to 73. Repeated for 80 s under that load, two of each suite at once: 52 runs of the computer's and 202 of the
phone's, none failed.

In CI, `scripts/check.sh` took 1,337 s with them and 1,310 s before (`247e2ec`), one run each: a difference that two
runs of the same code can have.

## The log, *Errors and the log* (2026-12-25)

What the milestone had to leave no worse: the wake-ups at rest and the start-up. Release builds of `e6f0cbc`
(before) and of the milestone's code (after), on the machine
[below](#rust-199-against-1100-rust-1100-2026-12-24); `library.py`'s 8,500 songs, nothing signed in, no CDM, in a
headless Yuna (`agent-headless --gpu --output 2560x1440@240,1`); the two builds in turn, on one profile.

**Disturbed**: other projects were being built, 13 to 16 cores busy, a load of 48 to 120. The figures compare the two
builds under one load; they are no baseline.

| Measure | Before | After |
|---|---|---|
| At rest, wake-ups a second, `rest.sh`, two runs of 60 s | 26.9 and 28.9 | 28.3 and 27.3 |
| At rest, processor | 0.20 and 0.18 % | 0.18 and 0.20 % |
| Highest resident memory | 220 MiB | 219 to 220 MiB |
| Start to the first saved frame, `startup.py`, medians of 3 times 7 runs | 258, 320 and 401 ms | 238, 286 and 347 ms |
| Instructions of the program, that start, `perf stat -e instructions:u`, 6 runs | median 1.76 billion (1.43 to 1.92) | median 1.80 billion (1.68 to 1.92) |

Neither is shown worse: each difference is within the runs' own spread. The log adds no thread.

**One line** costs the thread that says it 9 µs, 17 µs at the 99th percentile (20,000 lines in a row, the secrets
taken out and the file written). The longest took 56 ms, on that loaded machine. Not measured: the phone.

## The digests over sorted keys, *Connect's versions* (2026-12-24)

What comparing the shared state costs once a digest no longer depends on the order of an object's keys.
A program of its own, release build, over 100,000 songs in one playlist shaped as Opium's are; on the
machine [below](#rust-199-against-1100-rust-1100-2026-12-24), other projects using 4 to 5 of its 16 threads.
Three runs of three rounds each; the median and the spread.

| Way | Time |
|---|---|
| Before: the JSON as written | 109 ms, 104 to 113 |
| Each song's keys sorted through a `serde_json::Value` | 411 ms, 375 to 424 |
| **Kept**: the fields hashed as they are written, their hashes sorted (`synced::digest`) | 167 ms, 149 to 175 |

A device computes them twice when it connects to another: to say them, then to compare them. The program was not kept.

## Every file's version read at start, *The files' formats and versions* (2026-12-24)

What the milestone had to leave no worse: the start up to the first useful frame. Release builds of
`bea103e` (before) and `1add0bf` (after), on the machine [below](#rust-199-against-1100-rust-1100-2026-12-24);
`library.py`'s 8,500 songs, read from the index the runs before left; nothing signed in, no network, no CDM, in a
headless Yuna (`agent-headless --gpu --output 2560x1440@240,1`); the two builds in turn, each on a profile of its own.

**Disturbed**: other projects were being built, 9 to 16 cores busy during the runs. The times compare the two
builds under one load; they are no baseline. Instructions, which that load hardly moves, compare them better.

| Measure | Before | After |
|---|---|---|
| Start to the first useful frame, `frames.py … start`, 6 runs each | median 301 ms (178 to 708) | median 263 ms (198 to 492) |
| Instructions of the program in the whole scenario, start and 3 s at rest, `perf stat -e instructions:u`, 5 runs each | median 2.912 billion (2.889 to 2.921) | median 2.954 billion (2.924 to 3.014) |
| Highest resident memory, median | 219 MiB | 223 MiB |

No start is shown slower. The work grows by 1.4 %: the versions, and the day each file joined the library, now read
from a file of its own. Not measured: a service's lists, read again once by the first start after the update, as
nothing was signed in; the phone's start.

**A library of 100,000 songs**, all in one playlist and all downloaded: files of 3, 78 and 83 MB, release builds.
*After* is the build with [ADR-0088](adr/0088-what-an-older-opium-keeps-and-going-back-to-it.md)'s fixes. **Disturbed**
as above, at a load of 16 to 25: the least of 10 runs before, of 5 after, which two sittings gave.

| Measure | Before | After |
|---|---|---|
| Shared state opened, on the app's start | 19 ms | 25 ms |
| Its playlists loaded, off the window's thread | 375 ms | 444 ms |
| A song played, on the window's thread | 3.3 ms | 4.3 ms |
| Digest of the whole / one playlist read | 87 / 62 ms | 97 / 91 ms |
| Memory of the shared state alone | 217 MB | 236 MB |
| Downloads opened; highest memory | 278 ms; 174 MB | 329 ms; 182 MB |

This is what keeping the unknown costs: each row is read in a way that sets aside the fields it does not know. The
saves are lost in the disk's noise.

## Rust 1.99 against 1.100, *Rust 1.100* (2026-12-24)

What the update had to leave no worse: start-up, rest and the program's size. **A new machine**: AMD
Ryzen 7 7800X3D, AMD Radeon RX 9070 XT, 32 GB, Mesa 26.3.2, Linux 7.3.9. The desktop's figures
below were taken on the one before it (Ryzen 7 5800X, Navi 21): these and those are no before and
after.

Release builds of the same sources (`80c6079`): by Rust 1.99.0 and the nixpkgs locked until then, by
Rust 1.100.0 and the new one, so that the whole update is compared, not the compiler alone. Library:
`library.py`'s 8,500 songs. Nothing signed in, no network, no CDM, in a headless Yuna
(`agent-headless --gpu --output 2560x1440@240,1`).

**Disturbed**: other projects were being built meanwhile (load average 8 to 10 at the start of each
measure, 22 at the end of the start-ups). The builds were alternated, or sampled side by side, so
that both met the same load. The figures show no loss; they do not serve as a baseline.

| Measure | Rust 1.99.0 | Rust 1.100.0 |
|---|---|---|
| Warm start to the first frame saved, `startup.py`, 3 times 5 runs each | median 235 ms (136 to 1,437) | median 257 ms (128 to 1,828) |
| At rest, `sample.py`, 30 s after 15 s to settle, twice: wake-ups a second | 26.9, 30.2 | 23.9, 24.8 |
| CPU at rest | 0.17, 0.13 % | 0.13, 0.13 % |
| Resident memory at rest | 210, 217 MiB | 211, 217 MiB |
| `target/release/opium` | 77,058,256 bytes | 76,782,272 bytes |

The start-ups' medians differ by less than the runs of one build among themselves: no difference is
shown. Not measured: the sound's path while playing, which needs the owner's speakers, the frames on
the owner's display, and the phone.

**CI**, commit `00d8898` (run `51526580470`), cold, its caches' keys new: `check` 23 min 13 s, of
which 9 min 20 s until the shell is ready, clippy and rustfmt being compiled
([debt](debt.md#not-waiting-for-a-stage)); `android` 14 min 48 s.
Then at `ceb2ae3` (run `51533803932`): `check` warm, 18 min 40 s, of which the disk freed in
3 min 19 s, clippy and rustfmt compiled in 9 min 42 s and `scripts/check.sh` itself 4 min 6 s;
`android` cold again, `android/build-core.sh` being in its cache's key, 18 min 27 s. The warm `check`
holds the [quality bar's](ROADMAP.md#quality-bar) 20 minutes by little; `android` was not run warm.

## CI's `android` job with the Kotlin and the APK, *Kotlin's CI* (2026-11-18)

GitHub's `ubuntu-24.04`, [`ci.yml`](../.github/workflows/ci.yml) at commit `f6d2b1a` (the same
tree as `3f6b7cb`, the pull request's commit), run `44203166761` of pull request #1. The job runs
`scripts/check.sh android`: clippy on the core, then `android/build-core.sh`, then
`gradle --no-daemon testDebugUnitTest assembleRelease`, 34 JVM tests. Cold: the cache's key was
new, since `scripts/check.sh` changed and the key now names `android/build-core.sh`. Warm: the same
job run again, its cache hit. The Nix store and Gradle's cache start empty at each run.

| Run | Duration | Of which |
|---|---|---|
| Cold | 21 min 7 s | the disk freed in 5 min 52 s; the shell, Google's SDK downloaded, in 2 min 21 s; clippy 1 min 11 s; `build-core.sh` 6 min 14 s (the release build 4 min 52 s); Gradle 4 min 31 s; the cache saved in 29 s, 1.06 GB |
| Warm | 12 min 23 s | the disk freed in 3 min 30 s; the cache restored in 26 s; the shell in 1 min 47 s; clippy 6 s; `build-core.sh` 2 min 5 s (the release build 1 min 52 s); Gradle 4 min 2 s |

- **Against the budget.** The workflow lasts as long as its longest job. The warm `check` job of the
  same run took 6 min 55 s, so the warm run is 12 min 23 s, under the
  [quality bar's](ROADMAP.md#quality-bar) 20 minutes. A cold run has no budget.
- **Before.** The job ran clippy alone: 4 min 41 s warm on 2026-11-16 (run `43908169478`), 9 min
  19 s cold on 2026-11-07 ([below](#the-android-shell-and-cis-android-job-m15-2026-11-07)). A warm
  push now takes about 12 minutes of runner time for this job instead of 5.
- **Why a warm run still builds.** The checkout gives the workspace's sources new times, so Cargo
  builds the workspace's own crates again over the cached dependencies. The release build, thin LTO
  on one codegen unit, takes 1 min 52 s of it.
- **Gradle** downloads the plugins and libraries at each run, 352 MB on the desktop: no cache keeps
  them, so that the verification file is checked as a fresh clone resolves it. Its 4 minutes also
  hold the Kotlin's compilation, twice (debug for the tests, release), R8 and lint's fatal checks,
  the longest stretch at 1 to 2 minutes.
- **Freeing the disk** took 1 to 6 minutes. These runners had 86 to 89 GB free before it, where
  those of 2026-11-07 had 14 to 17. The job used 15 to 16 GB.
- **Other runs.** Cold, the push of Kotlin's CI to `main` (`757706a` to `3c35a1b`, run
  `44208220195`): 19 min 29 s, of which the disk freed in 1 min 6 s, the shell 2 min 19 s, clippy
  1 min 30 s, `build-core.sh` 8 min 3 s, Gradle 5 min 42 s; a pull request's cache is not visible to
  `main`, so its first push runs cold. Cold again, `35058bb` (run `44234751188`), whose comments in
  `scripts/check.sh` changed the key: 16 min 13 s. Warm, pull request #1 at `b49510a` (run
  `44208193295`): 11 min 55 s. Cold runs spread from 16 to 21 minutes, warm ones 12.
- **A renamed export fails the job.** Run `44203168391` of pull request #2 renamed `copy_of`, which
  `Playback.kt` calls: `compileDebugKotlin` and `compileReleaseKotlin` failed with `Unresolved
  reference 'copyOf'`, after 13 minutes.
- **On the owner's desktop** (16 cores), `GRADLE_USER_HOME=<empty folder> nix develop .#android -c
  scripts/check.sh android`, its core already built: 2 min 2 s, one run. The machine's load was not
  checked; another session's builds may have run beside it.

## The audit's fixes, M1.15 (2026-11-11)

What M1.15 had to leave no worse: rest and the window's frames. Same machine as
[M1.8](#the-stage-audit-m18-2026-11-10); builds at `114fc3f` (M1.15) and `28a1c13` (before it),
`WIDEVINE_CDM=/nonexistent`, nothing signed in or paired, `library.py`'s 8,500 songs.

**At rest**, `scripts/measure/rest.sh` in a headless Weston (2560x1440 at 240 Hz), offline (the
runs under `agent-headless`, which gives no network), 30 s to settle then 60 s sampled:

| Build | Runs | Wake-ups a second | CPU | Resident memory |
|---|---|---|---|---|
| M1.15 (`114fc3f`) | 3 | 26.38, 27.23, 23.20 | 0.12–0.18 % | 216 to 238 MiB |
| Before M1.15 (`28a1c13`) | 7 | 24.5 to 30.1 (one run, the first on a new profile, 33.9 at 8.1 % CPU: the scan) | 0.23–0.32 % | 216 to 239 MiB |

The memory is above M1.8's 202 to 208 MiB for both builds alike: the conditions differ, not the
code. Wake-ups as M1.8's offline runs (27.25 to 33.04).

**A regression found and fixed on the way.** An earlier build of M1.15 (`2e5cdef`) drew the window
about 25 to 57 times a second at rest in 12 of 40 runs (eight instances at once, each on its own
profile, the window's thread counted from 10 to 40 s), where the build before M1.15 did in none of
40: the start's connects, made apart since W7 (`a28d0ee`, 6 of 40), could answer in another order,
and Home then stayed loading for ever. Fixed by `114fc3f`: none in 80 runs.

**The files while the services connect** (W7), a throwaway profile with three silent files under
`agent-headless`, `HTTPS_PROXY` and `HTTP_PROXY` at a local listener that accepts and never answers,
Apple Music and SoundCloud signed in with made-up tokens, the measuring mode's `start`: from the
process's start to the files' index written, before the fix (`7b9d019`) 10,590, 10,392 and 10,398 ms
(the 10 s connect timeout), after it (`a28d0ee`) 584, 368 and 373 ms.

**Warm start**, `scripts/measure/startup.py` in the same Weston, 10 runs each, to the first frame
saved: median 524.5 ms with M1.15, 719.0 ms before it. The cause is not established: with nothing
signed in, neither build waited on a service, and the figure includes encoding the frame saved.

**Writing a file whole**, 300 files of 60,000 bytes on the same disk, Opium's `write_whole`: 1.33 to
1.41 ms a file with the flush kept files need, 0.05 to 0.06 ms without it (`Mode::Cache`, which the
caches use since `54dbe57`).

**The window's frames**, `scripts/measure/frames.py` on the owner's 4K display at 240 Hz, as
[M1.14](#the-figures-to-beat-on-uwui-m114-2026-11-07) ran them, the load average 1.5, one run of
each (a `start` first, dropped):

| Measure | M1.15 | M1.8 |
|---|---|---|
| Start to the first useful frame | 163.7 ms (one run: it shows nothing alone; the warm start above, ten runs of each build in the same Weston, is the comparison) | median 156.0 ms (10 runs) |
| `scroll-songs`: intervals, over 6.25 ms, over 8.33 ms | 26,476, 2, 0; median 4.165 ms, p99 4.387, max 6.778 | 26,476, 0, 0 |
| `scroll-songs`: CPU a frame, median / p99 / max | 0.61 / 0.86 / 1.88 ms | |
| Highest resident memory scrolling Songs | 239.5 MiB | 245.7 MiB |

The run scrolled the whole list, as `frames.py`'s new check (W12) found. The budget, 99.9 % of
refreshes on time and none more than one refresh late, is met; the Albums grid was not run again.

## The stage audit, M1.8 (2026-11-10)

The quality bar measured again at `46e7a5a` ([audit](audits/2026-11-10-stage-1.md)). Machine and
software as [M1.14](#the-desktop-window-under-egui): Ryzen 7 5800X, RX 6800-class GPU at power level
`high`, Mesa 26.2.6, Linux 7.3.1. Library: `scripts/measure/library.py`'s 8,500 songs. Nothing
played, nothing paired, no service signed in, the session bus pointed nowhere.

**At rest**, `scripts/measure/rest.sh` in a headless Weston (2560x1440 at 240 Hz), 30 s to settle
then 60 s sampled, the load average 6 to 27 (other work on the machine):

| Condition | Runs | Wake-ups a second | CPU | By thread |
|---|---|---|---|---|
| Offline (`unshare --user --map-current-user --net`) | 3 | 27.25, 30.30, 33.04 | 0.60–0.82 % | `connect` 22.9–28.8, in bursts of 645 to 797 every 21 to 25 s; `blocking-1` 2.0; `theme-watch` 1.0; `player` 1.0; `mDNS_daemon` 0.2 |
| Online | 2 | 7.50, 7.35 | 0.05–0.07 % | `connect` 3.0–3.2, in bursts of 44 to 70 every 24 s; the others as offline |

Memory at rest in the same runs: VmRSS 202 to 208 MiB (RssAnon 92 to 98, RssFile 108 to 110), flat
over 95 s.

The script cuts the network, as [CONTRIBUTING](../CONTRIBUTING.md#measuring) says. The
[baseline](#1-at-rest-cpu-time-and-wake-ups) was taken online, with one run offline (41.5 a second,
its window covered): the online runs compare with the first, the offline ones with that run.
Offline, `unshare` also takes the loopback down, which a real loss of network does not: the bursts'
size may differ there.

**GPU power at rest**, `scripts/measure/power-compare.sh` on the owner's desktop, the window on its
1920x1080 display (the series below that was left out), 3 pairs of 30 s at 10 Hz, the load average
0.5 to 1.0: 33 W median closed and open in every pair (means 32.7 to 33.0), so 0 W of Opium's; open,
7.0 to 7.2 wake-ups a second, 0.067 % CPU.

**The window's scenarios**, `scripts/measure/frames.py` as [M1.14](#the-desktop-window-under-egui)
ran them, on the owner's 4K display at 240 Hz, scale 1.5, the window full screen at 1.65 pixels a
point, the load average 0.2 to 3.6. Of the three runs of `scroll-songs`, one alone scrolled the
whole library (441,064 points): one was left out (two frames begun and not drawn; it recorded
853,559 points, twice the list), and one stopped after 7,066 points, though `frames.py`'s checks
passed it, as they do not compare the distance scrolled with the list. Three more runs later the
same day are not counted: the load average rose to 10 during them (1,274 intervals over 6.25 ms of
49,345), one ran in a window of 3816x2082 (it scrolled the whole list), one stopped short at 411,933
points, and one scrolled the whole list, with 1,232 of its 24,656 intervals over 6.25 ms.

| Measure | Runs | Figure | M1.14 |
|---|---|---|---|
| Start to the first useful frame | 10 | median 156.0 ms, at most 160.2 | median 152.0 ms |
| Resident memory at the first useful frame | 20 | 226 to 231 MiB | 199 to 232 MiB |
| Highest resident memory: Songs scrolled / Albums grid / `animate` | 1 / 5 / 3 | 245.7 / 370.8 to 401.4 / 377.8 to 397.7 MiB | 235 to 249 / 365 to 395 / 376 to 391 MiB |

| Phase | Intervals | Interval median / p99 / max | Late (over 6.25 ms / 8.33 ms) | CPU median / p99 / max |
|---|---|---|---|---|
| Scrolling Songs, the whole library, one run | 26,476 | 4.17 / 4.36 / 5.96 ms | 0 / 0 | 0.61 / 0.86 / 1.8 ms |
| The Albums grid's first 3 s | 270 | 4.17 / 37.6 / 53.5 ms | 15 / 15 | 0.70 / 32.7 / 50.4 ms |
| Scrolling the Albums grid to its end | 6,010 | 4.16 / 5.75 / 7.5 ms | 2 / 0 | 0.68 / 2.29 / 3.2 ms |
| Moving between pages | 3,301 | 4.17 / 4.36 / 45.8 ms | 9 / 9 | 0.65 / 1.47 / 43.5 ms |
| The queue drawer | 1,008 | 4.17 / 4.33 / 4.5 ms | 0 / 0 | 0.55 / 1.05 / 2.2 ms |
| Now Playing | 1,255 | 4.17 / 4.33 / 4.5 ms | 0 / 0 | 0.47 / 0.93 / 1.9 ms |

The 3 s at rest after the first useful frame: 19 of 1,089 intervals over 6.25 ms and 9 over 8.33 ms
in `start`, against M1.14's 20 and 9 of 1,086. A first series the same day opened on the owner's
other display, 1920x1080 at about 180 Hz, and was left out whole; its start, 139 to 151 ms, does not
compare.

**The phone**, `scripts/measure/phone.py 10 <out>` over adb, the owner's Pixel 10 on GrapheneOS
(Android 17, build `CP3A.261005.005` as at [M1.14](#the-phone-under-compose), but its release
`2026110801`, a system update since), the same release APK as M1.14 (installed 2026-11-07, compiled
ahead of time), the owner's library, the Stock theme; nothing played. The script's checks before
each step held throughout.

| Measure | Figure | M1.14 |
|---|---|---|
| Cold start, `am start -W` TotalTime | median 590 ms, 575 to 857 (n=10) | median 543 ms |
| Hot start | median 28 ms, 20 to 35 (n=10) | median 27.5 ms |
| Memory 5 s after a cold start | 276.5 MiB PSS, 413 MiB RSS | 273 MiB PSS |
| Memory after the scrolls and the tabs | 394 MiB PSS, 527 MiB RSS | 380 MiB PSS |
| Scrolling Songs, 24 flings | 2,317 frames: 50th 5 ms, 90th 6, 99th 8; 3 janky; GPU 99th 2 ms | 1 janky |
| Scrolling Albums, 24 flings | 3,462 frames: 50th 5 ms, 90th 5, 99th 7; 2 janky; GPU 99th 2 ms | none janky |
| The four tabs in turn, 4 rounds | 699 frames: 50th 5 ms, 90th 6, 99th 20; 8 janky; GPU 99th 3 ms | 7 janky, 99th 19 |

The app is the same build as M1.14's; the system is not, so the differences may be the system's.

## The figures to beat on uwui, M1.14 (2026-11-07)

What uwui must match when it ports Opium
([ADR-0031](adr/0031-opium-moves-to-uwui-during-slimeengines-stage-6d.md)): the egui window's
start, frames and memory, and the phone's under Compose. uwui is measured the same way: the same
library, scenarios, scroll speed and display.

### The desktop window under egui

Machine: AMD Ryzen 7 5800X; AMD Radeon RX 6800-class (Navi 21), Mesa 26.2.6 radeonsi, the window
drawn through OpenGL on EGL, the GPU's power level set to `high` on this machine; Linux 7.3.1;
compositor Umbriel. Display: DP-3, ASUS PG32UCDM, 3840x2160 at 240.016 Hz, scale 1.5, no variable
refresh. Build: release (`cargo build --release -p app-desktop`), `9de52f3` with the measuring mode
of `51ff440`; `scroll-albums` with that of `71fd419`.

Library: `scripts/measure/library.py`'s, the same every time: 8,500 songs of silence in FLAC, in 647
album folders by 194 artists, which the app shows as 641 albums; one 1200x1200 JPEG cover of about
380 kB an album; read from the index the app keeps after its first scan. Conditions: a throwaway
profile, off the network, the session bus pointed nowhere, muted, nothing played, the Stock theme,
the interface at 100 % (1.65 pixels a point at scale 1.5), the window full screen, 3840x2160 pixels
or 2327x1309 points. The owner left the display alone during the runs; the system's load average
over a minute, read at the end of each scenario's runs, 0.8 to 2.4.

Method: the [measuring mode](../CONTRIBUTING.md#the-measuring-mode), run by
`scripts/measure/frames.py <profile> <scenario> <runs> <out>` with `WAYLAND_DISPLAY=wayland-0`.
A frame's *interval* is the time from the start of the frame before; it counts only when the frame
before asked for it at once, so that the window's rests are left out. One period is 4.17 ms; a
frame later than 6.25 ms (1.5 periods) missed at least one vsync. *CPU* is eframe's time for the
frame: the interface, tessellation and the drawing calls, not the GPU's work nor the wait for the
display; it is given for every frame of a phase. `scroll-albums` was run again once its first
useful frame moved to Songs: it had marked an Albums grid with no album yet. The other records came
before the record said how a scenario ended and how many frames went undrawn; their rows show it
(every phase named, each scroll at the list's end), and those lines were added to them by hand.
Their time of start was kept in their first summary only, as `start_ms`, from which `started` was
written back; `frames.py --again` summed them up again.

| Measure | Runs | Figure |
|---|---|---|
| Start: from just before the program starts to the end of the first useful frame's work (Songs from the index) | 10 | median 152.0 ms, 144.3 to 216.5 (nine of ten under 161) |
| The first useful frame's CPU time | 21 | 17.9 to 29.0 ms |
| Its interval to the next frame, which its own work makes long | 21 | median 25.1 ms, 20.9 to 33.4 |

| Phase | Runs | Intervals | Interval median / p99 / max | Late (over 6.25 ms / 8.33 ms) | CPU median / p99 / max |
|---|---|---|---|---|---|
| Scrolling Songs, the whole library, 441,065 to 441,070 points at 4,000 a second | 3 | 79,423 | 4.17 / 4.36 / 16.5 ms | 9 / 1 | 0.63 / 0.87 / 2.1 ms |
| Scrolling the Albums grid to its end, 19,855 to 19,856 points | 5 | 6,010 | 4.16 / 5.67 / 6.3 ms | 1 / 0 | 0.66 / 2.23 / 3.1 ms |
| Moving between pages: Albums, Artists, Home, Songs, four rounds | 3 | 3,290 | 4.17 / 4.43 / 43.3 ms | 10 / 10 | 0.68 / 1.45 / 41.7 ms |
| The queue drawer opened and closed, three times | 3 | 1,008 | 4.17 / 4.32 / 4.6 ms | 0 / 0 | 0.59 / 0.88 / 1.6 ms |
| Now Playing opened and closed, three times, no song shown | 3 | 1,249 | 4.17 / 4.36 / 4.6 ms | 0 / 0 | 0.52 / 0.84 / 2.0 ms |
| Songs at rest for 3 s after the first useful frame, its covers arriving | 10 | 1,086 | 4.17 / 8.32 / 8.8 ms | 20 / 9 | 0.57 / 4.43 / 6.1 ms |
| The Albums grid's first 3 s, opened from Songs, its albums and covers arriving | 5 | 263 | 4.17 / 45.5 / 56.8 ms | 15 / 15 | 0.72 / 38.6 / 55.6 ms |

| Memory (`/proc`, every 0.25 s) | Runs | Figure |
|---|---|---|
| In the first sample after the first useful frame began (within 0.25 s) | 21 | VmRSS 199 to 232 MiB, RssAnon 73 to 124 |
| Highest while scrolling Songs over the whole library | 3 | VmRSS 235 to 249 MiB |
| Highest with the Albums grid | 5 | VmRSS 308 to 322 MiB sampled; VmHWM 365 to 395 MiB |
| Highest during the transitions, Albums among them | 3 | VmHWM 376 to 391 MiB |

What the figures say:

- Scrolling, the drawer and Now Playing keep to the display's 240 Hz but for 10 frames late in
  85,433 scrolling; a frame's CPU stays under 3.2 ms.
- The stalls are first draws. The first useful frame takes 18 to 29 ms of CPU. The Albums grid's
  first second, as its albums and covers arrive, has frames of up to 56 ms of CPU, 57 ms apart (42
  and 43 ms when Albums first shows among the page changes); every other page change stays under 2.2
  ms of CPU. The covers are decoded on threads of their own; what these frames spend was not split
  further (uploads, layout, text).
- VmHWM stands 54 to 79 MiB above the highest VmRSS sampled with the Albums grid: a peak shorter
  than the sampling's 0.25 s. The covers decode one thread each, unbounded ([debt](debt.md)), which
  would make such a peak; it was not traced.
- Against the [quality bar](ROADMAP.md#quality-bar):
  - start, 152 ms to the first useful frame: the warm budget of 100 ms is missed;
  - memory, 199 to 232 MiB after start: the budget of 150 MiB at rest is missed; 249 MiB at most
    scrolling Songs over the whole library is within 400 MiB, and so, barely, is the Albums grid's
    peak of 395 MiB;
  - frames: the budget asks the display's rate held, no dropped frame, a 99th percentile within 4.17
    ms and no frame over 8.33 ms. It is missed: 10 frames late while scrolling, 1 of them over 8.33
    ms; over 8.33 ms too, 9 in Songs' first 3 s (10 runs), 15 in the Albums grid's (5 runs) and 10
    when Albums first shows among the page changes (3 runs). The intervals' 99th percentile is 4.32
    to 5.67 ms in the moving phases, above 4.17 ms; but a frame's start drifts around its vsync, so
    that a pace held to the vsync still gives intervals a little over one period, and the interval
    does not say a frame's time. The frames' CPU 99th percentile is within 4.17 ms in every moving
    phase; a frame's whole time, GPU included, was not measured.
- Not comparable with M1.7's figures: those were the owner's library from Apple Music, Connect on
  the network, a 1440x900 window, and start timed to the window's mapping.
- One `scroll-albums` run, the first after a build, started in 314 ms, its first useful frame
  taking 29.0 ms of CPU and 33.4 ms to the next: the two highest of their ranges above. The binary
  had likely not yet been read into the page cache; that was not checked.

In a headless Weston (`weston.sh`, 3840x2160 at 240 Hz, kiosk shell), on a first version of this
library, the same scenarios gave the same CPU times, but one frame in four came with an interval of
9.5 to 10.6 ms during the drawer, Now Playing, page changes and the Albums grid; one in two at
1920x1080. Setting its `repaint-window` from 7 to 2 ms moved the delay, not the pattern. Songs
scrolled without it. On the owner's display none of it showed: the headless Weston's pacing, not
the window's. Frame times are taken on a real display
([pitfall](../CONTRIBUTING.md#known-pitfalls)). Those trials' raw files were not kept.

Not measured: each frame's GPU time (Mesa's HUD gives none per frame here); a cold start (dropping
the page cache needs root); the 1080p display at 180 Hz; power while scrolling; the input's time
to the screen; a library of 100,000 songs (`library.py <profile> 100000 1.5` makes one, but its
scroll, about 22 minutes, would pass `measure.rs`'s limit of 300 s and `frames.py`'s 400 s per
run, and its first scan may pass the 60 s the library is waited for: all three need raising
first); the lowest tier.

### The phone under Compose

Phone: the owner's Pixel 10 on GrapheneOS (Android 17, build `CP3A.261005.005`), 1080x2424 at
120 Hz. Build: the release APK, signed with the debug key, built on 2026-11-07 from `a259613`, whose
phone code differs from `77d9925`'s by comments only; installed by adb, not `DEBUGGABLE`,
compiled ahead of time (`status=speed`). Library: the owner's, 8,554 songs, Stock theme, as the
phone held it; nothing played. Command: `scripts/measure/phone.py 10 <out>`, in
`nix shell nixpkgs#android-tools`, before its checks were tightened (focus, playback and downloads
checked before each step); what it measures is unchanged, and the script as it is now has not run
on the phone.

| Measure | Figure |
|---|---|
| Cold start, `am start -W` TotalTime (process ended first) | median 543 ms, 537 to 560 (n=10) |
| Hot start (Home, then the app again) | median 27.5 ms, 21 to 30 (n=10) |
| Memory 5 s after a cold start | 273 MiB PSS, 428 MiB RSS |
| Memory after the scrolls and the tabs | 380 MiB PSS, 537 MiB RSS |
| Scrolling Songs, 24 flings | 2,021 frames: 50th 5 ms, 90th 6, 95th 6, 99th 8; 1 janky (a deadline missed); GPU 50th 1 ms, 99th 2 |
| Scrolling Albums, 24 flings | 2,404 frames: 50th 5 ms, 90th 5, 95th 6, 99th 7; none janky; GPU 50th 2 ms, 99th 2 |
| The four tabs in turn, 4 rounds | 736 frames: 50th 5 ms, 90th 6, 95th 8, 99th 19; 7 janky (7 deadlines missed, 6 a slow UI thread); GPU 99th 3 ms |

- The percentiles are `dumpsys gfxinfo`'s, of each frame's time from its vsync to its end, in
  whole milliseconds; a 120 Hz frame is 8.33 ms. A janky frame missed its deadline.
- The cold start is the system's time from the intent to the first frame drawn: the first frame,
  not yet the library. M1.14's 543 ms against 600 to 750 ms on 2026-11-03 is not a gain to trust:
  that run's build, phone state and method were not recorded.
- Not measured: the time to the first useful frame (it needs a mark in the app, Stage 3's
  Macrobenchmark), animations within a page, the battery.

## The Android shell and CI's `android` job, M1.5 (2026-11-07)

**From an empty store, on the owner's desktop** (16 cores, a home connection; Google's
archives came at 2 to 4 MB/s): `nix build --store <empty folder> --substituters
https://cache.nixos.org/ .#devShells.x86_64-linux.android`, at `flake.lock`'s nixpkgs of
2026-10-27. Built in 8 min 30 s, 11 GB of store. Six SDK archives were downloaded from Google and
matched nixpkgs' hashes: the NDK r30, build-tools 36.1, platform 37.0 r02, platform-tools 37.0.1,
CMake 4.1.2, command-line tools 16111833; a seventh, `sdk-tools-linux-4333796.zip`, came from
cache.nixos.org. One run.

**CI**, GitHub's `ubuntu-24.04`, [`ci.yml`](../.github/workflows/ci.yml) at commit `1737924`, run
`42385634353`: cold, its caches' keys new, then warm, its jobs run again. The Nix store starts
empty at each run: Google's SDK is downloaded each time, but for `sdk-tools`, from
cache.nixos.org. Evaluating a shell for the cache's key takes 15 to 21 s.

| Job | Run | Duration | Of which |
|---|---|---|---|
| `android` | Cold | 9 min 19 s | the disk freed in 2 min 23 s; `nix develop` and the check in 6 min 20 s; the cache saved in 6 s, 238 MB |
| `android` | Warm | 6 min 4 s | the disk freed in 1 min 24 s; the cache restored in 4 s; `nix develop` and the check in 4 min 11 s, clippy's 14 s among them, 14 crates checked again |
| `check` | Cold | 17 min 8 s | the disk freed in 2 min 17 s; `scripts/check.sh` in 13 min 57 s; the cache saved in 28 s, 1.2 GB |
| `check` | Warm | 7 min 21 s | the disk freed in 1 min 16 s; the cache restored in 33 s; `scripts/check.sh` in 5 min 4 s |

A second cold run, at commit `373a0a4` (run `42388743339`), took 9 min 12 s for `android` but
27 min 33 s for `check`, the same build: clippy 11 min 50 s and the tests' build 10 min 54 s, where
the run above took 13 min 57 s for the whole script. Cold runs spread that far from one runner to
the next; why was not looked into. A cold run has no budget.

The two jobs run side by side: the workflow lasts as long as `check`, under the 20-minute budget
warm. The `android` job adds 7 billed minutes to a warm run and 10 to a cold one, as GitHub counts
each job in whole minutes, rounded up. The runner had 14 GB free before its disk was freed (17 on
run `42388743339`), 45 GB after; the `android` job used 11 to 12.

The first runs, at commit `8c16e3f` (run `42382084036`), took 10 min 49 s cold and 7 min 2 s warm
for `android`, built with debug info; the next, at `ddc6c5a` (run `42384547161`), 8 min 10 s: a
cache saved with other build settings was restored and rebuilt in full, so the caches' keys now
name the shell, the build settings, `Cargo.lock`, the workspace's manifests and
`scripts/check.sh` ([`ci.yml`](../.github/workflows/ci.yml)).

## Apple Music's steps, M1.12 (2026-11-05 and 2026-11-06)

How long Apple Music's steps take Opium on the owner's account, before and after
`crates/apple-music`'s derived items were written again
([M1.12](history.md#m110-to-m112--kopuzs-code-written-again)). Machine: AMD Ryzen 7 5800X, Linux
7.3.0, the owner's network. Command: `scripts/measure/cdm-cost.sh`, which runs release builds of
[`am_cost.rs`](../crates/apple-music/examples/am_cost.rs), with the owner's go: one licence and one
station batch on the owner's account a run, nothing played, nothing written to disk. Song
1463409605 and its station; a library of 8 499 songs.

- *Before, first*: five runs of the code at `c132830`, ten seconds apart, at a load average of 8.8
  rising to 16.6 (another build ran meanwhile).
- *Before* and *after*, on 2026-11-06: five rounds, each running the old code (`c132830`) then the
  new one (`316a8ee`, the clean side's first round), the same program, at a load average of 0.9 to
  0.6. Its second and third rounds, after the reviews, changed none of these requests for Apple's
  real answers: the search of the page and the script, measured apart below, an id's check, and
  how often the token is read again near its `exp`, which none of these runs came near.

| What | Before, first (5 runs) | Before (5 rounds), median and range | After (5 rounds), median and range |
|---|---|---|---|
| The developer token, on a client of its own | 507 to 791 ms | 506 ms, 495 to 529 | 534 ms, 508 to 646 |
| Connecting: the token and the storefront | 772 to 886 ms | 780 ms, 728 to 830 | 756 ms, 720 to 891 |
| The library's first page of 100 songs | 1 266 to 1 641 ms | 1 601 ms, 1 079 to 1 766 | 1 096 ms, 1 070 to 1 689 |
| Every song of the library | 7.3 to 12.2 s | 11.2 s, 7.6 to 31.6 | 10.3 s, 7.3 to 11.9 |
| A station's batch of 20 | 1 162 to 2 129 ms | 2 252 ms, 1 525 to 2 608 | **1 278 ms**, 1 065 to 1 395 |
| The song ready to play (webPlayback to the first samples decrypted) | 1 035 to 1 459 ms | 1 065 ms, 1 009 to 1 257 | 1 027 ms, 987 to 1 211 |
| Its first MiB of cleartext | `d467d7d1094aa53a` every run | the same | the same |

- **A station's batch is 43 % quicker**: up to six calls in flight, as many as the songs still
  missing need, instead of rounds of four that each waited for their slowest call. Every batch
  held 20 distinct songs on both sides.
- **The developer token**, alone, ten times each, alternately, on 2026-11-06, the clean side's
  first round against `c132830`
  ([`token-time.sh`](audits/2026-11-06-apple-music-clean-room/token-time.sh); Apple's public
  page, no account), at a load
  average of 17 falling to 6.5: median before 487.8 ms (460 to 626), after 494.4 ms (460 to 616). The
  28 ms of the rounds above are the network's: the two sides' spreads overlap, and the search
  itself costs microseconds.
- The library, its first page and a song's start go through the same requests as before; their
  differences are the network's.
- **Searching the page and the script for the token**, apart, on Apple's page (2.4 MB) and script
  (3.3 MB) of 2026-11-05, saved outside the repository, release builds, by
  [`token-search.sh`](audits/2026-11-06-apple-music-clean-room/token-search.sh), alternately:
  - round 1's code, which read the page's `<script>` tags: a process's first search the same as
    before (459 and 533 µs before, 459 and 521 µs after, medians of 30), and once warm 4.5 µs more
    (15.0 → 19.5 and 16.6 → 21.1 µs, p95 16.3 → 21.1 and 17.1 → 21.5 µs); accepted by the owner;
  - round 2's code, which found the address standing alone anywhere in the page: a process's
    first search 459 to 470 µs before, 280 to 311 µs after; once warm 1.0 to 1.7 µs more in
    median (p95 up to 2.4 µs more).
  - **The final code**, round 3's, which finds the address after whatever precedes it, its name
    with dots: three runs at a load average of 7 to 8 (other work on the machine). A process's
    first search: 577 to 588 µs before, 583 to 597 µs after (medians of 30; p95 683 to 759 µs
    before, 683 to 772 µs after): **2 to 12 µs more**, the wider expression's building. Once
    warm, medians of 101: 16.3 → 17.6, 17.1 → 18.3 and 17.3 → 18.5 µs, **1.2 to 1.3 µs more**,
    the token's header decoded to check that it is ES256; p95 34.4 → 36.5, 21.7 → 20.4 and
    23.8 → 24.9 µs, noisy at that load. Within the 4.5 µs the owner accepted. In round 2's runs,
    warm times fell into two groups, 15 or 28 µs, both sides alike, from one run to the next:
    where the process ran, not the code; round 3's runs showed the lower group only.
  - The figure first given, 0.08 ms for the code before, built its expressions in every one of 30
    searches in a row.

## The CDM, M1.11 (2026-11-05)

What the browser's CDM costs Opium, before and after `crates/widevine` was written again
([M1.11](history.md#m110-to-m112--kopuzs-code-written-again)); what is measured is set in
[`specs/widevine-host.md`](specs/widevine-host.md#11-what-is-measured) §11. Machine: AMD Ryzen 7
5800X, Linux 7.3.0. CDM: Widevine 4.10.3112.0, from Brave's profile. Command:
`scripts/measure/cdm-cost.sh`, which runs release builds of
[`cdm_cost.rs`](../crates/apple-music/examples/cdm_cost.rs), with the owner's go: one licence on
the owner's account a run, nothing played, nothing written to disk. Song 1463409605, 7.18 MB,
9 057 samples, 210.3 s of AAC.

- *Before, first*: five runs of the code at `133176e`, load average 2.6 to 3.6.
- *Before* and *after*: five rounds, each running the old code (built from `fce9347`) then the new
  one (`380bebc`), the same program but for its `cdm` module. The first round ran at a load
  average of 18 (another build), and is left out on both sides below: before, a session to a
  usable key in 1 084 ms and a decrypt's median 60.9 µs; after, 612 ms and 52.2 µs (p95 155 µs,
  p99 3.0 ms).

| What | Before, first (5 runs) | Before (rounds 2 to 5) | After (rounds 2 to 5) |
|---|---|---|---|
| Loading and initialising the CDM | 7.9 ms on the first run, 0.9 to 1.0 ms after | 0.9 to 1.2 ms | 1.7 to 1.9 ms |
| A session to a usable key | 573 to 612 ms | 573 to 589 ms | 566 to 584 ms |
| … of which the CDM: opening the session | 74 to 82 ms | 74 to 80 ms | 75 to 78 ms |
| … of which the licence server | 195 to 231 ms | 200 to 254 ms | 191 to 310 ms |
| … of which the CDM: taking the licence | 270 to 336 ms | 247 to 309 ms | 185 to 304 ms |
| A decrypt in place: median | 33 to 42 µs | 31.9 to 32.9 µs | 41.0 to 41.6 µs |
| A decrypt in place: p95, p99 | 62 to 93 µs, 0.89 to 1.6 ms | 47 to 56 µs, 0.99 to 1.08 ms | 71 to 82 µs, 0.98 to 1.02 ms |
| A decrypt in place: max | 196 to 197 ms | 197 ms | 196 ms |
| The whole song decrypted | 14.20 s every run | 14.20 s | 14.20 s |
| The cleartext's digest | `680d56e025ce09e0` | the same | the same |
| Wake-ups at rest, a session open, but the measuring thread's | 0 a second | 0 a second | 1.00 to 1.07 a second, all on the `cdm` thread |
| The session closed and the CDM shut down, after 30 s at rest | not measured | 0.16 to 0.25 ms | 0.30 to 0.34 ms |

- **The CDM paces its decrypts.** Most calls take tens of microseconds, but a few wait inside the
  CDM up to 197 ms, so that a song always takes the same time: 14.20 s for this one, about
  505 KB/s or 15 times real time. The mean, 1.57 ms a sample, is the pace, not the work; the old
  figure "1.5 ms a sample, 11.6 times real time" was this mean. The host cannot change that pace.
- **A decrypt's median grows by 8.8 µs** (32.5 to 41.3 µs, the rounds' means), the round trip to
  the `cdm` thread: within the budget of 15 µs the owner set. With the fake CDM, the round trip
  adds 6.5 to 7.1 µs.
- **A decrypt's p95 grows by about 25 µs** (47–56 to 71–82 µs): waking the `cdm` thread sometimes
  costs more than its median. The p99, the max and the whole song are unchanged. The owner
  accepted it.
- **Loading grows by about 0.8 ms**, once a process, on the backend's thread: the `cdm` thread
  started, and the calls sent to it. The owner accepted it, and the teardown after a while at rest
  growing from 0.2 to 0.3 ms.
- **One wake-up a second at rest, a session open**: the CDM sets a timer of about a second while a
  session is open (48 in a run), which the old host never fired and the new one fires in time, as
  ADR-0030 asks. The owner accepted it. With no session open, nothing wakes.
- **Quitting**: right after the CDM is loaded, its teardown takes 0.44 to 0.85 s (the probe), its
  module waiting for a thread of its own; after a while at rest, 0.3 ms. The window is gone by then.
  The owner chose to keep the teardown whole.
- A licence asked while a track decrypts waits behind one decrypt call: up to about 200 ms when
  that call is one the CDM paces.
- A licence's figures are the same within their noise; the CDM's share of a licence varies from
  run to run on both sides.

## Indexing an encrypted track, M1.10 (2026-11-05)

What indexing an Apple-shaped file costs, before and after `crates/cenc` was written again
([M1.10](history.md#m110-to-m112--kopuzs-code-written-again)); the budget is in
[`specs/fmp4-cenc.md`](specs/fmp4-cenc.md#10-performance) §10. Machine: AMD Ryzen 7 5800X, Linux
7.3.0, load average 0.8 to 4. Command: `cargo run --release -p cenc --example index_cost
[fragments]` ([`index_cost.rs`](../crates/cenc/examples/index_cost.rs)), inside `nix develop`.

The file is synthetic, built by the program: 7.39 MB, 9 000 samples of 700 to 900 bytes in 100
fragments, scheme `cenc`, 8-byte IVs, one subsample each; with 6 000 fragments, four hours. *Kept*
is the heap the result of indexing holds while it lives, counted by a counting allocator:
capacity, not length, so a `Vec` grown by doubling counts whole. Before and after were run
alternately, five times each against each round, the old code built from commit `39bb0fa` beside
the new.

| What | Before (`fmp4.rs`) | After | Budget |
|---|---|---|---|
| Indexing the whole file, best of 50 | 0.445 to 0.461 ms (medians 0.459 to 0.474) | 0.317 to 0.335 ms (medians 0.330 to 0.343) | not worse: met |
| The table kept | 1 222.3 KiB in 9 002 blocks: 139.1 bytes a sample | 406.3 KiB in 11 blocks: 46.2 bytes a sample | at most 48 bytes a sample: met |
| A download, 64 KiB at a time, made clear at each new fragment | not measured (another interface) | 0.77 to 0.79 ms in all | none |
| Four hours (443.5 MB, 540 000 samples): indexing, best of 5 | not measured | 25.8 ms | in proportion to the size |
| Four hours: the table kept | not measured | 23.8 MiB, 46.2 bytes a sample | under 26 MB: met |
| Four hours: a download | not measured | 763 ms in all | none |

- Indexing four hours takes 80 times as long as four minutes, for 60 times the samples: near
  proportion; the 443 MB file no longer fits any cache.
- A download costs more than indexing whole because the file is made clear again at each new
  fragment, over every fragment indexed so far: the time grows with the square of the fragments
  ([debt](debt.md)). For a four-minute song, 0.45 ms in all.
- The licence audit's figures, 0.37 ms and 632 KiB plus 140 KiB in 9 000 allocations
  ([audit §5](audits/2026-11-05-licence.md#5-measured)), came from a throwaway program on a 7.21 MB
  file and counted the table by its length (9 000 samples of 72 bytes); this kept program counts
  what the heap really holds.
- The first clean-room version indexed in 0.52 to 0.54 ms, slower than before; a second round made
  it 0.32 ms, and the third, which bounds the samples by the file's bytes, kept it so
  ([evidence](audits/2026-11-05-cenc-clean-room.md)).

## CI on GitHub (2026-11-05)

Runner: GitHub's `ubuntu-24.04`. Workflow: [`ci.yml`](../.github/workflows/ci.yml) at commit
`7d4336a`, run `41950023132`, with the disk freed and the tests built without debug info.

| Run | Cache | Duration | Cache saved |
|---|---|---|---|
| Cold | None | 24 min 3 s | 1.1 GB |
| Warm (run `41952855207`) | Hit | 9 min 25 s: the disk freed in 3 min 46 s, the cache restored in 53 s, `scripts/check.sh` in 4 min 35 s | Not saved again (hit) |

The run before (`41929905546`, without these changes) filled the runner's disk after 31 minutes.

## Baseline of the desktop app, before any budget (2026-11-05)

Machine: AMD Ryzen 7 5800X (8 cores, 16 threads); AMD Radeon RX 6800/6800 XT/6900 XT (Navi 21,
`1002:73bf`), Mesa 26.2.5 radeonsi (the app renders with OpenGL through EGL: `libgallium`,
`libEGL_mesa` are mapped); Linux 7.3.0; compositor umbriel. Displays: DP-2 ASUS PG32UCDM
3840x2160 at 240 Hz, scale 1.5 (2560x1440 logical); DP-3 MSI G244F 1920x1080 at 180 Hz, scale 1.0.
Build: release, commit `7a749d0` (`nix develop -c cargo build --release -p app-desktop`, clean tree),
binary `target/release/opium`. Library: 8553 songs (the owner's, from the cache).

Conditions: a copy of the owner's config (without `connect.json`, `muted = true`) and cache, an
empty data folder, the session bus pointed nowhere (`DBUS_SESSION_BUS_ADDRESS=unix:path=/nonexistent`,
so no MPRIS, no keyring, no single-instance check), the network on (so Opium Connect ran, as a new
unpaired device), `WIDEVINE_CDM` set. Nothing was played. The owner's own Opium was not running.
During most runs a game and other agents' Rust builds were running (load average 14 to 25); the
start-up and power runs were made after they stopped (load average about 2).

Case 1 = no session shown (`session.json` removed and `shared.session` set to null in the copy);
case 2 = the last song shown, paused (the normal state after launch).

| Budget | Default | Measured | |
|---|---|---|---|
| Wake-ups at rest, interface threads (main, Mesa, clipboard) | 0/s | 0/s in every run (12 runs, 60 s or 30 s each) | met |
| Wake-ups at rest, whole process | 0/s | mean 8.4/s (runs 7.1 to 9.9, n=12 runs); per second median 5, p95 19, max 101 (n=630 s) | missed |
| CPU at rest | none | 0.67 ms/s median (0.5 to 1.2 ms/s, n=12 runs), 0.05 to 0.12 % of one core | |
| Warm start, exec to window mapped | 150 ms | median 172.6 ms, min 168.9, max 356.9 (n=10) | missed |
| Warm start, exec to first frame read back | 150 ms | median 223.6 ms, min 216.6, max 251.1 (n=8), upper bound | missed |
| Memory at rest after start (VmRSS) | none | 339 to 371 MiB (RssAnon 208 to 241, RssFile 124 to 140), n=12 runs | |
| Memory, Songs / Albums open | none | Songs 361 to 376 MiB; Albums 346 to 352 MiB; highest VmHWM seen 383 MiB | |
| GPU power at rest, open minus closed | none | +0 W: medians closed 36 / 35 / 38 W, open 37 / 35 / 35 W (3 pairs of 30 s at 10 Hz); noise about ±2 W | met |
| Frames drawn at rest | 0 | main thread 0 wake-ups at rest, so 0 frames (indirect) | met |
| Animation and scroll frame times | display rate, p99 | not measurable without code or input injection | not measured |

### 1. At rest: CPU time and wake-ups

Method: `scripts/measure/sample.py <pid> 60` after 30 s to settle: the per-second delta of
`voluntary_ctxt_switches + nonvoluntary_ctxt_switches` summed over `/proc/<pid>/task/*/status`,
kept per thread name (the main thread apart), and `utime + stime` from `/proc/<pid>/stat` over the
run; `top -b -d 60 -n 2 -p <pid>` alongside agreed (0.0 to 0.1 %).

| State | Runs | Mean wake-ups/s (per run) | Per-second median / p95 / max | CPU ms/s |
|---|---|---|---|---|
| Hidden or covered, real compositor (minimized; offscreen column; floating under a maximized window) | 6 | 8.45 (7.35 to 9.93) | 5 / 19 / 101 | 0.67 (0.50 to 1.00) |
| Visible, unfocused, headless Weston 2560x1440 at 240 Hz, scale 1 | 3 | 8.38 (8.03 to 9.48) | 5 / 38 / 79 | 1.00 (0.83 to 1.17) |
| Visible and focused, real compositor, DP-3 (180 Hz, scale 1), 30 s runs | 3 | 7.46 (7.07 to 7.80) | 5 / 14 / 56 | 1.00 (0.67 to 1.00) |
| Case 1 only (no session shown) | 7 | 8.38 (7.35 to 9.48) | 5 / 19 / 87 | 0.67 |
| Case 2 only (song shown, paused) | 2 | 8.98 (8.03 to 9.93) | 5 / 38 / 101 | 0.92 |

Case 2 is the same as case 1: the shown song has no sink until it is played, so the player thread
keeps its 1 s timer.

Wake-ups per thread at rest (median of the runs, all states alike):

| Thread | Wake-ups/s | Cause |
|---|---|---|
| `connect` (Opium Connect's tokio runtime) | 3.8 (3.0 to 5.5); bursts of 40 to 100 in one second every 15 to 20 s | LAN, iroh and redial timers (`REDIAL` 5 s, `PING` 15 s): the stage 1 audit found these the wrong ones, `PING` running only on a connection; iroh's network report (every 20 to 26 s) and relay ping (15 s) wake it ([M1.8](#the-stage-audit-m18-2026-11-10)) |
| `blocking-1` | 2.00, exactly | the `blocking` crate 1.7.0 (through zbus and async-fs): its idle thread waits 500 ms and no longer exits under the thread limit, so it loops forever. 1.6.2 let it exit. |
| `theme-watch` | 1.00, exactly | `app.rs` `watch_theme`: polls the theme files' times every second |
| `player` | 1.00, exactly | `player/src/engine.rs` `idle()`: 1 s `recv_timeout` with no sink; 250 ms (4/s) once a song is paused with a sink (read in the code, not measured: it needs playing) |
| `mDNS_daemon` | 0.3 (0.2 to 0.85) | mdns-sd's daemon, a 5 s tick plus answers |
| `tokio-rt-worker` x16, `connect-mdns` | under 0.1 | |
| main thread, Mesa threads (`opium:gl0`, `cs0`, `sh*`, `disk$*`), `smithay-clipboard`, `backend`, `synced-save`, `notify-rs` | 0 | |

The floor in a quiet second is 4/s (blocking-1 2, theme-watch 1, player 1); Connect and mDNS add
the bursts.

Focus: a focused-and-idle run was made only on DP-3 (3 runs of 30 s, during the power pairs); the
first attempts on DP-2 were disturbed by the owner's pointer (bursts of 400 to 1500 wake-ups/s on the
main and `smithay-clipboard` threads, which wake on each Wayland event). With no input, focused and
unfocused do not differ.

Network cut (`unshare --user --map-current-user --net`, 1 run, covered window): 41.5/s and
1.3 % CPU; the `connect` thread alone 37/s, in bursts of about 700 wake-ups over 4 s every 20 s.

### 2. Paused with a song shown

Identical to case 1 (table above): 8.98/s against 8.38/s, within the spread set by Connect's
bursts; no thread wakes more.

### 3. Warm start-up

Method: `scripts/measure/startup.py`: `umbriel subscribe windows` is opened first; the time is
taken just before `run.sh` starts (bash, then `env`, then the binary), and again when the
compositor's event stream first lists a window of app id `opium`. A second series sets
`OPIUM_SCREENSHOT_AFTER=0` and records when "screenshot saved" appears on stderr. These runs closed
the window through a compositor command; that can reach the owner's focused window, so the script
kept now ends each run by SIGTERM to its own pid, and the measurements run in a headless Weston
(`scripts/measure/weston.sh`) where they can. Profile of case 2; window on DP-2 (240 Hz, scale 1.5) as a new column. Load average about 2.

- Exec to window mapped (the compositor has the first committed buffer): median 172.6 ms, min 168.9,
  max 356.9, n=10 (values 169, 171, 171, 171, 172, 173, 174, 175, 195, 357). Includes bash and
  `env` start (a few ms), the single-instance check failing fast on the dead bus, eframe, EGL and
  Mesa's start, the app's construction, the first frame, and the event's trip through the
  compositor.
- Exec to first frame saved: median 223.6 ms, min 216.6, max 251.1, n=8. An upper bound of the first
  frame: it adds egui's read-back and the PNG encoding. That first frame is not yet the Songs page:
  the page opens only once the playlists are loaded; "Songs page drawn" was not timed.
- Close to exit (not asked, seen with the compositor's close): about 1.08 s to the process's end
  (exec to exit 1252.9 ms median minus 172.6 ms to map; n=10, spread 1249 to 1448 ms).
- Cold start: not measured; dropping the page cache needs root.

### 4. Memory

Method: `scripts/measure/memwatch.py`: `VmRSS`, `RssAnon`, `RssFile`, `VmHWM` from `/proc/<pid>/status`
every 0.25 s for 95 s from launch. Pages through the screenshot mode with `OPIUM_SCREENSHOT_AFTER=100000`
(the run stays open), on a headless Weston where the window is always shown (window 1440x900,
scale 1; Songs and Albums checked on a capture, then deleted).

| State | VmRSS MiB | RssAnon | RssFile | Runs |
|---|---|---|---|---|
| Home at rest, 30 to 90 s after start | 339 to 371 | 208 to 241 | 124 to 140 | 12 |
| Songs page open (8553 songs) | 361 to 376 | 230 to 249 | 129 to 134 | 3 |
| Albums grid open | 346 to 352 | 215 to 222 | 129 | 2 |
| Highest VmHWM seen (after pointer use, Home) | 383 | | | |

RSS reaches about 370 MiB within 8 s of the start and stays flat. The Albums grid at scale 1 in a
1440x900 window shows few covers; at the owner's scale 1.5 and full screen it would load more:
not measured. Scrolling (the heaviest realistic load) was not measured: no input injection.
`heaptrack` was not run.

### 5. GPU power at rest

Method: `scripts/measure/power.py`: `power1_average` of `card1` (hwmon2) and `gpu_busy_percent`, at 10 Hz
for 30 s; three pairs, app closed then open at rest (case 1, floating and focused on DP-3, after
30 s), load average about 2.

| Pair | Closed median / mean W | Open median / mean W | Busy % mean closed / open |
|---|---|---|---|
| 1 | 36 / 36.4 | 37 / 37.4 | 1.8 / 3.2 |
| 2 | 35 / 35.1 | 35 / 36.0 | 0.3 / 1.6 |
| 3 | 38 / 38.6 | 35 / 34.6 | 4.6 / 0.3 |

Difference: 0 W within a noise of about ±2 W (the sensor's step is 1 W; the desktop's other
windows move the closed baseline by 3 W). A first baseline taken while the game ran read
89.5 W median (35 to 169 W, p5 to p95): unusable, discarded.

### 6. Frame times of scrolling and animations

Not measured.

- The app renders through OpenGL (EGL + radeonsi), so Mesa's `GALLIUM_HUD` applies:
  `GALLIUM_HUD=fps,frametime GALLIUM_HUD_PERIOD=0 GALLIUM_HUD_DUMP_DIR=<dir> GALLIUM_HUD_VISIBLE=false`
  should write one value per frame. One try produced empty files, but in a run whose window got no
  frame callbacks; it was not repeated. `frametime` there is the time between presents, not the
  frame's cost.
- Without input injection, nothing scrolls, and no animation runs at rest. The only animations
  that run without input are the loading spinner (fixed at 30 Hz, `ui/loading.rs`) and the moving
  covers (at the video's own rate).
- A proxy: with the screenshot mode's 200 ms repaint (5 frames/s at most), the main thread spent
  about 840 to 970 ms per minute on the Songs page and about 270 ms on the Albums grid: roughly
  3 ms of CPU per frame on Songs and 1 ms on Albums (the frame count is inferred, not counted).
  A 240 Hz frame is 4.17 ms.
- What would be needed: frame timing recorded in the app (eframe's `Frame::info().cpu_usage` and
  the present times, written as a trace), and a scripted scroll or animation in the screenshot
  mode (an `OPIUM_SCREENSHOT_SCROLL`-like variable), or an input-injection protocol in the
  compositor. The egui window being frozen, these were left to slime-ui's frame statistics and MCP
  server ([ADR-0026](adr/0026-the-egui-window-frozen-until-the-move.md)); since ADR-0031, M1.14
  adds them to the egui window to measure it before the move.

### Not measured, and why

- Cold start: needs root to drop caches.
- Scrolling: frame times, memory and power; no input injection and no frame statistics.
- Animation frame times (springs, transitions): same.
- Paused with a sink (after a song was played): needs playing; the code says 4/s more on `player`.
- With the session bus (MPRIS, keyring, AT-SPI): the bus was pointed nowhere, as CONTRIBUTING.md
  asks for a copied profile; the zbus threads' rest behavior is not in these figures.
- With pairing (the owner's `connect.json`): forbidden; Connect ran as an unpaired new device.
- At scale 1.5 with the window visible on DP-2: a test window could not be shown there without
  moving the owner's windows; the visible runs are on DP-3 (scale 1), placed through compositor
  commands, and on a headless Weston (scale 1). The scripts kept use the headless Weston only.

Runs counted: six covered or minimized runs, three on the headless Weston, three focused (during the
power pairs). Left out: runs disturbed by the owner's pointer, runs whose screenshot variables were
mis-passed, and runs where the screenshot mode's repaints or Weston's idle blanking changed what was
measured. The raw files were not kept in the repository; the scripts that made them are in
`scripts/measure/`.

## The phone, 2026-11-03

Phone: the owner's Pixel on GrapheneOS, at 120 Hz; its exact model was not recorded. Build: a release
APK built before the rename (the app then named Music), signed with the debug key; its exact commit
was not recorded. These figures came before the quality bar and before
[ADR-0025](adr/0025-the-quality-bar.md); they were kept in the owner's notes and are copied here.

| Measure | Method | Figure |
|---|---|---|
| Cold start | `adb shell am start -W` (`TotalTime`) | 600 to 750 ms, about 300 ms of it the app's own; the rest is GrapheneOS starting the process |
| Playing, screen off, a Navidrome or local song | CPU ticks over 60 s from `/proc/<pid>/stat`, over adb | about 1,500 to 1,900 ticks a minute through MediaCodec; 130 to 340 after the audio chip's offload (`d8055e7`) |
| Playing, screen off, Apple Music (Widevine) | As above | 1,500 to 1,900 ticks a minute: protected streams cannot be offloaded |
| Playing Dolby Atmos | As above | about 2,800 ticks a minute; since `1c51392`, Atmos plays only on headphones |
| Spotify, lossless, for comparison | As above | 844 ticks a minute |
| Frame statistics | `adb shell dumpsys gfxinfo` | used while tuning; no figure kept |

Known: GrapheneOS compiles apps fully ahead of time (`dexopt status=speed`), so baseline profiles
bring nothing there. Asynchronous or synchronous MediaCodec, dynamic scheduling and float output were
each tried and reverted: none explained the decoding's cost. Not known: the songs' exact formats,
the screen's state for the start-up runs, and the runs' spread.

## Linking with mold, 2026-12-26

`cargo test --workspace --no-run` on a Ryzen 7 7800X3D, debug builds with line tables only, the
target directory compressed by btrfs: from nothing, once, then after a change of
`crates/apple-music/src/lib.rs`, three times.

| Linker | From nothing | After a change | `target` |
|---|---|---|---|
| rustc's own | 106.8 s | 20.3, 19.0 and 18.8 s | 8.4 GB |
| mold 2.42.1 | 86.7 s | 5.4, 5.1 and 10.4 s | 8.7 GB |

mold came second, after the same build with rustc's own linker.

<!-- ## M1.7 — <title> (YYYY-MM-DD)

Machine: <CPU, GPU, display>. Build: <profile, commit>. Command: `<command>`.

| Budget | Target | Measured | |
|---|---|---|---|
| <name> | <target> | <median, p99, spread> | met / missed | -->
