//! Searching every service at once.

use fake_services::scenario;
use fake_services::{AppleMusic, Navidrome, SoundCloud};

use crate::app::{Account, Found, Opium, Service, signed_in_before};
use crate::services::*;

const APPLE: Service = Service::AppleMusic;
const SOUNDCLOUD: Service = Service::SoundCloud;
const NAVIDROME: Service = Service::Navidrome;

fn found(songs: &[(&str, Service)]) -> Result<Found, String> {
    Ok(Found {
        songs: songs.iter().map(|(t, s)| ((*t).to_owned(), *s)).collect(),
    })
}

/// Opium with the three services connected.
fn opened(world: &fake_services::scenario::World, navidrome: &Navidrome) -> Opium {
    signed_in_before(world, APPLE, "ana");
    signed_in_before(world, SOUNDCLOUD, "ana");
    let mut opium = Opium::open(world);
    opium.sign_in_to_navidrome(&navidrome.url(), "ana");
    opium.until("the three services", |w| {
        w.connected(APPLE) && w.connected(SOUNDCLOUD) && w.connected(NAVIDROME)
    });
    opium
}

#[test]
fn a_search_asks_every_service_and_shows_the_best_copy_of_each_song() {
    let Some(world) = scenario!() else { return };
    let _apple = apple(moons(100, "Moon Apple"));
    let _soundcloud = soundcloud(moons(200, "Moon Cloud"));
    let navidrome = navidrome(moons(300, "Moon Server"));
    let mut opium = opened(&world, &navidrome);

    // The user's own server's file is the best copy; the services' answers come in turns.
    let search = opium.search("moon", None);
    assert_eq!(
        opium.found(&search),
        found(&[
            ("Moon Apple", APPLE),
            ("Moon Cloud", SOUNDCLOUD),
            ("Moon Shared", NAVIDROME),
            ("Moon Server", NAVIDROME),
        ])
    );
    // Narrowed to a service, all it has, the copies others have too.
    let search = opium.search("moon", Some(SOUNDCLOUD));
    assert_eq!(
        opium.found(&search),
        found(&[("Moon Shared", SOUNDCLOUD), ("Moon Cloud", SOUNDCLOUD)])
    );
    // The library: Apple's and the server's. Whether SoundCloud's likes are among them isn't looked at:
    // today the window adds them itself (`docs/parity.md`).
    let search = opium.search_library("moon");
    let mine = opium.found(&search).expect("the library searched").songs;
    for song in [("Moon Apple", APPLE), ("Moon Server", NAVIDROME)] {
        assert!(
            mine.contains(&(song.0.to_owned(), song.1)),
            "{song:?} in {mine:?}"
        );
    }
    let search = opium.search("no such song", None);
    assert_eq!(opium.found(&search), found(&[]));
}

#[test]
fn a_service_that_fails_leaves_the_others_results() {
    let Some(world) = scenario!() else { return };
    let apple = apple(moons(100, "Moon Apple"));
    let soundcloud = soundcloud(moons(200, "Moon Cloud"));
    let navidrome = navidrome(moons(300, "Moon Server"));
    let mut opium = opened(&world, &navidrome);
    apple.fail(AppleMusic::SEARCH, 500);
    for kind in SoundCloud::SEARCH {
        soundcloud.fail(kind, 500);
    }
    let search = opium.search("moon", None);
    assert_eq!(
        opium.found(&search),
        found(&[("Moon Shared", NAVIDROME), ("Moon Server", NAVIDROME)])
    );
    // None left to answer: the search fails, and says why.
    navidrome.fail(&Navidrome::view("search3"), 500);
    let search = opium.search("moon", None);
    assert!(opium.found(&search).is_err());
}

#[test]
fn without_a_service_a_search_says_that_none_is_connected() {
    let Some(world) = scenario!() else { return };
    let mut opium = Opium::open(&world);
    opium.until("all signed out", |w| {
        [APPLE, SOUNDCLOUD, NAVIDROME]
            .iter()
            .all(|s| w.account(*s) == Account::SignedOut)
    });
    let search = opium.search("moon", None);
    assert_eq!(opium.found(&search), Err("No service is connected".into()));
}

#[test]
fn a_service_still_connecting_is_searched_once_it_has() {
    let Some(world) = scenario!() else { return };
    let apple = apple(moons(100, "Moon Apple"));
    let navidrome = navidrome(moons(300, "Moon Server"));
    signed_in_before(&world, APPLE, "ana");
    apple.hold(AppleMusic::STOREFRONT);
    let mut opium = Opium::open(&world);
    opium.sign_in_to_navidrome(&navidrome.url(), "ana");
    opium.until("Navidrome connected", |w| w.connected(NAVIDROME));
    // The others answer at once, then all of them together.
    let search = opium.search("moon", None);
    assert_eq!(
        opium.found(&search),
        found(&[("Moon Shared", NAVIDROME), ("Moon Server", NAVIDROME)])
    );
    apple.release(AppleMusic::STOREFRONT);
    assert_eq!(
        opium.found(&search),
        found(&[
            ("Moon Apple", APPLE),
            ("Moon Shared", NAVIDROME),
            ("Moon Server", NAVIDROME),
        ])
    );
}
