# 0058. Sign-outs made final by one count per service

- Status: Superseded by [0096](0096-an-account-ends-at-its-sign-out.md)
- Date: 2026-12-13

## Context

A sign-out must be final: nothing started before it may take effect after it, on either app. That
covers a connect, a sign-in, a token, credential or cache write, a reply, and a subscription
confirmation. The [architecture audit of 2026-11-17](../audits/2026-11-17-architecture.md) found
that this is not so:

- **The desktop** counts each service's sign-outs (`SignOuts` in `desktop::backend`). A connect, or
  a token renewal, that started before a sign-out is dropped. Other work is not checked: library
  loads write the cache and reply after the sign-out, a browser sign-in writes its token, and
  `Request::Reconnect` clears the sign-out's mark (SEC-2).
- **The phone** has no such check. `Session::disconnect` only empties the service's slot. A connect
  that ends after `Core.signOut` installs the account again, writes Navidrome's credentials back
  into the vault that `signOut` emptied, and confirms the downloads' subscription for an account the
  user has left (SEC-1). The library loads write the lists of a forgotten service again (SEC-3).
  `Downloads.kt` keeps a counter of its own, but it misses a confirmation asked after the sign-out.
- **On the phone, Kotlin writes the secrets**, in its vault (the Android Keystore), while Rust
  installs the services. A Kotlin cancellation never stops the work in Rust (SEC-6).

[ADR-0051](0051-what-opium-builds-while-it-waits-for-uwui.md) asks for one fence shared by both
apps, built before the shared layer is designed. That design adopts it or replaces it
([ADR-0057](0057-what-a-service-can-do-declared-by-the-service.md)).

## Decision

**Each service has a count of its sign-outs, raised at each sign-out.** Work notes the count when it
starts. Before any effect, it checks that the count has not moved. An effect is installing the
service, writing a token, credentials or the cache, sending a reply, or confirming a subscription.
A write runs under the count's lock, which the sign-out also takes, so that a sign-out cannot fall
between the check and the write. Work started before a sign-out may run to its end, but nothing it
does takes effect.

**Only a sign-out raises the count.** Turning a service off does not. A SoundCloud token renewed
while the service is off must still be kept: SoundCloud may already have revoked the token it
replaced, so dropping the new one would sign the user out.

**Work the apps already track is also called off at a sign-out**: the library loads on both apps.
Calling off every task of a service needs every task tracked; that belongs to the design of the
shared layer.

**There is one count, in Rust, in the `services` crate**, used by `desktop::backend` and
`opium-ffi`. On the phone, Kotlin notes the count through `Session` when a connect or a sign-in
starts. It writes the vault through a call that Rust runs under the count's lock. The downloads'
confirmation checks the same count, and `Downloads.kt`'s own counter goes. A Kotlin callback run
under that lock never calls back into `Session`.

## Alternatives considered

- **The count alone, nothing called off**: the same guarantee and less code, but a library load
  goes on over the network until it ends, after the user has left the account.
- **Every task of a service called off at its sign-out**: the work stops too. But every task must
  first be tracked, which is the shared layer's work. A Kotlin cancellation does not reach Rust
  (SEC-6). A write already under way escapes a cancellation, so a count is needed anyway.
- **A count on each side of the phone's boundary**: Kotlin would keep its own count and lock for
  the vault, and no Kotlin callback would run under a Rust lock. But two counts can disagree. That
  is the duplication ARC-1 describes, and `Downloads.kt`'s counter already misses a confirmation.

## Consequences

- One rule, checked at a few places: where a service is installed, where a reply is sent, and
  under the lock of each write. A new kind of work that skips the check is a bug a test can show.
- Work can outlive a sign-out by a few seconds. It uses the network and the processor without
  effect.
- The count's lock is held during a write, a vault write included. Writes are small and rare, so
  the wait is short. The Kotlin callback that runs under it must never call `Session`, or it would
  deadlock.
- The count lives in memory only. A restart ends all earlier work, so nothing needs to be kept
  across it.
- The shared layer's design adopts this count or replaces it, and says so.

## Validation and reconsideration

Tests with a fake service held during a sign-out, on both apps: no reply, no file, no token, no
confirmation after it. The desktop's tests drive `backend::run`; the phone's drive `opium-ffi`'s
`Session` and Kotlin's `Core` on the JVM. Reconsidered when the shared layer is designed, or if a
write is found that cannot run under the lock.
