# 0061. GPL-3.0-or-later, and the code from Kopuz

- Status: Accepted; supersedes [0001](0001-gpl-3-0-or-later.md),
  [0030](0030-the-kopuz-code-rewritten-in-a-clean-room.md),
  [0032](0032-the-gpl-kept-and-kopuzs-code-still-written-again.md) and
  [0033](0033-the-browser-sign-ins-pipe-kept-as-adapted-from-kopuz.md)
- Date: 2026-12-24

## Context

This ADR states whole, and unchanged, what four ADRs decided between 2026-10-29 and 2026-11-06.

Opium reaches Apple Music the way another open-source player, Kopuz
(<https://github.com/Kopuz-org/kopuz>, EUPL-1.2), does: its requests to Apple's web player and its
way of driving a browser's Widevine CDM were the starting point of `apple-music`, `cenc` and
`widevine`. The GPL was chosen because it lets that code in, through the EUPL's compatibility clause.

The [licence audit of 2026-11-05](../audits/2026-11-05-licence.md) measured what came from Kopuz
(most of the C++ shim, over half of `widevine`'s Rust, half of `cenc/src/fmp4.rs`, 5 to 12 % of four
files of `apple-music`) and what that code did badly: hangs, crashes and samples left encrypted on
odd files, a guessed IV size, timers fired in a loop, a failed start of the CDM taken for a success.

The owner first meant to move Opium to MIT OR Apache-2.0, as uwui and SlimeEngine did, which needed
that code gone; then kept the GPL on 2026-11-06, and had the code written again all the same.

Copyright protects code as written, not the requests, formats and protocols it carries out: code
written again without Kopuz's structure, order or names owes it nothing. This is the owner's
reading, not legal advice.

## Decision

**The workspace is licensed GPL-3.0-or-later**, set once in the root `Cargo.toml`
(`[workspace.package] license`) and in `LICENSE`, since the first commit.

**The code adapted from Kopuz is written again in a clean room**, by an agent that never read Kopuz nor
the adapted code, from specifications that describe behaviour only
([`docs/specs/`](../specs/README.md)): `cenc`'s `fmp4.rs`, all of `widevine`, and the identified items
of `apple-music`. Done in M1.10 to M1.12. The method, in [the specifications'
README](../specs/README.md), holds for any later rewrite:

- the clean side reads an allow-list, exported without history;
- the call sites are renamed beforehand;
- the questions and answers are written down;
- the new code is compared token by token with Kopuz and with the adapted files, read by hand above
  50 raw or 30 normalised tokens;
- the brief, the tool calls and the comparison are kept as evidence;
- the adapted files and their notices are deleted once their replacement passes.

**One part stays adapted from Kopuz, and says so**: `DevTools` in `crates/browser-signin/src/lib.rs`,
under 100 lines, which starts the sign-in browser with `--remote-debugging-pipe` and calls it. It
follows Kopuz's `daemon/server/src/cookies/cdp.rs` at `a58c385`; M1.13's
[comparison of the whole tree](../audits/2026-11-06-kopuz-whole-tree.md) found it. It is used under
the GPL through the EUPL-1.2's compatibility clause, which lists the GPL-3.0. The crate's
documentation gives Kopuz's revision, file, copyright and licence; both apps' about screens and the
README name it. A file that adapts Kopuz's code says so at its top: the project, the
revision, the path it came from, its copyright and its licence.

**Kopuz stays credited for the facts it found** about Apple's service, which are not code.

## Alternatives considered

- **MIT OR Apache-2.0**: code would move freely between Opium, uwui and SlimeEngine, but Opium's
  could be taken into closed software, and the copyleft would be lost.
- **Apache-2.0 alone**: one licence and a patent grant, but code that could not go into uwui or
  SlimeEngine as it is, incompatible with GPL-2.0-only projects, and a grant that covers only the
  contributors' patents.
- **EUPL-1.2**: possible, but less known, and its clause already lets the code live under the GPL.
- **The derived files under MPL-2.0**, which the EUPL's appendix lists: nothing written again, but
  part of Opium under another copyleft, and nothing better.
- **Keeping all of Kopuz's code, or stopping the rewrite half-way**, since the GPL accepts it: less
  work, but code resting on a debated clause, Kopuz's weaknesses kept, and no free choice of licence
  later.
- **A plain rewrite by the side that read Kopuz**: cheaper, but its author knows the old structure,
  and only the comparison would show the new code owes nothing to it.
- **Asking Kopuz's authors to relicense**: a public step, every contributor to agree, and no better
  code.
- **`DevTools` written again too**: nothing of Kopuz's left, at the cost of one more round for under
  100 lines whose behaviour Chromium fixes.

## Consequences

- Any dependency or copied code must be compatible with GPL-3.0; a dependency's licence is part of
  asking to add it (AGENTS.md).
- uwui, under MIT OR Apache-2.0, can be used by Opium. Code goes from uwui into Opium; from Opium
  into uwui only when the owner relicenses it.
- While the owner is its sole author, Opium can still take another licence, once `DevTools` is written
  again: until then it rests on the EUPL's debated clause for those lines. Once others have
  contributed, each contributor's consent is needed
  ([ADR-0050](0050-contributions-under-githubs-terms-alone.md)). The clean room stays possible at any
  time.
- The phone's core holds `browser-signin` too, through `apple-music`, though the phone signs in
  through a WebView: its about screen says the same as the desktop's.
- The versions before M1.13, and the public history, hold the code adapted from Kopuz, used under the
  GPL through the EUPL's clause.
- A rewrite may still carry what a model remembers of public code: the comparison catches it.
  Behaviour rewritten is verified again with the owner against the real service.
- What is bundled under other licences ships with its texts: Geist (SIL OFL 1.1) and Lucide (ISC),
  in `crates/app-desktop/assets/` and `android/app/src/main/assets/licenses/`. A full list of the
  third-party licences does not exist yet (ROADMAP, Stage 2).
- Google's Widevine CDM is never shipped: it is the user's browser's
  ([ADR-0063](0063-the-widevine-cdm-borrowed-and-driven-from-one-thread.md)).
