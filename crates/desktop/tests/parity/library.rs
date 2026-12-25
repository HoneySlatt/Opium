//! The library: read, kept, and read again.

use fake_services::scenario;
use fake_services::{AppleMusic, Library, Navidrome, SoundCloud, song};

use crate::app::{Account, Opium, Service, Settings, signed_in_before};
use crate::services::*;

const APPLE: Service = Service::AppleMusic;
const SOUNDCLOUD: Service = Service::SoundCloud;
const NAVIDROME: Service = Service::Navidrome;
const FILES: Service = Service::Local;

/// Ana's three services, as her window first shows them.
fn anas_libraries_shown(w: &crate::app::Window) -> bool {
    w.has_songs(APPLE, &["Ana's Aria", "Ana's Ballad", "Ana's Coda"])
        && w.has_songs(SOUNDCLOUD, &["Ana's Flip", "Ana's Edit", "Ana's Demo"])
        && w.has_songs(NAVIDROME, &["Ana's Hymn", "Ana's Idyll"])
        && w.playlists(APPLE) == ["Ana's Mornings"]
        && w.playlists(SOUNDCLOUD) == ["Ana's Mixtape"]
        && w.playlists(NAVIDROME) == ["Ana's Sundays"]
}

#[test]
fn the_library_kept_shows_before_any_service_answers_and_is_then_replaced() {
    let Some(world) = scenario!() else { return };
    let (apple, soundcloud) = (apple(anas_apple()), soundcloud(anas_soundcloud()));
    let navidrome = navidrome(anas_navidrome());
    signed_in_before(&world, APPLE, "ana");
    signed_in_before(&world, SOUNDCLOUD, "ana");
    let mut opium = Opium::open(&world);
    opium.sign_in_to_navidrome(&navidrome.url(), "ana");
    opium.until("Ana's libraries", anas_libraries_shown);
    opium.close();

    // The services changed meanwhile, and are slow to answer.
    apple.account(
        "ana-token",
        Library::of([song(14, "Ana's Dirge", "Alma", "Dirges")]),
    );
    soundcloud.account("ana", Library::of([song(34, "Ana's Gem", "Finn", "Flips")]));
    navidrome.account("ana", Library::of([song(53, "Ana's Jig", "Iris", "Jigs")]));
    let ping = Navidrome::view("ping");
    apple.hold(AppleMusic::STOREFRONT);
    soundcloud.hold(SoundCloud::ME);
    navidrome.hold(&ping);
    let mut opium = Opium::open(&world);
    opium.until("the libraries kept", anas_libraries_shown);
    for service in [APPLE, SOUNDCLOUD, NAVIDROME] {
        assert_eq!(opium.now().account(service), Account::Connecting);
    }

    apple.release(AppleMusic::STOREFRONT);
    soundcloud.release(SoundCloud::ME);
    navidrome.release(&ping);
    opium.until("the libraries as they are now", |w| {
        w.has_songs(APPLE, &["Ana's Dirge"])
            && w.has_songs(SOUNDCLOUD, &["Ana's Gem"])
            && w.has_songs(NAVIDROME, &["Ana's Jig"])
            && [APPLE, SOUNDCLOUD, NAVIDROME]
                .iter()
                .all(|s| w.playlists(*s).is_empty())
    });
}

#[test]
fn offline_the_library_shows_as_it_was_kept() {
    let Some(world) = scenario!() else { return };
    let (apple, soundcloud) = (apple(anas_apple()), soundcloud(anas_soundcloud()));
    let navidrome = navidrome(anas_navidrome());
    signed_in_before(&world, APPLE, "ana");
    signed_in_before(&world, SOUNDCLOUD, "ana");
    let mut opium = Opium::open(&world);
    opium.sign_in_to_navidrome(&navidrome.url(), "ana");
    opium.until("Ana's libraries", anas_libraries_shown);
    // Opened once, a playlist and an album of Apple's are kept too, and the albums and artists.
    let mornings = opium.open_playlist(APPLE, "Ana's Mornings");
    assert_eq!(mornings, Ok(vec!["Ana's Coda".into(), "Ana's Aria".into()]));
    opium.open_the_lists();
    opium.until("Apple's albums and artists", |w| {
        w.albums.get(&APPLE).is_some_and(|l| l.complete)
            && w.artists.get(&APPLE).is_some_and(|l| l.complete)
    });
    let arias = opium.open_album(APPLE, "Arias");
    assert_eq!(arias, Ok(vec!["Ana's Aria".into(), "Ana's Ballad".into()]));
    opium.close();

    apple.out_of_reach();
    soundcloud.out_of_reach();
    navidrome.out_of_reach();
    let mut opium = Opium::open(&world);
    opium.until("the libraries kept", anas_libraries_shown);
    let out = |a: Account| matches!(a, Account::OutOfReach(_));
    opium.until("no service in reach", |w| {
        out(w.account(APPLE)) && out(w.account(SOUNDCLOUD)) && out(w.account(NAVIDROME))
    });
    assert!(anas_libraries_shown(opium.now()));
    assert_eq!(opium.open_playlist(APPLE, "Ana's Mornings"), mornings);
    assert_eq!(
        opium.open_playlist(SOUNDCLOUD, "Ana's Mixtape"),
        Err("SoundCloud isn't connected".into())
    );
    opium.open_the_lists();
    opium.until("Apple's albums and artists kept", |w| {
        w.albums
            .get(&APPLE)
            .is_some_and(|l| l.items == ["Arias", "Codas"])
            && w.artists
                .get(&APPLE)
                .is_some_and(|l| l.items == ["Alma", "Cato"])
    });
    assert_eq!(opium.open_album(APPLE, "Arias"), arias);
}

#[test]
fn a_library_read_in_part_says_so_and_is_not_kept() {
    let Some(world) = scenario!() else { return };
    let (apple, soundcloud) = (apple(anas_apple()), soundcloud(anas_soundcloud()));
    signed_in_before(&world, APPLE, "ana");
    signed_in_before(&world, SOUNDCLOUD, "ana");
    let likes = soundcloud.likes("ana");
    // A later page fails: SoundCloud's songs show as they come, Apple's once all are there.
    apple.fail_after(AppleMusic::SONGS, 1, 500);
    soundcloud.fail_after(&likes, 1, 500);
    let mut opium = Opium::open(&world);
    opium.until("both failures", |w| {
        w.has_songs(APPLE, &[])
            && w.has_songs(SOUNDCLOUD, &["Ana's Flip", "Ana's Edit"])
            && w.messages.len() == 2
    });
    // What is read whole after them is kept: they had their time to be.
    opium.open_the_lists();
    for title in ["Ana's Mornings", "Ana's Mixtape", "Arias"] {
        opium.until_kept(title);
    }
    opium.close_now();

    apple.out_of_reach();
    soundcloud.out_of_reach();
    let mut opium = Opium::open(&world);
    opium.until("both out of reach, their playlists as kept", |w| {
        [APPLE, SOUNDCLOUD]
            .iter()
            .all(|s| matches!(w.account(*s), Account::OutOfReach(_)))
            && w.playlists(APPLE) == ["Ana's Mornings"]
            && w.playlists(SOUNDCLOUD) == ["Ana's Mixtape"]
    });
    opium.settle();
    assert_eq!(opium.now().songs(APPLE), [""; 0]);
    assert_eq!(opium.now().songs(SOUNDCLOUD), [""; 0]);
}

#[test]
fn a_page_that_fails_leaves_the_library_kept() {
    let Some(world) = scenario!() else { return };
    let apple = apple(anas_apple());
    signed_in_before(&world, APPLE, "ana");
    let all = ["Ana's Aria", "Ana's Ballad", "Ana's Coda"];
    let mut opium = Opium::open(&world);
    opium.until("Ana's songs", |w| w.has_songs(APPLE, &all));
    opium.close();

    apple.account("ana-token", bens_apple());
    apple.fail(AppleMusic::SONGS, 500);
    let mut opium = Opium::open(&world);
    opium.until("the failure", |w| w.messages.len() == 1);
    assert!(opium.now().has_songs(APPLE, &all));
}

#[test]
fn a_service_that_answers_with_nothing_doesnt_empty_the_library() {
    let Some(world) = scenario!() else { return };
    let (apple, soundcloud) = (apple(anas_apple()), soundcloud(anas_soundcloud()));
    let navidrome = navidrome(anas_navidrome());
    signed_in_before(&world, APPLE, "ana");
    signed_in_before(&world, SOUNDCLOUD, "ana");
    let mut opium = Opium::open(&world);
    opium.sign_in_to_navidrome(&navidrome.url(), "ana");
    opium.until("Ana's libraries", anas_libraries_shown);
    opium.close();

    // No song any more; the playlists changed too, whose new names say that the answers came.
    let emptied = || Library::default().with_playlist(9, "Ana's Leftovers", &[]);
    apple.account("ana-token", emptied());
    soundcloud.account("ana", emptied());
    navidrome.account("ana", emptied());
    let songs_there = |w: &crate::app::Window| {
        w.songs(APPLE).len() == 3 && w.songs(SOUNDCLOUD).len() == 3 && w.songs(NAVIDROME).len() == 2
    };
    let (likes, songs) = (soundcloud.likes("ana"), Navidrome::view("search3"));
    let ping = Navidrome::view("ping");
    // The second time, what is kept is what the first left.
    for _ in 0..2 {
        let asked = [
            apple.requests_to(AppleMusic::SONGS).len(),
            soundcloud.requests_to(&likes).len(),
            navidrome.requests_to(&songs).len(),
        ];
        // The services answer once what was kept shows: it could replace their lists (`docs/parity.md`).
        apple.hold(AppleMusic::STOREFRONT);
        soundcloud.hold(SoundCloud::ME);
        navidrome.hold(&ping);
        let mut opium = Opium::open(&world);
        opium.until("the songs kept", songs_there);
        apple.release(AppleMusic::STOREFRONT);
        soundcloud.release(SoundCloud::ME);
        navidrome.release(&ping);
        apple.wait_answered(AppleMusic::SONGS, asked[0] + 1);
        soundcloud.wait_answered(&likes, asked[1] + 1);
        navidrome.wait_answered(&songs, asked[2] + 1);
        opium.until("the songs, beside the new playlists", |w| {
            songs_there(w)
                && [APPLE, SOUNDCLOUD, NAVIDROME]
                    .iter()
                    .all(|s| w.playlists(*s) == ["Ana's Leftovers"])
        });
        opium.close_now();
    }
}

#[test]
fn each_service_brings_its_albums_artists_and_recent_additions() {
    let Some(world) = scenario!() else { return };
    let (_apple, _soundcloud) = (apple(anas_apple()), soundcloud(anas_soundcloud()));
    let navidrome = navidrome(anas_navidrome());
    signed_in_before(&world, APPLE, "ana");
    signed_in_before(&world, SOUNDCLOUD, "ana");
    let mut opium = Opium::open(&world);
    opium.sign_in_to_navidrome(&navidrome.url(), "ana");
    opium.until("Ana's libraries", anas_libraries_shown);
    opium.open_the_lists();
    opium.until("every list", |w| {
        w.albums.len() == 2
            && w.albums
                .values()
                .chain(w.artists.values())
                .all(|l| l.complete)
            && w.artists.len() == 2
            && w.recent.len() == 3
            && [APPLE, SOUNDCLOUD, NAVIDROME]
                .iter()
                .all(|s| !w.newest(*s).is_empty())
    });
    let w = opium.now();
    assert_eq!(w.albums[&APPLE].items, ["Arias", "Codas"]);
    assert_eq!(w.albums[&NAVIDROME].items, ["Hymns", "Idylls"]);
    assert_eq!(w.artists[&APPLE].items, ["Alma", "Cato"]);
    assert_eq!(w.artists[&NAVIDROME].items, ["Hana", "Iris"]);
    assert_eq!(w.recent[&APPLE], ["Codas", "Arias"]);
    assert_eq!(w.recent[&NAVIDROME], ["Idylls", "Hymns"]);
    // The first page of the likes.
    assert_eq!(w.recent[&SOUNDCLOUD], ["Ana's Flip", "Ana's Edit"]);
    // The last added first, but for Navidrome's: its songs come in the server's order.
    assert_eq!(
        w.newest(APPLE),
        ["Ana's Coda", "Ana's Ballad", "Ana's Aria"]
    );
    assert_eq!(
        w.newest(SOUNDCLOUD),
        ["Ana's Flip", "Ana's Edit", "Ana's Demo"]
    );
    assert_eq!(w.newest(NAVIDROME), ["Ana's Hymn", "Ana's Idyll"]);
}

#[test]
fn a_folder_of_music_files_is_a_library_beside_the_services() {
    let Some(world) = scenario!() else { return };
    let folder = world.dir().join("music");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("Tape One.wav"), a_wav(1)).unwrap();
    let chosen = || Settings {
        folders: vec![folder.clone()],
        ..Settings::default()
    };
    let mut opium = Opium::open_with(&world, chosen());
    opium.until("the file", |w| {
        w.has_songs(FILES, &["Tape One"]) && w.files == Some((1, false))
    });
    // One more, put there while Opium is open.
    std::fs::write(folder.join("Tape Two.wav"), a_wav(2)).unwrap();
    opium.until("both files", |w| {
        w.has_songs(FILES, &["Tape One", "Tape Two"])
    });
    assert_eq!(opium.play(FILES, "Tape Two"), Ok(a_wav(2)));
    opium.close();

    // Without folders any longer, no files.
    let mut opium = Opium::open(&world);
    opium.settle();
    assert_eq!(opium.now().files, None);
    assert_eq!(opium.now().songs(FILES), [""; 0]);
}

#[test]
fn a_playlist_of_opiums_own_holds_songs_of_any_service_and_outlives_them() {
    let Some(world) = scenario!() else { return };
    let (_apple, _soundcloud) = (apple(anas_apple()), soundcloud(anas_soundcloud()));
    signed_in_before(&world, APPLE, "ana");
    signed_in_before(&world, SOUNDCLOUD, "ana");
    let mut opium = Opium::open(&world);
    opium.until("both libraries", |w| {
        w.songs(APPLE).len() == 3 && w.songs(SOUNDCLOUD).len() == 3
    });
    opium.make_playlist(
        "For the road",
        &[(SOUNDCLOUD, "Ana's Demo"), (APPLE, "Ana's Coda")],
    );
    let songs = Ok(vec!["Ana's Demo".to_owned(), "Ana's Coda".to_owned()]);
    opium.until("the playlist", |w| {
        w.playlists(Service::Opium) == ["For the road"]
    });
    assert_eq!(opium.open_playlist(Service::Opium, "For the road"), songs);
    opium.sign_out(APPLE);
    opium.sign_out(SOUNDCLOUD);
    opium.close();

    let mut opium = Opium::open(&world);
    opium.until("the playlist still", |w| {
        w.playlists(Service::Opium) == ["For the road"]
    });
    assert_eq!(opium.open_playlist(Service::Opium, "For the road"), songs);
}

#[test]
fn an_album_opens_with_its_songs() {
    let Some(world) = scenario!() else { return };
    let (_apple, navidrome) = (apple(anas_apple()), navidrome(anas_navidrome()));
    signed_in_before(&world, APPLE, "ana");
    let mut opium = Opium::open(&world);
    opium.sign_in_to_navidrome(&navidrome.url(), "ana");
    opium.until("Ana's libraries", |w| {
        w.songs(APPLE).len() == 3 && w.songs(NAVIDROME).len() == 2
    });
    opium.open_the_lists();
    opium.until("the albums", |w| {
        [(APPLE, "Arias"), (NAVIDROME, "Hymns")]
            .iter()
            .all(|(s, a)| {
                w.albums
                    .get(s)
                    .is_some_and(|l| l.items.iter().any(|t| t == a))
            })
    });
    let arias = opium.open_album(APPLE, "Arias");
    assert_eq!(arias, Ok(vec!["Ana's Aria".into(), "Ana's Ballad".into()]));
    let hymns = opium.open_album(NAVIDROME, "Hymns");
    assert_eq!(hymns, Ok(vec!["Ana's Hymn".into()]));
}
