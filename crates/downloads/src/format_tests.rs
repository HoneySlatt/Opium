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
fn items() -> Vec<Item> {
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
    vec![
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
