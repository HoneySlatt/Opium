//! The files this crate keeps, as the first version of their format wrote them: `formats/`
//! holds one of each, written by the build of 2026-12-24, and these tests hold every later build
//! to reading them ([ADR-0087](../../../docs/adr/0087-the-files-formats-and-versions.md)).

use std::time::Duration;

use opium_core::model::{Artwork, AudioQuality, Codec, ItemId, ProviderKind, Track};
use opium_core::{Handoff, Repeat};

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

/// What this build writes, from the copy the first version's files hold, is those files.
#[test]
fn the_shared_state_is_written_as_its_first_version() {
    let state = copy();
    let rest = SavedRef {
        me: &state.me,
        shared: state.shared.rest(),
    };
    assert_eq!(serde_json::to_string(&rest).unwrap(), SHARED);
    // One moved to the top, one taken out; one playlist deleted.
    let mix = state.shared.playlists.get("00000000000000b1").unwrap();
    assert_eq!((&*mix.name, &*mix.description), ("Mix", "Words"));
    assert_eq!(mix.cover_data.as_deref(), Some("AAAA"));
    assert_eq!(mix.tracks(), [bare(ProviderKind::Navidrome, "3"), full()]);
    assert!(state.shared.playlists.get("00000000000000b2").is_none());
    assert_eq!(
        serde_json::to_string(&state.shared.playlists).unwrap(),
        PLAYLISTS
    );
    let whole = SavedRef {
        me: &state.me,
        shared: &state.shared,
    };
    assert_eq!(
        serde_json::to_string(&whole).unwrap(),
        SHARED_WITH_PLAYLISTS
    );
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
