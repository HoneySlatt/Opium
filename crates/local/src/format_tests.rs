//! The files' index as the first version of its format wrote it, in `formats/`, by the build of
//! 2026-12-24 ([ADR-0087](../../../docs/adr/0087-the-files-formats-and-versions.md)).

use super::*;

const INDEX: &str = include_str!("../formats/index.v1.json");

/// An index with something in every field, always the same.
fn index() -> Index {
    Index {
        entries: vec![Entry {
            path: "/music/Élégie.flac".into(),
            size: 1_000,
            modified: 1_700_000_100,
            added: 1_600_000_000,
            title: "Élégie".into(),
            artists: vec!["One".into(), "Two".into()],
            album_artist: Some("One".into()),
            album: Some("Album".into()),
            track: Some(3),
            disc: Some(1),
            year: Some(1999),
            genre: Some("Classical".into()),
            duration_ms: 215_250,
            codec: Codec::Flac,
            sample_rate: Some(96_000),
            bit_depth: Some(24),
            bitrate: Some(2_304),
            cover: Some("/cache/covers/a.jpg".into()),
        }],
        skipped: vec![("/music/broken.mp3".into(), 10, 1_700_000_000)],
    }
}

#[test]
fn the_index_is_written_and_read_as_its_first_version() {
    let dir = std::env::temp_dir().join(format!("local-formats-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("index.json");
    std::fs::write(&path, INDEX).unwrap();
    let read = Index::read(&path);
    assert_eq!(read.entries, index().entries);
    assert_eq!(read.skipped, index().skipped);
    index().write(&path).unwrap();
    let written = std::fs::read_to_string(&path).unwrap();
    // Its version first, then as the first version did.
    assert_eq!(written, INDEX.replacen('{', "{\"version\":1,", 1));
    // A cache: another version's is thrown away.
    std::fs::write(&path, INDEX.replacen('{', "{\"version\":2,", 1)).unwrap();
    assert!(Index::read(&path).entries.is_empty());
    std::fs::remove_dir_all(&dir).unwrap();
}
