//! `connect.json` as the first version of its format wrote it, in `formats/`, by the build of
//! 2026-12-24: every later build reads it
//! ([ADR-0087](../../../docs/adr/0087-the-files-formats-and-versions.md)).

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

/// Pairings with something in every field, always the same.
fn saved() -> Saved {
    Saved {
        id: "00000000000000aa".into(),
        away: "11".repeat(32),
        paired: vec![
            Paired {
                device: device("00000000000000bb", "Phone", DeviceKind::Phone),
                key: "22".repeat(32),
                away: Some("33".repeat(32)),
                by: None,
            },
            Paired {
                device: device("00000000000000cc", "Laptop", DeviceKind::Computer),
                key: "44".repeat(32),
                away: None,
                by: Some("00000000000000bb".into()),
            },
        ],
        made: BTreeMap::from([("00000000000000bb 00000000000000dd".into(), "55".repeat(32))]),
        forgotten: vec!["00000000000000ee".into()],
    }
}

#[test]
fn the_pairings_are_written_as_their_first_version() {
    assert_eq!(serde_json::to_string_pretty(&saved()).unwrap(), CONNECT);
}

/// The first version's file, opened, gives the devices, their keys and where they are reached.
#[test]
fn the_first_versions_pairings_are_read_whole() {
    let dir = std::env::temp_dir().join(format!("connect-formats-{}", hex::encode(random::<8>())));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("connect.json"), CONNECT).unwrap();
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
