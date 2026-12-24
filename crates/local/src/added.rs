//! When each file joined the library, kept in a file of its own beside the
//! settings ([`FORMAT`]) rather than in the index alone: the index is a
//! cache, read again from the files when it goes, and no file says when it
//! joined the library.

use std::collections::BTreeMap;
use std::path::Path;

use opium_core::files::Mode;
use opium_core::kept::{self, Format, More};
use serde::{Deserialize, Serialize};

use crate::scan::Index;

/// The file the dates are kept in, at the version this build writes.
pub const FORMAT: Format = Format {
    file: "files-added.json",
    version: 1,
};

#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct Dates {
    #[serde(default)]
    version: u32,
    /// By the file's path, in seconds since 1970.
    added: BTreeMap<String, u64>,
    #[serde(flatten)]
    more: More,
}

impl Dates {
    /// The dates at `path`; none when nothing is kept there yet, or nothing
    /// that reads ([`kept::read`]).
    pub fn read(path: &Path) -> Self {
        kept::read(path, FORMAT.version, |bytes| {
            serde_json::from_slice(bytes).ok()
        })
        .unwrap_or_default()
    }

    pub fn of(&self, path: &str) -> Option<u64> {
        self.added.get(path).copied()
    }

    /// These dates, and those `index` gives the songs that have none here.
    /// None is dropped for a song not found: a drive unplugged, a folder that
    /// doesn't read or is taken out of the library, look just like songs
    /// deleted, and are back another day.
    pub fn with_those_of(&self, index: &Index) -> Self {
        let mut added = self.added.clone();
        for entry in &index.entries {
            added.entry(entry.path.clone()).or_insert(entry.added);
        }
        Self {
            version: FORMAT.version,
            added,
            more: self.more.clone(),
        }
    }

    /// Write the dates to `path`, its folder made if missing, whole or not
    /// at all, readable by the user alone, as the settings beside them.
    ///
    /// # Errors
    ///
    /// As [`kept::write`].
    pub fn write(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let bytes = serde_json::to_vec(self)?;
        kept::write(path, &bytes, Mode::Private, FORMAT.version)
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::Local;

    struct Dir(PathBuf);
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// A folder of the test's own holding `music/a.wav` and `music/b.wav`.
    fn dir(name: &str) -> Dir {
        let dir = std::env::temp_dir().join(format!("local-added-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("music")).unwrap();
        for song in ["a.wav", "b.wav"] {
            std::fs::write(dir.join("music").join(song), crate::scan::tests::wav()).unwrap();
        }
        Dir(dir)
    }

    impl Dir {
        fn dates(&self) -> PathBuf {
            self.0.join("config").join(FORMAT.file)
        }

        /// The library opened, its folder read again: when each song joined.
        fn opened(&self) -> Vec<u64> {
            let library = Local::open(
                vec![self.0.join("music")],
                &self.0.join("cache"),
                &self.dates(),
            );
            library.rescan();
            let index = library.index();
            index.entries.iter().map(|entry| entry.added).collect()
        }

        /// The index as a build that kept the dates in it alone left it.
        fn index_says(&self, added: [u64; 2]) {
            self.opened();
            let path = self.0.join("cache/index.json");
            let mut index = Index::read(&path);
            for (entry, added) in index.entries.iter_mut().zip(added) {
                entry.added = added;
            }
            std::fs::write(&path, serde_json::to_vec(&index).unwrap()).unwrap();
            std::fs::remove_file(self.dates()).unwrap();
        }
    }

    /// DON-8: the cache cleared, each song keeps the day it joined.
    #[test]
    fn the_dates_survive_a_cache_that_goes() {
        let dir = dir("cache");
        dir.index_says([1_000, 2_000]);
        assert_eq!(dir.opened(), [1_000, 2_000], "taken from the index");
        std::fs::remove_dir_all(dir.0.join("cache")).unwrap();
        assert_eq!(dir.opened(), [1_000, 2_000]);
        // One changed, tags written in it: the same day still.
        let song = dir.0.join("music/a.wav");
        let mut longer = std::fs::read(&song).unwrap();
        longer.extend([0; 64]);
        std::fs::write(&song, longer).unwrap();
        std::fs::remove_dir_all(dir.0.join("cache")).unwrap();
        assert_eq!(dir.opened(), [1_000, 2_000]);
    }

    /// The cache gone while the drive is away, or its mount point empty: the dates wait for it.
    #[test]
    fn the_dates_of_a_drive_away_wait_for_it() {
        let dir = dir("away");
        dir.index_says([1_000, 2_000]);
        dir.opened();
        let (music, drive) = (dir.0.join("music"), dir.0.join("drive"));
        for empty_mount_point in [false, true] {
            std::fs::rename(&music, &drive).unwrap();
            std::fs::remove_dir_all(dir.0.join("cache")).unwrap();
            if empty_mount_point {
                std::fs::create_dir(&music).unwrap();
            }
            assert!(dir.opened().is_empty());
            let _ = std::fs::remove_dir(&music);
            std::fs::rename(&drive, &music).unwrap();
            assert_eq!(dir.opened(), [1_000, 2_000]);
        }
        // Gone from a folder that has others, for one reading: a drive mounted inside, a file
        // another program was writing.
        std::fs::rename(music.join("a.wav"), dir.0.join("a.wav")).unwrap();
        assert_eq!(dir.opened(), [2_000]);
        std::fs::rename(dir.0.join("a.wav"), music.join("a.wav")).unwrap();
        assert_eq!(dir.opened(), [1_000, 2_000]);
    }

    /// The first start after the dates left the index, its drive away or its mount point empty.
    #[test]
    fn the_indexs_dates_are_kept_though_their_songs_are_away() {
        for empty_mount_point in [false, true] {
            let dir = dir(&format!("first-{empty_mount_point}"));
            dir.index_says([1_000, 2_000]);
            let (music, drive) = (dir.0.join("music"), dir.0.join("drive"));
            std::fs::rename(&music, &drive).unwrap();
            if empty_mount_point {
                std::fs::create_dir(&music).unwrap();
            }
            dir.opened();
            let _ = std::fs::remove_dir(&music);
            std::fs::rename(&drive, &music).unwrap();
            assert_eq!(dir.opened(), [1_000, 2_000]);
        }
    }

    /// A folder taken out of the library and chosen again, another one staying; the dates are
    /// the user's alone to read.
    #[test]
    fn a_folder_chosen_again_has_its_dates_back() {
        use std::os::unix::fs::PermissionsExt;
        let dir = dir("again");
        dir.index_says([1_000, 2_000]);
        std::fs::create_dir(dir.0.join("other")).unwrap();
        std::fs::write(dir.0.join("other/c.wav"), crate::scan::tests::wav()).unwrap();
        let opened = |folders: &[&str]| {
            let folders = folders.iter().map(|name| dir.0.join(name)).collect();
            let library = Local::open(folders, &dir.0.join("cache"), &dir.dates());
            library.rescan();
            let index = library.index();
            let added = index.entries.iter().map(|entry| entry.added);
            added.filter(|at| *at <= 2_000).collect::<Vec<_>>()
        };
        assert_eq!(opened(&["music", "other"]), [1_000, 2_000]);
        assert!(opened(&["other"]).is_empty());
        assert_eq!(opened(&["music", "other"]), [1_000, 2_000]);
        let mode = std::fs::metadata(dir.dates()).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[test]
    fn dates_that_dont_read_are_put_aside_and_a_newer_builds_left() {
        let dir = dir("unread");
        dir.index_says([1_000, 2_000]);
        std::fs::write(dir.dates(), "{ damaged").unwrap();
        assert_eq!(dir.opened(), [1_000, 2_000]);
        let aside = dir.dates().with_extension("json.bad");
        assert_eq!(std::fs::read_to_string(aside).unwrap(), "{ damaged");
        let newer = r#"{"version":2,"added":[]}"#;
        std::fs::write(dir.dates(), newer).unwrap();
        assert_eq!(dir.opened(), [1_000, 2_000]);
        assert_eq!(std::fs::read_to_string(dir.dates()).unwrap(), newer);
    }

    #[test]
    fn the_dates_are_written_as_their_first_version() {
        const DATES: &str = include_str!("../formats/files-added.v1.json");
        let dir = dir("format");
        std::fs::create_dir_all(dir.0.join("config")).unwrap();
        std::fs::write(dir.dates(), DATES).unwrap();
        let dates = Dates::read(&dir.dates());
        assert_eq!(dates.of("/music/Élégie.flac"), Some(1_600_000_000));
        dates.write(&dir.dates()).unwrap();
        assert_eq!(std::fs::read_to_string(dir.dates()).unwrap(), DATES);
        // With what a newer build says beside them.
        let more = DATES.replacen("}}", r#"},"played":{"a":1}}"#, 1);
        std::fs::write(dir.dates(), &more).unwrap();
        Dates::read(&dir.dates()).write(&dir.dates()).unwrap();
        assert_eq!(std::fs::read_to_string(dir.dates()).unwrap(), more);
    }
}
