//! The files the apps keep, from one version of Opium to another
//! ([ADR-0087](../../../docs/adr/0087-the-files-formats-and-versions.md)):
//! the version each says, a profile from a newer Opium refused
//! ([`refuse_newer`]), the bytes of an older format copied before they are
//! written over ([`write()`]), and the types songs are kept as ([`KeptTrack`]),
//! which hold on to what this build doesn't know.
//!
//! A version goes up only when an older build would get the file wrong. A
//! field, a service or a value added doesn't raise it: an older build keeps
//! it as it read it.

mod rows;

use std::fmt;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use serde::de::{DeserializeOwned, IgnoredAny};
use serde::{Deserialize, Deserializer, Serialize};

use crate::files::{Mode, put_aside, write_whole};

pub use rows::{KeptId, KeptSession, KeptTrack, More, Open};

/// The version of a file that says none: every file from before they said it.
pub const FIRST: u32 = 1;

/// A file the apps keep, and the latest version of its format this build
/// reads, which is the one it writes. JSON, or TOML when its name says so.
#[derive(Debug, Clone, Copy)]
pub struct Format {
    /// Its name, in the folder its owner keeps it in.
    pub file: &'static str,
    pub version: u32,
}

/// A file a newer Opium wrote, at a version this build doesn't read: the
/// profile isn't this build's to open, nor to write in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Newer {
    pub path: PathBuf,
    /// The version it says.
    pub version: u32,
    /// The latest version this build reads.
    pub known: u32,
}

impl fmt::Display for Newer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "this profile comes from a newer Opium: {} is at version {}, and this one reads up \
             to version {}. Nothing was changed. Update Opium, or put back the copies the newer \
             one left beside its files ({}.v{} and the like); a sign-in has none: delete its \
             file and sign in again. A device forgotten since such a copy is paired again: \
             forget it again",
            self.path.display(),
            self.version,
            self.known,
            self.path.file_name().unwrap_or_default().to_string_lossy(),
            self.known,
        )
    }
}

impl std::error::Error for Newer {}

impl From<Newer> for io::Error {
    fn from(newer: Newer) -> Self {
        io::Error::new(io::ErrorKind::InvalidData, newer)
    }
}

/// Whether `formats`' files in `dir` are all at versions this build reads. A
/// file that is missing, or can't be read, passes: its owner sees to it.
///
/// The apps ask before they write anything, for every file they keep. It
/// reads the first bytes of each, whatever its length.
///
/// # Errors
///
/// [`Newer`], naming the first file at a later version.
pub fn refuse_newer(dir: &Path, formats: &[Format]) -> Result<(), Newer> {
    formats
        .iter()
        .try_for_each(|format| refuse_newer_file(&dir.join(format.file), format.version))
}

/// As [`refuse_newer`], of the file at `path` alone, whose name isn't known
/// beforehand; `known` is the latest version this build reads.
///
/// # Errors
///
/// [`Newer`], when it is at a later one.
pub fn refuse_newer_file(path: &Path, known: u32) -> Result<(), Newer> {
    match version_of(path) {
        Ok(Some(version)) => not_newer(path, version, known),
        _ => Ok(()),
    }
}

/// [`Newer`] when `path`, at `version`, is past the `known` one.
///
/// # Errors
///
/// [`Newer`], then.
pub fn not_newer(path: &Path, version: u32, known: u32) -> Result<(), Newer> {
    if version <= known {
        return Ok(());
    }
    Err(Newer {
        path: path.to_owned(),
        version,
        known,
    })
}

/// The version the file at `path` says; `None` when there is no such file.
///
/// # Errors
///
/// The file can't be opened or read.
fn version_of(path: &Path) -> io::Result<Option<u32>> {
    /// More than the braces, spaces and digits before the first key's value.
    const HEAD: u64 = 256;
    let file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    let mut bytes = Vec::new();
    if path.extension().is_some_and(|e| e == "toml") {
        (&file).read_to_end(&mut bytes)?;
        return Ok(Some(toml_version(&bytes)));
    }
    (&file).take(HEAD).read_to_end(&mut bytes)?;
    Ok(Some(json_version(&bytes)))
}

/// The version `bytes`, a kept JSON file or its first bytes, says:
/// [`FIRST`] unless `version`, its first key, holds a whole number. One too
/// large for a `u32` is the largest: later than any this build reads.
pub fn json_version(bytes: &[u8]) -> u32 {
    fn after<'a>(bytes: &'a [u8], token: &[u8]) -> Option<&'a [u8]> {
        bytes.trim_ascii_start().strip_prefix(token)
    }
    let said = after(bytes, b"{")
        .and_then(|rest| after(rest, b"\"version\""))
        .and_then(|rest| after(rest, b":"))
        .map(<[u8]>::trim_ascii_start);
    let Some(said) = said else { return FIRST };
    let digits = said.iter().take_while(|b| b.is_ascii_digit()).count();
    let whole = said
        .get(digits)
        .is_none_or(|b| matches!(b, b',' | b'}') || b.is_ascii_whitespace());
    if digits == 0 || !whole {
        return FIRST;
    }
    said[..digits].iter().fold(0u32, |n, b| {
        n.saturating_mul(10).saturating_add(u32::from(b - b'0'))
    })
}

/// For the `version` field of a type read from a file whose version was
/// already judged by its bytes ([`json_version`]): whatever is there passes,
/// as [`FIRST`], and costs the file nothing.
///
/// # Errors
///
/// What is there isn't JSON.
pub fn version_judged<'de, D: Deserializer<'de>>(from: D) -> Result<u32, D::Error> {
    IgnoredAny::deserialize(from)?;
    Ok(FIRST)
}

/// The version `bytes`, a kept TOML file, says, wherever its key stands, as
/// users edit theirs: [`FIRST`] unless it holds a whole number. One with a
/// slip in it, that TOML doesn't read, says the highest of its `version`
/// lines, so that a newer Opium's isn't taken for an old one.
fn toml_version(bytes: &[u8]) -> u32 {
    let text = String::from_utf8_lossy(bytes);
    if let Ok(table) = text.parse::<toml::Table>() {
        return match table.get("version") {
            Some(toml::Value::Integer(n)) if *n >= 0 => u32::try_from(*n).unwrap_or(u32::MAX),
            _ => FIRST,
        };
    }
    let said = |line: &str| {
        let (key, value) = line.split_once('=')?;
        let value = value.split('#').next()?.trim();
        (key.trim().trim_matches('"') == "version" && value.bytes().all(|b| b.is_ascii_digit()))
            .then(|| {
                if value.is_empty() {
                    FIRST
                } else {
                    value.parse().unwrap_or(u32::MAX)
                }
            })
    };
    let own = text.lines().take_while(|line| !line.starts_with('['));
    own.filter_map(said).max().unwrap_or(FIRST)
}

/// What `parse` makes of the bytes of the file at `path`, a JSON one read up
/// to version `known`; `None` when there is none, or it can't be read. One
/// that `parse` doesn't take is put aside as `<path>.bad`, or the first of
/// `.bad.1`, `.2`… free, and said on standard error; a newer Opium's is left
/// alone, as [`write()`] leaves it.
pub fn read<T>(path: &Path, known: u32, parse: impl FnOnce(&[u8]) -> Option<T>) -> Option<T> {
    let bytes = std::fs::read(path).ok()?;
    if json_version(&bytes) > known {
        return None;
    }
    let read = parse(&bytes);
    if read.is_none() {
        let mut bad = path.as_os_str().to_owned();
        bad.push(".bad");
        match put_aside(path, Path::new(&bad)) {
            Ok(aside) => eprintln!(
                "opium: {} doesn't read: put aside as {}",
                path.display(),
                aside.display()
            ),
            Err(e) => eprintln!(
                "opium: {} doesn't read, and can't be put aside: {e}",
                path.display()
            ),
        }
    }
    read
}

/// Write `bytes`, at `version` of their format, to `path`, whole or not at
/// all as [`write_whole`] does. A file there at an older version is first
/// copied beside it, as `<path>.v<version>` (then `.1`, `.2`… if taken),
/// readable by the user alone, so that an older build can be gone back to.
///
/// Not for a cache, whose older versions are only thrown away, nor for a
/// file that holds a sign-in, whose copy would outlive a sign-out.
///
/// # Errors
///
/// The file there comes from a newer Opium ([`Newer`], as an
/// [`io::ErrorKind::InvalidData`]), it can't be read or copied, or the write
/// fails: `path` is then as it was, with no copy more beside it.
pub fn write(path: &Path, bytes: &[u8], mode: Mode, version: u32) -> io::Result<()> {
    let there = version_of(path)?.unwrap_or(version);
    not_newer(path, there, version)?;
    if there == version {
        return write_whole(path, bytes, mode);
    }
    let copy = back_up(path, there)?;
    if let Err(e) = write_whole(path, bytes, mode) {
        // Or each save tried again would leave one more.
        let _ = std::fs::remove_file(&copy);
        return Err(e);
    }
    eprintln!(
        "opium: {} goes from version {there} of its format to version {version}; as it was, it \
         is kept as {}",
        path.display(),
        copy.display()
    );
    Ok(())
}

/// Delete the copies of the file at `path` left beside it: by [`write()`]
/// before a conversion, and by [`read`] when it didn't read. For a list the
/// user clears, which a copy would outlive; the file itself stays.
///
/// # Errors
///
/// The folder can't be listed, or a copy can't be deleted: the others are.
pub fn delete_copies(path: &Path) -> io::Result<()> {
    /// Whether `suffix`, what a name adds to the file's, is a copy's:
    /// `.v<version>` or `.bad`, then `.1`, `.2`… or nothing.
    fn is_copy(suffix: &str) -> bool {
        let number = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
        let mut parts = suffix.split('.');
        parts.next() == Some("")
            && parts
                .next()
                .is_some_and(|kind| kind == "bad" || kind.strip_prefix('v').is_some_and(number))
            && parts.next().is_none_or(number)
            && parts.next().is_none()
    }
    let (Some(dir), Some(file)) = (path.parent(), path.file_name().and_then(|f| f.to_str())) else {
        return Ok(());
    };
    let mut outcome = Ok(());
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name();
        let suffix = name.to_str().and_then(|name| name.strip_prefix(file));
        if suffix.is_some_and(is_copy)
            && let Err(e) = std::fs::remove_file(entry.path())
        {
            outcome = Err(e);
        }
    }
    outcome
}

/// The version of the library's lists the apps keep as a cache, and so of
/// the types in them ([`crate::model`]): raised when one of those changes in
/// a way that a list kept before doesn't read, or would read wrong.
pub const CACHE: u32 = 1;

#[derive(Serialize, Deserialize)]
struct Cached<T> {
    version: u32,
    value: T,
}

/// `value` as a cache's file holds it.
///
/// # Errors
///
/// It can't be told as JSON.
pub fn cached(value: &impl Serialize) -> serde_json::Result<Vec<u8>> {
    let version = CACHE;
    serde_json::to_vec(&Cached { version, value })
}

/// What `text`, a cache's file, holds; `None` when it is of another version,
/// or from before they said it, as when it doesn't read: it is read again
/// from where it came.
pub fn from_cache<T: DeserializeOwned>(text: &str) -> Option<T> {
    if json_version(text.as_bytes()) != CACHE {
        return None;
    }
    let cached: Cached<T> = serde_json::from_str(text).ok()?;
    Some(cached.value)
}

/// Copy `path`, at `version`, to `<path>.v<version>`, or the first of
/// `<path>.v<version>.1`, `.2`… free: whole, on disk, readable by the user
/// alone. The name used.
fn back_up(path: &Path, version: u32) -> io::Result<PathBuf> {
    let named = |suffix: String| {
        let mut name = path.as_os_str().to_owned();
        name.push(suffix);
        PathBuf::from(name)
    };
    let mut copy = named(format!(".v{version}"));
    let mut taken = 0u64;
    while copy.symlink_metadata().is_ok() {
        taken += 1;
        copy = named(format!(".v{version}.{taken}"));
    }
    write_whole(&copy, &std::fs::read(path)?, Mode::Private)?;
    Ok(copy)
}

#[cfg(test)]
mod tests;
