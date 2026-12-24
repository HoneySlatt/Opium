//! Versions read, refused and copied; songs a newer build wrote passed on unchanged.

use serde_json::{Value, json};

use super::*;
use crate::model::{Codec, ItemId, ProviderKind, Track};
use crate::queue::{Handoff, Repeat};

/// A folder of the test's own under the temporary folder, gone after.
struct Dir(PathBuf);
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn dir() -> Dir {
    let dir = std::env::temp_dir().join(format!("kept-{:016x}", rand::random::<u64>()));
    std::fs::create_dir_all(&dir).unwrap();
    Dir(dir)
}

fn names(dir: &Dir) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(&dir.0)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[test]
fn a_file_that_doesnt_read_is_put_aside_and_a_newer_one_left() {
    let dir = dir();
    let path = dir.0.join("a.json");
    let whole = |bytes: &[u8]| serde_json::from_slice::<Value>(bytes).ok();
    assert_eq!(super::read(&path, 2, whole), None);
    assert!(names(&dir).is_empty());
    std::fs::write(&path, r#"{"version":2}"#).unwrap();
    assert_eq!(super::read(&path, 2, whole), Some(json!({"version": 2})));
    assert_eq!(
        super::read(&path, 1, |_| -> Option<()> { panic!("a newer one's") }),
        None
    );
    assert_eq!(names(&dir), ["a.json"]);
    for _ in 0..2 {
        std::fs::write(&path, r#"{"version":2,"#).unwrap();
        assert_eq!(super::read(&path, 2, whole), None);
    }
    assert_eq!(names(&dir), ["a.json.bad", "a.json.bad.1"]);
}

#[test]
fn a_json_file_says_its_version_first_or_is_at_the_first() {
    for (text, version) in [
        (r#"{"version":2,"items":[]}"#, 2),
        ("{\n  \"version\" : 12\n}", 12),
        (r#"{"version":0}"#, 0),
        (r#"{"version":2"#, 2),
        (r#"{"version":99999999999999999999}"#, u32::MAX),
        // Not the first key, in another object, not a whole number, no object: none said.
        (r#"{"me":"a","version":2}"#, 1),
        (r#"{"shared":{"version":2}}"#, 1),
        (r#"{"version":"2"}"#, 1),
        (r#"{"version":2.5}"#, 1),
        (r#"{"version":-2}"#, 1),
        (r#"{"version":}"#, 1),
        ("[]", 1),
        ("", 1),
        ("\u{0}\u{0}", 1),
    ] {
        assert_eq!(json_version(text.as_bytes()), version, "{text}");
    }
}

#[test]
fn a_toml_file_says_its_version_wherever_its_user_put_it() {
    for (text, version) in [
        ("version = 3\nvolume = 0.5\n", 3),
        ("volume = 0.5\nversion = 3\n", 3),
        ("version = 9999999999\n", u32::MAX),
        ("version = -1\n", 1),
        ("version = \"3\"\n", 1),
        ("[other]\nversion = 3\n", 1),
        ("not toml", 1),
        // With a slip in it, the version still counts.
        ("version = 2\nvolume = 0.5\nvolume = 0.6\n", 2),
        ("version = 2 # mine\ntheme = \"stock\n", 2),
        ("\"version\" = 2\nversion = 1\n", 2),
        ("volume = \nversion = 99999999999\n", u32::MAX),
        ("volume = \n[table]\nversion = 2\n", 1),
        ("volume = \nversion = two\n", 1),
        ("", 1),
    ] {
        assert_eq!(toml_version(text.as_bytes()), version, "{text}");
    }
}

#[test]
fn a_newer_file_is_refused_and_named() {
    const FORMATS: [Format; 3] = [
        Format {
            file: "a.json",
            version: 2,
        },
        Format {
            file: "b.toml",
            version: 1,
        },
        Format {
            file: "missing.json",
            version: 1,
        },
    ];
    let dir = dir();
    std::fs::write(dir.0.join("a.json"), r#"{"version":2}"#).unwrap();
    std::fs::write(dir.0.join("b.toml"), "volume = 1.0\n").unwrap();
    assert_eq!(refuse_newer(&dir.0, &FORMATS), Ok(()));
    std::fs::write(dir.0.join("b.toml"), "version = 2\n").unwrap();
    let newer = refuse_newer(&dir.0, &FORMATS).unwrap_err();
    assert_eq!((newer.version, newer.known), (2, 1));
    assert_eq!(newer.path, dir.0.join("b.toml"));
    let said = newer.to_string();
    assert!(said.contains("newer Opium") && said.contains("b.toml.v1"));
}

#[test]
fn an_older_file_is_copied_before_it_is_written_over() {
    let dir = dir();
    let path = dir.0.join("a.json");
    let write = |text: &str, version| write(&path, text.as_bytes(), Mode::Default, version);
    write("[1]", 1).unwrap();
    assert_eq!(names(&dir), ["a.json"], "nothing there before to copy");
    write(r#"{"version":2}"#, 2).unwrap();
    write(r#"{"version":2,"n":1}"#, 2).unwrap();
    assert_eq!(names(&dir), ["a.json", "a.json.v1"], "copied once");
    // Gone back to, then on again: the first copy stays.
    std::fs::write(&path, "[2]").unwrap();
    write(r#"{"version":2}"#, 2).unwrap();
    assert_eq!(names(&dir), ["a.json", "a.json.v1", "a.json.v1.1"]);
    let read = |name: &str| std::fs::read_to_string(dir.0.join(name)).unwrap();
    assert_eq!(
        [read("a.json.v1"), read("a.json.v1.1")],
        ["[1]", "[2]"].map(String::from)
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let copy = std::fs::metadata(dir.0.join("a.json.v1")).unwrap();
        assert_eq!(copy.permissions().mode() & 0o077, 0, "the user's alone");
    }
}

/// Only the file's own copies go: not the file, nor another whose name starts alike.
#[test]
fn a_files_copies_are_deleted_and_nothing_else() {
    let dir = dir();
    let copies = [
        "a.json.v1",
        "a.json.v1.2",
        "a.json.v12",
        "a.json.bad",
        "a.json.bad.1",
    ];
    let others = [
        "a.json",
        "a.json.bak",
        "a.json.v",
        "a.json.v1.old",
        "a.json.version",
        "ba.json.v1",
        "a.json5.v1",
        "a.json.v1.2.3",
    ];
    for name in copies.iter().chain(&others) {
        std::fs::write(dir.0.join(name), "[]").unwrap();
    }
    delete_copies(&dir.0.join("a.json")).unwrap();
    let mut left = others.map(String::from);
    left.sort();
    assert_eq!(names(&dir), left);
}

#[test]
fn a_newer_file_is_never_written_over() {
    let dir = dir();
    let path = dir.0.join("a.json");
    std::fs::write(&path, r#"{"version":3}"#).unwrap();
    let refused = write(&path, b"{}", Mode::Default, 2).unwrap_err();
    assert_eq!(refused.kind(), io::ErrorKind::InvalidData);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), r#"{"version":3}"#);
    assert_eq!(names(&dir), ["a.json"]);
}

/// A copy that can't be made (here, a folder that takes no new file) leaves the file as it was.
#[cfg(unix)]
#[test]
fn a_file_that_cant_be_copied_is_not_written() {
    use std::os::unix::fs::PermissionsExt;
    let dir = dir();
    let path = dir.0.join("a.json");
    std::fs::write(&path, "[1]").unwrap();
    let mode = |m| std::fs::set_permissions(&dir.0, std::fs::Permissions::from_mode(m)).unwrap();
    mode(0o500);
    let refused = write(&path, br#"{"version":2}"#, Mode::Default, 2);
    mode(0o700);
    assert!(refused.is_err());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "[1]");
}

/// A file there that can't be read, of what version isn't known, is not written over.
#[cfg(unix)]
#[test]
fn a_file_that_cant_be_read_is_not_written_over() {
    use std::os::unix::fs::PermissionsExt;
    let dir = dir();
    let path = dir.0.join("a.json");
    std::fs::write(&path, r#"{"version":3}"#).unwrap();
    let mode = |m| std::fs::set_permissions(&path, std::fs::Permissions::from_mode(m)).unwrap();
    mode(0o000);
    let refused = write(&path, b"{}", Mode::Default, 2);
    mode(0o600);
    assert!(refused.is_err());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), r#"{"version":3}"#);
}

fn track() -> Track {
    Track {
        id: ItemId::new(ProviderKind::AppleMusic, "1"),
        title: "Song".into(),
        artists: vec!["Someone".into()],
        album: None,
        album_id: Some(ItemId::new(ProviderKind::AppleMusic, "2")),
        duration: Some(std::time::Duration::from_millis(1_500)),
        track_number: Some(1),
        disc_number: None,
        artwork: Some(crate::model::Artwork {
            url_template: "https://example.org/{size}.jpg".into(),
            background: None,
        }),
        explicit: false,
        quality: Some(crate::model::AudioQuality {
            codec: Codec::Aac,
            sample_rate: Some(44_100),
            bit_depth: None,
            bitrate_kbps: Some(256),
        }),
        in_library: true,
        library_id: None,
    }
}

/// `track()` as a newer build might write it: a field more at every level.
fn from_a_newer_build() -> Value {
    let mut row = serde_json::to_value(track()).unwrap();
    row["mood"] = json!({"name": "calm", "by": [1, 2]});
    row["id"]["server"] = json!("home");
    row["artwork"]["blurhash"] = json!("LEHV6nWB2yk8");
    row["quality"]["channels"] = json!(6);
    row
}

fn read(row: &Value) -> KeptTrack {
    serde_json::from_value(row.clone()).unwrap()
}

#[test]
fn a_song_is_kept_as_the_apps_have_it() {
    let row = KeptTrack::from(track());
    assert_eq!(
        serde_json::to_string(&row).unwrap(),
        serde_json::to_string(&track()).unwrap(),
        "key for key, in the same order"
    );
    assert_eq!(row.track(), Some(track()));
    assert!(!row.holds_unknown());
}

#[test]
fn an_unknown_field_service_or_value_is_written_back_unchanged() {
    let mut service = from_a_newer_build();
    service["id"]["provider"] = json!("Jellyfin");
    let mut album = from_a_newer_build();
    album["album_id"]["provider"] = json!("Jellyfin");
    let mut codec = from_a_newer_build();
    codec["quality"]["codec"] = json!("Dsd");
    let mut codec_with_fields = from_a_newer_build();
    codec_with_fields["quality"]["codec"] = json!({"Dsd": {"rate": 64}});
    for (row, shown) in [
        (from_a_newer_build(), true),
        (service, false),
        (album, true),
        (codec, true),
        (codec_with_fields, true),
    ] {
        let kept = read(&row);
        assert_eq!(serde_json::to_value(&kept).unwrap(), row);
        assert_eq!(kept.track().is_some(), shown, "{row}");
        assert_eq!(kept.is_shown(), shown);
        assert!(kept.holds_unknown());
    }
    // Each place alone is noticed.
    for place in ["", "/id", "/album_id", "/artwork", "/quality"] {
        let mut row = serde_json::to_value(track()).unwrap();
        row.pointer_mut(place).unwrap()["new"] = json!(1);
        assert!(read(&row).holds_unknown(), "{place}");
    }
}

#[test]
fn a_codec_this_build_doesnt_know_shows_by_its_name() {
    let mut row = from_a_newer_build();
    row["quality"]["codec"] = json!("Dsd");
    let quality = read(&row).track().unwrap().quality.unwrap();
    assert_eq!(quality.codec, Codec::Other("Dsd".into()));
}

#[test]
fn a_song_kept_again_keeps_what_was_not_known() {
    let mut newer = from_a_newer_build();
    newer["quality"]["codec"] = json!("Dsd");
    newer["library_id"] = json!({"provider": "Jellyfin", "id": "3"});
    let older = read(&newer);
    let track = || older.track().unwrap();
    // Alike: the row as it was, an unknown codec with it.
    assert_eq!(KeptTrack::keeping(track(), Some(&older)), older);
    // Changed since: the new words, and the fields not known.
    let mut renamed = track();
    renamed.title = "Another name".into();
    let mut expected = newer.clone();
    expected["title"] = json!("Another name");
    let again = KeptTrack::keeping(renamed, Some(&older));
    assert_eq!(serde_json::to_value(again).unwrap(), expected);
    // Another song's row gives nothing.
    let mut other = track();
    other.id.id = "9".into();
    let kept = KeptTrack::keeping(other.clone(), Some(&older));
    assert_eq!(kept, KeptTrack::from(other));
}

/// A field more in each id stays when only something else of the song changed; what was said of a
/// cover or an encoding goes with it.
#[test]
fn what_was_not_known_stays_with_what_it_was_said_of() {
    let mut newer = serde_json::to_value(track()).unwrap();
    newer["library_id"] = json!({"provider": "Navidrome", "id": "3"});
    for id in ["id", "album_id", "library_id"] {
        newer[id]["server"] = json!("home");
    }
    newer["artwork"]["blurhash"] = json!("of this cover");
    newer["quality"]["channels"] = json!(6);
    let older = read(&newer);
    let mut again = older.track().unwrap();
    again.in_library = !again.in_library;
    let kept = serde_json::to_value(KeptTrack::keeping(again.clone(), Some(&older))).unwrap();
    newer["in_library"] = json!(again.in_library);
    assert_eq!(kept, newer);

    again.album_id = Some(ItemId::new(ProviderKind::Navidrome, "another"));
    again.artwork.as_mut().unwrap().url_template = "https://example.org/new.jpg".into();
    again.quality.as_mut().unwrap().bitrate_kbps = Some(1);
    let kept = serde_json::to_value(KeptTrack::keeping(again.clone(), Some(&older))).unwrap();
    let mut expected = serde_json::to_value(again).unwrap();
    expected["id"]["server"] = json!("home");
    expected["library_id"]["server"] = json!("home");
    assert_eq!(kept, expected);
}

/// Of a field two rows hold, the first's; of one that only the second holds, the second's.
#[test]
fn a_song_kept_again_keeps_what_each_row_says() {
    let row = |fields: Value| {
        let mut row = serde_json::to_value(track()).unwrap();
        row.as_object_mut()
            .unwrap()
            .extend(fields.as_object().unwrap().clone());
        read(&row)
    };
    let rows = [
        row(json!({"mood": "calm"})),
        row(json!({"mood": "sad", "key": "A"})),
    ];
    let kept = KeptTrack::keeping(track(), &rows);
    assert_eq!(kept, row(json!({"mood": "calm", "key": "A"})));
}

/// One row as two devices have it, each saying more than this build knows: the same on both.
#[test]
fn one_row_merges_alike_on_two_devices() {
    let mut one = serde_json::to_value(track()).unwrap();
    let mut other = one.clone();
    one["mood"] = json!({"at": {"at": 9, "device": "a"}, "value": "calm"});
    other["mood"] = json!({"at": {"at": 10, "device": "a"}, "value": "calm"});
    one["id"]["server"] = json!("home");
    other["album_id"]["server"] = json!("home");
    other["artwork"]["blurhash"] = json!("x");
    one["quality"]["channels"] = json!(2);
    other["quality"]["channels"] = json!(6);
    let (mut a, mut b) = (read(&one), read(&other));
    a.merge_unknown(&read(&other));
    b.merge_unknown(&read(&one));
    assert_eq!(a, b);
    let merged = serde_json::to_value(&a).unwrap();
    assert_eq!(
        merged["mood"]["at"]["at"], 10,
        "the later, though its text comes first"
    );
    assert_eq!(merged["quality"]["channels"], 6);
    for id in ["id", "album_id"] {
        assert_eq!(merged[id]["server"], "home");
    }
    assert_eq!(merged["artwork"]["blurhash"], "x");
}

/// A gain, a loudness: a fraction is written back digit for digit.
#[test]
fn a_fraction_not_known_is_written_back_as_read() {
    for text in ["-13.396870365329576", "0.1", "29.999999999999996", "1e-7"] {
        let row = format!("{{\"gain\":{text}}}");
        let more: More = serde_json::from_str(&row).unwrap();
        assert_eq!(serde_json::to_string(&more).unwrap(), row);
    }
    let mut seed = 0x2545_f491_4f6c_dd1d_u64;
    for _ in 0..10_000 {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let row = json!({"gain": seed as f64 / u64::MAX as f64 * 60.0 - 30.0}).to_string();
        let more: More = serde_json::from_str(&row).unwrap();
        assert_eq!(serde_json::to_string(&more).unwrap(), row);
    }
}

/// How each value is named in the files and between devices.
#[test]
fn each_value_keeps_its_name() {
    let codecs = [
        (Codec::Aac, "Aac"),
        (Codec::Alac, "Alac"),
        (Codec::Flac, "Flac"),
        (Codec::Mp3, "Mp3"),
        (Codec::Opus, "Opus"),
        (Codec::Vorbis, "Vorbis"),
        (Codec::Wav, "Wav"),
    ];
    for (codec, name) in codecs {
        assert_eq!(serde_json::to_value(codec).unwrap(), name);
    }
    assert_eq!(
        serde_json::to_value(Codec::Other("x".into())).unwrap(),
        json!({"Other": "x"})
    );
    for (repeat, name) in [
        (Repeat::Off, "Off"),
        (Repeat::All, "All"),
        (Repeat::One, "One"),
    ] {
        assert_eq!(serde_json::to_value(repeat).unwrap(), name);
    }
}

#[test]
fn unknown_fields_merge_alike_in_any_order() {
    let more = |value: Value| -> More { serde_json::from_value(value).unwrap() };
    let at = |at: u64, value: &str| json!({"at": {"at": at, "device": "a"}, "value": value});
    let copies = [
        json!({"sort": at(9, "older"), "size": 10}),
        json!({"sort": at(10, "later"), "size": 9, "closed": {"at": 9, "device": "a"}}),
        json!({"size": "big", "closed": {"at": 10, "device": "a"}}),
        json!({}),
    ];
    let mut outcomes = Vec::new();
    for order in [[0, 1, 2, 3], [3, 2, 1, 0], [1, 0, 3, 2], [2, 0, 1, 1]] {
        let mut merged = More::default();
        for i in order {
            merged.merge(&more(copies[i].clone()));
        }
        outcomes.push(serde_json::to_value(&merged).unwrap());
    }
    let expected = json!({
        "sort": at(10, "later"),
        "size": 9,
        "closed": {"at": 10, "device": "a"},
    });
    assert_eq!(outcomes, vec![expected; 4]);
}

fn session() -> Handoff {
    Handoff {
        tracks: vec![track()],
        order: vec![0],
        at: 0,
        shuffle: true,
        repeat: Repeat::One,
        position_ms: 1_000,
        playing: false,
        station: Some(ItemId::new(ProviderKind::AppleMusic, "ra.1")),
    }
}

#[test]
fn a_session_is_kept_as_the_apps_have_it_and_what_it_doesnt_know_too() {
    let kept = KeptSession::of(session(), Into::into);
    assert_eq!(
        serde_json::to_string(&kept).unwrap(),
        serde_json::to_string(&session()).unwrap()
    );
    assert_eq!(kept.handoff(), Some(session()));
    assert!(kept.row(&track().id).is_some());
    // The same number at another service is another song.
    let elsewhere = ItemId::new(ProviderKind::SoundCloud, track().id.id);
    assert!(kept.row(&elsewhere).is_none());

    let newer = |change: fn(&mut Value)| {
        let mut row = serde_json::to_value(session()).unwrap();
        change(&mut row);
        let kept: KeptSession = serde_json::from_value(row.clone()).unwrap();
        assert_eq!(serde_json::to_value(&kept).unwrap(), row);
        kept.handoff()
    };
    // Shuffled another way, repeated another way: taken up without.
    let repeated = newer(|row| {
        row["repeat"] = json!("Album");
        row["speed"] = json!(1.5);
    });
    assert_eq!(repeated.unwrap().repeat, Repeat::Off);
    // A song, or a station, this build can't play: not taken up.
    assert!(newer(|row| row["tracks"][0]["id"]["provider"] = json!("Jellyfin")).is_none());
    assert!(newer(|row| row["station"]["provider"] = json!("Jellyfin")).is_none());
}

#[test]
fn a_service_is_named_alike_in_every_file() {
    for (kind, name) in [
        (ProviderKind::AppleMusic, "AppleMusic"),
        (ProviderKind::SoundCloud, "SoundCloud"),
        (ProviderKind::Navidrome, "Navidrome"),
        (ProviderKind::Opium, "Opium"),
        (ProviderKind::Local, "Local"),
    ] {
        assert_eq!(kind.name(), name);
        assert_eq!(ProviderKind::named(name), Some(kind));
        assert_eq!(serde_json::to_value(kind).unwrap(), name);
        assert_eq!(ItemId::new(kind, "7").to_string(), format!("{name}:7"));
    }
    assert_eq!(ProviderKind::named("Jellyfin"), None);
}
