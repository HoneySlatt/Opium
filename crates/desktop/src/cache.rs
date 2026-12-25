//! The library as it was last read, kept in `~/.cache/opium/library/`: shown at
//! once when the app starts or a playlist opens, while Apple is asked again.

use std::path::{Path, PathBuf};

use opium_core::files::{Mode, write_whole};
use opium_core::kept::{cached, from_cache};
use serde::Serialize;
use serde::de::DeserializeOwned;

/// The library's folder: `library` in the cache folder.
pub(crate) fn dir() -> Option<PathBuf> {
    Some(crate::folders::cache()?.join("library"))
}

/// `playlist p.AbC` → `playlist-p.AbC.json`: ids are letters, digits and dots.
fn file(name: &str) -> Option<PathBuf> {
    let safe: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' {
                c
            } else {
                '-'
            }
        })
        .collect();
    Some(dir()?.join(format!("{safe}.json")))
}

/// What was kept under `name`, if anything readable was.
pub fn read<T: DeserializeOwned>(name: &str) -> Option<T> {
    let text = std::fs::read_to_string(file(name)?).ok()?;
    from_cache(&navidrome::scrub_kept(&text))
}

/// Keep `value` under `name`, replacing the old one whole or not at all, as
/// a cache ([`write_whole`], [`Mode::Cache`]), even with two writers of one
/// entry at once (an album opened twice over). A write that fails keeps
/// nothing, and is said in the log.
pub fn write<T: Serialize>(name: &str, value: &T) {
    let (Some(dir), Some(path)) = (dir(), file(name)) else {
        return;
    };
    let Ok(bytes) = cached(value) else {
        return;
    };
    let written =
        std::fs::create_dir_all(&dir).and_then(|()| write_whole(&path, &bytes, Mode::Cache));
    if let Err(e) = written {
        unkept(&path, &e);
    }
}

/// [`write()`] in two steps, for a write that must not happen once a sign-out
/// has come: `value` written whole beside its file now, then put in place
/// by the returned [`Aside::put_in_place`], quick enough to run under the
/// sign-outs' lock. `None` when there is nowhere to write, or it failed, which
/// the log says.
pub fn write_aside<T: Serialize>(name: &str, value: &T) -> Option<Aside> {
    let (dir, path) = (dir()?, file(name)?);
    let bytes = cached(value).ok()?;
    // A name of its own, so that two writers of one entry never meet;
    // numbers after `.part`, which the sweep at start still takes.
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let mut aside = path.clone().into_os_string();
    aside.push(format!(".part.{}.{n}", std::process::id()));
    let aside = PathBuf::from(aside);
    let written =
        std::fs::create_dir_all(&dir).and_then(|()| write_whole(&aside, &bytes, Mode::Cache));
    if let Err(e) = written {
        unkept(&path, &e);
        return None;
    }
    Some(Aside { aside, path })
}

fn unkept(path: &Path, e: &std::io::Error) {
    tracing::warn!("{} isn't kept: {e}", path.display());
}

/// A cache entry written beside its file, by [`write_aside`]. Dropped
/// unplaced, it goes; one a crash left is swept at the next start, its name
/// ending in `.part`.
pub struct Aside {
    aside: PathBuf,
    path: PathBuf,
}

impl Aside {
    /// Put in place of the entry, whole; a rename that fails keeps nothing,
    /// and is said in the log.
    pub fn put_in_place(self) {
        if let Err(e) = std::fs::rename(&self.aside, &self.path) {
            unkept(&self.path, &e);
        }
    }
}

impl Drop for Aside {
    fn drop(&mut self) {
        // Gone already once put in place.
        let _ = std::fs::remove_file(&self.aside);
    }
}

/// Forget everything kept: another account may sign in. What can't be deleted
/// is said in the log.
pub fn clear() {
    if let Some(dir) = dir()
        && let Err(e) = std::fs::remove_dir_all(&dir)
        && e.kind() != std::io::ErrorKind::NotFound
    {
        tracing::error!("{} isn't deleted: {e}", dir.display());
    }
}
