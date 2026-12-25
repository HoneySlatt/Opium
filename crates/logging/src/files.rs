//! The log's two files: the one written, and the one before it. Together they never pass twice
//! [`LARGEST`].

use std::fs::{File, Metadata, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

/// The file written now.
pub const NOW: &str = "opium.log";
/// The file written before it, whole.
pub const BEFORE: &str = "opium.1.log";

/// The most each file holds, in bytes: months of what Opium says on a good day, and small enough
/// for an issue.
pub(crate) const LARGEST: u64 = 1024 * 1024;

/// The two files, in a folder of one process's.
pub(crate) struct Files {
    dir: PathBuf,
    now: File,
    largest: u64,
}

impl Files {
    /// The files in `dir`, made if missing, readable by the user alone: the log says what they
    /// listen to. What a run before left is written on.
    pub(crate) fn open(dir: &Path, largest: u64) -> io::Result<Self> {
        Ok(Self {
            dir: dir.to_owned(),
            now: open(dir)?,
            largest,
        })
    }

    /// Write `line` at the end. A file it would take past its bound becomes the one before, whose
    /// lines go. A line longer than the bound is left out, and so is one that can't be written
    /// whole.
    pub(crate) fn write(&mut self, line: &[u8]) -> io::Result<()> {
        let len = line.len() as u64;
        if len > self.largest {
            return Ok(());
        }
        let mut size = self.size()?;
        if size.saturating_add(len) > self.largest {
            self.turn()?;
            size = self.now.metadata()?.len();
        }
        let written = self.now.write_all(line);
        if written.is_err() {
            // A full disk may have taken a part of it, which the next line would be glued to.
            let _ = self.now.set_len(size);
        }
        written
    }

    /// What the file written holds, in bytes. The user may have edited it since the last line,
    /// which most editors do by putting another file in its place, or deleted it, or the folder:
    /// the one there now is written on, or a new one.
    fn size(&mut self) -> io::Result<u64> {
        let open_one = self.now.metadata()?;
        if let Ok(there) = std::fs::metadata(self.dir.join(NOW))
            && same_file(&there, &open_one)
        {
            return Ok(there.len());
        }
        self.now = open(&self.dir)?;
        Ok(self.now.metadata()?.len())
    }

    /// Start a new file, the one written becoming the one before.
    fn turn(&mut self) -> io::Result<()> {
        if std::fs::rename(self.dir.join(NOW), self.dir.join(BEFORE)).is_err() {
            // Kept within its bound all the same: its lines go instead of the older ones.
            self.now.set_len(0)?;
        }
        self.now = open(&self.dir)?;
        Ok(())
    }

    /// What both hold, the older first.
    pub(crate) fn whole(&self) -> io::Result<Vec<u8>> {
        let mut whole = Vec::new();
        for name in [BEFORE, NOW] {
            match File::open(self.dir.join(name)) {
                Ok(mut file) => {
                    file.read_to_end(&mut whole)?;
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(e),
            }
        }
        Ok(whole)
    }
}

/// [`NOW`] in `dir`, both made if missing, each write at its end.
fn open(dir: &Path) -> io::Result<File> {
    let mut folder = std::fs::DirBuilder::new();
    folder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut folder, 0o700);
    folder.create(dir)?;
    let mut options = OpenOptions::new();
    options.create(true).append(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(dir.join(NOW))
}

#[cfg(unix)]
fn same_file(one: &Metadata, other: &Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;
    (one.dev(), one.ino()) == (other.dev(), other.ino())
}

/// Not told apart here: a file edited is written on once Opium starts again.
#[cfg(not(unix))]
fn same_file(_: &Metadata, _: &Metadata) -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder of the test's own, gone with it.
    struct Folder(PathBuf);

    impl Folder {
        fn new(test: &str) -> Self {
            let name = format!("opium-log-{test}-{}", std::process::id());
            let folder = Self(std::env::temp_dir().join(name));
            let _ = std::fs::remove_dir_all(&folder.0);
            folder
        }

        fn sizes(&self) -> [u64; 2] {
            [BEFORE, NOW].map(|name| std::fs::metadata(self.0.join(name)).map_or(0, |m| m.len()))
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn text(files: &Files) -> String {
        String::from_utf8(files.whole().unwrap()).unwrap()
    }

    #[test]
    fn a_flood_stays_within_the_bound_and_keeps_the_last_lines() {
        let folder = Folder::new("flood");
        let mut files = Files::open(&folder.0, 1000).unwrap();
        for n in 0..5000 {
            files.write(format!("line {n}\n").as_bytes()).unwrap();
            assert!(folder.sizes().iter().all(|size| *size <= 1000));
        }
        let kept = text(&files);
        let first: usize = kept.lines().next().unwrap()[5..].parse().unwrap();
        let expected: String = (first..5000).map(|n| format!("line {n}\n")).collect();
        assert_eq!(kept, expected, "the last lines, in order, none missing");
        assert!(kept.len() > 1000, "at least one whole file of them");
    }

    #[test]
    fn a_file_is_filled_to_its_bound_exactly_and_a_longer_line_left_out() {
        let folder = Folder::new("exact");
        let mut files = Files::open(&folder.0, 10).unwrap();
        files.write(b"12345\n").unwrap();
        files.write(b"789\n").unwrap();
        assert_eq!(folder.sizes(), [0, 10]);
        files.write(b"longer than ten\n").unwrap();
        assert_eq!(folder.sizes(), [0, 10]);
        files.write(b"x\n").unwrap();
        assert_eq!(folder.sizes(), [10, 2]);
        assert_eq!(text(&files), "12345\n789\nx\n");
    }

    #[test]
    fn the_next_run_writes_on_and_counts_what_was_there() {
        let folder = Folder::new("again");
        Files::open(&folder.0, 10)
            .unwrap()
            .write(b"first\n")
            .unwrap();
        let mut files = Files::open(&folder.0, 10).unwrap();
        files.write(b"second\n").unwrap();
        assert_eq!(folder.sizes(), [6, 7]);
        assert_eq!(text(&files), "first\nsecond\n");
    }

    #[test]
    fn a_log_already_past_the_bound_is_turned_at_the_next_line() {
        let folder = Folder::new("past");
        std::fs::create_dir_all(&folder.0).unwrap();
        std::fs::write(folder.0.join(NOW), "twenty bytes of a log").unwrap();
        let mut files = Files::open(&folder.0, 10).unwrap();
        files.write(b"x\n").unwrap();
        assert_eq!(folder.sizes(), [21, 2]);
        files.write(b"12345678\n").unwrap();
        assert_eq!(folder.sizes(), [2, 9]);
    }

    /// Far from its bound, where only the next line can tell.
    #[cfg(unix)]
    #[test]
    fn a_log_edited_or_deleted_while_opium_runs_takes_the_next_line() {
        let folder = Folder::new("edited");
        let mut files = Files::open(&folder.0, 1000).unwrap();
        files.write(b"a line to take out\n").unwrap();
        // As an editor saves: another file, put in its place.
        let edited = folder.0.join("edited");
        std::fs::write(&edited, "the rest\n").unwrap();
        std::fs::rename(&edited, folder.0.join(NOW)).unwrap();
        files.write(b"after the edit\n").unwrap();
        assert_eq!(text(&files), "the rest\nafter the edit\n");

        std::fs::write(folder.0.join(NOW), "").unwrap();
        files.write(b"after it was emptied\n").unwrap();
        assert_eq!(text(&files), "after it was emptied\n");

        std::fs::remove_file(folder.0.join(NOW)).unwrap();
        files.write(b"after it was deleted\n").unwrap();
        assert_eq!(text(&files), "after it was deleted\n");

        std::fs::remove_dir_all(&folder.0).unwrap();
        files.write(b"after its folder was\n").unwrap();
        assert_eq!(text(&files), "after its folder was\n");
    }

    #[test]
    fn a_file_grown_by_another_hand_still_turns_at_its_bound() {
        let folder = Folder::new("grown");
        let mut files = Files::open(&folder.0, 10).unwrap();
        files.write(b"1\n").unwrap();
        std::fs::write(folder.0.join(NOW), "12345678\n").unwrap();
        files.write(b"2\n").unwrap();
        assert_eq!(folder.sizes(), [9, 2]);
    }

    /// The name of the older file taken by a folder: it can't be renamed over.
    #[test]
    fn a_log_that_cannot_be_turned_is_emptied_and_stays_within_its_bound() {
        let folder = Folder::new("stuck");
        std::fs::create_dir_all(folder.0.join(BEFORE).join("x")).unwrap();
        let mut files = Files::open(&folder.0, 10).unwrap();
        for _ in 0..5 {
            files.write(b"1234567\n").unwrap();
            assert_eq!(std::fs::metadata(folder.0.join(NOW)).unwrap().len(), 8);
        }
    }

    #[cfg(unix)]
    #[test]
    fn only_the_user_reads_the_log() {
        use std::os::unix::fs::PermissionsExt;
        let folder = Folder::new("private");
        let mut files = Files::open(&folder.0, 10).unwrap();
        files.write(b"12345678\n").unwrap();
        files.write(b"12345678\n").unwrap();
        for (path, mode) in [
            (folder.0.clone(), 0o700),
            (folder.0.join(NOW), 0o600),
            (folder.0.join(BEFORE), 0o600),
        ] {
            let found = std::fs::metadata(&path).unwrap().permissions().mode();
            assert_eq!(found & 0o777, mode, "{}", path.display());
        }
    }
}
