//! The downloads' manifest as the first version of its format wrote it, in `formats/`: every
//! later build reads it ([ADR-0087](../../../docs/adr/0087-the-files-formats-and-versions.md)).

use std::time::Duration;

use opium_core::model::{Artwork, AudioQuality, Codec};

use super::*;

/// Written by the build of 2026-12-24.
const MANIFEST_1: &str = include_str!("../formats/manifest.v1.json");
/// Written before 2026-11-11, without the clock's count nor `unnamed_songs`.
const MANIFEST_1_FIRST: &str = include_str!("../formats/manifest-without-count.v1.json");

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

/// Two songs kept, one through DRM, always the same.
fn items() -> [Item; 2] {
    let original = Track {
        id: ItemId::new(ProviderKind::Navidrome, "nd-1"),
        title: "Original".into(),
        artists: vec![],
        album: None,
        album_id: None,
        duration: None,
        track_number: None,
        disc_number: None,
        artwork: None,
        explicit: false,
        quality: None,
        in_library: false,
        library_id: None,
    };
    [
        Item {
            track: full(),
            file: "000000000000000000000000000000aa.sealed".into(),
            len: 5,
            extension: "m4a".into(),
            priming: 2112,
            protected: true,
            kbps: Some(256),
            spatial: true,
            added: 1_700_000_000,
            row: None,
        },
        Item {
            track: original,
            file: "000000000000000000000000000000bb.sealed".into(),
            len: 7,
            extension: "flac".into(),
            priming: 0,
            protected: false,
            kbps: None,
            spatial: false,
            added: 1_700_000_100,
            row: None,
        },
    ]
}

/// A folder of the test's own, gone after.
struct Dir(PathBuf);
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A folder holding `manifest` and its two sealed files.
fn folder(manifest: &str) -> Dir {
    let dir = Dir(std::env::temp_dir().join(format!("formats-{:016x}", rand::random::<u64>())));
    std::fs::create_dir_all(&dir.0).unwrap();
    std::fs::write(dir.0.join(MANIFEST), manifest).unwrap();
    for item in items() {
        std::fs::write(dir.0.join(item.file), b"sealed").unwrap();
    }
    dir
}

/// The first version's manifests, opened, give their songs and the service's confirmation, the
/// time since counted from the confirmation where the manifest holds no count.
#[test]
fn the_first_versions_manifests_are_read_whole() {
    for (manifest, counted) in [(MANIFEST_1, 86_400), (MANIFEST_1_FIRST, 0)] {
        let dir = folder(manifest);
        let store = Store::open(&dir.0, sealed::new_key()).unwrap();
        for item in items() {
            assert_eq!(store.get(&item.track.id), Some(&item));
            assert!(dir.0.join(&item.file).exists());
        }
        assert_eq!(store.items().count(), 2);
        let last = 1_700_000_000 + counted;
        assert_eq!(
            store.standing(&items()[0], last),
            Standing::PlaysUntil(last + PROTECTED_FOR - counted)
        );
    }
}

/// What this build writes, from the songs the first version's manifest holds, is that file.
#[test]
fn the_manifest_is_written_as_its_first_version() {
    let dir = folder(MANIFEST_1);
    let store = Store::open(&dir.0, sealed::new_key()).unwrap();
    store.save().unwrap();
    let written = std::fs::read_to_string(dir.0.join(MANIFEST)).unwrap();
    assert_eq!(written, MANIFEST_1);
}

fn names(dir: &Dir) -> Vec<String> {
    let mut names = file_names(&dir.0).unwrap();
    names.sort();
    names
}

fn read(dir: &Dir) -> serde_json::Value {
    serde_json::from_slice(&std::fs::read(dir.0.join(MANIFEST)).unwrap()).unwrap()
}

/// A sealed file `name` no song names, from before the manifest, as one whose removal was cut
/// short.
fn leftover(dir: &Dir, name: &str) {
    std::fs::write(dir.0.join(name), b"sealed").unwrap();
    let file = File::options().write(true).open(dir.0.join(name)).unwrap();
    let before = std::time::SystemTime::now() - Duration::from_secs(60);
    file.set_modified(before).unwrap();
}

/// DON-1: a manifest of a later version is refused, and nothing in the folder changes.
#[test]
fn a_later_versions_manifest_is_refused_and_left_as_it_is() {
    let later = MANIFEST_1.replacen("\"version\":1", "\"version\":2", 1);
    let dir = folder(&later);
    std::fs::write(dir.0.join("half.part"), b"half").unwrap();
    std::fs::write(dir.0.join("unnamed.sealed"), b"sealed").unwrap();
    std::fs::write(dir.0.join(LOCK), b"").unwrap();
    let before = names(&dir);
    let refused = Store::open(&dir.0, sealed::new_key()).err().unwrap();
    assert!(refused.to_string().contains("newer Opium"), "{refused}");
    assert_eq!(names(&dir), before);
    let after = std::fs::read_to_string(dir.0.join(MANIFEST)).unwrap();
    assert_eq!(after, later);
}

/// DON-2, DON-6: a song of a service this build doesn't know keeps its row and its sealed file;
/// fields it doesn't know are written back; songs beside them come and go.
#[test]
fn what_a_newer_build_wrote_is_written_back() {
    let mut newer: serde_json::Value = serde_json::from_str(MANIFEST_1).unwrap();
    newer["quota"] = 5.into();
    newer["confirmed"]["Tidal"] = 1_700_000_000.into();
    newer["elapsed"]["Tidal"] = serde_json::json!({"last": 1_700_000_000, "progress": 0});
    newer["items"][0]["lyrics"] = "words".into();
    newer["items"][0]["track"]["mood"] = "calm".into();
    newer["items"][1]["track"]["id"]["provider"] = "Tidal".into();
    let dir = folder(&newer.to_string());
    // A leftover no song names, swept while the foreign song's file stays.
    leftover(&dir, "unnamed.sealed");
    let mut store = Store::open(&dir.0, sealed::new_key()).unwrap();
    assert_eq!(
        store.items().count(),
        1,
        "the unknown service's isn't shown"
    );
    store.save().unwrap();
    assert_eq!(read(&dir), newer);
    let files = items().map(|item| item.file);
    assert!(files.iter().all(|file| dir.0.join(file).exists()));
    assert!(!dir.0.join("unnamed.sealed").exists());
    store.remove(&[full().id]).unwrap();
    newer["items"].as_array_mut().unwrap().remove(0);
    assert_eq!(read(&dir), newer);
    assert!(dir.0.join(&files[1]).exists());
}

/// A manifest put aside gives its songs back, whole or damaged, at this opening or a later one;
/// not what it says of the subscriptions.
#[test]
fn a_manifest_put_aside_is_read_back() {
    let [protected, original] = items();
    let cut = MANIFEST_1.find("\"confirmed\"").unwrap();
    let other_shape = MANIFEST_1.replacen("\"confirmed\":{", "\"confirmed\":[{", 1);
    for damaged in [&MANIFEST_1[..cut], other_shape.as_str()] {
        let dir = folder(damaged);
        for opening in ["put aside", "next"] {
            let store = Store::open(&dir.0, sealed::new_key()).unwrap();
            assert_eq!(store.items().count(), 2, "{opening}");
            assert_eq!(store.get(&original.track.id), Some(&original));
            assert_eq!(
                store.standing(&protected, 1_700_000_001),
                Standing::Expired,
                "until its service confirms again"
            );
        }
        assert!(!dir.0.join(PUT_ASIDE).exists());
        let aside = std::fs::read_to_string(dir.0.join(READ_BACK)).unwrap();
        assert_eq!(aside, damaged, "renamed, as it was");
    }
    // One row damaged: the other comes back.
    let dir = folder(&MANIFEST_1.replacen("\"len\":5", "\"len\":", 1));
    let store = Store::open(&dir.0, sealed::new_key()).unwrap();
    assert_eq!(store.items().collect::<Vec<_>>(), [&original]);
}

/// Read back, no song replaces one kept since, nor comes without its file, nor from a manifest a
/// newer Opium wrote.
#[test]
fn only_what_is_missing_is_read_back() {
    let [protected, original] = items();
    let aside = |manifest: &str, dir: &Dir| {
        std::fs::write(dir.0.join(PUT_ASIDE), manifest).unwrap();
    };
    let empty = r#"{"version":1,"items":[],"confirmed":{}}"#;

    let dir = folder(empty);
    aside(MANIFEST_1, &dir);
    std::fs::remove_file(dir.0.join(&original.file)).unwrap();
    let mut store = Store::open(&dir.0, sealed::new_key()).unwrap();
    assert_eq!(store.items().collect::<Vec<_>>(), [&protected]);
    // Kept again since: the new copy stays, the old file is left.
    let song = Song {
        track: full(),
        extension: "m4a".into(),
        priming: 0,
        protected: false,
        kbps: None,
        spatial: false,
    };
    let pending = store.begin().unwrap();
    let new = store.keep(pending, song, 1).unwrap().clone();
    std::fs::write(dir.0.join(&protected.file), b"sealed").unwrap();
    drop(store);
    let store = Store::open(&dir.0, sealed::new_key()).unwrap();
    assert_eq!(store.items().collect::<Vec<_>>(), [&new]);
    drop(store);

    let dir = folder(empty);
    aside(
        &MANIFEST_1.replacen("\"version\":1", "\"version\":2", 1),
        &dir,
    );
    let store = Store::open(&dir.0, sealed::new_key()).unwrap();
    assert_eq!(store.items().count(), 0);
    assert!(dir.0.join(&original.file).exists(), "left for a newer one");
}

fn open(dir: &Dir) -> Store {
    Store::open(&dir.0, [7; 32]).unwrap()
}

/// The first of the songs downloaded again.
fn download_again(store: &mut Store) -> Item {
    let song = Song {
        track: full(),
        extension: "m4a".into(),
        priming: 0,
        protected: true,
        kbps: None,
        spatial: false,
    };
    let pending = store.begin().unwrap();
    store.keep(pending, song, 1_800_000_000).unwrap().clone()
}

/// Whatever a manifest says of its version but a later one, its songs and confirmations are read,
/// as [`kept::json_version`] takes it for the first.
#[test]
fn a_version_that_is_no_number_costs_nothing() {
    for said in [
        "",
        "\"version\":-1,",
        "\"version\":\"1\",",
        "\"version\":1.0,",
        "\"version\":null,",
    ] {
        let dir = folder(&MANIFEST_1.replacen("\"version\":1,", said, 1));
        let store = open(&dir);
        assert_eq!(store.items().count(), 2, "{said}");
        assert_eq!(store.confirmed.len(), 1, "{said}");
        store.save().unwrap();
        assert_eq!(
            std::fs::read_to_string(dir.0.join(MANIFEST)).unwrap(),
            MANIFEST_1
        );
    }
}

/// Each thing a song's row can say that this build doesn't know, alone, is written back.
#[test]
fn each_unknown_part_of_a_row_alone_is_written_back() {
    type Change = fn(&mut serde_json::Value);
    let changes: [Change; 6] = [
        |row| row["lyrics"] = "words".into(),
        |row| row["track"]["mood"] = "calm".into(),
        |row| row["track"]["album_id"]["provider"] = "Tidal".into(),
        |row| row["track"]["library_id"]["provider"] = "Tidal".into(),
        |row| row["track"]["quality"]["codec"] = "Dsd".into(),
        |row| row["track"]["artwork"]["blurhash"] = "x".into(),
    ];
    for change in changes {
        let mut newer: serde_json::Value = serde_json::from_str(MANIFEST_1).unwrap();
        change(&mut newer["items"][0]);
        newer["elapsed"]["AppleMusic"]["zone"] = "UTC".into();
        let dir = folder(&newer.to_string());
        let mut store = open(&dir);
        store.save().unwrap();
        assert_eq!(read(&dir), newer);
        store
            .subscription(ProviderKind::AppleMusic, true, 1_800_000_000)
            .unwrap();
        assert_eq!(read(&dir)["elapsed"]["AppleMusic"]["zone"], "UTC");
    }
}

/// Downloaded again, a song keeps what a newer build said of it, not of the file before.
#[test]
fn a_song_downloaded_again_keeps_what_was_not_known_of_it() {
    let mut newer: serde_json::Value = serde_json::from_str(MANIFEST_1).unwrap();
    newer["items"][0]["track"]["mood"] = "calm".into();
    newer["items"][0]["loudness"] = (-9).into();
    let dir = folder(&newer.to_string());
    let mut store = open(&dir);
    let again = download_again(&mut store);
    let row = read(&dir)["items"][1].clone();
    assert_eq!(row["file"], again.file);
    assert_eq!(row["track"]["mood"], "calm");
    assert!(row.get("loudness").is_none());
}

/// A song read back, then removed, stays removed, its file's deletion lost with the power or not.
#[test]
fn a_song_read_back_then_removed_stays_removed() {
    let dir = folder(&MANIFEST_1[..MANIFEST_1.len() - 40]);
    let mut store = open(&dir);
    assert_eq!(store.items().count(), 2, "read back");
    store.remove(&[full().id]).unwrap();
    drop(store);
    leftover(&dir, &items()[0].file);
    let store = open(&dir);
    assert!(store.get(&full().id).is_none());
    assert_eq!(store.items().count(), 1);
}

/// As a build before this one left it: a manifest aside, and a song it names downloaded again
/// since. Removed, it doesn't come back from the manifest aside.
#[test]
fn a_song_kept_since_then_removed_stays_removed() {
    let dir = folder(r#"{"version":1,"items":[],"confirmed":{},"unnamed_songs":true}"#);
    download_again(&mut open(&dir));
    std::fs::write(dir.0.join(PUT_ASIDE), MANIFEST_1).unwrap();
    let mut store = open(&dir);
    let (protected, original) = (full().id, items()[1].track.id.clone());
    assert_ne!(
        store.get(&protected).unwrap().file,
        items()[0].file,
        "the one kept since"
    );
    store.remove(&[protected, original]).unwrap();
    drop(store);
    assert_eq!(open(&dir).items().count(), 0);
}

#[test]
fn of_two_copies_put_aside_the_last_downloaded_comes_back() {
    let later = MANIFEST_1
        .replacen("00aa.sealed", "00cc.sealed", 1)
        .replacen("\"added\":1700000000", "\"added\":1700009999", 1);
    for [first, second] in [[MANIFEST_1, &later], [&later, MANIFEST_1]] {
        let dir = folder(r#"{"version":1,"items":[],"confirmed":{}}"#);
        leftover(&dir, "000000000000000000000000000000cc.sealed");
        std::fs::write(dir.0.join(PUT_ASIDE), first).unwrap();
        std::fs::write(dir.0.join(format!("{PUT_ASIDE}.1")), second).unwrap();
        assert_eq!(open(&dir).get(&full().id).unwrap().added, 1_700_009_999);
    }
}

/// The copy a newer Opium left put back, renamed or copied, as the refusal says to: the songs
/// downloaded since stay on the disk, at this opening and the next.
#[test]
fn an_older_manifest_put_back_costs_no_song() {
    for renamed in [true, false] {
        let dir = folder(MANIFEST_1);
        let since = "000000000000000000000000000000dd.sealed";
        let (manifest, copy) = (dir.0.join(MANIFEST), dir.0.join("manifest.json.v1"));
        std::fs::rename(&manifest, &copy).unwrap();
        leftover(&dir, since);
        let old = File::options().write(true).open(&copy).unwrap();
        old.set_modified(std::time::SystemTime::now() - Duration::from_secs(3_600))
            .unwrap();
        if renamed {
            std::fs::rename(&copy, &manifest).unwrap();
        } else {
            std::fs::copy(&copy, &manifest).unwrap();
        }
        for _ in 0..2 {
            let store = open(&dir);
            assert_eq!(store.items().count(), 2);
            store.save().unwrap();
            assert!(dir.0.join(since).exists(), "renamed: {renamed}");
        }
    }
    // The copy of an older format than this build's says nothing of the kind.
    let dir = folder(MANIFEST_1);
    std::fs::write(dir.0.join("manifest.json.v0"), b"{}").unwrap();
    leftover(&dir, "unnamed.sealed");
    drop(open(&dir));
    assert!(!dir.0.join("unnamed.sealed").exists());
}
