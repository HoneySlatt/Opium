//! Each service's sign-outs, counted, so that a sign-out is final: nothing
//! started before it takes effect after it
//! ([ADR-0058](../../../docs/adr/0058-sign-outs-made-final-by-one-count-per-service.md)).
//!
//! Work notes the sign-ins it starts under (a [`Fence`]). It checks them
//! before each effect: installing a service, writing a token, credentials
//! or a cache, sending a reply, confirming a subscription. The check and the
//! effect run under the same lock as [`SignOuts::sign_out`], so a sign-out
//! never falls between them: an effect either ends before the sign-out or
//! never happens. Both apps share this one count: the desktop's backend and
//! the phone's `opium-ffi`.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

use opium_core::model::ProviderKind;

/// Each service's sign-outs so far, in memory: a restart ends every earlier
/// task, so nothing needs counting across one. Clones share the count.
#[derive(Clone, Default)]
pub struct SignOuts(Arc<Mutex<HashMap<ProviderKind, u64>>>);

impl SignOuts {
    /// How many times `provider` was signed out of so far.
    pub fn count(&self, provider: ProviderKind) -> u64 {
        self.counts().get(&provider).copied().unwrap_or(0)
    }

    /// One more sign-out of `provider`: to call before its sign-in is
    /// deleted. It waits for an effect under way to end; every fence taken
    /// before it then refuses its effects.
    pub fn sign_out(&self, provider: ProviderKind) {
        self.sign_out_and(provider, || ());
    }

    /// [`SignOuts::sign_out`], and `then` run under the same lock: for what
    /// must stop at the same instant, as the service no longer used, so that
    /// no work sees it still there once counted, nor counted before it goes.
    /// `then` must not take a fence: it would wait on itself.
    pub fn sign_out_and(&self, provider: ProviderKind, then: impl FnOnce()) {
        let mut counts = self.counts();
        *counts.entry(provider).or_default() += 1;
        then();
    }

    /// The sign-ins of `providers` as they stand now, for work that starts
    /// now under them. None given: a fence that always holds.
    pub fn fence(&self, providers: &[ProviderKind]) -> Fence {
        let counts = self.counts();
        let since = providers
            .iter()
            .map(|&p| (p, counts.get(&p).copied().unwrap_or(0)))
            .collect();
        Fence {
            sign_outs: self.clone(),
            since,
        }
    }

    /// The sign-in of `provider` as it stood when its count was `count`: for
    /// work that noted the count earlier, across a boundary (the phone's
    /// Kotlin notes it through `opium-ffi`).
    pub fn fence_since(&self, provider: ProviderKind, count: u64) -> Fence {
        Fence {
            sign_outs: self.clone(),
            since: vec![(provider, count)],
        }
    }

    /// The counts, even after a panic under the lock: a count is a plain
    /// number, never left half changed.
    fn counts(&self) -> MutexGuard<'_, HashMap<ProviderKind, u64>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// The sign-ins some work started under: its effects take place only while
/// none of them has been signed out of since.
#[derive(Clone)]
pub struct Fence {
    sign_outs: SignOuts,
    /// Each service's count of sign-outs when the work started.
    since: Vec<(ProviderKind, u64)>,
}

impl Fence {
    /// `effect` run, under the lock that sign-outs take, unless one of the
    /// sign-ins was signed out of since: what it returned, or none.
    ///
    /// `effect` must be short (a file written, a message sent) and must not
    /// sign out, nor take this fence again: the lock is not reentrant, so
    /// either would deadlock.
    pub fn unless_signed_out<T>(&self, effect: impl FnOnce() -> T) -> Option<T> {
        let counts = self.sign_outs.counts();
        let holds = self
            .since
            .iter()
            .all(|(p, since)| counts.get(p).copied().unwrap_or(0) == *since);
        holds.then(effect)
    }

    /// Whether none of its sign-ins has been signed out of yet. It may
    /// change as soon as it is read: an effect goes through
    /// [`Fence::unless_signed_out`].
    pub fn holds(&self) -> bool {
        self.unless_signed_out(|| ()).is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const APPLE: ProviderKind = ProviderKind::AppleMusic;
    const SOUNDCLOUD: ProviderKind = ProviderKind::SoundCloud;

    #[test]
    fn an_effect_takes_place_until_a_sign_out_and_never_after() {
        let sign_outs = SignOuts::default();
        let fence = sign_outs.fence(&[APPLE]);
        assert_eq!(fence.unless_signed_out(|| 1), Some(1));
        sign_outs.sign_out(APPLE);
        assert_eq!(fence.unless_signed_out(|| 2), None);
        assert!(!fence.holds());
        // Work started after the sign-out, under the sign-in made since.
        assert!(sign_outs.fence(&[APPLE]).holds());
    }

    #[test]
    fn a_count_noted_earlier_fences_as_one_taken_then() {
        let sign_outs = SignOuts::default();
        let noted = sign_outs.count(APPLE);
        sign_outs.sign_out(APPLE);
        assert!(!sign_outs.fence_since(APPLE, noted).holds());
        assert!(sign_outs.fence_since(APPLE, sign_outs.count(APPLE)).holds());
    }

    #[test]
    fn another_services_sign_out_leaves_a_fence_alone() {
        let sign_outs = SignOuts::default();
        let fence = sign_outs.fence(&[APPLE]);
        sign_outs.sign_out(SOUNDCLOUD);
        assert!(fence.holds());
    }

    #[test]
    fn a_fence_on_several_services_falls_with_any_of_them() {
        let sign_outs = SignOuts::default();
        let fence = sign_outs.fence(&[APPLE, SOUNDCLOUD]);
        sign_outs.sign_out(SOUNDCLOUD);
        assert!(!fence.holds());
        assert!(sign_outs.fence(&[]).holds(), "a fence on none always holds");
    }

    #[test]
    fn a_sign_out_waits_for_an_effect_under_way_to_end() {
        let sign_outs = SignOuts::default();
        let fence = sign_outs.fence(&[APPLE]);
        let (started, start) = std::sync::mpsc::channel();
        let (ended, end) = std::sync::mpsc::channel();
        let written = Arc::new(Mutex::new(false));
        let effect = {
            let written = written.clone();
            std::thread::spawn(move || {
                fence.unless_signed_out(|| {
                    started.send(()).unwrap();
                    end.recv().unwrap();
                    *written.lock().unwrap() = true;
                })
            })
        };
        start.recv().unwrap();
        let signing_out = {
            let sign_outs = sign_outs.clone();
            let written = written.clone();
            std::thread::spawn(move || {
                sign_outs.sign_out(APPLE);
                // What the sign-out deletes next is already written whole.
                *written.lock().unwrap()
            })
        };
        ended.send(()).unwrap();
        assert_eq!(effect.join().unwrap(), Some(()));
        assert!(
            signing_out.join().unwrap(),
            "the sign-out came after the write"
        );
        assert_eq!(sign_outs.count(APPLE), 1);
    }
}
