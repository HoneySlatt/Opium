# 0071. Themes that choose a variant of each component, and the interface on uwui

- Status: Accepted; supersedes [0011](0011-themes-as-toml-files-of-component-variants.md),
  [0034](0034-what-opium-is-to-become.md) and
  [0037](0037-uwuis-decisions-of-2026-11-07-taken-into-opium.md)
- Date: 2026-12-24

## Context

This ADR states whole, and unchanged, what three ADRs decided between 2026-10-31 and 2026-11-07 about
how Opium looks.

The first window had one look, Apple Music's, recoloured by the user's desktop theme switch, Amane,
through the `theme.toml` it writes in Opium's config folder. The owner wanted drastically different
looks beside it, a Spotify one first, without forking the interface, and the same looks on the phone. A
look is more than colours: Spotify's has its library in a sidebar, search in the top bar, a docked
player bar and a Now Playing panel, where Apple Music's has none of them in the same place.

uwui's core ships one sober look. Glass, Material 3 Expressive and Pro become its official themes, each
a crate of its own; the glass material is an effect of its core. It also asks for a fifth *screen of
reference*, rich in effects, to be judged on: SlimeEngine's ADR-0213 proposed Opium's song playing "in
Opium's Glass theme", which does not exist.

## Decision

**A theme is a TOML file** (`opium_core::theme`): a `name`, a `[layout]` table of the choices both apps
make (header, rows, cards, favourite, headings, motion), `[layout.desktop]` and `[layout.mobile]` for
each app's own (on the desktop: window, sidebar, top bar, player bar, panel, lyrics, glow, Now Playing;
on the phone: tabs, mini player, Now Playing, search, library), and `[colors]`, with `[colors.light]`
for a theme that has light colours too.

**Each choice names a variant of a component, not a colour**: the apps draw a different component for
each value. Whatever a file leaves out is Stock's. A malformed colour, an unknown key or an unknown
choice rejects the file and says why (`deny_unknown_fields`).

**Three themes are built in** (`crates/opium-core/assets/themes/`):

- **Stock**: Apple Music's look, Carbonfox's black with Apple Music's pink; it gains glass on uwui,
  through uwui's core's material;
- **Spotify**, renamed before a public release, its look kept;
- **M3E**: Material 3 Expressive, with a fixed violet tonal scheme.

**On uwui, Opium keeps these themes, built from uwui's components.** M3E takes every generic
component's look from uwui's Material 3 Expressive crate, on both apps. What is proper to a music
player, the player bar, the wave of progress and the composition of Opium's pages, stays in Opium under
the GPL, built on that crate. The generic part of today's M3E goes to uwui under MIT OR Apache-2.0,
which the owner, holding its rights, may give. Stock and Spotify stay Opium's.

**The user's own themes** are files in the config folder's `themes/`, read again as they change; the
phone imports them, and the desktop shares its own with the paired phone over Opium Connect. Whether
they are written in Opium's TOML or uwui's format is decided at Stage 5. No theme editor, no gallery of
users' themes.

**Colours come from the theme or from Amane**, a setting apart from the theme, so that a theme's layout
can be worn in the desktop's colours. The colour roles are named after Amane's keys (`base`, `mantle`,
`surface0`…, `accent`), plus the phone's own roles and Material's tonal roles. High contrast is uwui's
theme, chosen when the system asks ([ADR-0068](0068-what-opium-is-to-become.md)).

**The desktop and the phone keep two interfaces**, both on uwui, over the same Rust core. What counts
most: the cover flying from one screen to the next, gestures that drive animations and interrupt them
without a jump, glass materials, haptics on the phone. On the desktop, a mini-player and an icon in the
system's tray come at Stage 6.

**When state changes while the user looks** (a library syncing, another device editing the queue,
search results arriving service by service), from Stage 5, on uwui, the screen changes in place, animated,
what the user looks at and the selection kept.

**At start, Opium returns where the user was**: besides the song, its position and the panels, which
come back today, the page, the scroll, the selection and the window's size.

**uwui's fifth screen of reference is Opium's song playing, in Stock, with glass.** For that screen
alone, glass, the cover flying to it from the screen before, and the transitions on springs come at
Stage 5. The rest of this motion, the gestures, glass, haptics and the full return at start come at
Stage 6.

## Alternatives considered

- **A hard-coded look per theme in the code**: each new look a fork of the interface, and none of them
  the user's to make. **Colours only**: Spotify's layout cannot be reached by recolouring Apple Music's.
- **One interface for the desktop and the phone**, adapting to size and input: a function written once,
  but each screen thought for both.
- **The fifth screen with its effects kept for Stage 6**: Stage 5 stays small, but uwui's first glass is
  judged without its real client. **Another program as the fifth screen**: uwui without a real program
  to judge glass on. **A Glass theme of Opium's own**: a fourth theme to keep.
- **All of M3E in uwui, the player's parts included**: components in uwui that no other program needs.
  **Opium's M3E kept apart**: two M3Es that drift.
- **A theme editor, a couch mode**: weighed against their cost and left out.

## Consequences

- Every component exists in as many variants as the themes ask, on both platforms: a change to a page
  is checked in each theme.
- The theme format is shared by both apps and parsed once, in Rust. uwui must let a theme choose a
  variant of each component ([`ui-framework-needs.md`](../ui-framework-needs.md)).
- The M3E crate's calendar is uwui's; until it exists, Opium's `m3e.toml` stays as it is.
- SlimeEngine records the choice of the fifth screen, and names Stock.
