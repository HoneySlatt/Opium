# 0075. The Android app: Kotlin over the Rust core, through UniFFI

- Status: Accepted; supersedes [0009](0009-the-android-app-over-the-rust-core.md),
  [0034](0034-what-opium-is-to-become.md) and [0038](0038-opium-measured-against-the-market.md); superseded in part by
  [0095](0095-the-shared-layer-in-parts.md) (where the logic both apps share lives)
- Date: 2026-12-24

## Context

This ADR states whole, and unchanged, what three ADRs decided between 2026-10-30 and 2026-11-08 about
the phone.

Opium is for the phone as well as the computer, with the same functions. The services' clients, the
copy matching, the themes, the shared state and the downloads' sealing are Rust crates; writing them
again in Kotlin would double every fix. On Android, though, the system's own media stack is what plays
efficiently and decrypts Widevine in hardware.

## Decision

**The Android app is written in Kotlin** (`android/`) and **calls the Rust core through UniFFI**. Its
screens are in Jetpack Compose until uwui replaces them
([ADR-0066](0066-opium-moves-to-uwui-before-anything-else.md)).

- **`crates/opium-ffi` is the one library the app loads** (`cdylib`): it exports the services, the
  library, search, downloads, Connect and the shared state as UniFFI objects and suspending functions.
  `opium-core` and `connect` derive their types for it behind their `ffi` feature.
- **The bindings are generated from the built library**: `android/build-core.sh` builds `opium-ffi` for
  `arm64-v8a` with `cargo-ndk` (Android API 34), then runs the crate's own `uniffi-bindgen` binary to
  write the Kotlin into `android/app/build/generated/`, which Gradle compiles.
- **What the two apps share lives in Rust**: logic that first lived in the desktop app moves into
  `opium-core` before the phone uses it.
- **The phone plays through ExoPlayer (Media3)**, not through `crates/player`: Apple Music's songs as
  HLS with the phone's own Widevine through MediaDrm, the licence asked through the core
  (`playback/AppleSource.kt`); unencrypted songs through the audio chip's offload where it can.
- **Only `arm64-v8a` is built, for Android 14 (API 34) today.** The lowest Android is decided at Stage
  3, as low as uwui allows, aiming at Android 10 or 12 for the public. Below 14, everything works but
  bit-perfect USB output ([ADR-0070](0070-the-sound-unchanged-by-default.md)).
- **No Google Play Services library**: the app runs on Android builds without them.

**Android Auto is kept, and made complete at Stage 3**, within Google's rules for driving: the library
browsed, voice search, text search when parked, the queue, the favourites, every source, protected songs
included. It stays for those who find Android Auto's "Unknown sources" setting, as Android Auto hides an
app not installed from Google Play: Opium ships no store build for it and does not document the setting.

**The watch**: Wear OS's own media controls, checked at Stage 3 to work with Opium. An app of its own is
weighed after 1.0, once uwui says whether it aims at watches.

## Alternatives considered

- **A second implementation in Kotlin**: every service fixed twice, and drift between the apps.
- **The Rust player on the phone too**: no hardware Widevine and no offload.
- **Android Auto's essentials alone, or as today**: below Symfonium and Spotify. **Google Play**:
  Android Auto for everyone, but a developer account, the review of car apps, and a real risk of refusal
  for Apple Music and SoundCloud. **The setting documented**: more reach; the owner chose not to.
- **A Wear OS app now**: Compose for Wear OS, outside uwui, screens of its own to keep.

## Consequences

- A change to a type crossing the boundary changes the Kotlin that uses it; `build-core.sh` must be run
  before Gradle.
- The core must build for Android: `widevine` compiles a stub there, and nothing desktop-only
  (`player`, `desktop`, `motion`, `app-desktop`) is a dependency of `opium-ffi`.
- TLS on Android checks certificates against the system's store through `rustls-platform-verifier`,
  whose Kotlin part's version must match `Cargo.lock` (`android/app/build.gradle.kts`).
- The APK is signed with Android's debug key until the owner creates a release key (ROADMAP).
- Android Auto reaches few users, as Google Play is not planned.
