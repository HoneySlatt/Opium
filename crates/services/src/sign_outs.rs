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

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use opium_core::model::ProviderKind;

/// Each service's sign-outs so far, in memory: a restart ends every earlier
/// task, so nothing needs counting across one. Clones share the count.
#[derive(Clone, Default)]
pub struct SignOuts(Arc<Counts>);

#[derive(Default)]
struct Counts {
    /// Held by a sign-out and by every effect a fence lets through.
    lock: Mutex<()>,
    /// Each service's count, by [`slot`]: raised under `lock`, read without
    /// it, so that noting a count never waits on a write under way.
    by_service: [AtomicU64; 5],
}

/// Where `provider`'s count is kept.
fn slot(provider: ProviderKind) -> usize {
    match provider {
        ProviderKind::AppleMusic => 0,
        ProviderKind::SoundCloud => 1,
        ProviderKind::Navidrome => 2,
        ProviderKind::Local => 3,
        ProviderKind::Opium => 4,
    }
}

impl SignOuts {
    /// How many times `provider` was signed out of so far. Never waits: a
    /// sign-out under way may not be counted yet, which a fence's check,
    /// made under the lock, sees.
    pub fn count(&self, provider: ProviderKind) -> u64 {
        self.0.by_service[slot(provider)].load(Ordering::SeqCst)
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
        let _held = self.lock();
        self.0.by_service[slot(provider)].fetch_add(1, Ordering::SeqCst);
        then();
    }

    /// The sign-ins of `providers` as they stand now, for work that starts
    /// now under them. None given: a fence that always holds.
    pub fn fence(&self, providers: &[ProviderKind]) -> Fence {
        Fence {
            sign_outs: self.clone(),
            since: providers.iter().map(|&p| (p, self.count(p))).collect(),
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

    /// The lock, even after a panic under it: it guards no data, only the
    /// order of sign-outs and effects.
    fn lock(&self) -> MutexGuard<'_, ()> {
        self.0.lock.lock().unwrap_or_else(|e| e.into_inner())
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
    /// `effect` must be short (a file renamed, a message sent): a sign-out,
    /// and every other effect, waits for it. It must not sign out, nor take
    /// a fence again: the lock is not reentrant, so either would deadlock.
    pub fn unless_signed_out<T>(&self, effect: impl FnOnce() -> T) -> Option<T> {
        let _held = self.sign_outs.lock();
        let holds = self
            .since
            .iter()
            .all(|&(p, since)| self.sign_outs.count(p) == since);
        holds.then(effect)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const APPLE: ProviderKind = ProviderKind::AppleMusic;
    const SOUNDCLOUD: ProviderKind = ProviderKind::SoundCloud;

    fn holds(fence: &Fence) -> bool {
        fence.unless_signed_out(|| ()).is_some()
    }

    #[test]
    fn an_effect_takes_place_until_a_sign_out_and_never_after() {
        let sign_outs = SignOuts::default();
        let fence = sign_outs.fence(&[APPLE]);
        assert_eq!(fence.unless_signed_out(|| 1), Some(1));
        sign_outs.sign_out(APPLE);
        assert_eq!(fence.unless_signed_out(|| 2), None);
        assert!(!holds(&fence));
        // Work started after the sign-out, under the sign-in made since.
        assert!(holds(&sign_outs.fence(&[APPLE])));
    }

    #[test]
    fn a_count_noted_earlier_fences_as_one_taken_then() {
        let sign_outs = SignOuts::default();
        let noted = sign_outs.count(APPLE);
        sign_outs.sign_out(APPLE);
        assert!(!holds(&sign_outs.fence_since(APPLE, noted)));
        assert!(holds(&sign_outs.fence_since(APPLE, sign_outs.count(APPLE))));
    }

    #[test]
    fn another_services_sign_out_leaves_a_fence_alone() {
        let sign_outs = SignOuts::default();
        let fence = sign_outs.fence(&[APPLE]);
        sign_outs.sign_out(SOUNDCLOUD);
        assert!(holds(&fence));
    }

    #[test]
    fn a_fence_on_several_services_falls_with_any_of_them() {
        let sign_outs = SignOuts::default();
        let fence = sign_outs.fence(&[APPLE, SOUNDCLOUD]);
        sign_outs.sign_out(SOUNDCLOUD);
        assert!(!holds(&fence));
        assert!(holds(&sign_outs.fence(&[])), "a fence on none always holds");
    }

    /// A sign-out that comes while an effect runs waits for it: counted
    /// only once the effect has ended, and never before, which a count read
    /// meanwhile (without the lock) shows.
    #[test]
    fn a_sign_out_waits_for_an_effect_under_way_to_end() {
        let sign_outs = SignOuts::default();
        let fence = sign_outs.fence(&[APPLE]);
        let mut signing_out = None;
        let counted_meanwhile = fence.unless_signed_out(|| {
            let other = sign_outs.clone();
            signing_out = Some(std::thread::spawn(move || other.sign_out(APPLE)));
            // Time for a sign-out that skipped the lock to have counted.
            std::thread::sleep(std::time::Duration::from_millis(200));
            sign_outs.count(APPLE)
        });
        signing_out.unwrap().join().unwrap();
        assert_eq!(counted_meanwhile, Some(0), "counted while the effect ran");
        assert_eq!(sign_outs.count(APPLE), 1);
        assert!(!holds(&fence));
    }

    #[test]
    fn noting_a_count_never_waits_on_an_effect() {
        let sign_outs = SignOuts::default();
        let fence = sign_outs.fence(&[APPLE]);
        let noted = fence.unless_signed_out(|| {
            let other = sign_outs.clone();
            std::thread::spawn(move || other.count(APPLE))
                .join()
                .unwrap()
        });
        assert_eq!(noted, Some(0));
    }
}
