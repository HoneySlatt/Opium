# 0094. Today's behaviour recorded before the port

- Status: Accepted
- Date: 2026-12-25

## Context

The port to uwui replaces the two layers the windows talk to: `Request` and `Reply` of
`desktop::backend` on the computer, `Session` of `opium-ffi` on the phone. What they do was hardly
tested: the loop of `desktop::backend::run`, about 1,170 lines, had tests of a few of its pieces and of
the sign-outs ([architecture audit](../audits/2026-11-17-architecture.md), ARC-1). A new layer written
from the code alone would lose behaviour nobody listed.

[ADR-0086](0086-the-five-milestones-left-built-while-opium-waits.md) asks for tests of both boundaries, to be passed
again by the new layer. That needs services which answer without the network, and tests that name nothing
of the code the port deletes.

## Decision

**The fake services are small servers on the machine, and Opium's own code talks to them.** The crate
`fake-services` holds a fake Apple Music, a fake SoundCloud and a fake Navidrome, each with its songs, its
account, and what a test asks of it: to hold an answer, to fail, to go out of reach. It also holds a fake
browser for the sign-ins. Everything between the boundary and the socket is the app's real code.

**The services' addresses, the CDM, the downloads' key and Opium Connect's network are replaced only under
a `fake` feature**, in `apple-music`, `soundcloud`, `widevine`, `downloads` and `connect`. Only the tests'
`[dev-dependencies]` turn it on, so no program built has it; `scripts/check.sh` proves so for both apps.
SoundCloud's addresses are replaced last, once the app has decided which gets a token; Apple Music's
as it connects, so that no scenario sees its token go with a song's file, which only an `https` address gets.

**A scenario says what the user does and what they must then see, in the app's words**: sign in to
Navidrome, open the library, see these songs. One small piece a boundary, its *app* (`tests/parity/app.rs`),
turns those words into the messages of today. The port rewrites that piece and keeps the scenarios. The two
boundaries have a list of scenarios each: they do not do the same work, as the phone's Kotlin does part of
what the desktop's backend does.

**A scenario runs in a process and folders of its own**, as the folders come from the environment. It waits
for what it expects, up to a limit, never for a fixed time.

**A known defect is not recorded as the reference.** No scenario requires it, and
[what the new layer must do better](../parity.md#what-the-new-layer-must-do-better) lists it. A defect found
while recording goes to the owner: kept, fixed, or listed there.

## Alternatives considered

- **Fake services in place of the `Provider` trait's**: less to write, and the backend holds `AppleMusic`,
  `SoundCloud` and `Navidrome` themselves, not the trait. It would mean changing the code to be recorded,
  and would leave out the clients' own part: tokens renewed, pages followed.
- **Answers recorded from the real services**: closer to them, but they hold the owner's account, go stale,
  and need an account to be made again.
- **Tests written on `Request` and `Reply` directly**: shorter today, and all to be written again at the
  port, by someone who would then read the behaviour from the code being deleted.
- **One list of scenarios for both boundaries**: the phone's would then test a copy of Kotlin's work
  written in Rust for the test.
- **The defects recorded as they are**: the new layer would have to reproduce them.
- **HTTPS with a certificate of the tests' own**: no replaced address, and a certificate authority to
  slip into three HTTP clients, a server that speaks TLS, and a new dependency.

## Consequences

- Five crates hold a `fake` feature, a few lines each but for the fake CDM, that must stay out of what is shipped.
- The fake services say what Opium expects of the services, not what these do: a scenario never makes a
  service's behaviour "verified".
- A change of behaviour changes a scenario, in the same commit, until the port.
- Kotlin's own part (`Core.kt`, the vault, MediaDrm) is not recorded: it needs Android's classes.

## Validation and reconsideration

The app was broken on purpose, one behaviour at a time, and each break was seen by a scenario
([the list](../measurements.md#what-the-scenarios-notice-parity-tests-2026-12-25)); what they cover, and what
they leave out, is in [the parity tests](../parity.md). A scenario that the new layer can only pass by
copying the old one's internals is badly written: it is changed, and the reason noted there. If the real
services move away from the fakes, the fakes follow what the clients then expect.
