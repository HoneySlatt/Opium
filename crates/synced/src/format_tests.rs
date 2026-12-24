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
        Latest {
            at: at(5_000, "00000000000000bb"),
            value: "https://relay.example".into(),
        },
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

/// The two files as a newer build might write them, at the same version: a field more in every
/// object, a service, a codec and a way to repeat this build doesn't know.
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
    assert_eq!(play["track"]["mood"], json!({"name": "calm"}));
    let queued = &after["session"]["value"]["tracks"][0];
    assert_eq!(queued["mood"], json!({"name": "calm"}));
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
