//! The user's own lists the phone keeps, which no service can give again:
//! what was opened from searches, and the songs of each playlist downloaded.
//! Each says the version of its format, and holds on to what a newer Opium
//! said in it; the first version was the bare list, with no room for one.

use std::io;
use std::path::Path;

use opium_core::files::Mode;
use opium_core::kept::{self, Format, KeptTrack, More, Newer};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{KEPT_LISTS, RecentlySearched, Track};

/// The recent searches' file (`searched` in `android/…/data/Core.kt`), at
/// the version this build writes.
const SEARCHED: Format = Format {
    file: "recently-searched.json",
    version: 2,
};

/// How the files of the playlists downloaded start, in [`KEPT_LISTS`]
/// (`playlistFile` in `android/…/data/Downloads.kt`), and their version.
const PLAYLIST: Format = Format {
    file: "downloaded-playlist-",
    version: 2,
};

/// The downloads' folder (`dir` in `android/…/data/Downloads.kt`).
const DOWNLOADS: &str = "downloads";

/// Whether this build reads every file the app keeps in `dir`, its files
/// folder, but the caches. Changes nothing.
///
/// # Errors
///
/// [`Newer`], naming the first it doesn't.
pub(crate) fn refuse_newer(dir: &Path) -> Result<(), Newer> {
    kept::refuse_newer(dir, &synced::FORMATS)?;
    let own = [connect::FORMAT, apple_music::seen::FORMAT, SEARCHED];
    kept::refuse_newer(dir, &own)?;
    kept::refuse_newer(&dir.join(DOWNLOADS), &[downloads::store::FORMAT])?;
    let Ok(lists) = std::fs::read_dir(dir.join(KEPT_LISTS)) else {
        return Ok(());
    };
    for list in lists.flatten() {
        let name = list.file_name();
        // Not a copy left beside one (`.json.v1`).
        if name
            .to_str()
            .is_some_and(|name| name.starts_with(PLAYLIST.file) && name.ends_with(".json"))
        {
            kept::refuse_newer_file(&list.path(), PLAYLIST.version)?;
        }
    }
    Ok(())
}

/// A list, as written.
#[derive(Serialize, Deserialize)]
struct List<T> {
    version: u32,
    items: Vec<T>,
    #[serde(flatten)]
    more: More,
}

impl<T: DeserializeOwned> List<T> {
    /// The list at `path`, whichever version wrote it, up to `version`; an
    /// empty one when there is none that reads ([`kept::read`]).
    fn read(path: &str, version: u32) -> Self {
        let read = kept::read(Path::new(path), version, |bytes| {
            let text = navidrome::scrub_kept(std::str::from_utf8(bytes).ok()?);
            match kept::json_version(text.as_bytes()) {
                kept::FIRST => Some(Self::of(version, serde_json::from_str(&text).ok()?)),
                _ => serde_json::from_str(&text).ok(),
            }
        });
        read.unwrap_or_else(|| Self::of(version, Vec::new()))
    }

    fn of(version: u32, items: Vec<T>) -> Self {
        Self {
            version,
            items,
            more: More::default(),
        }
    }
}

/// Written whole, on disk, one of an older version copied beside first
/// ([`kept::write`]); a write that fails is said on standard error, which
/// Android drops (docs/debt.md).
fn write(path: &str, version: u32, list: &impl Serialize) {
    let written = serde_json::to_vec(list)
        .map_err(io::Error::from)
        .and_then(|bytes| kept::write(Path::new(path), &bytes, Mode::Default, version));
    if let Err(e) = written {
        eprintln!("opium: {path} isn't kept: {e}");
    }
}

/// Keep at `path` the user's recent searches, `items`. Those there that this
/// build doesn't know stay after them, until the list is cleared: the copies
/// of it left beside go then too (ADR-0089).
#[uniffi::export]
pub fn keep_searched(path: String, items: Vec<RecentlySearched>) {
    #[derive(Serialize)]
    #[serde(untagged)]
    enum Row {
        New(Box<RecentlySearched>),
        AsRead(Value),
    }
    let before = List::<Value>::read(&path, SEARCHED.version);
    let held_some = !before.items.is_empty();
    let known = |row: &Value| {
        let read = RecentlySearched::deserialize(row).ok()?;
        serde_json::to_value(read).ok()
    };
    let (mut read, mut unknown) = (Vec::new(), Vec::new());
    for row in before.items {
        match known(&row) {
            Some(known) => read.push((known, row)),
            None => unknown.push(Row::AsRead(row)),
        }
    }
    let cleared = items.is_empty();
    let mut rows: Vec<Row> = items
        .into_iter()
        .map(|item| {
            // As it was, if it says more than this build knows.
            let as_read = serde_json::to_value(&item)
                .ok()
                .and_then(|new| read.iter().find(|(known, _)| *known == new))
                .filter(|(known, row)| known != row);
            match as_read {
                Some((_, row)) => Row::AsRead(row.clone()),
                None => Row::New(Box::new(item)),
            }
        })
        .collect();
    if !cleared {
        rows.append(&mut unknown);
    }
    let list = List {
        version: SEARCHED.version,
        items: rows,
        more: before.more,
    };
    write(&path, SEARCHED.version, &list);
    // After the write, which may just have made one. An empty list where none
    // was read clears nothing: it may be one just put aside.
    if cleared
        && held_some
        && let Err(e) = kept::delete_copies(Path::new(&path))
    {
        eprintln!("opium: a copy of {path} isn't deleted: {e}");
    }
}

/// The recent searches kept at `path`, but those this build doesn't know.
#[uniffi::export]
pub fn kept_searched(path: String) -> Vec<RecentlySearched> {
    let list = List::<Value>::read(&path, SEARCHED.version);
    let known = |row: Value| serde_json::from_value(row).ok();
    list.items.into_iter().filter_map(known).collect()
}

/// Keep at `path` the songs of a playlist downloaded, for its page offline.
/// Those there of a service this build doesn't know stay after them, until
/// the list is emptied.
#[uniffi::export]
pub fn keep_downloaded_playlist(path: String, songs: Vec<Track>) {
    let mut before = List::<KeptTrack>::read(&path, PLAYLIST.version);
    let foreign = before.items.extract_if(.., |row| row.track().is_none());
    let foreign: Vec<KeptTrack> = foreign.collect();
    let cleared = songs.is_empty();
    let older: std::collections::HashMap<_, _> = before
        .items
        .iter()
        .filter(|row| row.holds_unknown())
        .filter_map(|row| Some((row.track()?.id, row)))
        .collect();
    let mut rows: Vec<KeptTrack> = songs
        .into_iter()
        .map(|song| {
            let row = older.get(&song.id).copied();
            KeptTrack::keeping(song, row)
        })
        .collect();
    if !cleared {
        rows.extend(foreign);
    }
    let list = List {
        version: PLAYLIST.version,
        items: rows,
        more: before.more,
    };
    write(&path, PLAYLIST.version, &list);
}

/// The songs of a playlist downloaded, as kept at `path`; none if it wasn't.
#[uniffi::export]
pub fn kept_downloaded_playlist(path: String) -> Vec<Track> {
    let list = List::<KeptTrack>::read(&path, PLAYLIST.version);
    list.items.iter().filter_map(KeptTrack::track).collect()
}
