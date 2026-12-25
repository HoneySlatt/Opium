//! Searching every service at once.

use fake_services::scenario;
use fake_services::scenario::World;
use fake_services::{AppleMusic, Navidrome, SoundCloud};

use crate::app::{Opium, Service, Why};
use crate::services::*;

type Found = Result<Vec<(String, Service)>, Why>;

fn found(songs: &[(&str, Service)]) -> Found {
    Ok(songs.iter().map(|(t, s)| ((*t).to_owned(), *s)).collect())
}

fn opened(world: &World, navidrome: &Navidrome) -> Opium {
    let opium = Opium::open(world);
    opium.sign_in_to_apple("ana-token").expect("signed in");
    opium.sign_in_to_soundcloud("ana").expect("signed in");
    let server = opium.sign_in_to_navidrome(&navidrome.url(), "ana");
    server.expect("signed in");
    opium
}

#[test]
fn a_search_asks_every_service_and_shows_the_best_copy_of_each_song() {
    let Some(world) = scenario!() else { return };
    let _apple = apple(moons(100, "Moon Apple"));
    let _soundcloud = soundcloud(moons(200, "Moon Cloud"));
    let navidrome = navidrome(moons(300, "Moon Server"));
    let opium = opened(&world, &navidrome);
    // The user's own server's file is the best copy; the services' answers come in turns.
    assert_eq!(
        opium.search("moon", None),
        found(&[
            ("Moon Apple", APPLE),
            ("Moon Cloud", SOUNDCLOUD),
            ("Moon Shared", NAVIDROME),
            ("Moon Server", NAVIDROME),
        ])
    );
    // Narrowed to a service, all it has, the copies others have too.
    assert_eq!(
        opium.search("moon", Some(SOUNDCLOUD)),
        found(&[("Moon Shared", SOUNDCLOUD), ("Moon Cloud", SOUNDCLOUD)])
    );
    // The library: Apple's and the server's. Whether SoundCloud's likes are among them isn't looked at:
    // today the app adds them itself (`docs/parity.md`).
    let mine = opium.search_library("moon").expect("the library searched");
    for song in [("Moon Apple", APPLE), ("Moon Server", NAVIDROME)] {
        assert!(
            mine.contains(&(song.0.to_owned(), song.1)),
            "{song:?} in {mine:?}"
        );
    }
    assert_eq!(opium.search("no such song", None), found(&[]));
}

#[test]
fn a_service_that_fails_leaves_the_others_results() {
    let Some(world) = scenario!() else { return };
    let apple = apple(moons(100, "Moon Apple"));
    let soundcloud = soundcloud(moons(200, "Moon Cloud"));
    let navidrome = navidrome(moons(300, "Moon Server"));
    let opium = opened(&world, &navidrome);
    apple.fail(AppleMusic::SEARCH, 500);
    for kind in SoundCloud::SEARCH {
        soundcloud.fail(kind, 500);
    }
    assert_eq!(
        opium.search("moon", None),
        found(&[("Moon Shared", NAVIDROME), ("Moon Server", NAVIDROME)])
    );
    // None left to answer: the search fails, and says why.
    navidrome.fail(&Navidrome::view("search3"), 500);
    assert!(opium.search("moon", None).is_err());
}

#[test]
fn without_a_service_a_search_says_that_none_is_connected() {
    let Some(world) = scenario!() else { return };
    let opium = Opium::open(&world);
    let why = Why::Said("No service is connected".into());
    assert_eq!(opium.search("moon", None), Err(why));
}
