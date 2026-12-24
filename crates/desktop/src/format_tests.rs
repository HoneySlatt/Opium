//! The files the desktop app itself keeps, as the first version of each format wrote them:
//! `formats/` holds one of each, written by the build of 2026-12-24, and these tests hold every
//! later build to them ([ADR-0087](../../../docs/adr/0087-the-files-formats-and-versions.md)).

use std::time::Duration;

use opium_core::kept::{cached, from_cache};
use opium_core::model::{
    Album, Artist, Artwork, AudioQuality, Codec, Collection, ItemId, Playlist, ProviderKind,
    Station, StationKind, Track,
};

use crate::backend::{navidrome_kept, soundcloud_tokens_kept, soundcloud_tokens_read};
use crate::settings::{AlbumSort, Appearance, MotionQuality, Repeat, Settings};
use crate::{SearchScope, Side};

const SETTINGS: &str = include_str!("../formats/settings.v1.toml");
const LIBRARY: &str = include_str!("../formats/library.v1.json");
const SOUNDCLOUD_TOKENS: &str = include_str!("../formats/soundcloud-tokens.v1.json");

/// A JSON file's text as this build writes it: its version first, then as the first version did.
fn versioned(text: &str) -> String {
    text.replacen('{', r#"{"version":1,"#, 1)
}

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

/// One of each thing the library's lists are made of, as the cache writes them. A change to one
/// of them fails here: raise the cache's version with it.
fn library() -> impl serde::Serialize {
    let station = |kind| Station {
        id: ItemId::new(ProviderKind::AppleMusic, "ra.1"),
        name: "Station".into(),
        description: None,
        artwork: None,
        kind,
    };
    let codecs = [
        Codec::Aac,
        Codec::Flac,
        Codec::Mp3,
        Codec::Opus,
        Codec::Vorbis,
        Codec::Wav,
        Codec::Other("audio/x-ape".into()),
    ];
    (
        (album(), vec![full()]),
        vec![artist()],
        vec![
            Collection::Album(album()),
            Collection::Playlist(playlist()),
            Collection::Station(station(StationKind::Live)),
            Collection::Station(station(StationKind::Episode)),
            Collection::Station(station(StationKind::Tracks)),
        ],
        codecs,
    )
}

#[test]
fn the_librarys_lists_are_written_as_their_first_version() {
    let entry = String::from_utf8(cached(&library()).unwrap()).unwrap();
    assert_eq!(entry, format!(r#"{{"version":1,"value":{LIBRARY}}}"#));
    assert_eq!(from_cache::<serde_json::Value>(&entry), {
        serde_json::from_str(LIBRARY).ok()
    });
    // A cache: from before it said its version, or of another, it counts as nothing kept.
    for other in [
        LIBRARY.to_owned(),
        format!(r#"{{"version":2,"value":{LIBRARY}}}"#),
    ] {
        assert_eq!(from_cache::<serde_json::Value>(&other), None);
    }
}

#[test]
fn soundclouds_tokens_are_written_and_read_as_their_first_version() {
    let tokens = soundcloud::Tokens {
        oauth: "2-1234-5678-abc".into(),
        refresh: Some("def".into()),
    };
    let written = soundcloud_tokens_kept(&tokens);
    assert!(written == versioned(SOUNDCLOUD_TOKENS));
    for text in [SOUNDCLOUD_TOKENS, &written] {
        assert!(soundcloud_tokens_read(text).as_ref() == Some(&tokens));
    }
}

/// `navidrome`'s own tests hold how the first version wrote them.
#[test]
fn navidromes_credentials_are_written_with_their_version_and_read() {
    let first = include_str!("../../navidrome/formats/credentials.v1.json");
    let credentials: navidrome::Credentials = serde_json::from_str(first).unwrap();
    let written = String::from_utf8(navidrome_kept(&credentials).unwrap()).unwrap();
    assert!(written == versioned(first));
    assert!(serde_json::from_str::<navidrome::Credentials>(&written).unwrap() == credentials);
}

/// Settings with every key set.
fn settings() -> Settings {
    use ProviderKind::{AppleMusic, Local, Navidrome, SoundCloud};
    use lyrics::Source;
    Settings {
        grid_source: Some(AppleMusic),
        songs_source: Some(SoundCloud),
        search_source: Some(Navidrome),
        browse_source: Some(Local),
        appearance: Some(Appearance::Amane),
        theme: Some("stock".into()),
        ui_scale: Some(1.25),
        favourites_to_library: Some(false),
        playlist_songs_to_library: Some(false),
        removals_leave_playlists: Some(true),
        recent_playlists: vec!["00000000000000b1".into()],
        volume: Some(0.5),
        muted: Some(true),
        shuffle: Some(true),
        repeat: Some(Repeat::One),
        search_scope: Some(SearchScope::Library),
        animated_artwork: Some(false),
        motion_quality: Some(MotionQuality::High),
        albums_sort: Some(AlbumSort::Released),
        albums_ascending: Some(false),
        soundcloud_originals: Some(false),
        lyrics_order: vec![Source::NetEase, Source::Lrclib, Source::KuGou],
        lyrics_on: Some(vec![Source::Lrclib]),
        lyrics_sites_first: Some(true),
        spatial_audio: Some(false),
        services_off: vec![SoundCloud],
        local_folders: vec!["/music/a".into()],
        sidebar_collapsed: Some(true),
        side_closed: Some(false),
        side: Some(Side::Queue),
        relay: Some("https://relay.example".into()),
        recent_by_date: Some(true),
        unknown: toml::Table::from_iter([("sleep_timer_minutes".into(), 30.into())]),
        unread: Default::default(),
    }
}

#[test]
fn the_settings_are_written_and_read_as_their_first_version() {
    assert_eq!(
        settings().text().unwrap(),
        format!("version = 1\n{SETTINGS}")
    );
    assert_eq!(toml::from_str::<Settings>(SETTINGS).unwrap(), settings());
}
