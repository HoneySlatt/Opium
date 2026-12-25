//! Signing in and out.

use fake_services::scenario;
use fake_services::scenario::{Machine, holds};
use fake_services::{AppleMusic, SoundCloud};

use crate::app::{Account, Opium, Service, signed_in_before};
use crate::services::*;

const APPLE: Service = Service::AppleMusic;
const SOUNDCLOUD: Service = Service::SoundCloud;
const NAVIDROME: Service = Service::Navidrome;

const NO_BROWSER: Machine = Machine {
    browser: false,
    cdm: true,
};

fn connected(name: &str) -> Account {
    Account::Connected(name.to_owned())
}

#[test]
fn signed_in_nowhere_nothing_is_asked_of_any_service() {
    let Some(world) = scenario!() else { return };
    let (apple, soundcloud) = (apple(anas_apple()), soundcloud(anas_soundcloud()));
    let mut opium = Opium::open(&world);
    opium.until("every service signed out", |w| {
        [APPLE, SOUNDCLOUD, NAVIDROME]
            .iter()
            .all(|s| w.account(*s) == Account::SignedOut)
    });
    opium.open_the_lists();
    opium.settle();
    assert!(apple.requests().is_empty() && soundcloud.requests().is_empty());
    assert!(!world.browser().was_started());
    assert_eq!(opium.now().messages, [""; 0]);
}

#[test]
fn a_sign_in_to_apple_connects_and_brings_the_library() {
    let Some(world) = scenario!() else { return };
    let _apple = apple(anas_apple());
    let mut opium = Opium::open(&world);
    opium.until("Apple signed out", |w| {
        w.account(APPLE) == Account::SignedOut
    });
    opium.sign_in_to_apple();
    world.browser().sign_in_to_apple("ana-token");
    opium.until("Ana's library", |w| {
        w.has_songs(APPLE, &["Ana's Aria", "Ana's Ballad", "Ana's Coda"])
            && w.playlists(APPLE) == ["Ana's Mornings"]
    });
    assert_eq!(opium.now().account(APPLE), connected("zz"));
    assert_eq!(opium.now().messages, ["Signed in to Apple Music"]);

    // Kept: the next time, nobody signs in.
    opium.close();
    let mut opium = Opium::open(&world);
    opium.until("Apple connected", |w| w.connected(APPLE));
}

#[test]
fn a_sign_in_to_soundcloud_connects_and_brings_the_library() {
    let Some(world) = scenario!() else { return };
    let _soundcloud = soundcloud(anas_soundcloud());
    let mut opium = Opium::open(&world);
    opium.until("SoundCloud signed out", |w| {
        w.account(SOUNDCLOUD) == Account::SignedOut
    });
    opium.sign_in_to_soundcloud();
    world.browser().sign_in_to_soundcloud("ana");
    opium.until("Ana's likes, the last first", |w| {
        w.has_songs(SOUNDCLOUD, &["Ana's Flip", "Ana's Edit", "Ana's Demo"])
            && w.playlists(SOUNDCLOUD) == ["Ana's Mixtape"]
    });
    assert_eq!(opium.now().account(SOUNDCLOUD), connected("ana"));
    assert_eq!(opium.now().messages, ["Signed in to SoundCloud"]);

    opium.close();
    let mut opium = Opium::open(&world);
    opium.until("SoundCloud connected", |w| w.connected(SOUNDCLOUD));
}

#[test]
fn a_sign_in_to_navidrome_connects_and_brings_the_library() {
    let Some(world) = scenario!() else { return };
    let navidrome = navidrome(anas_navidrome());
    let mut opium = Opium::open(&world);
    opium.sign_in_to_navidrome(&navidrome.url(), "ana");
    opium.until("Ana's server's library", |w| {
        w.has_songs(NAVIDROME, &["Ana's Hymn", "Ana's Idyll"])
            && w.playlists(NAVIDROME) == ["Ana's Sundays"]
    });
    assert_eq!(opium.now().account(NAVIDROME), connected("ana"));
    assert_eq!(opium.now().messages, ["Signed in to Navidrome"]);

    opium.close();
    assert!(
        !holds(world.dir(), "made-up password"),
        "the password was kept"
    );
    let mut opium = Opium::open(&world);
    opium.until("Navidrome connected", |w| w.connected(NAVIDROME));
}

#[test]
fn a_browser_closed_without_signing_in_signs_in_to_nothing() {
    let Some(world) = scenario!() else { return };
    let mut opium = Opium::open(&world);
    opium.until("both signed out", |w| {
        w.account(APPLE) == Account::SignedOut && w.account(SOUNDCLOUD) == Account::SignedOut
    });
    let closed = "Sign-in didn't finish: the browser was closed without signing in";
    opium.sign_in_to_apple();
    world.browser().close();
    opium.until("why Apple isn't signed in to", |w| w.messages == [closed]);
    opium.sign_in_to_soundcloud();
    world.browser().close();
    opium.until("why SoundCloud isn't", |w| w.messages == [closed, closed]);
    assert_eq!(opium.now().account(APPLE), Account::SignedOut);
    assert_eq!(opium.now().account(SOUNDCLOUD), Account::SignedOut);
}

#[test]
fn without_a_browser_a_sign_in_says_which_ones_would_do() {
    let Some(world) = scenario!(NO_BROWSER) else {
        return;
    };
    let _soundcloud = soundcloud(anas_soundcloud());
    signed_in_before(&world, SOUNDCLOUD, "ana");
    let mut opium = Opium::open(&world);
    let why = "Signing in needs one of Chromium, Chrome, Brave, Vivaldi or Edge installed: Opium \
               opens the service's own page in it. None was found on this computer.";
    // SoundCloud's changes go through one, so it connects no more than it signs in.
    opium.until("why SoundCloud doesn't connect", |w| {
        w.account(SOUNDCLOUD) == Account::OutOfReach(why.to_owned())
    });
    opium.sign_in_to_apple();
    opium.sign_in_to_soundcloud();
    opium.until("why neither signs in", |w| w.messages.len() == 2);
    let said = format!("Sign-in didn't finish: {why}");
    assert_eq!(opium.now().messages, [said.clone(), said]);
}

#[test]
fn a_navidrome_sign_in_that_fails_says_why_and_keeps_nothing() {
    let Some(world) = scenario!() else { return };
    let navidrome = navidrome(anas_navidrome());
    let not_one = soundcloud(anas_soundcloud());
    let mut opium = Opium::open(&world);
    opium.sign_in_to_navidrome(&navidrome.url(), "nobody");
    opium.until("the refusal", |w| w.messages.len() == 1);
    // A server that isn't Navidrome, then one that isn't there.
    opium.sign_in_to_navidrome(&format!("http://127.0.0.1:{}", not_one.port()), "ana");
    opium.until("no Navidrome there", |w| w.messages.len() == 2);
    opium.sign_in_to_navidrome("http://127.0.0.1:9", "ana");
    opium.until("nobody there", |w| w.messages.len() == 3);
    let said = opium.now().messages.clone();
    assert_eq!(
        said[0],
        "Navidrome: the server didn't take this user and password"
    );
    assert!(said[1].starts_with("Navidrome: ") && said[2].starts_with("Navidrome: "));
    assert!(!opium.now().connected(NAVIDROME));

    opium.close();
    let mut opium = Opium::open(&world);
    opium.until("still signed out", |w| {
        w.account(NAVIDROME) == Account::SignedOut
    });
}

#[test]
fn a_kept_sign_in_no_longer_taken_shows_as_signed_out() {
    let Some(world) = scenario!() else { return };
    let (apple, soundcloud) = (apple(anas_apple()), soundcloud(anas_soundcloud()));
    let navidrome = navidrome(anas_navidrome());
    signed_in_before(&world, APPLE, "ana");
    signed_in_before(&world, SOUNDCLOUD, "ana");
    let mut opium = Opium::open(&world);
    opium.sign_in_to_navidrome(&navidrome.url(), "ana");
    opium.until("all three connected", |w| {
        w.connected(APPLE) && w.connected(SOUNDCLOUD) && w.connected(NAVIDROME)
    });
    opium.close_now();

    apple.refuse("ana-token");
    soundcloud.refuse("ana");
    navidrome.refuse("ana");
    let mut opium = Opium::open(&world);
    opium.until("all three signed out", |w| {
        [APPLE, SOUNDCLOUD, NAVIDROME]
            .iter()
            .all(|s| w.account(*s) == Account::SignedOut)
    });
}

#[test]
fn a_lapsed_soundcloud_token_is_renewed_once_and_kept() {
    let Some(world) = scenario!() else { return };
    let soundcloud = soundcloud(anas_soundcloud());
    signed_in_before(&world, SOUNDCLOUD, "ana");
    soundcloud.lapse("ana");
    let mut opium = Opium::open(&world);
    opium.until("Ana's likes", |w| {
        w.has_songs(SOUNDCLOUD, &["Ana's Flip", "Ana's Edit", "Ana's Demo"])
    });
    assert_eq!(soundcloud.requests_to(SoundCloud::RENEW).len(), 1);
    // The one that renews serves once: only the new pair, kept, connects again.
    opium.close();
    let mut opium = Opium::open(&world);
    opium.until("connected again", |w| w.connected(SOUNDCLOUD));
    assert_eq!(soundcloud.requests_to(SoundCloud::RENEW).len(), 1);
}

#[test]
fn a_service_out_of_reach_says_so_and_connects_once_it_is_back() {
    let Some(world) = scenario!() else { return };
    let (apple, soundcloud) = (apple(anas_apple()), soundcloud(anas_soundcloud()));
    signed_in_before(&world, APPLE, "ana");
    signed_in_before(&world, SOUNDCLOUD, "ana");
    apple.out_of_reach();
    soundcloud.out_of_reach();
    let mut opium = Opium::open(&world);
    let out = |a: Account| matches!(a, Account::OutOfReach(_));
    opium.until("both out of reach", |w| {
        out(w.account(APPLE)) && out(w.account(SOUNDCLOUD))
    });
    apple.back();
    soundcloud.back();
    opium.try_again(APPLE);
    opium.until("Apple's library", |w| {
        w.has_songs(APPLE, &["Ana's Aria", "Ana's Ballad", "Ana's Coda"])
    });
    opium.try_again(SOUNDCLOUD);
    opium.until("SoundCloud's, beside it", |w| {
        w.has_songs(SOUNDCLOUD, &["Ana's Flip", "Ana's Edit", "Ana's Demo"])
            && w.songs(APPLE).len() == 3
    });
}

/// Ana's sign-in lapsed; Ben signs in: her library, still kept, isn't shown as his.
#[test]
fn another_account_of_apples_is_shown_nothing_of_the_former() {
    let Some(world) = scenario!() else { return };
    let apple = apple(anas_apple());
    apple.account("ben-token", bens_apple());
    signed_in_before(&world, APPLE, "ana");
    let mut opium = Opium::open(&world);
    opium.until("Ana's songs", |w| w.songs(APPLE).len() == 3);
    opium.close();
    apple.refuse("ana-token");
    let mut opium = Opium::open(&world);
    opium.until("Ana signed out", |w| w.account(APPLE) == Account::SignedOut);
    let asked = apple.requests_to(AppleMusic::SONGS).len();
    apple.hold(AppleMusic::SONGS);
    opium.sign_in_to_apple();
    world.browser().sign_in_to_apple("ben-token");
    opium.until("Ben connected", |w| w.connected(APPLE));
    apple.wait_for(AppleMusic::SONGS, asked + 1);
    opium.settle();
    assert_eq!(opium.now().songs(APPLE), [""; 0], "shown to Ben");
    apple.release(AppleMusic::SONGS);
    opium.until("Ben's library", |w| w.has_songs(APPLE, &["Ben's Beat"]));
}
