//! Opium on the computer, as the scenarios see it: what the user does, and what the window shows.
//!
//! The one place that knows `Request` and `Reply`. A new layer under the window is held to the same
//! scenarios by writing this file again over it, and nothing else.

use std::collections::{BTreeMap, HashMap};
use std::io::Read;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

use desktop::SearchScope;
use desktop::backend::{Backend, Downloading, Own, Playable, Reply, Request};
use desktop::devices::Devices;
use fake_services::scenario::{World, keeps};
use opium_core::model::{ItemId, ProviderKind, SearchResults, Track};

pub use opium_core::model::ProviderKind as Service;

/// How long the window may take to show what a scenario waits for, before the scenario fails.
const PATIENCE: Duration = Duration::from_secs(30);

/// How a service's account stands.
#[derive(Debug, Clone, PartialEq)]
pub enum Account {
    Connecting,
    SignedOut,
    /// Connected, as this user: Apple Music says the account's country instead.
    Connected(String),
    /// Signed in, but the service can't be reached: why.
    OutOfReach(String),
}

/// How a song's download stands.
#[derive(Debug, Clone, PartialEq)]
pub enum Download {
    Waiting,
    Coming,
    /// Kept, and playing.
    Kept,
    /// Kept, but its service must confirm the subscription for it to play.
    Expired,
    Failed(String),
}

/// A list of the library, one service's.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct List {
    pub items: Vec<String>,
    /// Nothing more of it is coming.
    pub complete: bool,
}

/// What a search found, by title.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    /// Each song, and the service it plays from.
    pub songs: Vec<(String, Service)>,
}

/// What a play brings to the player: the audio's bytes, all of them, or why there is none.
pub type Heard = Result<Vec<u8>, String>;

/// What the window shows. The lists are of titles, by service.
#[derive(Default)]
pub struct Window {
    accounts: HashMap<Service, Account>,
    tracks: HashMap<Service, (Vec<Track>, bool)>,
    playlists: HashMap<Service, Vec<(ItemId, String)>>,
    pub albums: HashMap<Service, List>,
    pub artists: HashMap<Service, List>,
    /// What was added lately.
    pub recent: HashMap<Service, Vec<String>>,
    /// The songs' ids, the last added first.
    newest: HashMap<Service, Vec<ItemId>>,
    /// The albums a list has shown, by title.
    album_ids: HashMap<(Service, String), ItemId>,
    /// The playlists and the albums opened, each its songs or why it doesn't show.
    pages: HashMap<ItemId, Result<List, String>>,
    /// The messages shown, the last one last.
    pub messages: Vec<String>,
    /// The songs asked to play, by the order they were in.
    heard: HashMap<u64, Heard>,
    downloads: BTreeMap<String, Download>,
    kept: Vec<String>,
    names: HashMap<ItemId, String>,
    found: Vec<(Search, Result<Found, String>)>,
    /// The files: how many, and whether they are being read.
    pub files: Option<(usize, bool)>,
    /// Every title a list has shown, whether it still does or not.
    ever: Vec<String>,
}

/// A search: its words, whether of the library only, and of one service only.
#[derive(Debug, Clone, PartialEq)]
pub struct Search {
    words: String,
    library: bool,
    only: Option<Service>,
}

impl Window {
    pub fn account(&self, service: Service) -> Account {
        self.accounts
            .get(&service)
            .cloned()
            .unwrap_or(Account::Connecting)
    }

    pub fn connected(&self, service: Service) -> bool {
        matches!(self.account(service), Account::Connected(_))
    }

    /// The titles of `service`'s songs, as shown.
    pub fn songs(&self, service: Service) -> Vec<&str> {
        let tracks = self.tracks.get(&service);
        tracks.map_or(Vec::new(), |(t, _)| {
            t.iter().map(|t| t.title.as_str()).collect()
        })
    }

    /// Whether `service`'s songs are all there, and are `titles`.
    pub fn has_songs(&self, service: Service, titles: &[&str]) -> bool {
        self.tracks.get(&service).is_some_and(|(_, done)| *done) && self.songs(service) == titles
    }

    /// The names of `service`'s playlists.
    pub fn playlists(&self, service: Service) -> Vec<&str> {
        let playlists = self.playlists.get(&service);
        playlists.map_or(Vec::new(), |p| p.iter().map(|(_, n)| n.as_str()).collect())
    }

    /// The titles of `service`'s songs, the last added first; the number of one that no list has shown.
    pub fn newest(&self, service: Service) -> Vec<&str> {
        let ids = self.newest.get(&service);
        ids.map_or(Vec::new(), |ids| {
            ids.iter()
                .map(|id| self.names.get(id).unwrap_or(&id.id).as_str())
                .collect()
        })
    }

    /// How the download of the song `title` stands; none when it isn't one.
    pub fn download(&self, title: &str) -> Option<&Download> {
        self.downloads.get(title)
    }

    /// The titles of the songs kept to play offline.
    pub fn kept(&self) -> Vec<&str> {
        let mut kept: Vec<&str> = self.kept.iter().map(String::as_str).collect();
        kept.sort_unstable();
        kept
    }

    /// Whether any list has ever shown `title`, since the window opened.
    pub fn ever_showed(&self, title: &str) -> bool {
        self.ever.iter().any(|t| t == title)
    }

    /// The songs of the opened playlist `id`, once all are there, or why it doesn't show.
    fn page(&self, id: &ItemId) -> Option<Result<Vec<String>, String>> {
        match self.pages.get(id)? {
            Ok(list) => list.complete.then(|| Ok(list.items.clone())),
            Err(e) => Some(Err(e.clone())),
        }
    }

    fn track(&self, service: Service, title: &str) -> Option<&Track> {
        let (tracks, _) = self.tracks.get(&service)?;
        tracks.iter().find(|t| t.title == title)
    }
}

/// Opium, open.
pub struct Opium {
    backend: Backend,
    window: Window,
    woken: Receiver<()>,
    /// Alive as long as anything of the backend is.
    alive: Weak<dyn Fn() + Send + Sync>,
    kept: synced::Kept,
    /// Held for as long as the window is open.
    _devices: Devices,
    cache: PathBuf,
    tokens: u64,
    /// Whether the start's connects have said how they ended, by service.
    started: HashMap<Service, bool>,
}

/// What Opium's settings say as it opens.
#[derive(Default)]
pub struct Settings {
    pub off: Vec<Service>,
    pub folders: Vec<PathBuf>,
}

/// Leave Opium on `world` signed in as `name` to Apple Music or SoundCloud, as if from an earlier day.
///
/// The files are those the settings folder keeps, whose formats are a contract of their own
/// (`src/format_tests.rs`).
pub fn signed_in_before(world: &World, service: Service, name: &str) {
    let (file, text) = match service {
        Service::AppleMusic => ("apple-music/media-user-token", format!("{name}-token")),
        Service::SoundCloud => (
            "soundcloud/tokens.json",
            format!(r#"{{"version":1,"oauth":"{name}-token","refresh":"{name}-refresh"}}"#),
        ),
        other => panic!("{other:?} is signed in to through the window"),
    };
    let path = world.dir().join("config/opium").join(file);
    std::fs::create_dir_all(path.parent().expect("a folder")).expect("the config folder");
    std::fs::write(path, text).expect("the sign-in kept");
}

impl Opium {
    /// Open Opium on `world`, every service on, without folders of music.
    pub fn open(world: &World) -> Self {
        Self::open_with(world, Settings::default())
    }

    /// Open Opium as `settings` say. As the window does, it asks for the library at once.
    pub fn open_with(world: &World, settings: Settings) -> Self {
        let (wake, woken) = channel();
        let wake: desktop::Wake = Arc::new(move || {
            let _ = wake.send(());
        });
        let alive = Arc::downgrade(&wake);
        let kept = synced::Kept::open(&desktop::settings::dir(), Vec::new);
        let devices = Devices::start(Arc::new(|| {}), kept.clone(), None);
        let own = Own::new(kept.clone(), devices.node.sharer());
        let backend = Backend::start(wake, settings.off, own);
        backend.send(Request::SetLocalFolders(settings.folders));
        backend.send(Request::Library);
        Self {
            backend,
            window: Window::default(),
            woken,
            alive,
            kept,
            _devices: devices,
            cache: world.dir().join("cache"),
            tokens: 0,
            started: HashMap::new(),
        }
    }

    /// Open Opium where a keyring keeps the downloads' key, and wait for the downloads to be open: a song
    /// asked for before fails (`docs/parity.md`), and the window isn't told when they are.
    pub fn open_with_downloads(world: &World) -> Self {
        downloads::keyring::fake::keep([7; 32]);
        let opium = Self::open(world);
        // Written as they open, under the lock that the first song waits for.
        let manifest = world.dir().join("data/opium/downloads/manifest.json");
        let deadline = Instant::now() + PATIENCE;
        while !manifest.exists() {
            assert!(Instant::now() < deadline, "the downloads never opened");
            std::thread::sleep(Duration::from_millis(5));
        }
        opium
    }

    // What the user does.

    pub fn sign_in_to_apple(&mut self) {
        self.ask(Request::SignIn);
    }

    pub fn sign_in_to_soundcloud(&mut self) {
        self.ask(Request::SignInSoundCloud);
    }

    pub fn sign_in_to_navidrome(&mut self, url: &str, user: &str) {
        self.ask(Request::SignInNavidrome {
            url: url.to_owned(),
            user: user.to_owned(),
            password: "made-up password".to_owned(),
        });
    }

    pub fn sign_out(&mut self, service: Service) {
        // As the window: at once, before the backend has answered.
        self.window.accounts.insert(service, Account::SignedOut);
        self.ask(Request::SignOut(service));
    }

    /// Connect again to a service that was out of reach: the window does so after a while.
    pub fn try_again(&mut self, service: Service) {
        self.ask(match service {
            ProviderKind::AppleMusic => Request::Reconnect,
            ProviderKind::SoundCloud => Request::ReconnectSoundCloud,
            ProviderKind::Navidrome => Request::ReconnectNavidrome,
            other => panic!("{other:?} isn't connected to"),
        });
    }

    pub fn turn(&mut self, service: Service, on: bool) {
        self.started.remove(&service);
        self.window.accounts.insert(service, Account::Connecting);
        if !on {
            self.window.tracks.remove(&service);
            self.window.playlists.remove(&service);
        }
        self.ask(Request::SetService {
            provider: service,
            on,
        });
    }

    /// Read the playlists again, as the window does once one was edited.
    pub fn read_playlists_again(&mut self) {
        self.ask(Request::Playlists);
    }

    /// The songs of `service`'s album `title`, or why they don't show.
    pub fn open_album(&mut self, service: Service, title: &str) -> Result<Vec<String>, String> {
        let id = self.window.album_ids.get(&(service, title.to_owned()));
        let id = id
            .cloned()
            .unwrap_or_else(|| panic!("no album {title:?} is shown"));
        self.ask(Request::Album(id.clone()));
        self.open_page(id, title)
    }

    /// Open the library's albums, artists and recent additions, and sort its songs by date.
    pub fn open_the_lists(&mut self) {
        self.ask(Request::LibraryAlbums);
        self.ask(Request::LibraryArtists);
        self.ask(Request::RecentlyAdded);
        self.ask(Request::NewestSongs);
    }

    /// The songs of `service`'s playlist `name`, or why they don't show.
    pub fn open_playlist(&mut self, service: Service, name: &str) -> Result<Vec<String>, String> {
        let playlists = self.window.playlists.get(&service);
        let id = playlists
            .and_then(|p| p.iter().find(|(_, n)| n == name))
            .map(|(id, _)| id.clone())
            .unwrap_or_else(|| panic!("no playlist {name:?} is shown"));
        self.ask(Request::Playlist(id.clone()));
        self.open_page(id, name)
    }

    /// The page of `id`, `name`, just asked for, once it is whole.
    fn open_page(&mut self, id: ItemId, name: &str) -> Result<Vec<String>, String> {
        self.window.pages.remove(&id);
        self.until(&format!("the page of {name:?}"), |w| w.page(&id).is_some());
        self.window.page(&id).expect("just seen")
    }

    /// Play the song `title` of `service`'s library, and hear all of it.
    pub fn play(&mut self, service: Service, title: &str) -> Heard {
        let song = self.start(service, title);
        self.hear(song)
    }

    /// Ask for the song `title` to play; what it brings comes to [`hear`](Self::hear).
    pub fn start(&mut self, service: Service, title: &str) -> Asked {
        let track = self.shown(service, title);
        self.start_as(&track, false, false)
    }

    /// The same, for a song whose uploader's own file is wanted.
    pub fn start_original(&mut self, service: Service, title: &str) -> Asked {
        let track = self.shown(service, title);
        self.start_as(&track, true, false)
    }

    /// Ask for a song of `service` by its number there, whether the library shows it or not.
    pub fn start_number(&mut self, service: Service, id: &str) -> Asked {
        let track = track(service, id, "");
        self.start_as(&track, false, false)
    }

    fn start_as(&mut self, track: &Track, original: bool, next: bool) -> Asked {
        self.tokens += 1;
        self.ask(Request::Fetch {
            token: self.tokens,
            track: track.id.clone(),
            fallback: track.library_id.clone(),
            original,
            spatial: false,
            next,
        });
        Asked(self.tokens)
    }

    /// Rest the pointer on the song `title`: it is made ready, in case it is played.
    pub fn point_at(&mut self, service: Service, title: &str) -> Asked {
        let track = self.shown(service, title);
        self.tokens += 1;
        self.ask(Request::Warm {
            token: self.tokens,
            track: track.id,
            fallback: track.library_id,
            original: false,
            spatial: false,
        });
        Asked(self.tokens)
    }

    /// Ask for the song `title` ahead: it is the next to play.
    pub fn line_up(&mut self, service: Service, title: &str) -> Asked {
        let track = self.shown(service, title);
        self.start_as(&track, false, true)
    }

    /// Play the song the pointer rests on, or the one asked for ahead.
    pub fn play_pointed(&mut self, song: Asked) {
        self.ask(Request::Play(song.0));
    }

    /// What a song asked for brought.
    pub fn hear(&mut self, song: Asked) -> Heard {
        self.until("the song to play", |w| w.heard.contains_key(&song.0));
        self.window.heard.remove(&song.0).expect("just seen")
    }

    /// Whether a song asked for has brought anything, as far as the window knows.
    pub fn heard_of(&mut self, song: Asked) -> bool {
        self.settle();
        self.window.heard.contains_key(&song.0)
    }

    /// Download songs of `service`'s library.
    pub fn download(&mut self, service: Service, titles: &[&str]) {
        let tracks = titles.iter().map(|t| self.shown(service, t)).collect();
        self.ask(Request::Download {
            tracks,
            original: false,
        });
    }

    /// Download a song of `service` by its number there, though no list shows it yet.
    pub fn download_number(&mut self, service: Service, id: &str, title: &str) {
        let named = ItemId::new(service, id);
        self.window.names.insert(named, title.to_owned());
        self.ask(Request::Download {
            tracks: vec![track(service, id, title)],
            original: false,
        });
    }

    pub fn remove_download(&mut self, service: Service, title: &str) {
        let track = self.shown(service, title);
        self.ask(Request::RemoveDownloads(vec![track.id]));
    }

    pub fn remove_download_number(&mut self, service: Service, id: &str) {
        self.ask(Request::RemoveDownloads(vec![ItemId::new(service, id)]));
    }

    /// Search every service's catalogue, or `only` one's.
    pub fn search(&mut self, words: &str, only: Option<Service>) -> Search {
        self.search_as(words, false, only)
    }

    /// Search the library.
    pub fn search_library(&mut self, words: &str) -> Search {
        self.search_as(words, true, None)
    }

    fn search_as(&mut self, words: &str, library: bool, only: Option<Service>) -> Search {
        let search = Search {
            words: words.to_owned(),
            library,
            only,
        };
        let scope = match library {
            true => SearchScope::Library,
            false => SearchScope::AppleMusic,
        };
        self.ask(Request::Search(scope, only, words.to_owned()));
        search
    }

    /// What a search found, once it has answered.
    pub fn found(&mut self, search: &Search) -> Result<Found, String> {
        self.until("the search's results", |w| {
            w.found.iter().any(|(s, _)| s == search)
        });
        let found = &mut self.window.found;
        let at = found.iter().position(|(s, _)| s == search);
        found.remove(at.expect("just seen")).1
    }

    /// Whether a search has answered, as far as the window knows.
    pub fn has_found(&mut self, search: &Search) -> bool {
        self.now().found.iter().any(|(s, _)| s == search)
    }

    /// Make a playlist of Opium's own, of songs the library shows.
    pub fn make_playlist(&mut self, name: &str, songs: &[(Service, &str)]) {
        let tracks = songs.iter().map(|(s, t)| self.shown(*s, t)).collect();
        self.ask(Request::CreateOpiumPlaylist {
            name: name.to_owned(),
            description: String::new(),
            tracks,
        });
    }

    /// Close Opium, once what the window shows of the services' libraries is kept.
    pub fn close(mut self) {
        self.settle();
        let shown: Vec<String> = [
            ProviderKind::AppleMusic,
            ProviderKind::SoundCloud,
            ProviderKind::Navidrome,
        ]
        .into_iter()
        .flat_map(|s| {
            let playlists = self.window.playlists(s);
            let titles = [self.window.songs(s), playlists].concat();
            titles.into_iter().map(str::to_owned).collect::<Vec<_>>()
        })
        .collect();
        for title in shown {
            self.until_kept(&title);
        }
        self.close_now();
    }

    /// Wait until `title` is kept with what the services gave, to show at the next start.
    ///
    /// # Panics
    ///
    /// After 30 seconds without it.
    pub fn until_kept(&self, title: &str) {
        let deadline = Instant::now() + PATIENCE;
        while !keeps(&self.cache, title) {
            assert!(Instant::now() < deadline, "{title:?} was never kept");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Wait until Apple Music's albums and artists are kept, which name nothing its songs don't.
    ///
    /// # Panics
    ///
    /// After 30 seconds without it.
    pub fn until_apples_lists_are_kept(&self) {
        let deadline = Instant::now() + PATIENCE;
        let kept =
            ["albums.json", "artists.json"].map(|f| self.cache.join("opium/library").join(f));
        while !kept.iter().all(|file| file.exists()) {
            assert!(Instant::now() < deadline, "the lists were never kept");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Close the window as the user does: the process ends a little later, and what was asked last goes on
    /// until then.
    pub fn leave(self) {}

    /// Add the song `title` to the favourites.
    pub fn like(&mut self, service: Service, title: &str) {
        let id = self.shown(service, title).id;
        self.ask(Request::SetFavourite {
            kind: opium_core::model::FavouriteKind::Song,
            id,
            on: true,
        });
    }

    /// Close Opium as it stands, and wait for all of it to end.
    pub fn close_now(self) {
        self.kept.flush();
        let Self {
            backend,
            alive,
            _devices,
            ..
        } = self;
        backend.close();
        drop(_devices);
        let deadline = Instant::now() + PATIENCE;
        while alive.strong_count() > 0 {
            assert!(Instant::now() < deadline, "Opium never ended");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    // What the window shows.

    /// What it shows now, every reply so far taken in.
    pub fn now(&mut self) -> &Window {
        self.take_in();
        &self.window
    }

    /// Wait for the window to show `what`, as `shown` tells it.
    ///
    /// # Panics
    ///
    /// After 30 seconds without it.
    #[track_caller]
    pub fn until(&mut self, what: &str, shown: impl Fn(&Window) -> bool) {
        let deadline = Instant::now() + PATIENCE;
        loop {
            self.take_in();
            if shown(&self.window) {
                return;
            }
            let left = deadline.saturating_duration_since(Instant::now());
            match self.woken.recv_timeout(left) {
                Ok(()) => {}
                Err(RecvTimeoutError::Timeout) => {
                    panic!("the window never showed {what}: {}", self.said())
                }
                Err(RecvTimeoutError::Disconnected) => panic!("Opium ended before {what}"),
            }
        }
    }

    /// Wait until everything asked so far was taken, and what it brought at once is shown. What a service
    /// has yet to answer still comes after.
    pub fn settle(&mut self) {
        self.ask(Request::OpenFiles(Vec::new()));
        let deadline = Instant::now() + PATIENCE;
        loop {
            while let Some(reply) = self.backend.try_recv() {
                if matches!(reply, Reply::Opened(_)) {
                    return;
                }
                self.show(reply);
            }
            let left = deadline.saturating_duration_since(Instant::now());
            self.woken
                .recv_timeout(left)
                .expect("the backend takes what it is asked");
        }
    }

    /// What the window says, for a scenario that fails.
    fn said(&self) -> String {
        let w = &self.window;
        let songs: Vec<_> = w.tracks.keys().map(|s| (s, w.songs(*s))).collect();
        format!(
            "accounts {:?}, songs {songs:?}, messages {:?}, downloads {:?}",
            w.accounts, w.messages, w.downloads
        )
    }

    fn ask(&self, request: Request) {
        self.backend.send(request);
    }

    fn shown(&self, service: Service, title: &str) -> Track {
        self.window
            .track(service, title)
            .cloned()
            .unwrap_or_else(|| panic!("no song {title:?} of {service:?} is shown"))
    }

    fn take_in(&mut self) {
        while let Some(reply) = self.backend.try_recv() {
            self.show(reply);
        }
    }

    /// `reply` taken in as the window takes it (`App` in `app-desktop`).
    fn show(&mut self, reply: Reply) {
        let w = &mut self.window;
        match reply {
            Reply::Connected { storefront } => {
                // At start, the library was asked for already.
                let first = self.started.insert(Service::AppleMusic, true).is_none();
                w.accounts
                    .insert(Service::AppleMusic, Account::Connected(storefront));
                if !first {
                    w.tracks.clear();
                    w.playlists.clear();
                    w.albums.clear();
                    w.artists.clear();
                    w.recent.clear();
                    w.newest.clear();
                    self.ask(Request::Library);
                }
            }
            Reply::NotSignedIn => {
                self.started.insert(Service::AppleMusic, true);
                w.accounts.insert(Service::AppleMusic, Account::SignedOut);
            }
            Reply::CouldntConnect(e) => {
                self.started.insert(Service::AppleMusic, true);
                w.accounts
                    .insert(Service::AppleMusic, Account::OutOfReach(e));
            }
            Reply::SoundCloud(result) => {
                w.accounts.insert(Service::SoundCloud, standing(result));
            }
            Reply::Navidrome(result) => {
                w.accounts.insert(Service::Navidrome, standing(result));
            }
            Reply::SignedIn(result) => w.messages.push(match result {
                Ok(()) => "Signed in to Apple Music".to_owned(),
                Err(e) => format!("Sign-in didn't finish: {e}"),
            }),
            Reply::SignedInSoundCloud(result) => w.messages.push(match result {
                Ok(()) => "Signed in to SoundCloud".to_owned(),
                Err(e) => format!("Sign-in didn't finish: {e}"),
            }),
            Reply::SignedInNavidrome(result) => w.messages.push(match result {
                Ok(()) => "Signed in to Navidrome".to_owned(),
                Err(e) => format!("Navidrome: {e}"),
            }),
            Reply::Failed(e) => w.messages.push(e),
            Reply::Songs {
                provider,
                tracks,
                done,
                whole,
            } => {
                for t in &tracks {
                    w.ever.push(t.title.clone());
                    w.names.insert(t.id.clone(), t.title.clone());
                }
                let shown = w.tracks.entry(provider).or_default();
                if whole {
                    shown.0.clear();
                }
                shown.0.extend(tracks);
                shown.1 = done;
            }
            Reply::Playlists {
                provider,
                playlists,
            } => {
                w.ever.extend(playlists.iter().map(|p| p.name.clone()));
                let named = playlists.into_iter().map(|p| (p.id, p.name)).collect();
                w.playlists.insert(provider, named);
            }
            Reply::LibraryAlbums {
                provider,
                albums,
                done,
                whole,
            } => {
                for a in &albums {
                    w.album_ids
                        .insert((provider, a.title.clone()), a.id.clone());
                }
                let titles = albums.into_iter().map(|a| a.title).collect();
                came(&mut w.albums, provider, titles, done, whole);
            }
            Reply::LibraryArtists {
                provider,
                artists,
                done,
                whole,
            } => {
                let names = artists.into_iter().map(|a| a.name).collect();
                came(&mut w.artists, provider, names, done, whole);
            }
            Reply::RecentlyAdded {
                provider, items, ..
            } => {
                let titles = items.iter().map(title_of).collect();
                w.recent.insert(provider, titles);
            }
            Reply::NewestSongs { provider, ids } => {
                w.newest.insert(provider, ids);
            }
            Reply::PlaylistTracks {
                id,
                result,
                done,
                whole,
            } => match result {
                Ok(tracks) => {
                    let titles = tracks.into_iter().map(|t| t.title);
                    let page = w.pages.entry(id).or_insert_with(|| Ok(List::default()));
                    match page {
                        Ok(list) if !whole => {
                            list.items.extend(titles);
                            list.complete = done;
                        }
                        _ => {
                            *page = Ok(List {
                                items: titles.collect(),
                                complete: done,
                            });
                        }
                    }
                }
                Err(e) => drop(w.pages.insert(id, Err(e))),
            },
            Reply::Album { id, result } => {
                let page = result.map(|page| List {
                    items: page.1.into_iter().map(|t| t.title).collect(),
                    complete: true,
                });
                w.pages.insert(id, page);
            }
            Reply::Files(files) => w.files = files,
            Reply::Fetched { token, result } => {
                w.heard.insert(token, result.and_then(listen));
            }
            Reply::Downloads(kept) => {
                for song in &kept {
                    let track = &song.track;
                    w.names.insert(track.id.clone(), track.title.clone());
                    w.downloads
                        .insert(track.title.clone(), standing_of(song.standing));
                }
                w.kept = kept.into_iter().map(|k| k.track.title).collect();
            }
            Reply::Download { id, state } => {
                let title = w.names.get(&id).cloned().unwrap_or_else(|| id.id.clone());
                let state = match state {
                    Downloading::Queued => Download::Waiting,
                    Downloading::Coming(_) => Download::Coming,
                    Downloading::Kept(standing) => standing_of(standing),
                    Downloading::Failed(e) => Download::Failed(e),
                    Downloading::Gone => {
                        w.downloads.remove(&title);
                        w.kept.retain(|t| *t != title);
                        return;
                    }
                };
                w.downloads.insert(title, state);
            }
            Reply::Search {
                scope,
                source,
                query,
                result,
            } => {
                let search = Search {
                    words: query,
                    library: scope == SearchScope::Library,
                    only: source,
                };
                w.found.push((search, result.map(found_in)));
            }
            // What no scenario looks at.
            _ => {}
        }
    }
}

/// A song asked to play.
#[derive(Debug, Clone, Copy)]
pub struct Asked(u64);

/// A song known by its number in `service` alone, as a playlist from another device names it.
fn track(service: Service, id: &str, title: &str) -> Track {
    Track {
        id: ItemId::new(service, id),
        title: title.to_owned(),
        artists: Vec::new(),
        album: None,
        album_id: None,
        duration: None,
        track_number: None,
        disc_number: None,
        artwork: None,
        explicit: false,
        quality: None,
        in_library: false,
        library_id: None,
    }
}

fn standing(result: Result<Option<String>, String>) -> Account {
    match result {
        Ok(Some(name)) => Account::Connected(name),
        Ok(None) => Account::SignedOut,
        Err(e) => Account::OutOfReach(e),
    }
}

fn standing_of(standing: downloads::store::Standing) -> Download {
    match standing {
        downloads::store::Standing::Expired => Download::Expired,
        _ => Download::Kept,
    }
}

fn came(
    lists: &mut HashMap<Service, List>,
    service: Service,
    items: Vec<String>,
    complete: bool,
    whole: bool,
) {
    let list = lists.entry(service).or_default();
    if whole {
        list.items.clear();
    }
    list.items.extend(items);
    list.complete = complete;
}

fn title_of(item: &opium_core::model::Collection) -> String {
    use opium_core::model::Collection;
    match item {
        Collection::Album(a) => a.title.clone(),
        Collection::Playlist(p) => p.name.clone(),
        Collection::Station(s) => s.name.clone(),
    }
}

fn found_in(results: SearchResults) -> Found {
    Found {
        songs: results
            .tracks
            .into_iter()
            .map(|t| (t.title, t.id.provider))
            .collect(),
    }
}

/// All that a player would read of `song`.
fn listen(song: Playable) -> Heard {
    let mut heard = Vec::new();
    let read = match song {
        Playable::Track { mut stream, .. } => stream.read_to_end(&mut heard),
        Playable::SoundCloud(mut audio) => audio.reader.read_to_end(&mut heard),
        Playable::Navidrome(mut audio) => audio.reader.read_to_end(&mut heard),
        Playable::Local(mut audio) => audio.file.read_to_end(&mut heard),
        Playable::Stored(mut song) => song.reader.read_to_end(&mut heard),
        Playable::Live(_) => panic!("a live station has no end to hear"),
    };
    read.map_err(|e| e.to_string())?;
    Ok(heard)
}
