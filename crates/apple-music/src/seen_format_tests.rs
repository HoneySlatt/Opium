//! `apple-seen.json` as each version of its format wrote it, in `formats/`: every later build reads
//! them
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

const SEEN_2: &str = include_str!("../formats/apple-seen.v2.json");

fn file(text: &str) -> PathBuf {
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let name = format!("seen-formats-{}-{n}", std::process::id());
    let dir = std::env::temp_dir().join(name);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(FORMAT.file);
    std::fs::write(&path, text).unwrap();
    path
}

#[test]
fn every_version_is_read_and_the_last_written() {
    for (text, copied) in [(SEEN, true), (SEEN_2, false)] {
        let path = file(text);
        let mut seen = Seen::open(path.clone(), None);
        assert_eq!(seen.kept.times, times());
        assert!(!seen.first, "what was seen is known, not a first run");
        // One less: written again.
        seen.when(&["i.AbC".into()]);
        let written = std::fs::read_to_string(&path).unwrap();
        let copy = std::fs::read_to_string(path.with_extension("json.v1")).ok();
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
        assert_eq!(
            written,
            r#"{"version":2,"times":{"i.AbC":"2026-11-10T10:00:00Z"}}"#
        );
        assert_eq!(copy.as_deref(), copied.then_some(SEEN), "as it was before");
    }
}

#[test]
fn what_a_newer_build_says_beside_is_kept_and_a_damaged_file_put_aside() {
    let path = file(r#"{"version":2,"times":{"a":"","b":""},"albums":{"c":1}}"#);
    Seen::open(path.clone(), None).when(&["a".into()]);
    let written = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, &SEEN_2[..SEEN_2.len() - 3]).unwrap();
    Seen::open(path.clone(), None).when(&["a".into()]);
    let aside = std::fs::read_to_string(path.with_extension("json.bad"));
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
    assert_eq!(
        written,
        r#"{"version":2,"times":{"a":""},"albums":{"c":1}}"#
    );
    assert_eq!(aside.unwrap(), SEEN_2[..SEEN_2.len() - 3]);
}

#[test]
fn a_newer_builds_file_is_never_written_over() {
    let newer = r#"{"version":3,"times":[]}"#;
    let path = file(newer);
    Seen::open(path.clone(), None).when(&["a".into()]);
    let after = std::fs::read_to_string(&path).unwrap();
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
    assert_eq!(after, newer);
}
