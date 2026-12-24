//! `apple-seen.json` as the first version of its format wrote it, in `formats/`, by the build of
//! 2026-12-24: every later build reads it
//! ([ADR-0087](../../../docs/adr/0087-the-files-formats-and-versions.md)).

use super::*;

const SEEN: &str = include_str!("../formats/apple-seen.v1.json");

/// A song first seen at a known time, and one already there the first time, of which nothing is
/// known.
fn times() -> HashMap<String, String> {
    HashMap::from([
        ("i.AbC".into(), "2026-11-10T10:00:00Z".into()),
        ("1440857781".into(), String::new()),
    ])
}

#[test]
fn the_times_are_written_and_read_as_their_first_version() {
    let kept: serde_json::Value = serde_json::from_str(SEEN).unwrap();
    assert_eq!(serde_json::to_value(times()).unwrap(), kept);
    let path = std::env::temp_dir().join(format!("seen-formats-{}.json", std::process::id()));
    std::fs::write(&path, SEEN).unwrap();
    let seen = Seen::open(path.clone(), None);
    let _ = std::fs::remove_file(&path);
    assert_eq!(seen.times, times());
    assert!(!seen.first, "what was seen is known, not a first run");
}
