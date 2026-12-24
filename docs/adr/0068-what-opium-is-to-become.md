# 0068. What Opium is to become

- Status: Accepted; supersedes [0034](0034-what-opium-is-to-become.md),
  [0037](0037-uwuis-decisions-of-2026-11-07-taken-into-opium.md) and
  [0038](0038-opium-measured-against-the-market.md)
- Date: 2026-12-24

## Context

On 2026-11-06 the owner answered, theme by theme, what Opium must become in the end: for whom, on
what, doing what. Two later sessions changed parts of it: uwui's decisions on 2026-11-07, a survey of
the market on 2026-11-08. Those three ADRs touched a dozen subjects that had ADRs of their own.

This ADR states whole, and unchanged, the direction that has no other home: the public, the
platforms, the pieces, the order. Each other subject is in its own ADR:

| Subject | ADR |
|---|---|
| The quality bar | [0067](0067-the-quality-bar.md) |
| Discovery, the library, notes around the music | [0069](0069-discovery-the-library-and-notes.md) |
| The sound and its treatments | [0070](0070-the-sound-unchanged-by-default.md) |
| Themes and the interface | [0071](0071-themes-and-the-interface.md) |
| Users' agents and the `opium` command | [0072](0072-actions-for-users-agents-and-the-opium-command.md) |
| The services | [0073](0073-the-services-and-their-sources.md) |
| Lyrics | [0074](0074-the-lyrics.md) |
| The phone, Android Auto, the watch | [0075](0075-the-android-app.md) |
| Opium Connect | [0076](0076-opium-connect-at-home-and-away.md) |
| Secrets | [0078](0078-secrets-and-what-is-kept-on-disk.md) |
| The shared state, every play kept | [0079](0079-the-shared-state-merged-and-sent-in-parts.md) |
| Downloads and the offline mode | [0080](0080-downloads-sealed-for-thirty-days.md) |

## Decision

**Who it is for.** The general public: made first for its owner, built so that anyone can install and
understand it. It plays music only: no podcasts, audiobooks or internet radio stations; the services'
own stations and Apple Music's live radio stay. One person per installation, no profiles. Opium has no
account of its own, ever: only the services' accounts and the devices paired together. It serves four
ways of listening equally: albums from start to finish, discovery, playlists in the background, and
lyrics.

**Platforms.**

- **Linux and Windows**, then **macOS after uwui's 1.0**, at Stage 10. The owner's virtual machine is
  enough to check macOS; the documentation says that Apple's chips are not checked until a Mac with
  them has been. A spike of the CDM's host verification there comes first. Opium writes for macOS what
  uwui does not cover: the sound through Core Audio, the CDM's host, the tokens in the Keychain, the
  single instance.
- **Android** ([ADR-0075](0075-the-android-app.md)). **iOS is not planned but kept possible**, its core
  portable: on an iPhone, Apple Music would go through MusicKit, Apple's own route.
- **A player without a screen**, on a Raspberry Pi, plays in a room and is driven by the other devices.
  It is a program of its own on the same core, `opium-headless`, without uwui, and serves nothing.
- Tablets and the web are not planned.

**Privacy.** No telemetry, not even anonymous: nothing about the app's use is sent anywhere, and a
crash report stays on the machine, attached by hand. Opium asks for the fewest rights: the desktop's
portals, Flatpak's sandbox, no superfluous Android permission.

**Accessibility and language.** WCAG 2.2 at level AA, checked. One high-contrast theme, uwui's, chosen
when the system asks. Every shortcut remappable, with chords, and a palette of commands. No global
shortcuts beyond the media keys. The text is made ready for translation from the move to uwui; English
and French on the desktop at the first public release, on the phone at Stage 3, other languages after.

**Distribution and updates.** On Linux, Flathub and Nix; on Android, a signed APK on GitHub, which
Obtainium can watch. On Linux and Android, Opium never looks for updates itself. On Windows and macOS,
the app updates itself. The name Opium is kept, checked against the chosen stores' rules before the
first release.

**Extensions.** Themes stay the only extension until after 1.0, when uwui's isolated WebAssembly
extensions are weighed. Connect, synchronisation and sealed downloads stay in Opium until a second
program needs them. Discord may show the song playing, turned on by the user.

**Around the system.** On the phone, a home-screen widget and a tile in the quick settings, beside the
sharing of a song's link that it has today. On the desktop, files dropped on the window under Wayland
too (opening them already works), a notification when the song changes (off by default), a start with
the session. No deep links (`opium://` addresses).

**Native or optional.** *Native* means always built, perhaps off by default; *optional* means a piece a
build can leave out whole.

- **Optional, built by default**: Apple Music, SoundCloud, Navidrome, Jellyfin, Plex and the Widevine
  layer. A public build without DRM, or without a service that breaks, needs no change elsewhere.
- **Optional, off by default when built**, seven pieces: ListenBrainz, Last.fm, MusicBrainz with the
  Cover Art Archive, Wikipedia with Wikidata, Discord, the lyrics sites besides LRCLIB, and UPnP.
- **Native**: everything else. The device's files, LRCLIB, Opium Connect with iroh's relays, the queue,
  the timer, the shuffle, the sound's three treatments, the signal path, bit-perfect USB, the smart
  playlists, the statistics, the favourites, the tags, the export, resuming and handing over, the
  guest, translation, accessibility, the shortcuts and the palette, the mini-player, the tray, the
  notification when the song changes, the widget, the actions for users' agents and the `opium`
  command. Of these, the three treatments, bit-perfect USB, the guest and that notification are off by
  default, and nothing answers an agent before the user has accepted it.

These lists are the whole of the optional pieces.

**Order.** After Stage 1 comes the move to uwui
([ADR-0066](0066-opium-moves-to-uwui-before-anything-else.md)). The first public release, 0.1.0, is then
today's Opium with its desktop on uwui, clean, translated into French and accessible, with Stage 2's
decisions; the phone, still on Compose, gets French with uwui at Stage 3. New functions come after,
release by release: after the phone on uwui, listening first (with a spike of Widevine on Windows
already in Stage 2), then Windows, then the library, then Connect with the player without a screen, then
Jellyfin and Plex, then macOS.

Of the new needs, only those the quality bar asks of 0.1.0 belong to the move to uwui, and so to the
end of uwui's first stage: WCAG 2.2 AA with the high-contrast theme, the translation, remappable
shortcuts, and lists of 100,000 rows changed in place. With them come the effects of uwui's fifth
screen of reference ([ADR-0071](0071-themes-and-the-interface.md)) and the actions declared
([ADR-0072](0072-actions-for-users-agents-and-the-opium-command.md)).

**What was left open** is decided when it becomes necessary, and listed in the
[ROADMAP](../ROADMAP.md#open).

## Alternatives considered

- **Opium for its owner first, open to others like them, or for the owner and close friends alone**:
  fewer duties of support, translation and safety towards strangers, and the DRM question stays small.
  The owner chose the general public.
- **An account of Opium's**: backups without a device switched on, but a server to host and personal
  data to keep.
- **Telemetry, anonymous and opt-in**: real reports, but a server and a privacy policy.
- **Profiles, podcasts, radio stations, a couch mode**: each weighed against its cost and left out.
- **Every piece native**: one build to test, but no public build without DRM without changing code.
- **The player without a screen as a mode of Opium**: one program, but it would carry the whole
  interface onto a Pi.
- **Windows right after the phone, or after everything**: the public of Windows sooner, or a perfect
  Linux first; the owner put it after the listening, with its risk known early.
- **macOS kept eventual until a Mac with Apple's chips**: no unchecked promise, and Opium without macOS
  while uwui supports it. **macOS with Windows, at Stage 4**: the Mac's public sooner, Stage 4 larger
  and tied to uwui's calendar.

## Consequences

- Each optional piece becomes a Cargo feature, and CI builds the combinations that ship.
- Six new outside services are accepted, each off by default: ListenBrainz, Last.fm, MusicBrainz, the Cover
  Art Archive, Wikimedia's and Discord. Jellyfin and Plex are servers the user chooses; UPnP speaks to
  devices on the local network.
- The public target raises the weight of Stage 2's DRM decision, of the name, and of the stores' rules.
- [`ui-framework-needs.md`](../ui-framework-needs.md) lists what these needs ask of uwui. The owner
  carries it to SlimeEngine; this repository touches neither SlimeEngine's nor uwui's.
