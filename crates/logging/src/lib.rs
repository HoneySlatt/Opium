//! Opium's log ([ADR-0093](../../../docs/adr/0093-the-log.md)): one that a user can attach to an
//! issue, on the computer and on the phone.
//!
//! The crates say their lines through `tracing`'s macros and know nothing of where they go. The
//! app calls [`start`] once; from then on each line loses its secrets (`clean.rs`), here and nowhere
//! else, then goes to the log's files (`files.rs`) and, on the computer, to standard error.
//!
//! A line is written by the thread that says it, before it goes on: no thread, no timer and no
//! queue of the log's own, so nothing wakes at rest and a crash loses no line said before it. The
//! cost is about 10 µs, a write to the system's cache, never flushed to the disk. So a
//! line is for what is worth a user's report, never for each frame, packet or cover.

mod clean;
mod files;

use std::io::{self, Write};
use std::path::Path;
use std::sync::{Mutex, MutexGuard, OnceLock};

use tracing_subscriber::filter::{LevelFilter, Targets};
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

use clean::clean;
use files::Files;
pub use files::{BEFORE, NOW};

/// The crates whose lines are kept: Opium's own, which this file's test holds to the workspace.
/// What the libraries say is left out, as nobody here checked what it holds.
const OURS: [&str; 18] = [
    "apple_music",
    "browser_signin",
    "cenc",
    "connect",
    "desktop",
    "downloads",
    "local",
    "logging",
    "lyrics",
    "motion",
    "navidrome",
    "opium_core",
    "opium_ffi",
    "player",
    "services",
    "soundcloud",
    "synced",
    "widevine",
];

/// Where the lines go: one for the process, as `tracing`'s subscriber is.
static SINK: OnceLock<Mutex<Sink>> = OnceLock::new();

struct Sink {
    /// None when there is no folder, or it can't be written.
    files: Option<Files>,
    /// Whether the lines go to standard error too.
    terminal: bool,
}

/// Keep what Opium says from now on in `dir`, made if missing, and on standard error when
/// `terminal`; the first line says the version and `system`, what it runs on. Called once, by the
/// one process that owns `dir`: a second call changes nothing.
///
/// Never fails: with no folder, or one that can't be written, the lines go to standard error only,
/// or nowhere, and Opium runs all the same.
pub fn start(dir: Option<&Path>, terminal: bool, system: &str) {
    let opened = dir.map(|dir| Files::open(dir, files::LARGEST));
    let (files, failed) = match opened {
        Some(Ok(files)) => (Some(files), None),
        Some(Err(e)) => (None, Some(e)),
        None => (None, None),
    };
    if SINK.set(Mutex::new(Sink { files, terminal })).is_err() {
        return;
    }
    let ours = OURS.map(|name| (name, LevelFilter::INFO));
    let lines = tracing_subscriber::fmt::layer()
        .with_ansi(false)
        // It would print to standard error, and panic where that is closed; no write here fails.
        .log_internal_errors(false)
        .with_writer(|| Line);
    // Refused only when something else listens to `tracing` already: a test.
    let _ = tracing_subscriber::registry()
        .with(lines)
        .with(Targets::new().with_targets(ours))
        .try_init();
    tracing::info!("Opium {} starts, on {system}", env!("CARGO_PKG_VERSION"));
    if let (Some(dir), Some(e)) = (dir, failed) {
        tracing::error!("the log isn't kept in {}: {e}", dir.display());
    }
}

/// The whole log, the older file first: what a user attaches.
///
/// # Errors
///
/// It isn't kept ([`start`]), or can't be read.
pub fn whole() -> io::Result<Vec<u8>> {
    let sink = SINK.get().map(lock);
    match sink.as_ref().and_then(|sink| sink.files.as_ref()) {
        Some(files) => files.whole(),
        None => Err(io::Error::new(
            io::ErrorKind::NotFound,
            "no log is kept here",
        )),
    }
}

/// Takes each line whole, in one write, as `tracing-subscriber` gives it.
struct Line;

impl Write for Line {
    fn write(&mut self, line: &[u8]) -> io::Result<usize> {
        let said = clean(&String::from_utf8_lossy(line)) + "\n";
        let terminal = SINK.get().is_some_and(|sink| {
            let mut sink = lock(sink);
            // Nowhere to say that the log itself fails.
            if let Some(files) = &mut sink.files {
                let _ = files.write(said.as_bytes());
            }
            sink.terminal
        });
        // The log let go first: a terminal that is stopped holds back who writes to it.
        if terminal {
            let _ = io::stderr().write_all(said.as_bytes());
        }
        Ok(line.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn lock(sink: &Mutex<Sink>) -> MutexGuard<'_, Sink> {
    sink.lock().unwrap_or_else(|e| e.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every crate that says lines is in [`OURS`], or they would go nowhere. The window's own
    /// binary says none.
    #[test]
    fn every_crate_that_says_lines_is_kept() {
        let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let mut saying = 0;
        for entry in std::fs::read_dir(crates).unwrap() {
            let path = entry.unwrap().path();
            let Ok(manifest) = std::fs::read_to_string(path.join("Cargo.toml")) else {
                continue;
            };
            if manifest.lines().any(|line| line.starts_with("tracing = ")) {
                let name = path
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .replace('-', "_");
                assert!(OURS.contains(&&*name), "{name}'s lines are left out");
                saying += 1;
            }
        }
        assert!(saying > 1, "only {saying} found in {}", crates.display());
    }
}
