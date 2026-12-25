//! The library: read, kept, and read again.

use fake_services::{Navidrome, scenario};

use crate::app::{Opium, Service, Why};
use crate::services::*;

const FILES: Service = Service::Local;
const OWN: Service = Service::Opium;

fn signed_in(opium: &Opium, navidrome: &Navidrome) {
    opium.sign_in_to_apple("ana-token").expect("signed in");
    opium.sign_in_to_soundcloud("ana").expect("signed in");
    let server = opium.sign_in_to_navidrome(&navidrome.url(), "ana");
    server.expect("signed in");
}

fn listed(titles: &[&str]) -> Result<Vec<String>, Why> {
    Ok(titles.iter().map(|t| (*t).to_owned()).collect())
}

#[test]
fn each_service_brings_its_whole_library() {
    let Some(world) = scenario!() else { return };
    let (_apple, _soundcloud) = (apple(anas_apple()), soundcloud(anas_soundcloud()));
    let navidrome = navidrome(anas_navidrome());
    let opium = Opium::open(&world);
    signed_in(&opium, &navidrome);

    let songs = listed(&["Ana's Aria", "Ana's Ballad", "Ana's Coda"]);
    assert_eq!(opium.songs(APPLE), songs);
    let newest = listed(&["Ana's Coda", "Ana's Ballad", "Ana's Aria"]);
    assert_eq!(opium.newest_songs(APPLE), newest);
    assert_eq!(opium.albums(APPLE), listed(&["Arias", "Codas"]));
    assert_eq!(opium.artists(APPLE), listed(&["Alma", "Cato"]));
    assert_eq!(opium.recent(APPLE), listed(&["Codas", "Arias"]));
    assert_eq!(opium.playlists(APPLE), listed(&["Ana's Mornings"]));
    let mornings = listed(&["Ana's Coda", "Ana's Aria"]);
    assert_eq!(opium.playlist(APPLE, "Ana's Mornings"), mornings);

    // SoundCloud's songs are the likes, the last first whichever order is asked for.
    let likes = listed(&["Ana's Flip", "Ana's Edit", "Ana's Demo"]);
    assert_eq!(opium.songs(SOUNDCLOUD), likes);
    assert_eq!(opium.newest_songs(SOUNDCLOUD), likes);
    assert_eq!(opium.playlists(SOUNDCLOUD), listed(&["Ana's Mixtape"]));
    let mixtape = listed(&["Ana's Demo", "Ana's Flip"]);
    assert_eq!(opium.playlist(SOUNDCLOUD, "Ana's Mixtape"), mixtape);

    let songs = listed(&["Ana's Hymn", "Ana's Idyll"]);
    assert_eq!(opium.songs(NAVIDROME), songs);
    assert_eq!(opium.albums(NAVIDROME), listed(&["Hymns", "Idylls"]));
    assert_eq!(opium.artists(NAVIDROME), listed(&["Hana", "Iris"]));
    assert_eq!(opium.recent(NAVIDROME), listed(&["Idylls", "Hymns"]));
    let sundays = listed(&["Ana's Idyll", "Ana's Hymn"]);
    assert_eq!(opium.playlist(NAVIDROME, "Ana's Sundays"), sundays);
}

#[test]
fn a_page_that_fails_is_asked_for_again_from_where_it_was() {
    let Some(world) = scenario!() else { return };
    let (apple, soundcloud) = (apple(anas_apple()), soundcloud(anas_soundcloud()));
    let opium = Opium::open(&world);
    opium.sign_in_to_apple("ana-token").expect("signed in");
    opium.sign_in_to_soundcloud("ana").expect("signed in");
    let likes = soundcloud.likes("ana");
    let first = opium.page(SOUNDCLOUD, None).expect("a page");
    assert_eq!(first.songs, ["Ana's Flip", "Ana's Edit"]);
    soundcloud.fail(&likes, 500);
    let next = opium.page(SOUNDCLOUD, first.next.clone());
    assert_eq!(next, Err(Why::Unavailable));
    soundcloud.mend(&likes);
    let last = opium.page(SOUNDCLOUD, first.next).expect("a page");
    assert_eq!((last.songs, last.next), (vec!["Ana's Demo".into()], None));

    // Apple's songs, asked for all at once, come whole or not at all.
    apple.fail_after(fake_services::AppleMusic::SONGS, 1, 500);
    assert_eq!(opium.songs(APPLE), Err(Why::Unavailable));
}

#[test]
fn the_songs_kept_show_at_the_next_start_before_any_service_is_reached() {
    let Some(world) = scenario!() else { return };
    let _apple = apple(anas_apple());
    let opium = Opium::open(&world);
    assert_eq!(opium.songs_kept(APPLE), [""; 0], "nothing kept yet");
    opium.sign_in_to_apple("ana-token").expect("signed in");
    let loading = opium.loading_songs(APPLE);
    opium.songs(APPLE).expect("the songs");
    let titles = ["Ana's Aria", "Ana's Ballad", "Ana's Coda"];
    assert!(opium.keep_songs(loading, &titles));
    opium.close();

    let opium = Opium::open(&world);
    assert_eq!(opium.songs_kept(APPLE), titles);
    // One that doesn't read is as none: the service is asked again.
    std::fs::write(opium.songs_file(APPLE), "[{").unwrap();
    assert_eq!(opium.songs_kept(APPLE), [""; 0]);
}

#[test]
fn the_phones_music_files_are_a_library_beside_the_services() {
    let Some(world) = scenario!() else { return };
    let opium = Opium::open(&world);
    let none = Err(Why::Said("Local isn't connected".into()));
    assert_eq!(opium.songs(FILES), none);
    opium.set_files(&["Tape One", "Tape Two"]);
    assert_eq!(opium.songs(FILES), listed(&["Tape One", "Tape Two"]));
    assert_eq!(opium.albums(FILES), listed(&["Tapes"]));
    opium.set_files(&["Tape Two"]);
    assert_eq!(opium.songs(FILES), listed(&["Tape Two"]));
    opium.set_files(&[]);
    assert_eq!(opium.songs(FILES), none);
}

#[test]
fn a_playlist_of_opiums_own_holds_songs_of_any_service_and_outlives_them() {
    let Some(world) = scenario!() else { return };
    let (_apple, _soundcloud) = (apple(anas_apple()), soundcloud(anas_soundcloud()));
    let opium = Opium::open(&world);
    opium.keep_own_playlists();
    opium.sign_in_to_apple("ana-token").expect("signed in");
    opium.sign_in_to_soundcloud("ana").expect("signed in");
    opium.songs(APPLE).expect("the songs");
    opium.songs(SOUNDCLOUD).expect("the songs");
    let road = [(SOUNDCLOUD, "Ana's Demo"), (APPLE, "Ana's Coda")];
    opium.make_playlist("For the road", &road).expect("made");
    let songs = listed(&["Ana's Demo", "Ana's Coda"]);
    assert_eq!(opium.playlist(OWN, "For the road"), songs);
    opium.close();

    // Signed in nowhere, it is still there.
    let opium = Opium::open(&world);
    opium.keep_own_playlists();
    assert_eq!(opium.playlists(OWN), listed(&["For the road"]));
    assert_eq!(opium.playlist(OWN, "For the road"), songs);
}

#[test]
fn an_album_opens_with_its_songs() {
    let Some(world) = scenario!() else { return };
    let (_apple, _soundcloud) = (apple(anas_apple()), soundcloud(anas_soundcloud()));
    let navidrome = navidrome(anas_navidrome());
    let opium = Opium::open(&world);
    signed_in(&opium, &navidrome);
    let arias = opium.open_album(Service::AppleMusic, "Arias");
    assert_eq!(arias, listed(&["Ana's Aria", "Ana's Ballad"]));
    let hymns = opium.open_album(Service::Navidrome, "Hymns");
    assert_eq!(hymns, listed(&["Ana's Hymn"]));
}
