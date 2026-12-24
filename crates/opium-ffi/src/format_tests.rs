//! The lists the phone keeps, as the first version of each format wrote them, in `formats/`, by
//! the build of 2026-12-24: every later build reads the user's own, and throws away the library's
//! of another version ([ADR-0087](../../../docs/adr/0087-the-files-formats-and-versions.md)).

use std::time::Duration;

use opium_core::model::{Artwork, AudioQuality, Codec};

use super::lists::{
    keep_downloaded_playlist, keep_searched, kept_downloaded_playlist, kept_searched,
};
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

/// A folder of the test's own, gone after.
struct Dir(std::path::PathBuf);
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn dir() -> Dir {
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("opium-ffi-formats-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    Dir(dir)
}

impl Dir {
    fn path(&self, name: &str) -> String {
        self.0.join(name).to_string_lossy().into_owned()
    }

    fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.0.join(name)).unwrap()
    }

    fn write(&self, name: &str, text: &str) {
        let path = self.0.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
}

/// The second version of a list is the first in an object that says so.
fn second(first: &str) -> String {
    format!(r#"{{"version":2,"items":{first}}}"#)
}

fn json(value: &impl serde::Serialize) -> String {
    serde_json::to_string(value).unwrap()
}

#[test]
fn the_recent_searches_are_read_at_each_version_and_written_at_the_last() {
    assert_eq!(json(&searched()), SEARCHED);
    for (text, copied) in [(SEARCHED.to_owned(), true), (second(SEARCHED), false)] {
        let dir = dir();
        dir.write("a.json", &text);
        assert_eq!(json(&kept_searched(dir.path("a.json"))), SEARCHED);
        keep_searched(dir.path("a.json"), searched());
        assert_eq!(dir.read("a.json"), second(SEARCHED));
        assert_eq!(dir.0.join("a.json.v1").exists(), copied);
        if copied {
            assert_eq!(dir.read("a.json.v1"), SEARCHED);
        }
    }
}

#[test]
fn a_downloaded_playlist_is_read_at_each_version_and_written_at_the_last() {
    assert_eq!(json(&[full()]), PLAYLIST);
    for (text, copied) in [(PLAYLIST.to_owned(), true), (second(PLAYLIST), false)] {
        let dir = dir();
        dir.write("a.json", &text);
        assert_eq!(kept_downloaded_playlist(dir.path("a.json")), [full()]);
        keep_downloaded_playlist(dir.path("a.json"), vec![full()]);
        assert_eq!(dir.read("a.json"), second(PLAYLIST));
        assert_eq!(dir.0.join("a.json.v1").exists(), copied);
    }
}

/// `list` as a newer build would write it: its version first.
fn written(mut list: serde_json::Value) -> String {
    let version = list.as_object_mut().unwrap().remove("version").unwrap();
    format!(r#"{{"version":{version},{}"#, &list.to_string()[1..])
}

/// What a newer build says of a search or a song is written back with it; a find of a service
/// this build doesn't know stays until the searches are cleared.
#[test]
fn what_a_newer_build_wrote_is_written_back() {
    use serde_json::{Value, json};
    let dir = dir();
    let read = |name: &str| -> Value { serde_json::from_str(&dir.read(name)).unwrap() };

    let mut newer: Value = serde_json::from_str(&second(SEARCHED)).unwrap();
    newer["pinned"] = json!([0]);
    newer["items"][2]["at"] = json!(1_700_000_000);
    let mut foreign = newer["items"][2].clone();
    foreign["item"]["SongPlayed"]["track"]["id"]["provider"] = json!("Tidal");
    newer["items"].as_array_mut().unwrap().push(foreign);
    dir.write("searched.json", &written(newer.clone()));
    let path = dir.path("searched.json");
    let known = kept_searched(path.clone());
    assert_eq!(json(&known), SEARCHED);
    keep_searched(path.clone(), known);
    assert_eq!(read("searched.json"), newer);
    keep_searched(path, Vec::new());
    assert_eq!(read("searched.json")["items"], json!([]));

    let mut newer: Value = serde_json::from_str(&second(PLAYLIST)).unwrap();
    newer["name"] = json!("Mix");
    newer["items"][0]["mood"] = json!("calm");
    dir.write("playlist.json", &written(newer.clone()));
    let mut foreign = newer["items"][0].clone();
    foreign["id"]["provider"] = json!("Tidal");
    newer["items"].as_array_mut().unwrap().push(foreign);
    dir.write("playlist.json", &written(newer.clone()));
    let path = dir.path("playlist.json");
    assert_eq!(kept_downloaded_playlist(path.clone()), [full()]);
    keep_downloaded_playlist(path.clone(), vec![full()]);
    assert_eq!(read("playlist.json"), newer);
    keep_downloaded_playlist(path, Vec::new());
    assert_eq!(read("playlist.json")["items"], json!([]));
}

/// Neither list is lost to a write once damaged, and neither keeps the salted token that covers'
/// addresses once held.
#[test]
fn a_damaged_list_is_put_aside_and_no_sign_in_is_kept() {
    for list in [SEARCHED, PLAYLIST] {
        let dir = dir();
        let keep = |name: &str| {
            let path = dir.path(name);
            if list == SEARCHED {
                keep_searched(path.clone(), kept_searched(path));
            } else {
                keep_downloaded_playlist(path.clone(), kept_downloaded_playlist(path));
            }
        };
        let damaged = &second(list)[..200];
        dir.write("a.json", damaged);
        keep("a.json");
        assert_eq!(dir.read("a.json.bad"), damaged);

        let cover = "https://example.org/{size}.jpg";
        let signed = "https://nas.example/rest/getCoverArt.view?id=al-1&u=me&t=abc123&s=salt&v=1.16.1&c=opium";
        assert!(list.contains(cover));
        dir.write("b.json", &second(list).replace(cover, signed));
        keep("b.json");
        let kept = dir.read("b.json");
        assert!(kept.contains("al-1") && !kept.contains("abc123"), "{kept}");
    }
}

/// A cache of the library's lists of another version, or from before they said it, counts as
/// nothing kept.
#[test]
fn a_librarys_list_of_another_version_is_thrown_away() {
    let dir = dir();
    keep_tracks(dir.path("a.json"), vec![full()]);
    let written = format!(r#"{{"version":1,"value":{PLAYLIST}}}"#);
    assert_eq!(dir.read("a.json"), written);
    assert_eq!(kept_tracks(dir.path("a.json")), [full()]);
    for other in [PLAYLIST.to_owned(), written.replacen('1', "2", 1)] {
        dir.write("a.json", &other);
        assert!(kept_tracks(dir.path("a.json")).is_empty());
    }
}

/// Any one file of a later version stops the app's start, and nothing changes: not even the
/// partial files a crash left are swept.
#[test]
fn a_profile_with_one_newer_file_is_refused() {
    let files = [
        ("shared.json", 1),
        ("playlists.json", 1),
        ("connect.json", 1),
        ("apple-seen.json", 2),
        ("recently-searched.json", 2),
        ("downloads/manifest.json", 1),
        ("library/downloaded-playlist-APPLE_MUSIC-7.json", 2),
    ];
    let dir = dir();
    let at = |version: u32| format!(r#"{{"version":{version},"new":1}}"#);
    let start = || Session::new().keep_in(dir.path(""));
    dir.write("library/songs-APPLE_MUSIC.json", &at(9));
    dir.write("library/downloaded-playlist-APPLE_MUSIC-7.json.v1", &at(9));
    for (name, version) in files {
        dir.write(name, &at(version));
    }
    start().unwrap();
    for (name, version) in files {
        dir.write(name, &at(version + 1));
        dir.write("left.part", "x");
        let refused = start().unwrap_err().to_string();
        assert!(refused.contains(name), "{refused}");
        assert_eq!(dir.read(name), at(version + 1));
        assert!(dir.0.join("left.part").exists());
        dir.write(name, &at(version));
    }
}

/// Cleared, the recent searches are in no copy either: neither the one of their first version, be it
/// made by this very write, nor one put aside.
#[test]
fn searches_cleared_are_in_no_copy() {
    for converted_before in [true, false] {
        let dir = dir();
        let path = dir.path("searched.json");
        dir.write("searched.json", SEARCHED);
        dir.write("searched.json.bad", SEARCHED);
        if converted_before {
            keep_searched(path.clone(), kept_searched(path.clone()));
            assert!(dir.0.join("searched.json.v1").exists());
        }
        keep_searched(path.clone(), Vec::new());
        let names: Vec<_> = std::fs::read_dir(&dir.0)
            .unwrap()
            .map(|file| file.unwrap().file_name())
            .collect();
        assert_eq!(names, ["searched.json"]);
        assert!(kept_searched(path).is_empty());
    }
}
