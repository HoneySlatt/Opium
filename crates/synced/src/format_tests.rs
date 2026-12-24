//! The files this crate keeps, as the first version of their format wrote them: `formats/`
//! holds one of each, written by the build of 2026-12-24, and these tests hold every later build
//! to reading them ([ADR-0087](../../../docs/adr/0087-the-files-formats-and-versions.md)).

use std::time::Duration;

use opium_core::model::{Artwork, AudioQuality, Codec, ItemId, ProviderKind, Track};
use opium_core::{Handoff, Repeat};
use serde_json::{Value, json};

use super::*;

const SHARED: &str = include_str!("../formats/shared.v1.json");
const PLAYLISTS: &str = include_str!("../formats/playlists.v1.json");
/// `shared.json` from before the playlists had a file of their own.
const SHARED_WITH_PLAYLISTS: &str = include_str!("../formats/shared-with-playlists.v1.json");
/// The history and the session from before the devices shared them.
const HISTORY: &str = include_str!("../formats/history.v1.json");
const SESSION: &str = include_str!("../formats/session.v1.json");

/// A song saying everything a service can say of one.
fn full() -> Track {
    Track {
        id: ItemId::new(ProviderKind::AppleMusic, "1440857781"),
        title: "Élégie \"No. 1\"".into(),
        artists: vec!["One".into(), "Two".into()],
        album: Some("Album".into()),
        album_id: Some(ItemId::new(ProviderKind::AppleMusic, "1440857000")),
        duration: Some(Duration::from_millis(215_250)),
        track_number: Some(3),
        disc_number: Some(1),
        artwork: Some(Artwork {
            url_template: "https://example.org/{size}.jpg".into(),
            background: Some(0x0010_2030),
        }),
        explicit: true,
        quality: Some(AudioQuality {
            codec: Codec::Alac,
            sample_rate: Some(96_000),
            bit_depth: Some(24),
            bitrate_kbps: Some(2_304),
        }),
        in_library: true,
        library_id: Some(ItemId::new(ProviderKind::AppleMusic, "i.AbC")),
    }
}

/// A song saying no more than it must, of `provider`.
fn bare(provider: ProviderKind, id: &str) -> Track {
    Track {
        id: ItemId::new(provider, id),
        title: format!("Song {id}"),
        artists: Vec::new(),
        album: None,
        album_id: None,
        duration: None,
        track_number: None,
        disc_number: None,
        artwork: None,
        explicit: false,
        quality: Some(AudioQuality {
            codec: Codec::Other("audio/x-ape".into()),
            sample_rate: None,
            bit_depth: None,
            bitrate_kbps: None,
        }),
        in_library: false,
        library_id: None,
    }
}

fn session() -> Handoff {
    Handoff {
        tracks: vec![full(), bare(ProviderKind::Local, "/music/a.flac")],
        order: vec![1, 0],
        at: 1,
        shuffle: true,
        repeat: Repeat::All,
        position_ms: 61_000,
        playing: false,
        station: Some(ItemId::new(ProviderKind::AppleMusic, "ra.1")),
    }
}

fn at(at: u64, device: &str) -> Stamp {
    Stamp {
        at,
        device: device.into(),
    }
}

/// A device's copy with something in every part, always the same.
fn copy() -> State {
    let mut state = State::new("00000000000000aa".into(), Shared::default());
    state.clear_history(1_000);
    for (when, track) in [
        full(),
        bare(ProviderKind::SoundCloud, "2"),
        bare(ProviderKind::Navidrome, "3"),
        bare(ProviderKind::Local, "/music/a.flac"),
    ]
    .into_iter()
    .enumerate()
    {
        state.played(track, 2_000 + when as u64);
    }
    state.left(session(), 3_000);
    // Places between songs are picked at random: the playlists are the file's.
    state.merge(Shared {
        playlists: serde_json::from_str(PLAYLISTS).unwrap(),
        ..Shared::default()
    });
    let id = "00000000000000b1";
    state.shared.seen = BTreeMap::from([("i.AbC".into(), 1_700_000_000)]);
    state.shared.used = BTreeMap::from([(id.into(), 1_700_000_000_000)]);
    state.shared.settings = BTreeMap::from([(
        "relay".into(),
        Latest::new(
            at(5_000, "00000000000000bb"),
            "https://relay.example".into(),
        ),
    )]);
    state
}

/// A file's text as this build writes it: its version first, then as the first version did.
fn versioned(text: &str) -> String {
    text.replacen('{', r#"{"version":1,"#, 1)
}

fn text(bytes: Option<Vec<u8>>) -> String {
    String::from_utf8(bytes.unwrap()).unwrap()
}

/// What this build writes, from the copy the first version's files hold, is those files.
#[test]
fn the_shared_state_is_written_as_its_first_version() {
    let mut state = copy();
    assert_eq!(text(state.rest_file()), versioned(SHARED));
    // One moved to the top, one taken out; one playlist deleted.
    let mix = state.shared.playlists.get("00000000000000b1").unwrap();
    assert_eq!((&*mix.name, &*mix.description), ("Mix", "Words"));
    assert_eq!(mix.cover_data.as_deref(), Some("AAAA"));
    assert_eq!(mix.tracks(), [bare(ProviderKind::Navidrome, "3"), full()]);
    assert!(state.shared.playlists.get("00000000000000b2").is_none());
    assert_eq!(text(state.playlists_file()), versioned(PLAYLISTS));
    // What devices send each other holds no version.
    assert_eq!(
        serde_json::to_string(&state.shared.playlists).unwrap(),
        PLAYLISTS
    );
    state.moving = true;
    assert_eq!(text(state.rest_file()), versioned(SHARED_WITH_PLAYLISTS));
}

/// The first version's files, opened by this build, hold what was kept.
#[test]
fn the_first_versions_files_are_read_whole() {
    let expected = copy().shared;
    for (shared, playlists) in [(SHARED, Some(PLAYLISTS)), (SHARED_WITH_PLAYLISTS, None)] {
        let dir = std::env::temp_dir().join(format!("synced-formats-{}", new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("shared.json"), shared).unwrap();
        if let Some(playlists) = playlists {
            std::fs::write(dir.join("playlists.json"), playlists).unwrap();
        }
        let kept = Kept::open(&dir, Vec::new);
        let (me, everything) = (kept.me(), kept.everything());
        kept.flush();
        drop(kept);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(me, "00000000000000aa");
        assert_eq!(everything, expected);
    }
}

/// A folder of the test's own holding `shared.json` and `playlists.json`.
fn folder(shared: &str, playlists: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("synced-formats-{}", new_id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("shared.json"), shared).unwrap();
    std::fs::write(dir.join("playlists.json"), playlists).unwrap();
    dir
}

fn read(dir: &Path, name: &str) -> String {
    std::fs::read_to_string(dir.join(name)).unwrap()
}

/// `value` with a field more in every object of ours but those ADR-0088 closes to additions: a
/// stamp, a song taken out, a playlist deleted.
fn more_everywhere(value: &mut Value, name: &str) {
    match value {
        Value::Object(fields) => {
            let maps = ["played", "lists", "songs", "seen", "used", "settings"];
            let not_ours = ["codec", "duration"];
            let stamp = fields.len() == 2 && fields.contains_key("device");
            let gone = fields.contains_key("removed") || fields.contains_key("deleted");
            for (name, value) in fields.iter_mut() {
                more_everywhere(value, name);
            }
            if !(maps.contains(&name) || not_ours.contains(&name) || stamp || gone) {
                fields.insert("zz_new".into(), json!({"any": [1, null]}));
            }
        }
        Value::Array(items) => items.iter_mut().for_each(|v| more_everywhere(v, "")),
        _ => {}
    }
}

/// The two files as a newer build might write them, at the same version: a field more in every
/// object that may hold one, a service, a codec and a way to repeat this build doesn't know.
fn from_a_newer_build() -> (Value, Value) {
    let mut shared: Value = serde_json::from_str(&versioned(SHARED)).unwrap();
    let mut playlists: Value = serde_json::from_str(&versioned(PLAYLISTS)).unwrap();
    fn mark(row: &mut Value) {
        row["mood"] = json!({"name": "calm"});
        row["id"]["server"] = json!("home");
    }
    shared["next"] = json!([1]);
    shared["shared"]["podcasts"] = json!({"a": 1});
    let history = &mut shared["shared"]["history"];
    history["limit"] = json!(200);
    for play in history["played"].as_object_mut().unwrap().values_mut() {
        play["heard_ms"] = json!(1_000);
        mark(&mut play["track"]);
    }
    let played = history["played"].as_object_mut().unwrap();
    let mut foreign = played["AppleMusic:1440857781"].clone();
    foreign["track"]["id"]["provider"] = json!("Jellyfin");
    played.insert("Jellyfin:1440857781".into(), foreign);
    let session = &mut shared["shared"]["session"]["value"];
    session["speed"] = json!(1.5);
    session["repeat"] = json!("Album");
    mark(&mut session["tracks"][0]);
    session["tracks"][0]["quality"]["codec"] = json!("Dsd");

    playlists["folders"] = json!({"f": ["00000000000000b1"]});
    let list = &mut playlists["lists"]["00000000000000b1"];
    list["sort"] = json!({"at": {"at": 1, "device": "a"}, "value": "title"});
    let mut services = ["Jellyfin", "Navidrome"].into_iter();
    for entry in list["songs"].as_object_mut().unwrap().values_mut() {
        if entry.get("track").is_some() {
            entry["note"] = json!("live");
            mark(&mut entry["track"]);
            entry["track"]["id"]["provider"] = json!(services.next().unwrap());
        }
    }
    more_everywhere(&mut shared, "");
    more_everywhere(&mut playlists, "");
    (shared, playlists)
}

/// DON-1, DON-2, DON-6: a profile back from a newer build loses nothing to this one, not even
/// once both files are written again.
#[test]
fn what_a_newer_build_wrote_is_written_back() {
    let (mut shared, mut playlists) = from_a_newer_build();
    let dir = folder(&shared.to_string(), &playlists.to_string());
    let kept = Kept::open(&dir, Vec::new);
    assert_eq!(kept.history().len(), 4, "the unknown service's isn't shown");
    let (session, _) = kept.session().unwrap();
    assert_eq!(session.repeat, Repeat::Off);
    assert_eq!(kept.playlist("00000000000000b1").unwrap().songs.len(), 1);
    // A change in each, so that each is written.
    kept.set_setting("theme", "dark".into());
    kept.edit_playlist("00000000000000b1", "Mix 2".into(), "Words".into());
    kept.flush();
    let text = |name| serde_json::from_str::<Value>(&read(&dir, name)).unwrap();
    let (shared_after, playlists_after) = (text("shared.json"), text("playlists.json"));
    drop(kept);
    let _ = std::fs::remove_dir_all(&dir);
    shared["shared"]["settings"]["theme"] = shared_after["shared"]["settings"]["theme"].clone();
    assert_eq!(shared_after["shared"]["settings"]["theme"]["value"], "dark");
    assert_eq!(shared_after, shared);
    let list = "00000000000000b1";
    for field in ["name", "description"] {
        playlists["lists"][list][field] = playlists_after["lists"][list][field].clone();
    }
    assert_eq!(playlists_after["lists"][list]["name"]["value"], "Mix 2");
    assert_eq!(playlists_after, playlists);
}

/// Songs of a service this build doesn't know keep their places among the others.
#[test]
fn a_song_added_goes_after_those_not_shown() {
    let (shared, playlists) = from_a_newer_build();
    let dir = folder(&shared.to_string(), &playlists.to_string());
    let kept = Kept::open(&dir, Vec::new);
    let id = "00000000000000b1";
    kept.add_to_playlist(id, vec![bare(ProviderKind::Local, "/last.flac")]);
    let state = kept.with_playlists();
    let list = &serde_json::to_value(&state.shared.playlists).unwrap()["lists"][id];
    drop(state);
    let mut places: Vec<(String, String)> = list["songs"]
        .as_object()
        .unwrap()
        .values()
        .filter_map(|e| {
            Some((
                e.get("place")?["value"].as_str()?.to_owned(),
                e["track"]["id"]["id"].as_str()?.to_owned(),
            ))
        })
        .collect();
    places.sort();
    drop(kept);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(places.last().unwrap().1, "/last.flac");
    assert_eq!(places.len(), 3);
}

/// A song played, and a queue left, by this build keep what a newer one said of the song.
#[test]
fn a_song_played_again_keeps_what_was_not_known() {
    let (shared, playlists) = from_a_newer_build();
    let dir = folder(&shared.to_string(), &playlists.to_string());
    let kept = Kept::open(&dir, Vec::new);
    kept.played(full());
    kept.left(Handoff {
        tracks: vec![full()],
        order: vec![0],
        at: 0,
        ..session()
    });
    let after = serde_json::to_value(kept.everything()).unwrap();
    drop(kept);
    let _ = std::fs::remove_dir_all(&dir);
    let play = &after["history"]["played"]["AppleMusic:1440857781"];
    assert_eq!(play["track"]["mood"]["name"], "calm");
    let queued = &after["session"]["value"]["tracks"][0];
    assert_eq!(queued["mood"]["name"], "calm");
    assert_eq!(queued["id"]["server"], "home");
}

/// Two devices of this build pass on, between them, what neither knows.
#[test]
fn what_no_device_knows_goes_from_one_to_the_other() {
    let (shared, playlists) = from_a_newer_build();
    let (one, other) = (
        folder(&shared.to_string(), &playlists.to_string()),
        std::env::temp_dir().join(format!("synced-formats-{}", new_id())),
    );
    let (a, b) = (Kept::open(&one, Vec::new), Kept::open(&other, Vec::new));
    let sent = serde_json::to_string(&a.unlike(&b.digest())).unwrap();
    assert!(b.merge(serde_json::from_str(&sent).unwrap()));
    assert_eq!(b.everything(), a.everything());
    assert_eq!(b.digest(), a.digest());
    assert!(a.unlike(&b.digest()).is_empty(), "nothing left to send");
    drop((a, b));
    let _ = std::fs::remove_dir_all(&one);
    let _ = std::fs::remove_dir_all(&other);
}

/// A folder opened all the same, though the apps refuse it first: neither file is touched.
#[test]
fn files_of_a_later_version_are_never_written_over() {
    let later = |text: &str| text.replacen('{', r#"{"version":2,"#, 1);
    let dir = folder(&later(SHARED), &later(PLAYLISTS));
    let kept = Kept::open(&dir, Vec::new);
    kept.played(full());
    kept.create_playlist("Mix".into(), String::new(), vec![full()]);
    kept.flush();
    drop(kept);
    let (shared, playlists) = (read(&dir, "shared.json"), read(&dir, "playlists.json"));
    let files = std::fs::read_dir(&dir).unwrap().count();
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!((shared, playlists), (later(SHARED), later(PLAYLISTS)));
    assert_eq!(files, 2, "nothing put aside either");
}

#[test]
fn the_history_and_the_session_from_before_sharing_are_read() {
    let history: Vec<Track> = serde_json::from_str(HISTORY).unwrap();
    assert_eq!(history, [full(), bare(ProviderKind::Opium, "5")]);
    assert_eq!(serde_json::from_str::<Handoff>(SESSION).unwrap(), session());
}

/// How each service is named in the files, and in the keys the history keeps its songs under.
#[test]
fn each_service_keeps_its_name() {
    let names = [
        (ProviderKind::AppleMusic, "AppleMusic"),
        (ProviderKind::SoundCloud, "SoundCloud"),
        (ProviderKind::Navidrome, "Navidrome"),
        (ProviderKind::Opium, "Opium"),
        (ProviderKind::Local, "Local"),
    ];
    for (provider, name) in names {
        assert_eq!(serde_json::to_value(provider).unwrap(), name);
        assert_eq!(
            ItemId::new(provider, "a:b").to_string(),
            format!("{name}:a:b")
        );
    }
}

fn device(name: &str) -> State {
    State::new(name.into(), Shared::default())
}

fn song(id: &str) -> Track {
    bare(ProviderKind::AppleMusic, id)
}

fn queue(songs: &[&str]) -> Handoff {
    Handoff {
        tracks: songs.iter().map(|id| song(id)).collect(),
        order: (0..songs.len() as u32).collect(),
        at: 0,
        station: None,
        ..session()
    }
}

/// `state`'s copy, changed as a newer build would have it.
fn newer(state: &State, change: impl FnOnce(&mut Value)) -> Shared {
    let mut copy = serde_json::to_value(&state.shared).unwrap();
    change(&mut copy);
    serde_json::from_value(copy).unwrap()
}

fn json_of(shared: &Shared) -> Value {
    serde_json::to_value(shared).unwrap()
}

/// `one` and `other`, each taken into the other, come out the same.
fn meet(one: &Shared, other: &Shared) -> Shared {
    let (mut a, mut b) = (one.clone(), other.clone());
    a.merge(other.clone());
    b.merge(one.clone());
    assert_eq!(a, b);
    assert_eq!(a.digest(), b.digest(), "sent again at each meeting");
    assert!(!a.merge(b), "nothing new the second time");
    a
}

/// A last session this build can't show stays, on the disk and on the other devices, through an
/// app opened and closed with nothing played.
#[test]
fn a_session_not_shown_outlives_an_app_opened_and_closed() {
    let (shared, playlists) = from_a_newer_build();
    let mut shared = shared;
    shared["shared"]["session"]["value"]["tracks"][1]["id"]["provider"] = json!("Jellyfin");
    let dir = folder(&shared.to_string(), &playlists.to_string());
    let kept = Kept::open(&dir, Vec::new);
    assert!(kept.session().is_none());
    assert!(kept.left(queue(&[])).is_empty(), "nothing to send");
    kept.flush();
    drop(kept);
    let after: Value = serde_json::from_str(&read(&dir, "shared.json")).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(after["shared"]["session"], shared["shared"]["session"]);
}

/// The same with a queue in the app since before that session came, left here or taken up from
/// another device; then music played says where it stopped.
#[test]
fn a_queue_from_before_doesnt_replace_a_session_not_shown() {
    let dir = std::env::temp_dir().join(format!("synced-formats-{}", new_id()));
    let kept = Kept::open(&dir, Vec::new);
    let mut other = device("b");
    other.left(queue(&["1"]), 1_000);
    kept.merge(other.shared.clone());
    let (shown, _) = kept.session().unwrap();
    other.left(queue(&["2"]), 2_000);
    let foreign = newer(&other, |copy| {
        copy["session"]["value"]["tracks"][0]["id"]["provider"] = json!("Jellyfin");
    });
    kept.merge(foreign.clone());
    assert!(kept.left(shown.clone()).is_empty());
    assert_eq!(
        json_of(&kept.everything())["session"],
        json_of(&foreign)["session"]
    );
    let played = Handoff {
        position_ms: shown.position_ms + 1,
        ..shown
    };
    assert!(!kept.left(played.clone()).is_empty());
    assert_eq!(kept.session().unwrap().0, played);
    // Left here, a later one not shown then coming.
    let mut foreign = foreign;
    foreign.session.as_mut().unwrap().at.at = u64::MAX / 2;
    kept.merge(foreign);
    assert!(kept.left(played).is_empty());
    drop(kept);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A song played again, or put in a playlist, keeps what the history and the last session say of
/// it, whichever of the two holds the more recent row.
#[test]
fn a_song_kept_again_keeps_what_every_row_says_of_it() {
    for session_first in [true, false] {
        let mut b = device("b");
        let (left, played) = if session_first {
            (1_000, 2_000)
        } else {
            (2_000, 1_000)
        };
        b.left(queue(&["1"]), left);
        b.clock = 0;
        b.played(song("1"), played);
        let mut a = device("a");
        a.merge(newer(&b, |copy| {
            let row = &mut copy["session"]["value"]["tracks"][0];
            row["mood"] = json!("left");
            row["key"] = json!("A");
            let row = &mut copy["history"]["played"]["AppleMusic:1"]["track"];
            row["mood"] = json!("played");
            row["tempo"] = json!(120);
            row["quality"]["codec"] = json!("audio/x-ape");
        }));
        let (change, _) = a.played(song("1"), 3_000);
        let row = &json_of(&change)["history"]["played"]["AppleMusic:1"]["track"];
        let last = if session_first { "played" } else { "left" };
        assert_eq!([&row["mood"], &row["key"]], [&json!(last), &json!("A")]);
        assert_eq!(
            [&row["tempo"], &row["quality"]["codec"]],
            [&json!(120), &json!("audio/x-ape")]
        );
        let (change, _) =
            a.create_playlist("aa", "Mix".into(), String::new(), vec![song("1")], 4_000);
        let (added, _) = a.add_to_playlist("aa", vec![song("1")], 5_000);
        for change in [change, added] {
            let songs = &json_of(&change)["playlists"]["lists"]["aa"]["songs"];
            let put = &songs.as_object().unwrap().values().next().unwrap()["track"];
            assert_eq!(put, row);
        }
    }
}

/// What a newer build adds to a song already in a playlist, to a play, a session or a dated value
/// both devices have reaches the other device, and of two values the later wins.
#[test]
fn what_is_added_to_a_row_both_devices_have_reaches_the_other() {
    let mut a = device("a");
    a.played(song("1"), 1_000);
    let station = session().station;
    a.left(
        Handoff {
            station,
            ..queue(&["1"])
        },
        2_000,
    );
    a.create_playlist("aa", "Mix".into(), String::new(), vec![song("1")], 3_000);
    let setting = Latest::new(at(4_000, "a"), "dark".into());
    a.shared.settings.insert("theme".into(), setting);
    let entry = |copy: &Value| -> String {
        let songs = copy["playlists"]["lists"]["aa"]["songs"]
            .as_object()
            .unwrap();
        songs.keys().next().unwrap().clone()
    };
    let rows = |copy: &Value| {
        let song = format!("/playlists/lists/aa/songs/{}", entry(copy));
        [
            "/history/played/AppleMusic:1".to_owned(),
            "/history/played/AppleMusic:1/track".to_owned(),
            "/session".to_owned(),
            "/session/value".to_owned(),
            "/session/value/tracks/0".to_owned(),
            "/session/value/tracks/0/id".to_owned(),
            "/session/value/station".to_owned(),
            "/settings/theme".to_owned(),
            "/playlists/lists/aa/name".to_owned(),
            format!("{song}/track"),
            format!("{song}/place"),
        ]
    };
    let mark = |mood: Option<u64>| {
        newer(&a, |copy| {
            for (i, row) in rows(copy).iter().enumerate() {
                let row = copy.pointer_mut(row).unwrap();
                if let Some(when) = mood {
                    row["mood"] = json!({"at": {"at": when, "device": "n"}, "value": i});
                }
            }
        })
    };
    // On one side only; then on both, the later one's text sorting first.
    for (one, other, wins) in [(None, Some(9), 9), (Some(9), Some(10), 10)] {
        let met = json_of(&meet(&mark(one), &mark(other)));
        for (i, row) in rows(&met).iter().enumerate() {
            let mood = &met.pointer(row).unwrap()["mood"];
            assert_eq!(
                *mood,
                json!({"at": {"at": wins, "device": "n"}, "value": i}),
                "{row}"
            );
        }
    }
}

/// A song taken out and a playlist deleted hold nothing more, whatever a device still said of them.
#[test]
fn what_is_gone_holds_nothing_more() {
    let mut a = device("a");
    a.create_playlist(
        "aa",
        "Mix".into(),
        String::new(),
        vec![song("1"), song("2")],
        1_000,
    );
    a.create_playlist("bb", "Gone".into(), String::new(), vec![song("1")], 1_000);
    let theirs = newer(&a, |copy| {
        for list in ["aa", "bb"] {
            let list = &mut copy["playlists"]["lists"][list];
            list["sort"] = json!("title");
            for entry in list["songs"].as_object_mut().unwrap().values_mut() {
                entry["note"] = json!("live");
            }
        }
    });
    let taken_out = a.shared.playlists.get("aa").unwrap().songs[0].entry.clone();
    a.remove_from_playlist("aa", std::slice::from_ref(&taken_out));
    a.delete_playlist("bb", 2_000);
    let met = json_of(&meet(&a.shared, &theirs));
    let lists = &met["playlists"]["lists"];
    assert_eq!(lists["aa"]["songs"][&taken_out], json!({"removed": true}));
    assert_eq!(lists["aa"]["sort"], "title");
    let deleted = lists["bb"].as_object().unwrap();
    assert_eq!(deleted.keys().collect::<Vec<_>>(), ["deleted"]);
}

/// A song moved lands where the screen says, among the songs shown.
#[test]
fn a_song_moved_lands_among_those_shown() {
    let mut b = device("b");
    let songs = ["1", "2", "3", "4"].map(song).to_vec();
    b.create_playlist("aa", "Mix".into(), String::new(), songs, 1_000);
    let mut a = device("a");
    a.merge(newer(&b, |copy| {
        let songs = copy["playlists"]["lists"]["aa"]["songs"]
            .as_object_mut()
            .unwrap();
        let second = songs
            .values_mut()
            .find(|e| e["track"]["id"]["id"] == "2")
            .unwrap();
        second["track"]["id"]["provider"] = json!("Jellyfin");
    }));
    let shown = |state: &State| -> Vec<(String, String)> {
        let songs = state.shared.playlists.get("aa").unwrap().songs;
        songs
            .into_iter()
            .map(|s| (s.track.id.id, s.entry))
            .collect()
    };
    for (moved, to, expected) in [("4", 1, ["1", "4", "3"]), ("1", 2, ["4", "3", "1"])] {
        let entry = shown(&a).into_iter().find(|s| s.0 == moved).unwrap().1;
        a.move_in_playlist("aa", &entry, to, 2_000);
        let order: Vec<String> = shown(&a).into_iter().map(|s| s.0).collect();
        assert_eq!(order, expected);
    }
}
