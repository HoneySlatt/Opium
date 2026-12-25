# 0057. What a service can do, declared by the service

- Status: Accepted; supersedes in part [0051](0051-what-opium-builds-while-it-waits-for-uwui.md)
  (the design of the shared layer); superseded in part by
  [0100](0100-the-record-of-what-a-service-offers.md) (the declaration's shape)
- Date: 2026-12-13

## Context

`opium_core::Provider` has about thirty methods. Many are optional (favourites, playlists, radio,
lyrics, suggesting less, sharing): a service without one answers an error or an empty result, and
never says beforehand what it offers. The apps decide which buttons and pages to show by matching
on the service's kind: `ProviderKind::` appears 105 times in `app-desktop/src/app.rs`, 120 in
`desktop/src/backend.rs` and 18 in `opium-ffi/src/lib.rs`, besides the Kotlin
([audit of 2026-11-17](../audits/2026-11-17-architecture.md), ARC-2).

So a new service, or a service that gains a feature, means editing every such match on both apps,
and each one missed is a button that fails. The ROADMAP's scenario "A service added" asks that such
a change touch only the new crate, `ProviderKind`, `services` and the interface's list of services.

[ADR-0051](0051-what-opium-builds-while-it-waits-for-uwui.md) set the design of the shared layer as
the last milestone of the wait. It did not name this.

## Decision

**Each service declares what it can do; the apps read that declaration** instead of matching on the
service's kind to decide what to offer. A match on the kind stays only where the kind itself is the
fact: an item's identity, which service plays it.

**The design of the shared layer**, the last milestone of the wait, now covers, as one whole: the
services' lifecycle; who owns and calls off each task; the policies both apps share (retries, a
station's refill, a search's pause); the errors' kinds; and the shape of each service's declaration
of what it can do. Nothing of it is built during the wait but the fence of *Final sign-outs*. The
declaration is built at Stage 5, when the port rewrites the matches anyway.

## Alternatives considered

- **The declaration built now, beside the frozen windows**: it would exist and be tested early, but
  serve nothing before the port, and its shape could change once the shared layer is designed.
- **Nothing planned before Stage 9's services**: no work now, but the port would rewrite the matches
  as they are, and Stage 9 would rework them again.

## Consequences

- The port's interface asks the core what a service offers; the frozen windows keep their matches
  until then.
- A declaration crosses UniFFI to Kotlin: its shape must survive an older build meeting a newer
  service, under the formats' conventions of ADR-0051.

## Validation and reconsideration

The ROADMAP's scenario "A service added (Jellyfin)", traced at Stage 5 and again at Stage 9: the
change touches the new crate, `ProviderKind`, `services` and the list of services, and no match on
what a service can do. Propose another way to the owner if the design finds that capabilities
depend on the account (a subscription, a region) in a way a declaration cannot hold.
