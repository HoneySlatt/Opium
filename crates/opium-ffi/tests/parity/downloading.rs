//! Downloading songs, to play them offline.

use fake_services::scenario;
use fake_services::scenario::{World, holds};
use fake_services::{Navidrome, SoundCloud};

use crate::app::{Download, Opium, Why};
use crate::services::*;

/// Opium with its downloads, signed in to Ana's server, whose songs were listed.
fn opened(world: &World, navidrome: &Navidrome) -> Opium {
    let opium = Opium::open_with_downloads(world);
    let server = opium.sign_in_to_navidrome(&navidrome.url(), "ana");
    server.expect("signed in");
    opium.songs(NAVIDROME).expect("the songs");
    opium
}

#[test]
fn a_song_downloaded_plays_from_the_phone_alone() {
    let Some(world) = scenario!() else { return };
    let soundcloud = soundcloud(anas_soundcloud());
    let navidrome = navidrome(anas_navidrome());
    let opium = opened(&world, &navidrome);
    opium.sign_in_to_soundcloud("ana").expect("signed in");
    opium.songs(SOUNDCLOUD).expect("the songs");
    opium.download(SOUNDCLOUD, &["Ana's Demo"]);
    opium.download(NAVIDROME, &["Ana's Hymn"]);
    opium.until("both songs kept", |d| {
        d.kept() == ["Ana's Demo", "Ana's Hymn"]
    });
    // Sealed: none of their sound is there to copy.
    for sound in [SoundCloud::heard(31), Navidrome::file(51)] {
        let part = &sound[sound.len() - 64..];
        assert!(!holds(world.dir(), part), "sound in the clear");
    }
    opium.close();

    soundcloud.out_of_reach();
    navidrome.out_of_reach();
    let opium = Opium::open_with_downloads(&world);
    opium.until("both songs still there", |d| {
        d.kept() == ["Ana's Demo", "Ana's Hymn"]
            && d.download(NAVIDROME, "so-51") == Some(&Download::Kept)
    });
    assert_eq!(opium.play_kept("Ana's Demo"), Some(SoundCloud::heard(31)));
    assert_eq!(opium.play_kept("Ana's Hymn"), Some(Navidrome::file(51)));
}

#[test]
fn what_the_phone_cant_decrypt_says_to_open_opium_on_the_computer() {
    let Some(world) = scenario!() else { return };
    let _apple = apple(anas_apple());
    let opium = Opium::open_with_downloads(&world);
    opium.sign_in_to_apple("ana-token").expect("signed in");
    opium.songs(APPLE).expect("the songs");
    opium.download(APPLE, &["Ana's Aria"]);
    let why = Download::Failed("Comes through your computer: open Opium on it".into());
    opium.until("why it isn't kept", |d| {
        d.download(APPLE, "11") == Some(&why)
    });
}

#[test]
fn songs_come_in_turn_and_one_that_fails_leaves_the_others() {
    let Some(world) = scenario!() else { return };
    let soundcloud = soundcloud(anas_soundcloud());
    let opium = Opium::open_with_downloads(&world);
    opium.sign_in_to_soundcloud("ana").expect("signed in");
    opium.songs(SOUNDCLOUD).expect("the songs");
    soundcloud.fail("/32/playlist", 500);
    soundcloud.hold("/31/playlist");
    opium.download(SOUNDCLOUD, &["Ana's Demo", "Ana's Edit", "Ana's Flip"]);
    opium.until("the last one waiting", |d| {
        d.download(SOUNDCLOUD, "33") == Some(&Download::Waiting)
    });
    assert!(opium.downloading());
    soundcloud.release("/31/playlist");
    opium.until("how all three ended", |d| {
        d.kept() == ["Ana's Demo", "Ana's Flip"]
            && matches!(d.download(SOUNDCLOUD, "32"), Some(Download::Failed(_)))
    });
    // Asked for again once its service answers, it comes.
    soundcloud.mend("/32/playlist");
    opium.download(SOUNDCLOUD, &["Ana's Edit"]);
    opium.until("all three", |d| d.kept().len() == 3);
}

#[test]
fn a_download_removed_is_gone_for_good() {
    let Some(world) = scenario!() else { return };
    let navidrome = navidrome(anas_navidrome());
    let opium = opened(&world, &navidrome);
    opium.download(NAVIDROME, &["Ana's Hymn", "Ana's Idyll"]);
    opium.until("both kept", |d| d.kept().len() == 2);
    opium.remove_download(NAVIDROME, "Ana's Hymn");
    opium.until("one gone", |d| {
        d.kept() == ["Ana's Idyll"] && d.download(NAVIDROME, "so-51") == Some(&Download::Gone)
    });
    assert_eq!(opium.play_kept("Ana's Hymn"), None);
    opium.close();
    let opium = opened(&world, &navidrome);
    opium.until("the other alone", |d| d.kept() == ["Ana's Idyll"]);
    opium.remove_all_downloads();
    opium.until("none left", |d| d.kept().is_empty());
    assert_eq!(opium.play_kept("Ana's Idyll"), None);
}

/// The songs kept stay, and those of the user's own server play on; what was coming is called off.
#[test]
fn a_sign_out_keeps_the_downloads_and_calls_off_those_to_come() {
    let Some(world) = scenario!() else { return };
    let navidrome = navidrome(anas_navidrome());
    let opium = opened(&world, &navidrome);
    opium.download(NAVIDROME, &["Ana's Hymn"]);
    opium.until("one kept", |d| d.kept() == ["Ana's Hymn"]);
    let stream = Navidrome::view("stream");
    navidrome.hold(&stream);
    opium.download(NAVIDROME, &["Ana's Idyll"]);
    navidrome.wait_for(&stream, 2);
    opium.sign_out(NAVIDROME);
    navidrome.release(&stream);
    opium.until("the other called off", |d| {
        d.download(NAVIDROME, "so-52") == Some(&Download::Gone)
    });
    opium.until("the first still kept", |d| d.kept() == ["Ana's Hymn"]);
    assert_eq!(opium.play_kept("Ana's Hymn"), Some(Navidrome::file(51)));
}

#[test]
fn without_their_whole_key_the_downloads_dont_open() {
    let Some(world) = scenario!() else { return };
    let opium = Opium::open(&world);
    let why = "the downloads' key isn't 32 bytes".to_owned();
    let opened = opium.open_downloads(vec![7; 31]).map(|_| ());
    assert_eq!(opened, Err(Why::Said(why)));
}
