//! `connect.json` as the first version of its format wrote it, in `formats/`, by the build of
//! 2026-12-24: every later build reads it
//! ([ADR-0087](../../../docs/adr/0087-the-files-formats-and-versions.md)).

use serde_json::json;

use super::*;
use crate::DeviceKind;

const CONNECT: &str = include_str!("../formats/connect.v1.json");

fn device(id: &str, name: &str, kind: DeviceKind) -> Device {
    Device {
        id: id.into(),
        name: name.into(),
        kind,
    }
}

/// The file's text as this build writes it: its version first, then as the first version did.
fn versioned() -> String {
    CONNECT.replacen('{', "{\n  \"version\": 1,", 1)
}

/// Pairings with something in every field, always the same.
fn saved() -> Saved {
    Saved {
        version: FORMAT.version,
        id: "00000000000000aa".into(),
        away: "11".repeat(32),
        paired: vec![
            Paired {
                device: device("00000000000000bb", "Phone", DeviceKind::Phone).into(),
                key: "22".repeat(32),
                away: Some("33".repeat(32)),
                by: None,
                since: None,
                before: None,
                more: More::default(),
            },
            Paired {
                device: device("00000000000000cc", "Laptop", DeviceKind::Computer).into(),
                key: "44".repeat(32),
                away: None,
                by: Some("00000000000000bb".into()),
                since: None,
                before: None,
                more: More::default(),
            },
        ],
        made: BTreeMap::from([("00000000000000bb 00000000000000dd".into(), "55".repeat(32))]),
        forgotten: ["00000000000000ee".into()].into(),
        marks: Marks::default(),
        cut: Vec::new(),
        more: More::default(),
    }
}

#[test]
fn the_pairings_are_written_as_their_first_version() {
    assert_eq!(serde_json::to_string_pretty(&saved()).unwrap(), versioned());
}

/// The first version's file, opened, gives the devices, their keys and where they are reached.
#[test]
fn the_first_versions_pairings_are_read_whole() {
    let dir = folder(CONNECT);
    let mut store = Store::open(&dir);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(store.id(), "00000000000000aa");
    assert_eq!(store.secret(), Some([0x11; 32]));
    assert_eq!(store.paired().count(), 2);
    assert_eq!(store.key("00000000000000bb"), Some([0x22; 32]));
    assert_eq!(
        store.away("00000000000000bb"),
        Some("33".repeat(32).as_str())
    );
    assert_eq!(store.key("00000000000000cc"), Some([0x44; 32]));
    assert_eq!(
        store.introduction("00000000000000dd", "00000000000000bb"),
        "55".repeat(32)
    );
    let forgotten = device("00000000000000ee", "Old", DeviceKind::Phone);
    assert!(!store.introduced(forgotten, "66".repeat(32), None, "00000000000000bb"));
}

fn folder(connect: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("connect-formats-{}", hex::encode(random::<8>())));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(FORMAT.file), connect).unwrap();
    dir
}

/// DON-6: a device of a kind this build doesn't know, and fields it doesn't know, are written
/// back as they were; the device stays paired, renamed, and forgotten by its id.
#[test]
fn what_a_newer_build_wrote_is_written_back() {
    let mut newer: serde_json::Value = serde_json::from_str(&versioned()).unwrap();
    newer["trust"] = "strict".into();
    newer["paired"][0]["met"] = 1_700_000_000.into();
    newer["paired"][0]["device"]["kind"] = "Tablet".into();
    newer["paired"][0]["device"]["model"] = "X".into();
    newer["marks"] = json!({"by_hand": {"00000000000000ee": 5}, "with_one": {}, "latest": 6});
    newer["marks"]["why"] = "lost".into();
    newer["cut"] = json!([{
        "id": "00000000000000ff", "key": "77".repeat(32), "away": "88".repeat(32), "why": "lost",
    }]);
    newer["paired"][0]["since"] = 4.into();
    newer["paired"][1]["before"] =
        json!({"key": "aa".repeat(32), "by": "00000000000000bb", "why": "lost"});
    let dir = folder(&newer.to_string());
    let read = || -> serde_json::Value {
        serde_json::from_slice(&std::fs::read(dir.join(FORMAT.file)).unwrap()).unwrap()
    };
    let mut store = Store::open(&dir);
    let tablet = "00000000000000bb";
    assert_eq!(store.key(tablet), Some([0x22; 32]));
    assert_eq!(store.cut_key("00000000000000ff"), Some([0x77; 32]));
    store.set_away(tablet, "99".repeat(32));
    newer["paired"][0]["away"] = "99".repeat(32).into();
    assert!(read() == newer, "connect.json lost something");
    // As it names itself to this build, under another name: the fields not known stay.
    store.update(&device(tablet, "Tab", DeviceKind::Phone));
    newer["paired"][0]["device"]["name"] = "Tab".into();
    newer["paired"][0]["device"]["kind"] = "Phone".into();
    assert!(read() == newer, "connect.json lost something");
    // With it goes the laptop it introduced (ADR-0077).
    assert_eq!(store.forget(tablet, 2), [tablet, "00000000000000cc"]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A device of a kind this build doesn't know is shown as a computer, and stays of its kind when it
/// comes back as shown.
#[test]
fn a_kind_not_known_is_shown_as_a_computer_and_kept() {
    let dir = folder(&CONNECT.replacen("\"Phone\"\n", "\"Tablet\"\n", 1));
    let mut store = Store::open(&dir);
    let tablet = store.paired().find(|d| d.id == "00000000000000bb").unwrap();
    assert_eq!(tablet.kind, DeviceKind::Computer);
    store.update(&tablet);
    let text = std::fs::read_to_string(dir.join(FORMAT.file)).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(text.contains("\"Tablet\""));
}

/// The file holds keys: the user's alone, it says its version from the first opening on.
#[test]
fn the_file_is_the_users_alone_and_says_its_version() {
    use std::os::unix::fs::PermissionsExt;
    for new in [true, false] {
        let dir = folder(CONNECT);
        if new {
            std::fs::remove_file(dir.join(FORMAT.file)).unwrap();
        }
        drop(Store::open(&dir));
        let path = dir.join(FORMAT.file);
        let mode = std::fs::metadata(&path).unwrap().permissions().mode();
        let text = std::fs::read_to_string(&path).unwrap();
        let files = std::fs::read_dir(&dir).unwrap().count();
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(mode & 0o777, 0o600);
        assert!(text.starts_with("{\n  \"version\": 1,"), "{text}");
        assert_eq!(files, 1, "no copy of a file at this version");
    }
}

/// Whatever the file says of its version but a later one costs no pairing.
#[test]
fn a_version_that_is_no_number_costs_no_pairing() {
    for said in ["-1", "\"1\"", "1.0", "null"] {
        let dir = folder(&CONNECT.replacen('{', &format!("{{\"version\": {said},"), 1));
        let store = Store::open(&dir);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(store.id(), "00000000000000aa", "{said}");
        assert_eq!(store.paired().count(), 2, "{said}");
    }
}

/// A folder opened all the same, though the apps refuse it first: the file isn't touched.
#[test]
fn a_later_versions_pairings_are_never_written_over() {
    let later = CONNECT.replacen('{', "{\"version\": 2,", 1);
    let dir = folder(&later);
    let mut store = Store::open(&dir);
    store.pair(
        device("00000000000000ff", "New", DeviceKind::Phone),
        [7; 32],
        1,
    );
    let after = std::fs::read_to_string(dir.join(FORMAT.file)).unwrap();
    let files = std::fs::read_dir(&dir).unwrap().count();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(after == later, "connect.json was written over");
    assert_eq!(files, 1, "nothing put aside either");
}
