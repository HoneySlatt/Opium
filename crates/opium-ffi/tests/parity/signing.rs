//! Signing in and out.

use fake_services::scenario;
use fake_services::scenario::holds;
use fake_services::{AppleMusic, Navidrome, SoundCloud};

use crate::app::{Opium, Service, Why, soundcloud_sign_in};
use crate::services::*;

#[test]
fn a_sign_in_connects_and_the_kept_one_connects_again() {
    let Some(world) = scenario!() else { return };
    let (_apple, _soundcloud) = (apple(anas_apple()), soundcloud(anas_soundcloud()));
    let navidrome = navidrome(anas_navidrome());
    let opium = Opium::open(&world);
    // Apple says the account's country, the others the user's name.
    assert_eq!(opium.sign_in_to_apple("ana-token"), Ok("zz".into()));
    assert_eq!(opium.sign_in_to_soundcloud("ana"), Ok("ana".into()));
    let signed_in = opium.sign_in_to_navidrome(&navidrome.url(), "ana");
    assert_eq!(signed_in, Ok("ana".into()));
    assert!(
        !holds(world.dir(), "made-up password"),
        "the password was kept"
    );
    opium.close();

    let opium = Opium::open(&world);
    assert_eq!(opium.connect(APPLE), Ok("zz".into()));
    assert_eq!(opium.connect(SOUNDCLOUD), Ok("ana".into()));
    assert_eq!(opium.connect(NAVIDROME), Ok("ana".into()));
}

#[test]
fn a_sign_in_that_fails_says_whether_the_service_refused_it_or_wasnt_reached() {
    let Some(world) = scenario!() else { return };
    let (apple, soundcloud) = (apple(anas_apple()), soundcloud(anas_soundcloud()));
    let navidrome = navidrome(anas_navidrome());
    let opium = Opium::open(&world);
    assert_eq!(opium.sign_in_to_apple("nobody"), Err(Why::NotSignedIn));
    assert_eq!(opium.sign_in_to_soundcloud("nobody"), Err(Why::NotSignedIn));
    // What it says of a wrong password is a defect (`docs/parity.md`): only that it isn't "not reached".
    let refused = opium.sign_in_to_navidrome(&navidrome.url(), "nobody");
    assert!(refused.is_err_and(|why| why != Why::NotReached));
    assert_eq!(opium.sign_in_kept(NAVIDROME), None);

    apple.out_of_reach();
    soundcloud.out_of_reach();
    navidrome.out_of_reach();
    assert_eq!(opium.sign_in_to_apple("ana-token"), Err(Why::NotReached));
    assert_eq!(opium.sign_in_to_soundcloud("ana"), Err(Why::NotReached));
    let unreached = opium.sign_in_to_navidrome(&navidrome.url(), "ana");
    assert_eq!(unreached, Err(Why::NotReached));

    // Within reach again, the same sign-ins connect.
    apple.back();
    soundcloud.back();
    assert_eq!(opium.connect(APPLE), Ok("zz".into()));
    assert_eq!(opium.connect(SOUNDCLOUD), Ok("ana".into()));
}

#[test]
fn a_lapsed_soundcloud_token_is_renewed_once_and_the_app_told_to_keep_it() {
    let Some(world) = scenario!() else { return };
    let soundcloud = soundcloud(anas_soundcloud());
    let opium = Opium::open(&world);
    soundcloud.lapse("ana");
    assert_eq!(opium.sign_in_to_soundcloud("ana"), Ok("ana".into()));
    assert_ne!(
        opium.sign_in_kept(SOUNDCLOUD),
        Some(soundcloud_sign_in("ana"))
    );
    opium.close();
    // The one that renews serves once: only the new pair, kept, connects again.
    let opium = Opium::open(&world);
    assert_eq!(opium.connect(SOUNDCLOUD), Ok("ana".into()));
    assert_eq!(soundcloud.requests_to(SoundCloud::RENEW).len(), 1);
}

#[test]
fn a_service_signed_out_of_or_turned_off_is_no_longer_used() {
    let Some(world) = scenario!() else { return };
    let (_apple, _soundcloud) = (apple(anas_apple()), soundcloud(anas_soundcloud()));
    let opium = Opium::open(&world);
    let not_connected = |service: Service, name: &str| {
        let why = Why::Said(format!("{name} isn't connected"));
        assert_eq!(opium.songs(service), Err(why));
    };
    not_connected(APPLE, "Apple Music");
    not_connected(SOUNDCLOUD, "SoundCloud");
    opium.sign_in_to_apple("ana-token").expect("signed in");
    opium.sign_in_to_soundcloud("ana").expect("signed in");
    assert_eq!(opium.songs(APPLE).map(|s| s.len()), Ok(3));
    assert_eq!(opium.songs(SOUNDCLOUD).map(|s| s.len()), Ok(3));

    opium.sign_out(APPLE);
    opium.turn_off(SOUNDCLOUD);
    not_connected(APPLE, "Apple Music");
    not_connected(SOUNDCLOUD, "SoundCloud");
    // Turned off is no sign-out.
    assert_eq!(opium.connect(SOUNDCLOUD), Ok("ana".into()));
    assert_eq!(opium.songs(SOUNDCLOUD).map(|s| s.len()), Ok(3));
}

/// ADR-0058: signed out of while the sign-in is under way, the service isn't connected, and nothing of it
/// is kept; the next sign-in is as any other.
#[test]
fn a_sign_in_under_way_at_a_sign_out_connects_nothing() {
    let Some(world) = scenario!() else { return };
    let (apple, soundcloud) = (apple(anas_apple()), soundcloud(anas_soundcloud()));
    let navidrome = navidrome(anas_navidrome());
    navidrome.account("ben", bens_navidrome());
    let opium = Opium::open(&world);
    opium.keep_sign_in(APPLE, "ana-token");
    opium.keep_sign_in(SOUNDCLOUD, &soundcloud_sign_in("ana"));
    let ping = Navidrome::view("ping");
    apple.hold(AppleMusic::STOREFRONT);
    soundcloud.hold(SoundCloud::ME);
    navidrome.hold(&ping);
    let under_way = [
        opium.connecting(APPLE),
        opium.connecting(SOUNDCLOUD),
        opium
            .signing_in_to_navidrome(&navidrome.url(), "ana")
            .expect("an address"),
    ];
    apple.wait_for(AppleMusic::STOREFRONT, 1);
    soundcloud.wait_for(SoundCloud::ME, 1);
    navidrome.wait_for(&ping, 1);
    for service in [APPLE, SOUNDCLOUD, NAVIDROME] {
        opium.sign_out(service);
    }
    apple.release(AppleMusic::STOREFRONT);
    soundcloud.release(SoundCloud::ME);
    navidrome.release(&ping);
    for sign_in in under_way {
        assert_eq!(opium.wait(sign_in), Err(Why::SignedOut));
    }
    for service in [APPLE, SOUNDCLOUD, NAVIDROME] {
        assert!(opium.songs(service).is_err(), "{service:?} is back");
        assert_eq!(opium.sign_in_kept(service), None);
    }
    let signed_in = opium.sign_in_to_navidrome(&navidrome.url(), "ben");
    assert_eq!(signed_in, Ok("ben".into()));
    assert_eq!(opium.songs(NAVIDROME), Ok(vec!["Ben's Jam".into()]));
}

#[test]
fn a_token_renewed_after_a_sign_out_is_not_kept() {
    let Some(world) = scenario!() else { return };
    let soundcloud = soundcloud(anas_soundcloud());
    let opium = Opium::open(&world);
    opium.keep_sign_in(SOUNDCLOUD, &soundcloud_sign_in("ana"));
    soundcloud.lapse("ana");
    soundcloud.hold(SoundCloud::RENEW);
    let connecting = opium.connecting(SOUNDCLOUD);
    soundcloud.wait_for(SoundCloud::RENEW, 1);
    opium.sign_out(SOUNDCLOUD);
    soundcloud.release(SoundCloud::RENEW);
    assert_eq!(opium.wait(connecting), Err(Why::SignedOut));
    assert_eq!(opium.sign_in_kept(SOUNDCLOUD), None);
}

/// A list the app was loading as the user signed out is never kept.
#[test]
fn a_library_loading_at_a_sign_out_is_not_kept() {
    let Some(world) = scenario!() else { return };
    let apple = apple(anas_apple());
    let opium = Opium::open(&world);
    opium.sign_in_to_apple("ana-token").expect("signed in");
    let titles = ["Ana's Aria", "Ana's Ballad", "Ana's Coda"];
    let loading = opium.loading_songs(APPLE);
    apple.hold(AppleMusic::SONGS);
    let songs = opium.reading_apples_songs();
    apple.wait_for(AppleMusic::SONGS, 1);
    opium.sign_out(APPLE);
    apple.release(AppleMusic::SONGS);
    assert_eq!(opium.titles_of(songs), Ok(titles.map(str::to_owned).into()));
    assert!(!opium.keep_songs(loading, &titles));
    assert!(!holds(world.dir(), "Ana's"), "something of Ana's is kept");
}

#[test]
fn apple_says_whether_the_subscription_is_active() {
    let Some(world) = scenario!() else { return };
    let apple = apple(anas_apple());
    let opium = Opium::open(&world);
    opium.sign_in_to_apple("ana-token").expect("signed in");
    assert_eq!(opium.apple_subscribed(), Ok(Some(true)));
    apple.unsubscribe("ana-token");
    assert_eq!(opium.apple_subscribed(), Ok(Some(false)));
    // Not reached, it says nothing: neither that it is active, nor that it ended.
    apple.out_of_reach();
    assert_eq!(opium.apple_subscribed(), Err(Why::NotReached));
}
