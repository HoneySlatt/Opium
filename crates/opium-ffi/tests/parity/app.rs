//! Opium's core on the phone, as the scenarios see it: what the app asks of it, and what comes back.
//!
//! The one place that knows `Session` and `Downloads`. A new layer under the phone's app is held to the
//! same scenarios by writing this file again over it, and nothing else.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use fake_services::scenario::{World, keeps};
use fake_services::{AppleMusic, Navidrome, SoundCloud};
use opium_core::model::{Collection, ItemId, SearchResults, Track};
use opium_ffi::downloading::{DownloadListener, DownloadState, Downloads, KeptDownload};
use opium_ffi::{
    Connect, ConnectListener, LocalFile, OpiumError, SearchScope, Session, SignedInWrite,
    SoundCloudAnswer, SoundCloudBrowser, TokenKeeper, keep_tracks, kept_tracks,
};
use tokio::runtime::Runtime;
use tokio::task::JoinHandle;

pub use opium_core::model::ProviderKind as Service;

/// How long the core may take to bring what a scenario waits for, before the scenario fails.
const PATIENCE: Duration = Duration::from_secs(30);

/// Why the core didn't do what was asked, by what the app does of it.
#[derive(Debug, Clone, PartialEq)]
pub enum Why {
    /// The service no longer takes the sign-in.
    NotSignedIn,
    /// The user signed out meanwhile.
    SignedOut,
    /// The service wasn't reached.
    NotReached,
    /// The service can't answer now.
    Unavailable,
    /// What the app shows as it is.
    Said(String),
}

impl From<OpiumError> for Why {
    fn from(e: OpiumError) -> Self {
        match e {
            OpiumError::NotSignedIn => Self::NotSignedIn,
            OpiumError::SignedOut => Self::SignedOut,
            OpiumError::Network { .. } => Self::NotReached,
            OpiumError::Unavailable { .. } => Self::Unavailable,
            other => Self::Said(other.to_string()),
        }
    }
}

/// How a song's download stands.
#[derive(Debug, Clone, PartialEq)]
pub enum Download {
    Waiting,
    Coming,
    Kept,
    Failed(String),
    Gone,
}

/// Something asked of the core, still on its way.
pub struct Asked<T>(JoinHandle<Result<T, OpiumError>>);

/// A page of a library's songs, by title, and where the next one starts.
#[derive(Debug, Clone, PartialEq)]
pub struct Page {
    pub songs: Vec<String>,
    pub next: Option<String>,
}

/// A song as the phone's player gets it.
#[derive(Debug, Clone, PartialEq)]
pub struct Sound {
    /// All its bytes, as the service sent them.
    pub bytes: Vec<u8>,
    /// What the service gave the phone's CDM to read them, when they are encrypted.
    pub licence: Option<Vec<u8>>,
}

/// The core, the app's files under it, and what the app keeps for a next time.
pub struct Opium {
    core: Arc<Session>,
    runtime: Runtime,
    dir: PathBuf,
    /// The songs the lists brought, for the scenarios to name them by title.
    seen: Mutex<HashMap<(Service, String), Track>>,
    downloads: Option<Arc<Downloads>>,
    told: Arc<Told>,
}

impl Opium {
    /// Open Opium on `world`, signed in to nothing yet.
    pub fn open(world: &World) -> Self {
        let dir = world.dir().join("files");
        for folder in ["", "library", "vault"] {
            std::fs::create_dir_all(dir.join(folder)).expect("the app's files");
        }
        let core = Session::new();
        core.keep_in(text(&dir)).expect("files this Opium reads");
        Self {
            core,
            runtime: Runtime::new().expect("a runtime"),
            dir,
            seen: Mutex::default(),
            downloads: None,
            told: Arc::default(),
        }
    }

    /// Open Opium on `world`, with its downloads.
    pub fn open_with_downloads(world: &World) -> Self {
        let mut opium = Self::open(world);
        let deadline = Instant::now() + PATIENCE;
        // One store at a time opens the folder: that of the scenario's last Opium may still be closing,
        // where a phone's would have ended with its process.
        let downloads = loop {
            match opium.open_downloads(vec![7; 32]) {
                Ok(downloads) => break downloads,
                Err(why) => assert!(Instant::now() < deadline, "the downloads: {why:?}"),
            }
            std::thread::sleep(Duration::from_millis(5));
        };
        opium.downloads = Some(downloads);
        opium
    }

    /// The downloads, sealed with `key`.
    pub fn open_downloads(&self, key: Vec<u8>) -> Result<Arc<Downloads>, Why> {
        let dir = text(&self.dir.join("downloads"));
        let opening = Downloads::open(self.core.clone(), dir, key, self.told.clone());
        Ok(self.runtime.block_on(opening)?)
    }

    /// Close Opium.
    pub fn close(self) {
        let core = Arc::downgrade(&self.core);
        drop(self);
        let deadline = Instant::now() + PATIENCE;
        while core.strong_count() > 0 {
            assert!(Instant::now() < deadline, "Opium never ended");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    // Signing in and out.

    /// Sign in to Apple Music, whose page left `token`; the account's country.
    pub fn sign_in_to_apple(&self, token: &str) -> Result<String, Why> {
        self.keep_sign_in(Service::AppleMusic, token);
        self.connect(Service::AppleMusic)
    }

    /// Sign in to SoundCloud as `name`, whose tokens its page left; the account's name.
    pub fn sign_in_to_soundcloud(&self, name: &str) -> Result<String, Why> {
        self.keep_sign_in(Service::SoundCloud, &soundcloud_sign_in(name));
        self.connect(Service::SoundCloud)
    }

    /// Sign in to the Navidrome server at `url`; the user's name there.
    pub fn sign_in_to_navidrome(&self, url: &str, user: &str) -> Result<String, Why> {
        let asked = self.signing_in_to_navidrome(url, user)?;
        self.wait(asked)
    }

    /// The same, the server's answer still to come.
    pub fn signing_in_to_navidrome(&self, url: &str, user: &str) -> Result<Asked<String>, Why> {
        let password = "made-up password".to_owned();
        let made = self
            .core
            .navidrome_credentials(url.to_owned(), user.to_owned(), password)?;
        let since = self.core.sign_outs(Service::Navidrome);
        let (core, vault) = (self.core.clone(), self.sign_in_file(Service::Navidrome));
        Ok(Asked(self.runtime.spawn(async move {
            let name = core.clone().connect_navidrome(made.clone(), since).await?;
            // Kept once it is known to be good, unless signed out of meanwhile.
            let keep = Arc::new(Keeping(vault, made));
            match core.while_signed_in(Service::Navidrome, since, keep) {
                true => Ok(name),
                false => Err(OpiumError::SignedOut),
            }
        })))
    }

    /// Connect to `service` with the sign-in kept for it.
    pub fn connect(&self, service: Service) -> Result<String, Why> {
        let asked = self.connecting(service);
        self.wait(asked)
    }

    /// The same, the service's answer still to come.
    pub fn connecting(&self, service: Service) -> Asked<String> {
        let file = self.sign_in_file(service);
        let kept = std::fs::read_to_string(&file).expect("a sign-in kept");
        let core = self.core.clone();
        let since = core.sign_outs(service);
        Asked(self.runtime.spawn(async move {
            match service {
                Service::AppleMusic => core.connect_apple(kept, since).await,
                Service::Navidrome => core.connect_navidrome(kept, since).await,
                Service::SoundCloud => {
                    let (oauth, refresh) = kept.split_once('\n').expect("two tokens");
                    let (oauth, refresh) = (oauth.to_owned(), Some(refresh.to_owned()));
                    core.connect_soundcloud(
                        oauth,
                        refresh,
                        Arc::new(Vault(file)),
                        Arc::new(NoBrowser),
                        since,
                    )
                    .await
                }
                other => panic!("{other:?} isn't signed in to"),
            }
        }))
    }

    /// Have a sign-in to `service` kept, as from an earlier day.
    pub fn keep_sign_in(&self, service: Service, sign_in: &str) {
        std::fs::write(self.sign_in_file(service), sign_in).expect("the sign-in kept");
    }

    /// The sign-in kept for `service`.
    pub fn sign_in_kept(&self, service: Service) -> Option<String> {
        std::fs::read_to_string(self.sign_in_file(service)).ok()
    }

    fn sign_in_file(&self, service: Service) -> PathBuf {
        self.dir.join("vault").join(format!("{service:?}"))
    }

    /// Sign out of `service`: the app then deletes the sign-in.
    pub fn sign_out(&self, service: Service) {
        self.core.sign_out(service);
        if let Some(downloads) = &self.downloads {
            downloads.forget(service);
        }
        let _ = std::fs::remove_file(self.sign_in_file(service));
    }

    /// Stop using `service`, its sign-in kept.
    pub fn turn_off(&self, service: Service) {
        self.core.disconnect(service);
    }

    /// The app starts to load the songs of `service`, to [keep](Self::keep_songs) them.
    pub fn loading_songs(&self, service: Service) -> Loading {
        Loading {
            service,
            since: self.core.sign_outs(service),
        }
    }

    /// Whether Apple says that the subscription is active.
    pub fn apple_subscribed(&self) -> Result<Option<bool>, Why> {
        Ok(self
            .runtime
            .block_on(self.core.clone().apple_subscribed())?)
    }

    // The library.

    /// Every song of `service`'s library.
    pub fn songs(&self, service: Service) -> Result<Vec<String>, Why> {
        // Apple's come many pages at a time.
        if service == Service::AppleMusic {
            let asked = self.reading_apples_songs();
            return self.titles_of(asked);
        }
        self.pages(|page| {
            let page = self.page(service, page)?;
            Ok((page.songs, page.next))
        })
    }

    /// Every song of the Apple Music library, still to come.
    pub fn reading_apples_songs(&self) -> Asked<Vec<Track>> {
        Asked(self.runtime.spawn(self.core.clone().apple_library_tracks()))
    }

    /// The titles of songs asked for.
    pub fn titles_of(&self, asked: Asked<Vec<Track>>) -> Result<Vec<String>, Why> {
        let tracks = self.wait(asked)?;
        Ok(self.titles(tracks))
    }

    /// Every song of `service`'s library, the last added first.
    pub fn newest_songs(&self, service: Service) -> Result<Vec<String>, Why> {
        let core = || self.core.clone();
        if service == Service::AppleMusic {
            let tracks = self
                .runtime
                .block_on(core().apple_library_tracks_newest())?;
            return Ok(self.titles(tracks));
        }
        self.pages(|page| {
            let asked = core().library_tracks_newest(service, page);
            let page = self.runtime.block_on(asked)?;
            Ok((self.titles(page.items), page.next))
        })
    }

    /// A page of the songs of `service`'s library: the first, or the one that starts at `next`.
    pub fn page(&self, service: Service, next: Option<String>) -> Result<Page, Why> {
        let asked = self.core.clone().library_tracks(service, next);
        let page = self.runtime.block_on(asked)?;
        Ok(Page {
            songs: self.titles(page.items),
            next: page.next,
        })
    }

    /// The songs of `service`'s album `title`.
    pub fn open_album(&self, service: Service, title: &str) -> Result<Vec<String>, Why> {
        let asked = self.core.clone().library_albums(service, None);
        let albums = self.runtime.block_on(asked)?.items;
        let album = albums.into_iter().find(|a| a.title == title);
        let id = album.unwrap_or_else(|| panic!("no album {title:?}")).id;
        let page = self.runtime.block_on(self.core.clone().album(id))?;
        Ok(self.titles(page.tracks))
    }

    pub fn albums(&self, service: Service) -> Result<Vec<String>, Why> {
        let core = || self.core.clone();
        let titles = |items: Vec<opium_core::model::Album>| items.into_iter().map(|a| a.title);
        if service == Service::AppleMusic {
            let albums = self.runtime.block_on(core().apple_library_albums())?;
            return Ok(titles(albums).collect());
        }
        self.pages(|page| {
            let page = self
                .runtime
                .block_on(core().library_albums(service, page))?;
            Ok((titles(page.items).collect(), page.next))
        })
    }

    pub fn artists(&self, service: Service) -> Result<Vec<String>, Why> {
        let core = || self.core.clone();
        let names = |items: Vec<opium_core::model::Artist>| items.into_iter().map(|a| a.name);
        if service == Service::AppleMusic {
            let artists = self.runtime.block_on(core().apple_library_artists())?;
            return Ok(names(artists).collect());
        }
        self.pages(|page| {
            let page = self
                .runtime
                .block_on(core().library_artists(service, page))?;
            Ok((names(page.items).collect(), page.next))
        })
    }

    /// The names of `service`'s playlists.
    pub fn playlists(&self, service: Service) -> Result<Vec<String>, Why> {
        let playlists = self.all_playlists(service)?;
        Ok(playlists.into_iter().map(|(_, name)| name).collect())
    }

    fn all_playlists(&self, service: Service) -> Result<Vec<(ItemId, String)>, Why> {
        self.pages(|page| {
            let asked = self.core.clone().library_playlists(service, page);
            let page = self.runtime.block_on(asked)?;
            let named = page.items.into_iter().map(|p| (p.id, p.name));
            Ok((named.collect(), page.next))
        })
    }

    /// The songs of `service`'s playlist `name`.
    pub fn playlist(&self, service: Service, name: &str) -> Result<Vec<String>, Why> {
        let playlists = self.all_playlists(service)?;
        let named = playlists.into_iter().find(|(_, n)| n == name);
        let (id, _) = named.unwrap_or_else(|| panic!("no playlist {name:?}"));
        self.pages(|page| {
            let asked = self.core.clone().playlist_tracks(id.clone(), page);
            let page = self.runtime.block_on(asked)?;
            Ok((self.titles(page.items), page.next))
        })
    }

    /// What was added lately to `service`'s library.
    pub fn recent(&self, service: Service) -> Result<Vec<String>, Why> {
        self.pages(|page| {
            let asked = self.core.clone().recently_added(service, page);
            let page = self.runtime.block_on(asked)?;
            Ok((page.items.iter().map(title_of).collect(), page.next))
        })
    }

    /// Every page that `page` brings, from the first.
    fn pages<T>(
        &self,
        page: impl Fn(Option<String>) -> Result<(Vec<T>, Option<String>), Why>,
    ) -> Result<Vec<T>, Why> {
        let (mut all, mut next) = page(None)?;
        while let Some(from) = next {
            let (items, then) = page(Some(from))?;
            all.extend(items);
            next = then;
        }
        Ok(all)
    }

    /// Keep the songs `titles`, now loaded, to show at the next start: whether they were kept.
    pub fn keep_songs(&self, loading: Loading, titles: &[&str]) -> bool {
        let Loading { service, since } = loading;
        let tracks = titles.iter().map(|t| self.seen(service, t)).collect();
        let keep = Arc::new(KeepingSongs(self.songs_file(service), tracks));
        self.core.while_signed_in(service, since, keep)
    }

    /// The songs of `service` kept.
    pub fn songs_kept(&self, service: Service) -> Vec<String> {
        self.titles(kept_tracks(text(&self.songs_file(service))))
    }

    /// Where the app keeps the songs of `service`.
    pub fn songs_file(&self, service: Service) -> PathBuf {
        self.dir
            .join("library")
            .join(format!("songs-{service:?}.json"))
    }

    /// The phone's own music files, each its title: all of them.
    pub fn set_files(&self, titles: &[&str]) {
        let files = titles.iter().map(|title| a_file(title)).collect();
        self.core.set_local_files(files);
    }

    /// Have the core keep Opium's own playlists, and those of the other devices.
    pub fn keep_own_playlists(&self) {
        let dir = |name: &str| text(&self.dir.join(name));
        let connect = Connect::new(
            "A phone".into(),
            text(&self.dir),
            dir("history.json"),
            dir("session.json"),
            None,
            Arc::new(Nobody),
        );
        self.core.own(connect);
    }

    /// Make a playlist of Opium's own, of songs the lists brought; done once it is on the disk.
    pub fn make_playlist(&self, name: &str, songs: &[(Service, &str)]) -> Result<(), Why> {
        let tracks = songs.iter().map(|(s, t)| self.seen(*s, t)).collect();
        let asked = self.core.clone().create_playlist(
            Service::Opium,
            name.to_owned(),
            String::new(),
            tracks,
        );
        self.runtime.block_on(asked)?;
        let deadline = Instant::now() + PATIENCE;
        while !keeps(&self.dir, name) {
            assert!(Instant::now() < deadline, "{name:?} was never kept");
            std::thread::sleep(Duration::from_millis(5));
        }
        Ok(())
    }

    // Playing.

    /// The song `id` of `service`'s Apple Music, as the player reads it.
    pub fn play_from_apple(&self, service: &AppleMusic, id: &str) -> Result<Sound, Why> {
        let song = ItemId::new(Service::AppleMusic, id);
        let asked = self.core.clone().protected(song, false);
        let song = self
            .runtime
            .block_on(asked)?
            .ok_or_else(|| Why::Said("it doesn't play".into()))?;
        // The player reads the playlist it is given, and the file that names.
        assert!(
            song.playlist().contains(&song.url()),
            "a playlist of another file: {}",
            song.playlist()
        );
        let licence = song.clone().license(b"a challenge".to_vec());
        Ok(Sound {
            bytes: service.fetch(&song.url()),
            licence: Some(self.runtime.block_on(licence)?),
        })
    }

    /// The song `id` of SoundCloud; `original`: the uploader's own file, if they allow it.
    pub fn play_from_soundcloud(
        &self,
        service: &SoundCloud,
        id: &str,
        original: bool,
    ) -> Result<Sound, Why> {
        let song = ItemId::new(Service::SoundCloud, id);
        let asked = self.core.clone().soundcloud_stream(song, original);
        let stream = self.runtime.block_on(asked)?;
        let mut bytes = service.fetch(&stream.url());
        if stream.hls() {
            let playlist = String::from_utf8(bytes).expect("a playlist");
            let first = playlist.lines().find_map(|l| {
                let uri = l.strip_prefix("#EXT-X-MAP:URI=\"")?;
                uri.strip_suffix('"')
            });
            let rest = playlist.lines().filter(|l| !l.starts_with('#'));
            bytes = first
                .into_iter()
                .chain(rest)
                .flat_map(|part| service.fetch(part))
                .collect();
        }
        let licence = stream.encrypted().then(|| {
            let asked = stream.license(b"a challenge".to_vec());
            self.runtime.block_on(asked)
        });
        Ok(Sound {
            bytes,
            licence: licence.transpose()?,
        })
    }

    /// The song `id` of a Navidrome server.
    pub fn play_from_navidrome(&self, service: &Navidrome, id: &str) -> Result<Sound, Why> {
        let song = ItemId::new(Service::Navidrome, id);
        Ok(Sound {
            bytes: service.fetch(&self.core.navidrome_stream_url(song)?),
            licence: None,
        })
    }

    // Downloading.

    /// Download songs of `service` the lists brought.
    pub fn download(&self, service: Service, titles: &[&str]) {
        let tracks = titles.iter().map(|t| self.seen(service, t)).collect();
        self.store().add(tracks, false);
    }

    pub fn remove_download(&self, service: Service, title: &str) {
        self.store().remove(vec![self.seen(service, title).id]);
    }

    pub fn remove_all_downloads(&self) {
        self.store().remove_all();
    }

    /// Whether songs are waiting or coming.
    pub fn downloading(&self) -> bool {
        self.store().busy()
    }

    /// The bytes of the song `title`, from the phone alone; none if it isn't kept, or doesn't play.
    pub fn play_kept(&self, title: &str) -> Option<Vec<u8>> {
        let id = self.told.lock().id_of(title)?;
        let song = self.store().song(id)?;
        // As the player reads: a part at a time.
        let mut bytes = Vec::new();
        while let Ok(part) = song.read(bytes.len() as u64, 10_000)
            && !part.is_empty()
        {
            bytes.extend(part);
        }
        assert_eq!(bytes.len() as u64, song.len(), "the length it said");
        Some(bytes)
    }

    fn store(&self) -> &Downloads {
        self.downloads.as_ref().expect("opened with its downloads")
    }

    /// Wait until the app is told what `done` looks for in the downloads.
    ///
    /// # Panics
    ///
    /// After 30 seconds without it.
    #[track_caller]
    pub fn until(&self, what: &str, done: impl Fn(&Shown) -> bool) {
        let deadline = Instant::now() + PATIENCE;
        let mut shown = self.told.lock();
        while !done(&shown) {
            let left = deadline.saturating_duration_since(Instant::now());
            assert!(!left.is_zero(), "the app was never told {what}: {shown:?}");
            shown = self
                .told
                .changed
                .wait_timeout(shown, left)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }

    // Searching.

    /// The songs that `words` find in every service's catalogue, or `only` one's, each with its service.
    pub fn search(
        &self,
        words: &str,
        only: Option<Service>,
    ) -> Result<Vec<(String, Service)>, Why> {
        self.search_in(SearchScope::Catalog, words, only)
    }

    /// The same, in the library.
    pub fn search_library(&self, words: &str) -> Result<Vec<(String, Service)>, Why> {
        self.search_in(SearchScope::Library, words, None)
    }

    fn search_in(
        &self,
        scope: SearchScope,
        words: &str,
        only: Option<Service>,
    ) -> Result<Vec<(String, Service)>, Why> {
        let asked = self.core.clone().search(scope, words.to_owned(), only);
        let SearchResults { tracks, .. } = self.runtime.block_on(asked)?;
        Ok(tracks
            .into_iter()
            .map(|t| (t.title, t.id.provider))
            .collect())
    }

    /// What `asked` brings.
    pub fn wait<T: Send + 'static>(&self, asked: Asked<T>) -> Result<T, Why> {
        let within = async { tokio::time::timeout(PATIENCE, asked.0).await };
        let came = self.runtime.block_on(within).expect("an answer in time");
        Ok(came.expect("the core doesn't panic")?)
    }

    /// The titles of `tracks`, which the scenario may name from now on.
    fn titles(&self, tracks: Vec<Track>) -> Vec<String> {
        let mut seen = self.seen.lock().expect("no scenario panicked with it");
        let mut title = |track: Track| {
            let title = track.title.clone();
            seen.insert((track.id.provider, title.clone()), track);
            title
        };
        tracks.into_iter().map(&mut title).collect()
    }

    fn seen(&self, service: Service, title: &str) -> Track {
        let seen = self.seen.lock().expect("no scenario panicked with it");
        let track = seen.get(&(service, title.to_owned()));
        track
            .unwrap_or_else(|| panic!("no list brought {title:?} of {service:?}"))
            .clone()
    }
}

/// Songs being loaded, for the account signed in as that started.
pub struct Loading {
    service: Service,
    since: u64,
}

/// SoundCloud's sign-in as the scenarios' vault keeps it: its two tokens, a line each.
pub fn soundcloud_sign_in(name: &str) -> String {
    format!("{name}-token\n{name}-refresh")
}

/// What the downloads told the app.
#[derive(Debug, Default)]
pub struct Shown {
    states: HashMap<ItemId, Download>,
    kept: Vec<(ItemId, String)>,
    names: HashMap<String, ItemId>,
}

impl Shown {
    /// How the download of the song `id` of `service` stands; none if the app was told nothing of it.
    pub fn download(&self, service: Service, id: &str) -> Option<&Download> {
        self.states.get(&ItemId::new(service, id))
    }

    /// The titles of the songs kept.
    pub fn kept(&self) -> Vec<&str> {
        let mut titles: Vec<&str> = self.kept.iter().map(|(_, t)| t.as_str()).collect();
        titles.sort_unstable();
        titles
    }

    fn id_of(&self, title: &str) -> Option<ItemId> {
        self.names.get(title).cloned()
    }
}

#[derive(Default)]
struct Told {
    shown: Mutex<Shown>,
    changed: Condvar,
}

impl Told {
    fn lock(&self) -> MutexGuard<'_, Shown> {
        self.shown.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl DownloadListener for Told {
    fn state(&self, id: ItemId, state: DownloadState) {
        let mut shown = self.lock();
        let state = standing(state);
        // As the app: the list of those kept is told whole only when one comes.
        if state == Download::Gone {
            shown.kept.retain(|(kept, _)| *kept != id);
        }
        shown.states.insert(id, state);
        drop(shown);
        self.changed.notify_all();
    }

    fn kept(&self, kept: Vec<KeptDownload>) {
        let mut shown = self.lock();
        for song in &kept {
            let id = song.track.id.clone();
            shown.names.insert(song.track.title.clone(), id.clone());
            shown.states.insert(id, standing(song.state.clone()));
        }
        shown.kept = kept
            .into_iter()
            .map(|k| (k.track.id, k.track.title))
            .collect();
        drop(shown);
        self.changed.notify_all();
    }

    fn failed(&self, message: String) {
        panic!("the downloads said {message:?}");
    }
}

fn standing(state: DownloadState) -> Download {
    match state {
        DownloadState::Queued => Download::Waiting,
        DownloadState::Coming { .. } => Download::Coming,
        DownloadState::Kept { .. } => Download::Kept,
        DownloadState::Failed { reason } => Download::Failed(reason),
        DownloadState::Gone => Download::Gone,
        // Only what the paired computer lends is protected, and none is here.
        DownloadState::Expired => panic!("a song of no subscription expired"),
    }
}

/// Keeps a sign-in the user made.
struct Keeping(PathBuf, String);

impl SignedInWrite for Keeping {
    fn write(&self) {
        std::fs::write(&self.0, &self.1).expect("the sign-in kept");
    }
}

/// Keeps a list the app loaded.
struct KeepingSongs(PathBuf, Vec<Track>);

impl SignedInWrite for KeepingSongs {
    fn write(&self) {
        keep_tracks(text(&self.0), self.1.clone());
    }
}

/// Keeps SoundCloud's tokens as they are renewed.
struct Vault(PathBuf);

impl TokenKeeper for Vault {
    fn keep(&self, oauth: String, refresh: Option<String>) {
        let tokens = format!("{oauth}\n{}", refresh.unwrap_or_default());
        std::fs::write(&self.0, tokens).expect("the tokens kept");
    }
}

/// For SoundCloud's changes, which no scenario makes.
struct NoBrowser;

#[async_trait::async_trait]
impl SoundCloudBrowser for NoBrowser {
    async fn send(
        &self,
        method: String,
        url: String,
        _headers: HashMap<String, String>,
        _body: Option<String>,
    ) -> SoundCloudAnswer {
        panic!("{method} {url}: a change to an account");
    }
}

/// Hears what the other devices say, of which there is none.
struct Nobody;

impl ConnectListener for Nobody {
    fn heard(&self, _event: connect::Event) {}
}

fn a_file(title: &str) -> LocalFile {
    LocalFile {
        uri: format!("content://media/{title}"),
        size: 1_000,
        modified: 1,
        added: 1,
        title: title.to_owned(),
        artists: vec!["Vera".into()],
        album_artist: None,
        album: Some("Tapes".into()),
        track: None,
        disc: None,
        year: None,
        genre: None,
        duration_ms: 1_000,
        mime: "audio/flac".into(),
        bitrate_kbps: None,
        sample_rate: None,
        bit_depth: None,
        cover: None,
    }
}

fn title_of(item: &Collection) -> String {
    match item {
        Collection::Album(a) => a.title.clone(),
        Collection::Playlist(p) => p.name.clone(),
        Collection::Station(s) => s.name.clone(),
    }
}

fn text(path: &Path) -> String {
    path.to_str().expect("a path in UTF-8").to_owned()
}
