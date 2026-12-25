//! Playing: what the player is given to read, from each service and from the disk.

use fake_services::scenario;
use fake_services::scenario::Machine;
use fake_services::{AppleMusic, Navidrome, Offered, SoundCloud};

use crate::app::{Account, Opium, Service, signed_in_before};
use crate::services::*;

const APPLE: Service = Service::AppleMusic;
const SOUNDCLOUD: Service = Service::SoundCloud;
const NAVIDROME: Service = Service::Navidrome;

const NO_CDM: Machine = Machine {
    browser: true,
    cdm: false,
};

#[test]
fn a_song_of_apple_plays_decrypted() {
    let Some(world) = scenario!() else { return };
    let apple = apple(anas_apple());
    signed_in_before(&world, APPLE, "ana");
    let mut opium = Opium::open(&world);
    opium.until("Ana's songs", |w| w.songs(APPLE).len() == 3);
    assert_eq!(opium.play(APPLE, "Ana's Ballad"), Ok(AppleMusic::heard(12)));
    // Read again, it is asked for again: a licence serves the one play.
    assert_eq!(opium.play(APPLE, "Ana's Ballad"), Ok(AppleMusic::heard(12)));
    assert_eq!(apple.requests_to(AppleMusic::LICENCE).len(), 2);
}

#[test]
fn a_song_that_left_the_catalogue_plays_from_the_library() {
    let Some(world) = scenario!() else { return };
    let apple = apple(anas_apple());
    signed_in_before(&world, APPLE, "ana");
    apple.withdraw(13);
    let mut opium = Opium::open(&world);
    opium.until("Ana's songs", |w| w.songs(APPLE).len() == 3);
    assert_eq!(opium.play(APPLE, "Ana's Coda"), Ok(AppleMusic::heard(13)));
    // As well when the pointer rested on it first.
    let song = opium.point_at(APPLE, "Ana's Coda");
    opium.play_pointed(song);
    assert_eq!(opium.hear(song), Ok(AppleMusic::heard(13)));
}

#[test]
fn without_a_cdm_apple_doesnt_play_and_says_what_to_install() {
    let Some(world) = scenario!(NO_CDM) else {
        return;
    };
    let (apple, soundcloud) = (apple(anas_apple()), soundcloud(anas_soundcloud()));
    signed_in_before(&world, APPLE, "ana");
    signed_in_before(&world, SOUNDCLOUD, "ana");
    let mut opium = Opium::open(&world);
    opium.until("both libraries", |w| {
        w.songs(APPLE).len() == 3 && w.songs(SOUNDCLOUD).len() == 3
    });
    assert_eq!(
        opium.play(APPLE, "Ana's Aria"),
        Err("no Widevine module found: install Brave, Chrome or Firefox".into())
    );
    assert!(apple.requests_to(AppleMusic::LICENCE).is_empty());
    // SoundCloud's clear streams need none; its encrypted ones do.
    assert_eq!(
        opium.play(SOUNDCLOUD, "Ana's Demo"),
        Ok(SoundCloud::heard(31))
    );
    soundcloud.offer(32, Offered::Encrypted);
    assert!(opium.play(SOUNDCLOUD, "Ana's Edit").is_err());
}

#[test]
fn a_song_of_soundcloud_plays_as_its_uploader_lets_it() {
    let Some(world) = scenario!() else { return };
    let soundcloud = soundcloud(anas_soundcloud());
    signed_in_before(&world, SOUNDCLOUD, "ana");
    let mut opium = Opium::open(&world);
    opium.until("Ana's likes", |w| w.songs(SOUNDCLOUD).len() == 3);
    let streamed = Ok(SoundCloud::heard(31));
    assert_eq!(opium.play(SOUNDCLOUD, "Ana's Demo"), streamed);
    soundcloud.offer(31, Offered::Encrypted);
    assert_eq!(opium.play(SOUNDCLOUD, "Ana's Demo"), streamed);

    // The uploader's own file, for a user who wants it and where there is one.
    let song = opium.start_original(SOUNDCLOUD, "Ana's Edit");
    assert_eq!(opium.hear(song), Ok(SoundCloud::heard(32)));
    soundcloud.offer(32, Offered::Original);
    assert_eq!(
        opium.play(SOUNDCLOUD, "Ana's Edit"),
        Ok(SoundCloud::heard(32))
    );
    let song = opium.start_original(SOUNDCLOUD, "Ana's Edit");
    assert_eq!(opium.hear(song), Ok(SoundCloud::original(32)));

    // Only its start, without a subscription: it isn't played as if it were the song.
    soundcloud.offer(33, Offered::Preview);
    assert!(opium.play(SOUNDCLOUD, "Ana's Flip").is_err());
}

#[test]
fn a_song_of_navidrome_plays_as_the_server_has_it() {
    let Some(world) = scenario!() else { return };
    let navidrome = navidrome(anas_navidrome());
    let mut opium = Opium::open(&world);
    opium.sign_in_to_navidrome(&navidrome.url(), "ana");
    opium.until("Ana's songs", |w| w.songs(NAVIDROME).len() == 2);
    assert_eq!(
        opium.play(NAVIDROME, "Ana's Idyll"),
        Ok(Navidrome::file(52))
    );
    navidrome.fail(&Navidrome::view("stream"), 500);
    assert!(opium.play(NAVIDROME, "Ana's Idyll").is_err());
}

#[test]
fn a_song_of_a_service_not_connected_says_so() {
    let Some(world) = scenario!() else { return };
    let mut opium = Opium::open(&world);
    opium.until("all signed out", |w| {
        [APPLE, SOUNDCLOUD, NAVIDROME]
            .iter()
            .all(|s| w.account(*s) == Account::SignedOut)
    });
    for (service, name) in [
        (APPLE, "Apple Music"),
        (SOUNDCLOUD, "SoundCloud"),
        (NAVIDROME, "Navidrome"),
    ] {
        let song = opium.start_number(service, "1");
        assert_eq!(opium.hear(song), Err(format!("{name} isn't connected")));
    }
}

/// Opium reopens on a song before its service is connected: the song waits, then plays.
#[test]
fn a_song_asked_for_while_its_service_connects_plays_once_it_has() {
    let Some(world) = scenario!() else { return };
    let (apple, soundcloud) = (apple(anas_apple()), soundcloud(anas_soundcloud()));
    signed_in_before(&world, APPLE, "ana");
    signed_in_before(&world, SOUNDCLOUD, "ana");
    apple.hold(AppleMusic::STOREFRONT);
    soundcloud.hold(SoundCloud::ME);
    let mut opium = Opium::open(&world);
    let of_apple = opium.start_number(APPLE, "11");
    let of_soundcloud = opium.start_number(SOUNDCLOUD, "31");
    assert!(!opium.heard_of(of_apple) && !opium.heard_of(of_soundcloud));
    apple.release(AppleMusic::STOREFRONT);
    soundcloud.release(SoundCloud::ME);
    assert_eq!(opium.hear(of_apple), Ok(AppleMusic::heard(11)));
    assert_eq!(opium.hear(of_soundcloud), Ok(SoundCloud::heard(31)));
}

/// ADR-0052: Apple is asked for a licence only for what is played.
#[test]
fn a_song_only_pointed_at_asks_apple_for_no_licence() {
    let Some(world) = scenario!() else { return };
    let apple = apple(anas_apple());
    signed_in_before(&world, APPLE, "ana");
    let mut opium = Opium::open(&world);
    opium.until("Ana's songs", |w| w.songs(APPLE).len() == 3);
    opium.point_at(APPLE, "Ana's Aria");
    // The song's address: a licence comes after it.
    apple.wait_answered(AppleMusic::PLAYBACK, 1);
    let song = opium.point_at(APPLE, "Ana's Ballad");
    apple.wait_answered(AppleMusic::PLAYBACK, 2);
    assert!(!opium.heard_of(song));
    // The one licence asked for meanwhile is that of the song played.
    assert_eq!(opium.play(APPLE, "Ana's Coda"), Ok(AppleMusic::heard(13)));
    assert_eq!(apple.requests_to(AppleMusic::LICENCE).len(), 1);
    opium.play_pointed(song);
    assert_eq!(opium.hear(song), Ok(AppleMusic::heard(12)));
    assert_eq!(apple.requests_to(AppleMusic::LICENCE).len(), 2);
}

/// ADR-0060: skipping through songs plays the last, and doesn't ask Apple for each one's licence.
#[test]
fn quick_skips_play_the_last_song_with_one_licence() {
    let Some(world) = scenario!() else { return };
    let apple = apple(anas_apple());
    signed_in_before(&world, APPLE, "ana");
    let mut opium = Opium::open(&world);
    opium.until("Ana's songs", |w| w.songs(APPLE).len() == 3);
    apple.hold(AppleMusic::PLAYBACK);
    let skipped = [
        opium.start(APPLE, "Ana's Aria"),
        opium.start(APPLE, "Ana's Ballad"),
    ];
    let last = opium.start(APPLE, "Ana's Coda");
    opium.settle();
    apple.release(AppleMusic::PLAYBACK);
    assert_eq!(opium.hear(last), Ok(AppleMusic::heard(13)));
    // Licences come in turn: those of the songs skipped would come before the next one's.
    assert_eq!(opium.play(APPLE, "Ana's Aria"), Ok(AppleMusic::heard(11)));
    assert_eq!(apple.requests_to(AppleMusic::LICENCE).len(), 2);
    assert!(!skipped.iter().any(|s| opium.heard_of(*s)));
}

/// ADR-0060: the song lined up and the one to play don't call each other off.
#[test]
fn the_song_lined_up_comes_beside_the_one_to_play() {
    let Some(world) = scenario!() else { return };
    let apple = apple(anas_apple());
    signed_in_before(&world, APPLE, "ana");
    let mut opium = Opium::open(&world);
    opium.until("Ana's songs", |w| w.songs(APPLE).len() == 3);
    apple.hold(AppleMusic::PLAYBACK);
    let playing = opium.start(APPLE, "Ana's Aria");
    let next = opium.line_up(APPLE, "Ana's Ballad");
    opium.settle();
    apple.release(AppleMusic::PLAYBACK);
    assert_eq!(opium.hear(playing), Ok(AppleMusic::heard(11)));
    assert_eq!(opium.hear(next), Ok(AppleMusic::heard(12)));
}

/// ADR-0060: a song lined up, then played before it came, is no longer called off by the next one lined
/// up.
#[test]
fn a_song_lined_up_then_played_still_comes() {
    let Some(world) = scenario!() else { return };
    let apple = apple(anas_apple());
    signed_in_before(&world, APPLE, "ana");
    let mut opium = Opium::open(&world);
    opium.until("Ana's songs", |w| w.songs(APPLE).len() == 3);
    apple.hold(AppleMusic::PLAYBACK);
    let song = opium.line_up(APPLE, "Ana's Aria");
    opium.play_pointed(song);
    let next = opium.line_up(APPLE, "Ana's Ballad");
    opium.settle();
    apple.release(AppleMusic::PLAYBACK);
    assert_eq!(opium.hear(next), Ok(AppleMusic::heard(12)));
    assert_eq!(opium.hear(song), Ok(AppleMusic::heard(11)));
}

#[test]
fn a_song_waiting_for_a_service_turned_off_or_signed_out_of_says_so() {
    let Some(world) = scenario!() else { return };
    let (apple, soundcloud) = (apple(anas_apple()), soundcloud(anas_soundcloud()));
    signed_in_before(&world, APPLE, "ana");
    signed_in_before(&world, SOUNDCLOUD, "ana");
    apple.hold(AppleMusic::STOREFRONT);
    soundcloud.hold(SoundCloud::ME);
    let mut opium = Opium::open(&world);
    let of_apple = opium.start_number(APPLE, "11");
    let of_soundcloud = opium.start_number(SOUNDCLOUD, "31");
    opium.turn(APPLE, false);
    opium.sign_out(SOUNDCLOUD);
    // At once, though both services still hold their answers.
    assert!(opium.heard_of(of_apple), "Apple's song still waits");
    assert!(
        opium.heard_of(of_soundcloud),
        "SoundCloud's song still waits"
    );
    assert_eq!(
        opium.hear(of_apple),
        Err("Apple Music isn't connected".into())
    );
    assert_eq!(
        opium.hear(of_soundcloud),
        Err("SoundCloud isn't connected".into())
    );
}
