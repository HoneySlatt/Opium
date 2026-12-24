//! One Opium per profile
//! ([ADR-0043](../../../docs/adr/0043-one-instance-per-profile-held-by-a-lock.md)): an
//! exclusive `flock` on [`LOCK_FILE`] in the config folder, taken before
//! anything else and held until the process ends. Two instances on one
//! profile would each rewrite its files whole from their own copies, and one
//! would sweep the other's downloads.
//!
//! The config folder is the profile: an instance started on another one, an
//! agent's throwaway profile say, runs beside, touching none of its files.
//! The kernel lets the lock go when the process ends in any way, a crash or
//! a kill included, so a stale lock never keeps Opium from starting. A
//! config folder on a network file system that ignores `flock` is not
//! guarded.

use std::fs::{File, OpenOptions};
use std::io;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

use opium_core::kept::{self, Newer};

use crate::backend::CONFIG_FORMATS;

/// The lock's file, in the config folder. Empty: only its lock matters.
pub const LOCK_FILE: &str = "instance.lock";

/// The lock held: no other Opium runs on this profile while it lives.
/// Dropping it lets another start; keep it for the process's life.
#[derive(Debug)]
pub struct Instance {
    // Open for as long as the lock is held: closing it releases the lock.
    _file: File,
}

/// Why this process may not run as its profile's Opium.
#[derive(Debug)]
pub enum Refused {
    /// Another process holds the lock: Opium already runs on this profile.
    Running,
    /// Neither `XDG_CONFIG_HOME` nor `HOME` names an absolute folder
    /// ([`crate::folders::config`]).
    NoConfigFolder,
    /// A newer Opium wrote a file of this profile, at a version this build
    /// doesn't read: nothing in it was changed
    /// ([ADR-0087](../../../docs/adr/0087-the-files-formats-and-versions.md)).
    Newer(Newer),
    /// The lock couldn't be made or taken: the folder can't be written, say.
    Failed {
        /// The lock's file.
        path: PathBuf,
        /// What failed: making the folder, opening the file, or `flock`.
        error: io::Error,
    },
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Running => write!(f, "Opium already runs on this profile"),
            Self::NoConfigFolder => write!(
                f,
                "there is no folder to keep the settings in: neither XDG_CONFIG_HOME nor HOME \
                 names an absolute folder"
            ),
            Self::Newer(newer) => write!(f, "{newer}"),
            Self::Failed { path, error } => {
                write!(f, "couldn't lock {}: {error}", path.display())
            }
        }
    }
}

impl std::error::Error for Refused {}

/// Take the lock of the profile the environment names: [`LOCK_FILE`] in
/// [`crate::folders::config`]; then make sure this build reads every file of
/// the profile, before any is read or written.
///
/// # Errors
///
/// [`Refused::Running`] while another process holds it,
/// [`Refused::NoConfigFolder`] without a config folder, [`Refused::Newer`]
/// when a newer Opium wrote one of its files, [`Refused::Failed`] when the
/// folder or the file can't be made, or `flock` fails otherwise.
pub fn take() -> Result<Instance, Refused> {
    let config = crate::folders::config().ok_or(Refused::NoConfigFolder)?;
    let instance = take_in(&config)?;
    refuse_newer(&config, crate::folders::data().as_deref())?;
    Ok(instance)
}

/// [`Refused::Newer`] when a newer Opium wrote a file kept in `config`, or
/// the downloads' list in `data`. The caches aren't asked: one of another
/// version is only thrown away.
fn refuse_newer(config: &Path, data: Option<&Path>) -> Result<(), Refused> {
    kept::refuse_newer(config, &CONFIG_FORMATS).map_err(Refused::Newer)?;
    let Some(data) = data else { return Ok(()) };
    let downloads = data.join(crate::folders::DOWNLOADS);
    kept::refuse_newer(&downloads, &[downloads::store::FORMAT]).map_err(Refused::Newer)
}

/// Take the lock in `dir`, as [`take`] does in the config folder; `dir` is
/// made if missing, for the user only (`0700`).
///
/// A second take while the first [`Instance`] lives fails, in this process
/// as in any other: `flock` locks belong to each opening of the file, not to
/// the process.
///
/// # Errors
///
/// As [`take`], but for [`Refused::NoConfigFolder`].
pub fn take_in(dir: &Path) -> Result<Instance, Refused> {
    let path = dir.join(LOCK_FILE);
    let failed = |error| Refused::Failed {
        path: path.clone(),
        error,
    };
    // Made if missing; an existing folder's permissions are left to the
    // backend, which lets a failure pass: a file system that keeps none
    // must not stop Opium starting.
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)
        .map_err(failed)?;
    // The standard library opens with `O_CLOEXEC`: a program Opium starts,
    // the sign-in browser say, doesn't inherit the file, which would hold
    // the lock on after Opium ended.
    let file = match OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(&path)
    {
        // A file left read-only (a profile restored from a backup, say):
        // `flock` needs no write access, so it is locked as it is.
        Err(e) if e.kind() == io::ErrorKind::PermissionDenied => {
            File::open(&path).map_err(|_| failed(e))?
        }
        opened => opened.map_err(failed)?,
    };
    // `flock` on Linux, as the standard library takes it (the downloads'
    // store locks its folder the same way).
    match file.try_lock() {
        Ok(()) => Ok(Instance { _file: file }),
        Err(std::fs::TryLockError::WouldBlock) => Err(Refused::Running),
        Err(std::fs::TryLockError::Error(e)) => Err(failed(e)),
    }
}

#[cfg(test)]
mod tests {
    use opium_core::kept::Format;

    use super::*;

    /// Every file of the folder, by path, with what it holds.
    fn files(dir: &Path) -> std::collections::BTreeMap<PathBuf, Vec<u8>> {
        let mut found = std::collections::BTreeMap::new();
        let mut todo = vec![dir.to_owned()];
        while let Some(dir) = todo.pop() {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    todo.push(path);
                } else {
                    found.insert(path.clone(), std::fs::read(path).unwrap());
                }
            }
        }
        found
    }

    /// Any one file of a later version refuses the profile, and leaves it as it is; at the
    /// versions this build writes, or none said, it is taken.
    #[test]
    fn a_profile_with_one_newer_file_is_refused() {
        let root = std::env::temp_dir().join(format!("opium-newer-{}", std::process::id()));
        let (config, data) = (root.join("config"), root.join("data"));
        let downloads = data.join(crate::folders::DOWNLOADS);
        let kept: Vec<(PathBuf, Format)> = CONFIG_FORMATS
            .iter()
            .map(|format| (config.join(format.file), *format))
            .chain([(
                downloads.join(downloads::store::FORMAT.file),
                downloads::store::FORMAT,
            )])
            .collect();
        let write = |path: &Path, version: u32| {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            let text = if path.extension().unwrap() == "toml" {
                format!("volume = 0.5\nversion = {version}\n")
            } else {
                format!("{{\"version\":{version},\"new\":1}}")
            };
            std::fs::write(path, text).unwrap();
        };
        assert!(refuse_newer(&config, Some(&data)).is_ok(), "a first run");
        for (path, format) in &kept {
            write(path, format.version);
        }
        assert!(refuse_newer(&config, Some(&data)).is_ok());
        for (path, format) in &kept {
            write(path, format.version + 1);
            let before = files(&root);
            let refused = refuse_newer(&config, Some(&data)).unwrap_err();
            assert!(refused.to_string().contains(format.file), "{refused}");
            assert_eq!(files(&root), before);
            write(path, format.version);
        }
        let _ = std::fs::remove_dir_all(&root);
    }
}
