//! Downloading songs, to play them offline.

use fake_services::scenario;
use fake_services::scenario::holds;
use fake_services::{AppleMusic, Navidrome, SoundCloud};

use crate::app::{Account, Download, Opium, Service, signed_in_before};
use crate::services::*;

const APPLE: Service = Service::AppleMusic;
const SOUNDCLOUD: Service = Service::SoundCloud;
const NAVIDROME: Service = Service::Navidrome;

fn kept(w: &crate::app::Window, titles: &[&str]) -> bool {
    w.kept() == titles
        && titles
            .iter()
            .all(|t| w.download(t) == Some(&Download::Kept))
}

#[test]
fn a_song_downloaded_plays_with_its_service_out_of_reach() {
    let Some(world) = scenario!() else { return };
    let (apple, soundcloud) = (apple(anas_apple()), soundcloud(anas_soundcloud()));
    let navidrome = navidrome(anas_navidrome());
    signed_in_before(&world, APPLE, "ana");
    signed_in_before(&world, SOUNDCLOUD, "ana");
    let mut opium = Opium::open_with_downloads(&world);
    opium.sign_in_to_navidrome(&navidrome.url(), "ana");
    opium.until("Ana's libraries", |w| {
        w.songs(APPLE).len() == 3 && w.songs(SOUNDCLOUD).len() == 3 && w.songs(NAVIDROME).len() == 2
    });
    opium.download(APPLE, &["Ana's Aria"]);
    opium.download(SOUNDCLOUD, &["Ana's Demo"]);
    opium.download(NAVIDROME, &["Ana's Hymn"]);
    let titles = ["Ana's Aria", "Ana's Demo", "Ana's Hymn"];
    opium.until("the three songs kept", |w| kept(w, &titles));
    opium.close();
    // Sealed: none of their sound is there to copy.
    for sound in [
        AppleMusic::heard(11),
        SoundCloud::heard(31),
        Navidrome::file(51),
    ] {
        let part = &sound[sound.len() - 64..];
        assert!(
            !holds(&world.dir().join("data"), part),
            "sound in the clear"
        );
    }

    apple.out_of_reach();
    soundcloud.out_of_reach();
    navidrome.out_of_reach();
    let mut opium = Opium::open_with_downloads(&world);
    opium.until("the libraries kept, and the downloads", |w| {
        w.songs(APPLE).len() == 3
            && w.songs(SOUNDCLOUD).len() == 3
            && w.songs(NAVIDROME).len() == 2
            && kept(w, &titles)
    });
    assert_eq!(opium.play(APPLE, "Ana's Aria"), Ok(AppleMusic::heard(11)));
    assert_eq!(
        opium.play(SOUNDCLOUD, "Ana's Demo"),
        Ok(SoundCloud::heard(31))
    );
    assert_eq!(opium.play(NAVIDROME, "Ana's Hymn"), Ok(Navidrome::file(51)));
}

#[test]
fn songs_come_in_turn_and_one_that_fails_leaves_the_others() {
    let Some(world) = scenario!() else { return };
    let apple = apple(anas_apple());
    signed_in_before(&world, APPLE, "ana");
    let mut opium = Opium::open_with_downloads(&world);
    opium.until("Ana's songs", |w| w.songs(APPLE).len() == 3);
    apple.fail("/12.m3u8", 500);
    apple.hold(AppleMusic::PLAYBACK);
    opium.download(APPLE, &["Ana's Aria", "Ana's Ballad", "Ana's Coda"]);
    // Asked again while it waits, a song comes once.
    opium.download(APPLE, &["Ana's Coda"]);
    opium.until("the last one waiting", |w| {
        w.download("Ana's Coda") == Some(&Download::Waiting)
    });
    apple.release(AppleMusic::PLAYBACK);
    opium.until("how all three ended", |w| {
        w.kept() == ["Ana's Aria", "Ana's Coda"]
            && matches!(w.download("Ana's Ballad"), Some(Download::Failed(_)))
    });
    opium.settle();
    assert_eq!(apple.requests_to("/13.m3u8").len(), 1);

    // Asked for again once its service answers, it comes.
    apple.mend("/12.m3u8");
    opium.download(APPLE, &["Ana's Ballad"]);
    opium.until("all three", |w| {
        kept(w, &["Ana's Aria", "Ana's Ballad", "Ana's Coda"])
    });
}

#[test]
fn a_download_removed_is_gone_for_good() {
    let Some(world) = scenario!() else { return };
    let navidrome = navidrome(anas_navidrome());
    let mut opium = Opium::open_with_downloads(&world);
    opium.sign_in_to_navidrome(&navidrome.url(), "ana");
    opium.until("Ana's songs", |w| w.songs(NAVIDROME).len() == 2);
    opium.download(NAVIDROME, &["Ana's Hymn", "Ana's Idyll"]);
    opium.until("both kept", |w| kept(w, &["Ana's Hymn", "Ana's Idyll"]));
    opium.remove_download(NAVIDROME, "Ana's Hymn");
    opium.until("one gone", |w| w.download("Ana's Hymn").is_none());

    // One still coming is called off.
    navidrome.hold(&Navidrome::view("stream"));
    opium.download(NAVIDROME, &["Ana's Hymn"]);
    navidrome.wait_for(&Navidrome::view("stream"), 3);
    opium.remove_download(NAVIDROME, "Ana's Hymn");
    opium.until("it called off", |w| w.download("Ana's Hymn").is_none());
    navidrome.release(&Navidrome::view("stream"));
    opium.close();

    let mut opium = Opium::open_with_downloads(&world);
    opium.until("the other alone", |w| kept(w, &["Ana's Idyll"]));
}

/// ADR-0080: what the subscription lets keep stops playing at a sign-out, and plays again once the
/// subscription is confirmed; the user's own server's songs play on.
#[test]
fn a_sign_out_keeps_the_downloads_and_stops_those_a_subscription_protects() {
    let Some(world) = scenario!() else { return };
    let _apple = apple(anas_apple());
    let navidrome = navidrome(anas_navidrome());
    signed_in_before(&world, APPLE, "ana");
    let mut opium = Opium::open_with_downloads(&world);
    opium.sign_in_to_navidrome(&navidrome.url(), "ana");
    opium.until("both libraries", |w| {
        w.songs(APPLE).len() == 3 && w.songs(NAVIDROME).len() == 2
    });
    opium.download(APPLE, &["Ana's Aria"]);
    opium.download(NAVIDROME, &["Ana's Hymn"]);
    opium.until("both kept", |w| kept(w, &["Ana's Aria", "Ana's Hymn"]));
    opium.sign_out(APPLE);
    opium.sign_out(NAVIDROME);
    opium.until("Apple's stopped", |w| {
        w.download("Ana's Aria") == Some(&Download::Expired)
    });
    assert_eq!(opium.now().kept(), ["Ana's Aria", "Ana's Hymn"]);
    assert_eq!(
        opium.now().download("Ana's Hymn"),
        Some(&Download::Kept),
        "the server's own"
    );
    let song = opium.start_number(NAVIDROME, "so-51");
    assert_eq!(opium.hear(song), Ok(Navidrome::file(51)));
    let song = opium.start_number(APPLE, "11");
    assert_eq!(opium.hear(song), Err("Apple Music isn't connected".into()));
    opium.close();

    signed_in_before(&world, APPLE, "ana");
    let mut opium = Opium::open_with_downloads(&world);
    opium.until("both playing again", |w| {
        kept(w, &["Ana's Aria", "Ana's Hymn"])
    });
}

#[test]
fn a_sign_out_calls_off_the_downloads_of_its_service() {
    let Some(world) = scenario!() else { return };
    let apple = apple(anas_apple());
    signed_in_before(&world, APPLE, "ana");
    let mut opium = Opium::open_with_downloads(&world);
    opium.until("Ana's songs", |w| w.songs(APPLE).len() == 3);
    apple.hold(AppleMusic::PLAYBACK);
    opium.download(APPLE, &["Ana's Aria", "Ana's Ballad", "Ana's Coda"]);
    apple.wait_for(AppleMusic::PLAYBACK, 1);
    opium.sign_out(APPLE);
    opium.until("none waiting", |w| {
        w.download("Ana's Ballad").is_none() && w.download("Ana's Coda").is_none()
    });
    // The one that was coming goes once its service lets go of it.
    apple.release(AppleMusic::PLAYBACK);
    opium.until("none coming", |w| w.download("Ana's Aria").is_none());
    opium.close();
    let mut opium = Opium::open_with_downloads(&world);
    opium.until("Apple signed out", |w| {
        w.account(APPLE) == Account::SignedOut
    });
    opium.settle();
    assert_eq!(opium.now().kept(), [""; 0]);
}

/// Apple says that the subscription ended: what it let keep stops playing.
#[test]
fn a_subscription_that_ends_stops_its_downloads() {
    let Some(world) = scenario!() else { return };
    let apple = apple(anas_apple());
    signed_in_before(&world, APPLE, "ana");
    let mut opium = Opium::open_with_downloads(&world);
    opium.until("Ana's songs", |w| w.songs(APPLE).len() == 3);
    opium.download(APPLE, &["Ana's Aria"]);
    opium.until("it kept", |w| kept(w, &["Ana's Aria"]));
    opium.close();
    apple.unsubscribe("ana-token");
    let mut opium = Opium::open_with_downloads(&world);
    opium.until("it stopped", |w| {
        w.download("Ana's Aria") == Some(&Download::Expired)
    });
}

/// Songs download in turn: the one asked for last, once kept, says that the one removed had its time.
#[test]
fn a_song_asked_for_while_its_service_connects_downloads_once_it_has() {
    let Some(world) = scenario!() else { return };
    let apple = apple(anas_apple());
    signed_in_before(&world, APPLE, "ana");
    apple.hold(AppleMusic::STOREFRONT);
    let mut opium = Opium::open_with_downloads(&world);
    opium.download_number(APPLE, "11", "Ana's Aria");
    opium.download_number(APPLE, "12", "Ana's Ballad");
    // One of them no longer wanted before it even starts.
    opium.remove_download_number(APPLE, "12");
    opium.download_number(APPLE, "13", "Ana's Coda");
    opium.settle();
    assert!(apple.requests_to(AppleMusic::PLAYBACK).is_empty());
    apple.release(AppleMusic::STOREFRONT);
    opium.until("the last one kept", |w| w.kept().contains(&"Ana's Coda"));
    assert_eq!(opium.now().kept(), ["Ana's Aria", "Ana's Coda"]);
}

/// Songs asked for while their service connects are called off by a sign-out, and the window told so.
#[test]
fn a_download_waiting_for_a_connect_goes_at_a_sign_out() {
    let Some(world) = scenario!() else { return };
    let apple = apple(anas_apple());
    signed_in_before(&world, APPLE, "ana");
    apple.hold(AppleMusic::STOREFRONT);
    let mut opium = Opium::open_with_downloads(&world);
    opium.download_number(APPLE, "11", "Ana's Aria");
    opium.settle();
    opium.sign_out(APPLE);
    opium.settle();
    // Asked again without its service, it would have failed by now.
    opium.settle();
    assert_eq!(opium.now().download("Ana's Aria"), None);
}

#[test]
fn without_a_keyring_a_download_fails_and_says_why() {
    let Some(world) = scenario!() else { return };
    let navidrome = navidrome(anas_navidrome());
    let mut opium = Opium::open(&world);
    opium.sign_in_to_navidrome(&navidrome.url(), "ana");
    opium.until("Ana's songs", |w| w.songs(NAVIDROME).len() == 2);
    opium.download(NAVIDROME, &["Ana's Hymn"]);
    opium.until("why it isn't kept", |w| {
        matches!(w.download("Ana's Hymn"), Some(Download::Failed(why))
            if why.starts_with("the keyring that keeps the downloads' key: "))
    });
    // Its service plays it all the same.
    assert_eq!(opium.play(NAVIDROME, "Ana's Hymn"), Ok(Navidrome::file(51)));
}
