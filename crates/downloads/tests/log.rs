//! ADR-0093: what a download that fails, and a removal that can't be saved, leave in the log. Alone in
//! this file, as a process has one log.

#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use downloads::queue::{Downloading, Downloads, Fetched, Fetcher, KeptSong, Listener};
use downloads::store::Store;
use opium_core::model::{ItemId, ProviderKind, Track};
use opium_core::{Error, NotReady};

struct Busy;

#[async_trait::async_trait]
impl Fetcher for Busy {
    async fn fetch(&self, _: Track, _: bool) -> Result<Fetched, NotReady> {
        Err(Error::playback_answered(503, "HTTP 503").into())
    }
}

/// What the app was told: the songs' ends, and the failures.
#[derive(Default)]
struct Told(Mutex<Vec<String>>);

impl Told {
    fn all(&self) -> Vec<String> {
        self.0.lock().unwrap().clone()
    }
}

impl Listener for Told {
    fn state(&self, _: ItemId, state: Downloading) {
        if let Downloading::Failed(why) = state {
            self.0.lock().unwrap().push(why);
        }
    }
    fn kept(&self, _: Vec<KeptSong>) {}
    fn failed(&self, message: String) {
        self.0.lock().unwrap().push(message);
    }
}

struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn track(id: &str) -> Track {
    Track {
        id: ItemId::new(ProviderKind::Navidrome, id),
        title: format!("song {id}"),
        artists: Vec::new(),
        album: None,
        album_id: None,
        duration: None,
        track_number: None,
        disc_number: None,
        artwork: None,
        explicit: false,
        quality: None,
        in_library: true,
        library_id: None,
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn what_fails_is_said_with_its_song_and_its_kind() {
    let folder = Folder(std::env::temp_dir().join(format!("downloads-log-{}", std::process::id())));
    let _ = std::fs::remove_dir_all(&folder.0);
    logging::start(Some(&folder.0.join("log")), false, "a test");
    let kept = folder.0.join("kept");
    let mut store = Store::open(&kept, downloads::sealed::new_key()).unwrap();
    let pending = store.begin().unwrap();
    let song = downloads::store::Song {
        track: track("1"),
        extension: "flac".into(),
        priming: 0,
        protected: false,
        kbps: None,
        spatial: false,
    };
    store.keep(pending, song, 1).unwrap();
    let told = Arc::new(Told::default());
    let queue = Downloads::new(Arc::new(Busy), told.clone());
    queue.opened(Ok(store));
    let until = async |wanted: usize| {
        while told.all().len() < wanted {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };

    queue.add(vec![track("4tZrNPnFM2xqvfYQGzXPKB")], false);
    until(1).await;
    let mode = |m| std::fs::set_permissions(&kept, std::fs::Permissions::from_mode(m)).unwrap();
    mode(0o500);
    queue.remove(vec![track("1").id]);
    until(2).await;
    mode(0o700);

    let told = told.all();
    assert_eq!(
        told[0], "playback failed: HTTP 503",
        "shown without the rest"
    );
    let log = String::from_utf8(logging::whole().unwrap()).unwrap();
    for said in [
        "couldn't download Navidrome:4tZrNPnFM2xqvfYQGzXPKB: service unavailable: playback failed: HTTP 503",
        &told[1],
    ] {
        assert_eq!(log.matches(said).count(), 1, "{said:?}: {log}");
    }
}
