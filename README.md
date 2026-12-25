<p align="center">
  <img src="packaging/opium.svg" alt="Opium's icon: a white note beside three bars of a sound wave, on a dark rounded square" width="192">
</p>

# Opium

A music player for the computer and the phone that puts Apple Music, SoundCloud, Navidrome and your
own music files in one library, in the spirit of Apple Music and [Cider](https://cider.sh). The
desktop app is written in Rust with [egui](https://github.com/emilk/egui); the Android app in Kotlin
with Jetpack Compose, over the same Rust core.

**State: in daily use by its author, on one computer and one phone; not released yet.** You can
build it today ([below](#build)) for Linux and for Android 14 or later on arm64. Its first release
comes after its interface moves to uwui, the author's UI framework; until then the windows change
only for a loss of data, a crash or a security flaw ([roadmap](docs/ROADMAP.md#4-stages), [current
plan](docs/PLAN.md)).

## What it does

- **One library, one search:** albums, songs, artists and playlists from every service share the same
  pages. A song or album you have on several services shows once, and plays from the best copy: your
  own file, then your Navidrome server's, then Apple Music, then SoundCloud.
- **Your files:** choose music folders in Settings and their FLAC, ALAC, WAV, AIFF, MP3, AAC, Ogg
  Vorbis and Opus files join the library, with their tags and covers, watched as they change. Their
  tags can be edited, as in iTunes. A file opened from the file manager or the command line plays;
  dropping one on the window does nothing under Wayland.
- **Sound:** each track plays at its own sample rate through PipeWire, without resampling, while
  other apps' sound still plays. You get Apple Music's AAC 256 and its Spatial Audio for headphones,
  SoundCloud's original uploads when the artist allows downloads, and your server's files as they
  are.
- **Lyrics:** synced lyrics from the song's own source first: Apple Music's, word by word; a
  Navidrome server's; a file's `.lrc` beside it, or its tags. Otherwise from lyrics sites, line by
  line: LRCLIB, and NetEase Cloud Music and KuGou if you turn them on in Settings.
- **Desktop:** a Now Playing view, a queue, MPRIS (media keys and desktop widgets), and keyboard
  shortcuts.
- **Opium Connect:** paired devices share the play history, Opium's own playlists and where the
  music stopped, and each can work the other's player. They find each other on the same network;
  away from home, they reach each other through [iroh](https://www.iroh.computer)'s relays, with the
  same encryption. Settings → Devices can set your own relay in place of n0's.
- **Offline:** songs can be downloaded, kept sealed with a key held in the desktop's keyring or the
  phone app's vault. A song that came through a service's DRM plays while that service's
  subscription was confirmed in the last 30 days.

Opium has no account of its own and sends no telemetry.

## Requirements

- **On the computer:** Linux, with **PipeWire**: it is the only audio output, so without it nothing
  plays.
- **On the phone:** Android 14 or later, arm64.
- **For the services**, as you like, each of which can be turned off in Settings: an Apple Music
  subscription, a SoundCloud account, a [Navidrome](https://www.navidrome.org) server (or any
  OpenSubsonic server).
- **To sign in** to Apple Music and SoundCloud on the computer: a Chromium-family browser (Brave,
  Chromium, Chrome, Vivaldi or Edge), which the app opens on a profile of its own. Set
  `OPIUM_BROWSER` to choose one.
- **For Apple Music and SoundCloud's protected streams** on the computer: the Widevine CDM that
  Chrome, Chromium, Brave, Vivaldi or Firefox installs. Play any DRM video once in that browser so
  the CDM gets its certificate. Set `WIDEVINE_CDM` to point at a `libwidevinecdm.so` elsewhere.
- **For Opium Connect**: 47820/tcp and 5353/udp open in the computer's firewall.

## Build

With Nix, from a clone of the repository:

```sh
nix build
result/bin/opium
```

This runs Opium on your own settings, sign-ins and downloads. To work on Opium, run it on a
throwaway profile instead ([CONTRIBUTING](CONTRIBUTING.md#a-throwaway-profile)).

Or with Cargo, inside the development shell (`nix develop`), which provides what the build needs:

```sh
cargo build --release -p app-desktop
target/release/opium
```

Without Nix, you need a Rust toolchain, `pkg-config`, a C and C++ compiler (the Widevine shim is
C++), libclang for `bindgen`, FFmpeg, PipeWire and libopus to link against, and `cmake`, `perl` and
`git` to build BoringSSL from source.

Settings live in `~/.config/opium`; covers and animated artwork are cached in `~/.cache/opium`;
downloaded songs in `~/.local/share/opium`; the log in `~/.local/state/opium`.

### The Android app

The Rust core is shared through UniFFI, so it is built first, then the APK:

```sh
nix develop .#android
./android/build-core.sh
cd android && gradle assembleRelease
```

The APK is in `android/app/build/outputs/apk/release`. It is **signed with Android's debug key** for
now, so it is not fit to hand to anyone else.

## Taking part

- **A bug or an idea**: [open an issue](https://github.com/Slime-Corp/Opium/issues/new/choose). For a
  bug, attach the log: `opium.log` in `~/.local/state/opium` on the computer, with `opium.1.log`, the
  older part, if it is there; on the phone, a long press on Opium's icon, then "Share log". It holds no
  password, but it names songs and folders: read it first.
- **A security flaw**: report it in private, as [SECURITY.md](SECURITY.md) says.
- **A change**: [CONTRIBUTING.md](CONTRIBUTING.md#from-outside-the-project) says how to start, what
  a pull request proves and what the author checks.
- **To understand the code**: [one page](docs/ARCHITECTURE.md#in-one-page) on its parts and flows,
  then [the decisions](docs/adr/README.md) and their reasons. What changed for users is in the
  [changelog](CHANGELOG.md).

## Credits

- [Kopuz](https://github.com/Kopuz-org/kopuz) (EUPL-1.2), which found the way to Apple Music's web
  player. Part of the browser sign-in (`crates/browser-signin`) is adapted from its code; other parts
  once were, and have been written again in a clean room
  ([ADR-0061](docs/adr/0061-the-licence-and-the-code-from-kopuz.md)).
- [Geist](https://vercel.com/font) fonts (SIL Open Font License), [Lucide](https://lucide.dev) icons
  (ISC), the SoundCloud and Apple Music marks from [Simple Icons](https://simpleicons.org) (CC0),
  and the Navidrome logo from [its website](https://github.com/navidrome/website) (Apache-2.0).

Opium is not affiliated with Apple, SoundCloud or Navidrome. Their names and logos belong to their
owners.

## Licence

GPL-3.0-or-later. See [LICENSE](LICENSE).
