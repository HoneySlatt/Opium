//! The lists the phone keeps, as the first version of each format wrote them, in `formats/`, by
//! the build of 2026-12-24: every later build reads the user's own, and a change to the library's
//! raises their version ([ADR-0087](../../../docs/adr/0087-the-files-formats-and-versions.md)).

use std::time::Duration;

use opium_core::model::{Artwork, AudioQuality, Codec};

use super::*;

const SEARCHED: &str = include_str!("../formats/recently-searched.v1.json");
const PLAYLIST: &str = include_str!("../formats/downloaded-playlist.v1.json");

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

fn album() -> Album {
    let id = |id: &str| Some(ItemId::new(ProviderKind::AppleMusic, id));
    Album {
        id: ItemId::new(ProviderKind::AppleMusic, "l.AbC"),
        title: "Album".into(),
        artists: vec!["One".into()],
        artist_id: id("r.1"),
        artist_artwork: full().artwork,
        released: Some("2020-01-31".into()),
        genre: Some("Classical".into()),
        description: Some("Words".into()),
        catalog_id: id("1440857000"),
        in_favourites: Some(true),
        year: Some(2020),
        artwork: full().artwork,
        track_count: Some(12),
        explicit: true,
        added: Some("2026-11-10T10:00:00Z".into()),
        motion: Some("https://example.org/motion.m3u8".into()),
        copyright: Some("℗ 2020".into()),
        mastered: true,
    }
}

fn artist() -> Artist {
    Artist {
        id: ItemId::new(ProviderKind::SoundCloud, "7"),
        name: "One".into(),
        artwork: full().artwork,
        in_favourites: Some(false),
        library_id: Some(ItemId::new(ProviderKind::SoundCloud, "8")),
    }
}

fn playlist() -> Playlist {
    Playlist {
        id: ItemId::new(ProviderKind::Navidrome, "p.1"),
        name: "Mix".into(),
        description: Some("Words".into()),
        curator: Some("me".into()),
        favourites: true,
        artwork: full().artwork,
        track_count: Some(3),
        catalog_id: Some(ItemId::new(ProviderKind::AppleMusic, "pl.1")),
        in_favourites: Some(true),
        editable: true,
        added: Some("2026-11-10T10:00:00Z".into()),
    }
}

/// One search's find of each kind.
fn searched() -> Vec<RecentlySearched> {
    [
        (Searched::AlbumOpened { album: album() }, true),
        (Searched::ArtistOpened { artist: artist() }, false),
        (Searched::SongPlayed { track: full() }, true),
        (
            Searched::PlaylistOpened {
                playlist: playlist(),
            },
            false,
        ),
    ]
    .into_iter()
    .map(|(item, library)| RecentlySearched { item, library })
    .collect()
}

/// `text` kept in a file of the test's own, for as long as `read` takes.
fn in_a_file<T>(name: &str, text: &str, read: impl FnOnce(String) -> T) -> T {
    let path = std::env::temp_dir().join(format!("opium-ffi-{name}-{}", std::process::id()));
    std::fs::write(&path, text).unwrap();
    let read = read(path.to_string_lossy().into_owned());
    let _ = std::fs::remove_file(&path);
    read
}

#[test]
fn the_recent_searches_are_written_and_read_as_their_first_version() {
    assert_eq!(serde_json::to_string(&searched()).unwrap(), SEARCHED);
    let read = in_a_file("searched", SEARCHED, kept_searched);
    assert_eq!(serde_json::to_string(&read).unwrap(), SEARCHED);
}

#[test]
fn a_downloaded_playlists_songs_are_written_and_read_as_their_first_version() {
    assert_eq!(serde_json::to_string(&[full()]).unwrap(), PLAYLIST);
    assert_eq!(in_a_file("playlist", PLAYLIST, kept_tracks), [full()]);
}
