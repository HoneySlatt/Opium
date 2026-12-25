//! Playing: what the phone's player is given to read, and the licences for its own CDM.

use fake_services::song_file::KEY_ID;
use fake_services::{AppleMusic, Navidrome, Offered, SoundCloud, scenario};

use crate::app::{Opium, Sound, Why};
use crate::services::*;

fn clear(bytes: Vec<u8>) -> Result<Sound, Why> {
    Ok(Sound {
        bytes,
        licence: None,
    })
}

/// Encrypted, with what the fake services give any CDM to read it.
fn licensed(bytes: Vec<u8>) -> Result<Sound, Why> {
    Ok(Sound {
        bytes,
        licence: Some(KEY_ID.to_vec()),
    })
}

#[test]
fn a_song_of_apple_comes_encrypted_with_a_licence_for_the_phones_cdm() {
    let Some(world) = scenario!() else { return };
    let apple = apple(anas_apple());
    let opium = Opium::open(&world);
    opium.sign_in_to_apple("ana-token").expect("signed in");
    let song = opium.play_from_apple(&apple, "12");
    assert_eq!(song, licensed(AppleMusic::sealed(12)));
    assert_eq!(apple.requests_to(AppleMusic::LICENCE).len(), 1);
    // Not in the catalogue, nor in the library.
    assert!(opium.play_from_apple(&apple, "99").is_err());
}

#[test]
fn a_song_of_soundcloud_comes_as_its_uploader_lets_it() {
    let Some(world) = scenario!() else { return };
    let soundcloud = soundcloud(anas_soundcloud());
    let opium = Opium::open(&world);
    opium.sign_in_to_soundcloud("ana").expect("signed in");
    let play = |id, original| opium.play_from_soundcloud(&soundcloud, id, original);
    assert_eq!(play("31", false), clear(SoundCloud::heard(31)));
    soundcloud.offer(31, Offered::Encrypted);
    assert_eq!(play("31", false), licensed(SoundCloud::sealed(31)));

    // The uploader's own file, for a user who wants it and where there is one.
    assert_eq!(play("32", true), clear(SoundCloud::heard(32)));
    soundcloud.offer(32, Offered::Original);
    assert_eq!(play("32", false), clear(SoundCloud::heard(32)));
    assert_eq!(play("32", true), clear(SoundCloud::original(32)));

    // Only its start, without a subscription: it isn't played as if it were the song.
    soundcloud.offer(33, Offered::Preview);
    assert!(play("33", false).is_err());
}

#[test]
fn a_song_of_navidrome_comes_as_the_server_has_it() {
    let Some(world) = scenario!() else { return };
    let navidrome = navidrome(anas_navidrome());
    let opium = Opium::open(&world);
    let server = opium.sign_in_to_navidrome(&navidrome.url(), "ana");
    server.expect("signed in");
    let song = opium.play_from_navidrome(&navidrome, "so-52");
    assert_eq!(song, clear(Navidrome::file(52)));
}

#[test]
fn a_song_of_a_service_not_connected_says_so() {
    let Some(world) = scenario!() else { return };
    let (apple, soundcloud) = (apple(anas_apple()), soundcloud(anas_soundcloud()));
    let navidrome = navidrome(anas_navidrome());
    let opium = Opium::open(&world);
    let not_connected = |name: &str| Err(Why::Said(format!("{name} isn't connected")));
    let song = opium.play_from_apple(&apple, "11");
    assert_eq!(song, not_connected("Apple Music"));
    let song = opium.play_from_soundcloud(&soundcloud, "31", false);
    assert_eq!(song, not_connected("SoundCloud"));
    let song = opium.play_from_navidrome(&navidrome, "so-51");
    assert_eq!(song, not_connected("Navidrome"));
}
