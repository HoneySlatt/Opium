//! Signing out of a service, and turning one off: what goes, what stops, and what was under way for the
//! account that left and must never come back.

use fake_services::scenario;
use fake_services::scenario::{World, holds};
use fake_services::{AppleMusic, Navidrome, SoundCloud};

use crate::app::{Account, Download, Opium, Service, Settings, signed_in_before};
use crate::services::*;

const APPLE: Service = Service::AppleMusic;
const SOUNDCLOUD: Service = Service::SoundCloud;
const NAVIDROME: Service = Service::Navidrome;

#[test]
fn a_sign_out_takes_the_account_off_the_window_and_the_disk() {
    let Some(world) = scenario!() else { return };
    let (_apple, _soundcloud) = (apple(anas_apple()), soundcloud(anas_soundcloud()));
    let navidrome = navidrome(anas_navidrome());
    signed_in_before(&world, APPLE, "ana");
    signed_in_before(&world, SOUNDCLOUD, "ana");
    let mut opium = Opium::open(&world);
    opium.sign_in_to_navidrome(&navidrome.url(), "ana");
    opium.until("all three libraries", |w| {
        w.songs(APPLE).len() == 3 && w.songs(SOUNDCLOUD).len() == 3 && w.songs(NAVIDROME).len() == 2
    });
    opium.open_the_lists();
    opium.until("the lists", |w| {
        w.albums.len() == 2 && w.artists.len() == 2 && w.recent.len() == 3
    });
    for service in [APPLE, SOUNDCLOUD, NAVIDROME] {
        opium.sign_out(service);
    }
    opium.until("no list left", |w| {
        [APPLE, SOUNDCLOUD, NAVIDROME].iter().all(|s| {
            w.has_songs(*s, &[])
                && w.playlists(*s).is_empty()
                && w.newest(*s).is_empty()
                && w.albums.get(s).is_some_and(|l| l.items.is_empty())
                && w.artists.get(s).is_some_and(|l| l.items.is_empty())
                && w.recent.get(s).is_some_and(Vec::is_empty)
        })
    });
    opium.close();
    // Neither what the services gave, nor a sign-in, is left in any file.
    for left in ["Ana's", "ana-token", "ana-refresh"] {
        assert!(!holds(world.dir(), left), "{left:?} is left on the disk");
    }
    let mut opium = Opium::open(&world);
    opium.until("still signed out", |w| {
        [APPLE, SOUNDCLOUD, NAVIDROME]
            .iter()
            .all(|s| w.account(*s) == Account::SignedOut)
    });
}

/// Ana signs out while a service answers her, then Ben signs in: nothing asked for Ana comes back, on the
/// window or on the disk. Ben's own library, shown and kept, says that the answers for Ana, sent before
/// his, had their time.
#[test]
fn nothing_of_an_account_signed_out_comes_back_from_navidrome() {
    let Some(world) = scenario!() else { return };
    let navidrome = navidrome(anas_navidrome());
    navidrome.account("ben", bens_navidrome());
    let (ping, playlists) = (Navidrome::view("ping"), Navidrome::view("getPlaylists"));
    let (songs, stream) = (Navidrome::view("search3"), Navidrome::view("stream"));
    let mut opium = Opium::open(&world);

    // Out while the sign-in is under way: it never took place.
    navidrome.hold(&ping);
    opium.sign_in_to_navidrome(&navidrome.url(), "ana");
    navidrome.wait_for(&ping, 1);
    opium.sign_out(NAVIDROME);
    opium.settle();
    navidrome.release(&ping);
    opium.until("how the sign-in ended", |w| {
        w.messages == ["Navidrome: signed out of the service meanwhile"]
    });
    opium.settle();
    assert_eq!(opium.now().account(NAVIDROME), Account::SignedOut);
    assert!(!holds(&world.dir().join("config"), "\"ana\""));

    // Out while the library comes, and a song.
    for held in [&playlists, &songs, &stream] {
        navidrome.hold(held);
    }
    opium.sign_in_to_navidrome(&navidrome.url(), "ana");
    opium.until("Ana connected", |w| w.connected(NAVIDROME));
    let song = opium.start_number(NAVIDROME, "so-51");
    opium.open_the_lists();
    for held in [&playlists, &songs, &stream] {
        navidrome.wait_for(held, 1);
    }
    opium.sign_out(NAVIDROME);
    opium.settle();
    for held in [&playlists, &songs, &stream] {
        navidrome.release(held);
    }
    assert_eq!(
        opium.hear(song),
        Err("signed out of the service meanwhile".to_owned())
    );
    opium.sign_in_to_navidrome(&navidrome.url(), "ben");
    opium.until("Ben's library", |w| w.has_songs(NAVIDROME, &["Ben's Jam"]));
    for title in ["Ana's Hymn", "Ana's Sundays"] {
        assert!(!opium.now().ever_showed(title), "{title:?} was shown");
    }
    opium.close();
    let mut opium = Opium::open(&world);
    opium.until("Ben's library again", |w| {
        w.has_songs(NAVIDROME, &["Ben's Jam"])
    });
    assert!(!holds(world.dir(), "Ana's"), "something of Ana's is kept");
    assert!(!opium.now().ever_showed("Ana's Hymn"));
}

#[test]
fn nothing_of_an_account_signed_out_comes_back_from_apple() {
    let Some(world) = scenario!() else { return };
    let apple = apple(anas_apple());
    apple.account("ben-token", bens_apple());
    let mut opium = Opium::open(&world);
    opium.until("Apple signed out", |w| {
        w.account(APPLE) == Account::SignedOut
    });

    // Out while the browser is open: what it brings is not kept.
    opium.sign_in_to_apple();
    world.browser().wait_open();
    opium.sign_out(APPLE);
    opium.settle();
    world.browser().sign_in_to_apple("ana-token");
    opium.until("how the sign-in ended", |w| {
        w.messages == ["Sign-in didn't finish: signed out of the service meanwhile"]
    });
    assert!(!holds(&world.dir().join("config"), "ana-token"));
    opium.close();

    // Out while the library comes, and a song's licence.
    signed_in_before(&world, APPLE, "ana");
    apple.hold(AppleMusic::SONGS);
    apple.hold(AppleMusic::PLAYBACK);
    let mut opium = Opium::open(&world);
    opium.until("Ana connected", |w| w.connected(APPLE));
    let song = opium.start_number(APPLE, "11");
    opium.open_the_lists();
    apple.wait_for(AppleMusic::SONGS, 1);
    apple.wait_for(AppleMusic::PLAYBACK, 1);
    opium.sign_out(APPLE);
    assert_eq!(
        opium.hear(song),
        Err("signed out of the service meanwhile".to_owned())
    );
    apple.release(AppleMusic::SONGS);
    apple.release(AppleMusic::PLAYBACK);
    opium.close();
    signed_in_before(&world, APPLE, "ben");
    let mut opium = Opium::open(&world);
    opium.until("Ben's library", |w| w.has_songs(APPLE, &["Ben's Beat"]));
    assert!(!opium.now().ever_showed("Ana's Aria"));
    opium.close();
    assert!(!holds(world.dir(), "Ana's"), "something of Ana's is kept");
    assert!(
        apple.requests_to(AppleMusic::LICENCE).is_empty(),
        "a licence was asked for the account that left"
    );
}

#[test]
fn nothing_of_an_account_signed_out_comes_back_from_soundcloud() {
    let Some(world) = scenario!() else { return };
    let soundcloud = soundcloud(anas_soundcloud());
    soundcloud.account("ben", bens_soundcloud());
    let navidrome = navidrome(anas_navidrome());
    signed_in_before(&world, SOUNDCLOUD, "ana");

    // Out while she is connected again: neither she nor her new tokens, come once Ben is there, take his
    // place. Navidrome's songs, read since, say that they had their time.
    soundcloud.lapse("ana");
    soundcloud.hold(SoundCloud::RENEW);
    let mut opium = Opium::open(&world);
    soundcloud.wait_for(SoundCloud::RENEW, 1);
    opium.sign_out(SOUNDCLOUD);
    opium.settle();
    opium.sign_in_to_soundcloud();
    world.browser().sign_in_to_soundcloud("ben");
    opium.until("Ben's likes", |w| {
        w.has_songs(SOUNDCLOUD, &["Ben's Groove"])
    });
    let asked = soundcloud.requests_to(SoundCloud::ME).len();
    soundcloud.release(SoundCloud::RENEW);
    // Whose the new token is: the last thing asked before she would be connected.
    soundcloud.wait_answered(SoundCloud::ME, asked + 1);
    opium.sign_in_to_navidrome(&navidrome.url(), "ana");
    opium.until("a library read since", |w| w.songs(NAVIDROME).len() == 2);
    assert_eq!(
        opium.now().account(SOUNDCLOUD),
        Account::Connected("ben".into())
    );
    opium.close();
    assert!(!holds(&world.dir().join("config"), "ana-token"));
    assert!(!holds(&world.dir().join("config"), "ana-refresh"));
    let mut opium = Opium::open(&world);
    opium.until("Ben still", |w| w.has_songs(SOUNDCLOUD, &["Ben's Groove"]));
}

/// Ana's lists, asked for and answered once she has left; Ben's library, shown after, says that they had
/// their time.
#[test]
fn no_list_of_an_account_signed_out_comes_back() {
    let Some(world) = scenario!() else { return };
    let navidrome = navidrome(anas_navidrome());
    navidrome.account("ben", bens_navidrome());
    let mut opium = Opium::open(&world);
    opium.sign_in_to_navidrome(&navidrome.url(), "ana");
    opium.until("Ana's songs", |w| {
        w.has_songs(NAVIDROME, &["Ana's Hymn", "Ana's Idyll"])
    });
    let (songs, albums) = (Navidrome::view("search3"), Navidrome::view("getAlbumList2"));
    let artists = Navidrome::view("getArtists");
    let held = [(&songs, 1), (&albums, 2), (&artists, 1)]
        .map(|(view, more)| (view, navidrome.requests_to(view).len() + more));
    for (view, _) in held {
        navidrome.hold(view);
    }
    opium.open_the_lists();
    for (view, times) in held {
        navidrome.wait_for(view, times);
    }
    opium.sign_out(NAVIDROME);
    opium.settle();
    for (view, times) in held {
        navidrome.release(view);
        navidrome.wait_answered(view, times);
    }
    opium.sign_in_to_navidrome(&navidrome.url(), "ben");
    opium.until("Ben's library", |w| w.has_songs(NAVIDROME, &["Ben's Jam"]));
    let w = opium.now();
    assert_eq!(w.newest(NAVIDROME), [""; 0], "Ana's newest songs");
    assert_eq!(w.albums[&NAVIDROME].items, [""; 0], "Ana's albums");
    assert_eq!(w.artists[&NAVIDROME].items, [""; 0], "Ana's artists");
    assert_eq!(w.recent[&NAVIDROME], [""; 0], "Ana's additions");
    opium.close();
    assert!(
        !holds(&world.dir().join("cache"), "so-51"),
        "Ana's newest songs are kept"
    );
}

/// Ana's lists on Apple Music, asked for and answered once she has left. Navidrome's library, read since,
/// says that they had their time.
#[test]
fn no_list_of_apples_comes_back() {
    let Some(world) = scenario!() else { return };
    let (apple, navidrome) = (apple(anas_apple()), navidrome(anas_navidrome()));
    signed_in_before(&world, APPLE, "ana");
    let mut opium = Opium::open(&world);
    opium.until("Ana's songs", |w| {
        w.has_songs(APPLE, &["Ana's Aria", "Ana's Ballad", "Ana's Coda"])
    });
    let lists = [
        AppleMusic::SONGS,
        "/v1/me/library/albums",
        "/v1/me/library/artists",
        "/v1/me/library/recently-added",
    ];
    let asked = lists.map(|list| apple.requests_to(list).len());
    for list in lists {
        apple.hold(list);
    }
    opium.open_the_lists();
    for (list, asked) in lists.iter().zip(asked) {
        apple.wait_for(list, asked + 1);
    }
    opium.sign_out(APPLE);
    opium.settle();
    for (list, asked) in lists.iter().zip(asked) {
        apple.release(list);
        apple.wait_answered(list, asked + 1);
    }
    opium.sign_in_to_navidrome(&navidrome.url(), "ana");
    opium.until("a library read since", |w| w.songs(NAVIDROME).len() == 2);
    let w = opium.now();
    assert_eq!(w.albums[&APPLE].items, [""; 0], "Ana's albums");
    assert_eq!(w.artists[&APPLE].items, [""; 0], "Ana's artists");
    assert_eq!(w.recent[&APPLE], [""; 0], "Ana's additions");
    assert_eq!(w.newest(APPLE), [""; 0], "Ana's newest songs");
    opium.close();
    for left in ["Ana's Aria", "Arias", "Alma"] {
        assert!(!holds(&world.dir().join("cache"), left), "{left:?} is kept");
    }
}

/// The same of SoundCloud, whose likes are its recent additions and its library.
#[test]
fn no_like_of_an_account_signed_out_comes_back() {
    let Some(world) = scenario!() else { return };
    let (soundcloud, navidrome) = (soundcloud(anas_soundcloud()), navidrome(anas_navidrome()));
    signed_in_before(&world, SOUNDCLOUD, "ana");
    let mut opium = Opium::open(&world);
    opium.until("Ana's likes", |w| w.songs(SOUNDCLOUD).len() == 3);
    // Its newest songs, then its recent likes.
    let newest = soundcloud.likes("ana");
    let lists = [newest.replace("track_likes", "likes"), newest];
    let asked = lists
        .each_ref()
        .map(|list| soundcloud.requests_to(list).len());
    for list in &lists {
        soundcloud.hold(list);
    }
    opium.open_the_lists();
    for (list, asked) in lists.iter().zip(asked) {
        soundcloud.wait_for(list, asked + 1);
    }
    opium.sign_out(SOUNDCLOUD);
    opium.settle();
    for (list, asked) in lists.iter().zip(asked) {
        soundcloud.release(list);
        soundcloud.wait_answered(list, asked + 1);
    }
    opium.sign_in_to_navidrome(&navidrome.url(), "ana");
    opium.until("a library read since", |w| w.songs(NAVIDROME).len() == 2);
    assert_eq!(opium.now().recent[&SOUNDCLOUD], [""; 0], "Ana's likes");
}

#[test]
fn no_search_of_an_account_signed_out_comes_back() {
    let Some(world) = scenario!() else { return };
    let navidrome = navidrome(anas_navidrome());
    navidrome.account("ben", bens_navidrome());
    let songs = Navidrome::view("search3");
    let mut opium = Opium::open(&world);
    opium.sign_in_to_navidrome(&navidrome.url(), "ana");
    opium.until("Ana's songs", |w| w.songs(NAVIDROME).len() == 2);
    let times = navidrome.requests_to(&songs).len() + 1;
    navidrome.hold(&songs);
    let search = opium.search("Ana", None);
    navidrome.wait_for(&songs, times);
    opium.sign_out(NAVIDROME);
    opium.settle();
    navidrome.release(&songs);
    navidrome.wait_answered(&songs, times);
    opium.sign_in_to_navidrome(&navidrome.url(), "ben");
    opium.until("Ben's library", |w| w.has_songs(NAVIDROME, &["Ben's Jam"]));
    assert!(
        !opium.has_found(&search),
        "Ana's songs were found after she left"
    );
}

#[test]
fn no_song_of_soundcloud_plays_for_an_account_signed_out() {
    let Some(world) = scenario!() else { return };
    let soundcloud = soundcloud(anas_soundcloud());
    signed_in_before(&world, SOUNDCLOUD, "ana");
    let mut opium = Opium::open(&world);
    opium.until("Ana's likes", |w| w.songs(SOUNDCLOUD).len() == 3);
    soundcloud.hold("/31/playlist");
    let song = opium.start(SOUNDCLOUD, "Ana's Demo");
    soundcloud.wait_for("/31/playlist", 1);
    opium.sign_out(SOUNDCLOUD);
    opium.settle();
    soundcloud.release("/31/playlist");
    assert_eq!(
        opium.hear(song),
        Err("signed out of the service meanwhile".to_owned())
    );
}

#[test]
fn a_sign_in_to_soundcloud_open_at_a_sign_out_connects_nothing() {
    let Some(world) = scenario!() else { return };
    let _soundcloud = soundcloud(anas_soundcloud());
    let mut opium = Opium::open(&world);
    opium.until("SoundCloud signed out", |w| {
        w.account(SOUNDCLOUD) == Account::SignedOut
    });
    opium.sign_in_to_soundcloud();
    world.browser().wait_open();
    opium.sign_out(SOUNDCLOUD);
    opium.settle();
    world.browser().sign_in_to_soundcloud("ana");
    opium.until("how the sign-in ended", |w| w.messages.len() == 1);
    assert_eq!(
        opium.now().messages,
        ["Sign-in didn't finish: signed out of the service meanwhile"]
    );
    assert!(!holds(&world.dir().join("config"), "ana-token"));
}

/// Apple's answer on the subscription, asked for Ana, comes once she has left: it doesn't let what she
/// downloaded play again.
#[test]
fn a_subscription_confirmed_after_a_sign_out_lets_nothing_play() {
    let Some(world) = scenario!() else { return };
    let (apple, navidrome) = (apple(anas_apple()), navidrome(anas_navidrome()));
    signed_in_before(&world, APPLE, "ana");
    let mut opium = Opium::open_with_downloads(&world);
    opium.until("Ana's songs", |w| w.songs(APPLE).len() == 3);
    opium.download(APPLE, &["Ana's Aria"]);
    opium.until("it kept", |w| {
        w.kept() == ["Ana's Aria"] && w.download("Ana's Aria") == Some(&Download::Kept)
    });
    opium.close();
    let asked = apple.requests_to(AppleMusic::SUBSCRIPTION).len();
    apple.hold(AppleMusic::SUBSCRIPTION);
    let mut opium = Opium::open_with_downloads(&world);
    apple.wait_for(AppleMusic::SUBSCRIPTION, asked + 1);
    opium.sign_out(APPLE);
    opium.until("it stopped", |w| {
        w.download("Ana's Aria") == Some(&Download::Expired)
    });
    apple.release(AppleMusic::SUBSCRIPTION);
    apple.wait_answered(AppleMusic::SUBSCRIPTION, asked + 1);
    opium.sign_in_to_navidrome(&navidrome.url(), "ana");
    opium.until("a library read since", |w| w.songs(NAVIDROME).len() == 2);
    assert_eq!(
        opium.now().download("Ana's Aria"),
        Some(&Download::Expired),
        "it plays again for an account that left"
    );
}

#[test]
fn a_sign_out_takes_the_browsers_profile_off_the_disk() {
    let Some(world) = scenario!() else { return };
    let (_apple, _soundcloud) = (apple(anas_apple()), soundcloud(anas_soundcloud()));
    signed_in_before(&world, APPLE, "ana");
    signed_in_before(&world, SOUNDCLOUD, "ana");
    let config = world.dir().join("config/opium");
    for service in ["apple-music", "soundcloud"] {
        let profile = config.join(service).join("browser-profile/Default");
        std::fs::create_dir_all(&profile).unwrap();
        std::fs::write(profile.join("Cookies"), format!("{service} left-by-ana")).unwrap();
    }
    std::fs::write(config.join("soundcloud/datadome"), "guard left-by-ana").unwrap();
    let mut opium = Opium::open(&world);
    opium.until("both connected", |w| {
        w.connected(APPLE) && w.connected(SOUNDCLOUD)
    });
    opium.sign_out(APPLE);
    opium.sign_out(SOUNDCLOUD);
    opium.close();
    for left in [
        "apple-music left-by-ana",
        "soundcloud left-by-ana",
        "guard left-by-ana",
    ] {
        assert!(!holds(&config, left), "{left:?} is left on the disk");
    }
}

/// Her albums and her artists too, which say nothing of Ana.
#[test]
fn a_sign_out_takes_every_list_off_the_disk() {
    let Some(world) = scenario!() else { return };
    let _apple = apple(anas_apple());
    signed_in_before(&world, APPLE, "ana");
    let mut opium = Opium::open(&world);
    opium.until("Ana's songs", |w| w.songs(APPLE).len() == 3);
    opium.open_the_lists();
    opium.until_apples_lists_are_kept();
    opium.sign_out(APPLE);
    opium.settle();
    opium.close();
    for left in ["Ana's Aria", "Arias", "Alma"] {
        assert!(
            !holds(&world.dir().join("cache"), left),
            "{left:?} is left on the disk"
        );
    }
}

/// A library still being read as Ana leaves, or as she turns the service off, never comes.
fn a_library_under_way_never_comes(world: &World, leave: fn(&mut Opium, Service)) {
    let (apple, soundcloud) = (apple(anas_apple()), soundcloud(anas_soundcloud()));
    let navidrome = navidrome(anas_navidrome());
    signed_in_before(world, APPLE, "ana");
    signed_in_before(world, SOUNDCLOUD, "ana");
    let likes = soundcloud.likes("ana");
    apple.hold(AppleMusic::SONGS);
    soundcloud.hold(&likes);
    let mut opium = Opium::open(world);
    apple.wait_for(AppleMusic::SONGS, 1);
    soundcloud.wait_for(&likes, 1);
    leave(&mut opium, APPLE);
    leave(&mut opium, SOUNDCLOUD);
    opium.settle();
    apple.release(AppleMusic::SONGS);
    soundcloud.release(&likes);
    apple.wait_answered(AppleMusic::SONGS, 1);
    soundcloud.wait_answered(&likes, 1);
    opium.sign_in_to_navidrome(&navidrome.url(), "ana");
    opium.until("a library read since", |w| w.songs(NAVIDROME).len() == 2);
    assert_eq!(opium.now().songs(APPLE), [""; 0], "Ana's songs");
    assert_eq!(opium.now().songs(SOUNDCLOUD), [""; 0], "Ana's likes");
    opium.close();
}

#[test]
fn a_library_under_way_at_a_sign_out_never_comes() {
    let Some(world) = scenario!() else { return };
    a_library_under_way_never_comes(&world, Opium::sign_out);
    assert!(!holds(&world.dir().join("cache"), "Ana's Aria"));
    assert!(!holds(&world.dir().join("cache"), "Ana's Flip"));
}

#[test]
fn a_service_turned_off_is_left_alone_and_stays_signed_in() {
    let Some(world) = scenario!() else { return };
    let apple = apple(anas_apple());
    signed_in_before(&world, APPLE, "ana");
    let off = Settings {
        off: vec![APPLE],
        ..Settings::default()
    };
    let mut opium = Opium::open_with(&world, off);
    opium.until("the others signed out", |w| {
        w.account(SOUNDCLOUD) == Account::SignedOut && w.account(NAVIDROME) == Account::SignedOut
    });
    assert!(apple.requests().is_empty(), "asked though turned off");

    opium.turn(APPLE, true);
    opium.until("Ana's library", |w| w.songs(APPLE).len() == 3);
    opium.turn(APPLE, false);
    let song = opium.start_number(APPLE, "11");
    assert_eq!(opium.hear(song), Err("Apple Music isn't connected".into()));

    opium.turn(APPLE, true);
    opium.until("Ana's library again", |w| w.songs(APPLE).len() == 3);
}

/// Navidrome's songs, asked for and shown after, say that what the connect found had its time.
#[test]
fn a_service_turned_off_while_it_connects_stays_off() {
    let Some(world) = scenario!() else { return };
    let (apple, navidrome) = (apple(anas_apple()), navidrome(anas_navidrome()));
    signed_in_before(&world, APPLE, "ana");
    apple.hold(AppleMusic::STOREFRONT);
    let mut opium = Opium::open(&world);
    apple.wait_for(AppleMusic::STOREFRONT, 1);
    opium.turn(APPLE, false);
    opium.settle();
    apple.release(AppleMusic::STOREFRONT);
    apple.wait_answered(AppleMusic::STOREFRONT, 1);
    opium.sign_in_to_navidrome(&navidrome.url(), "ana");
    opium.until("Ana's songs of Navidrome", |w| {
        w.songs(NAVIDROME).len() == 2
    });
    assert!(!opium.now().connected(APPLE));
    assert!(!opium.now().ever_showed("Ana's Aria"));
    let song = opium.start_number(APPLE, "11");
    assert_eq!(opium.hear(song), Err("Apple Music isn't connected".into()));
}

#[test]
fn a_library_under_way_as_its_service_is_turned_off_never_comes() {
    let Some(world) = scenario!() else { return };
    a_library_under_way_never_comes(&world, |opium, service| opium.turn(service, false));
}

/// The playlists alone, read again after one was edited, and answered once Ana has left.
#[test]
fn no_playlist_read_again_comes_back_after_a_sign_out() {
    let Some(world) = scenario!() else { return };
    let navidrome = navidrome(anas_navidrome());
    navidrome.account("ben", bens_navidrome());
    let playlists = Navidrome::view("getPlaylists");
    let mut opium = Opium::open(&world);
    opium.sign_in_to_navidrome(&navidrome.url(), "ana");
    opium.until("Ana's library", |w| {
        w.songs(NAVIDROME).len() == 2 && w.playlists(NAVIDROME) == ["Ana's Sundays"]
    });
    let times = navidrome.requests_to(&playlists).len() + 1;
    navidrome.hold(&playlists);
    opium.read_playlists_again();
    navidrome.wait_for(&playlists, times);
    opium.sign_out(NAVIDROME);
    opium.settle();
    assert_eq!(opium.now().playlists(NAVIDROME), [""; 0]);
    // Ben's own stay on their way: only Ana's could show.
    navidrome.release(&playlists);
    navidrome.wait_answered(&playlists, times);
    navidrome.hold(&playlists);
    opium.sign_in_to_navidrome(&navidrome.url(), "ben");
    navidrome.wait_for(&playlists, times + 1);
    opium.settle();
    assert_eq!(opium.now().playlists(NAVIDROME), [""; 0], "Ana's playlists");
    navidrome.release(&playlists);
    opium.until("Ben's library", |w| w.has_songs(NAVIDROME, &["Ben's Jam"]));
}

/// What the user asked for just before closing the window, and a token being renewed, whose old one serves
/// no more: neither is cut short while the process ends.
#[test]
fn closing_the_window_cuts_nothing_asked_before() {
    let Some(world) = scenario!() else { return };
    let (soundcloud, navidrome) = (soundcloud(anas_soundcloud()), navidrome(anas_navidrome()));
    signed_in_before(&world, SOUNDCLOUD, "ana");
    soundcloud.lapse("ana");
    soundcloud.hold(SoundCloud::RENEW);
    let mut opium = Opium::open(&world);
    opium.sign_in_to_navidrome(&navidrome.url(), "ana");
    opium.until("Ana's songs", |w| w.songs(NAVIDROME).len() == 2);
    soundcloud.wait_for(SoundCloud::RENEW, 1);
    opium.like(NAVIDROME, "Ana's Hymn");
    opium.leave();
    navidrome.wait_for(&Navidrome::view("star"), 1);
    let asked = soundcloud.requests_to(SoundCloud::ME).len();
    soundcloud.release(SoundCloud::RENEW);
    // Asked again with the new token, once it is kept.
    soundcloud.wait_answered(SoundCloud::ME, asked + 1);
    let mut opium = Opium::open(&world);
    opium.until("Ana still signed in", |w| w.connected(SOUNDCLOUD));
    assert_eq!(soundcloud.requests_to(SoundCloud::RENEW).len(), 1);
}
