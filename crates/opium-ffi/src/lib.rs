//! The Rust core as the Android app sees it, through UniFFI: Kotlin calls
//! these as suspending functions and objects.

use std::path::Path;
use std::sync::{Arc, RwLock};

use apple_music::{AppleMusic, Protected};
use navidrome::Navidrome;
use opium_core::Provider;
use opium_core::files::{Mode, write_whole};
use opium_core::kept;
use opium_core::model::{
    Album, AlbumExtras, Artist, ArtistDetail, Collection, Cursor, FavouriteKind, ItemId, Lyrics,
    Playlist, ProviderKind, SearchResults, Shelf, SongLinks, Track,
};
use services::Services;

uniffi::setup_scaffolding!();

mod downloading;
mod lists;

/// A music file of the phone, as its media index tells of it.
#[derive(uniffi::Record)]
pub struct LocalFile {
    /// Its address in the index: the song's id.
    pub uri: String,
    pub size: u64,
    /// When it last changed, and joined the library, in seconds.
    pub modified: u64,
    pub added: u64,
    pub title: String,
    pub artists: Vec<String>,
    pub album_artist: Option<String>,
    pub album: Option<String>,
    pub track: Option<u32>,
    pub disc: Option<u32>,
    pub year: Option<u16>,
    pub genre: Option<String>,
    pub duration_ms: u64,
    /// `audio/flac`…
    pub mime: String,
    pub bitrate_kbps: Option<u32>,
    /// As Android's index reads them, when it does.
    pub sample_rate: Option<u32>,
    pub bit_depth: Option<u8>,
    /// Its cover's address.
    pub cover: Option<String>,
}

impl From<LocalFile> for local::Entry {
    fn from(f: LocalFile) -> Self {
        use opium_core::model::Codec;
        let codec = match f.mime.as_str() {
            "audio/flac" | "audio/x-flac" => Codec::Flac,
            "audio/mpeg" | "audio/mp3" => Codec::Mp3,
            "audio/wav" | "audio/x-wav" | "audio/aiff" | "audio/x-aiff" => Codec::Wav,
            "audio/ogg" | "audio/vorbis" | "application/ogg" => Codec::Vorbis,
            "audio/opus" => Codec::Opus,
            // Apple Lossless has the same type as AAC: told by its rate, or
            // a depth no AAC has.
            "audio/mp4" | "audio/x-m4a" | "audio/m4a" | "audio/aac" | "audio/mp4a-latm"
                if f.bitrate_kbps.is_some_and(|k| k > 500)
                    || f.bit_depth.is_some_and(|b| b > 16) =>
            {
                Codec::Alac
            }
            "audio/mp4" | "audio/x-m4a" | "audio/m4a" | "audio/aac" | "audio/mp4a-latm" => {
                Codec::Aac
            }
            other => Codec::Other(other.to_owned()),
        };
        local::Entry {
            path: f.uri,
            size: f.size,
            modified: f.modified,
            added: f.added,
            title: f.title,
            artists: f.artists,
            album_artist: f.album_artist,
            album: f.album,
            track: f.track,
            disc: f.disc,
            year: f.year,
            genre: f.genre,
            duration_ms: f.duration_ms,
            codec,
            sample_rate: f.sample_rate,
            bit_depth: f.bit_depth,
            bitrate: f.bitrate_kbps,
            cover: f.cover,
        }
    }
}

/// Why something couldn't be done: the kinds of [`opium_core::Error`], one variant each, and
/// what only the app can meet.
///
/// Each kind holds its text as `reason` and nothing else: Kotlin's exceptions make their message
/// of their fields, names included, and the screens show it
/// ([ADR-0092](../../../docs/adr/0092-the-errors-kinds.md)). Not `message`: Kotlin's exceptions
/// have one of their own.
#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum OpiumError {
    /// The session lapsed, or there is none.
    #[error("not signed in")]
    NotSignedIn,
    /// The service wasn't reached.
    #[error("{reason}")]
    Network { reason: String },
    /// The service can't answer now.
    #[error("{reason}")]
    Unavailable { reason: String },
    /// The service asks for fewer requests.
    #[error("{reason}")]
    RateLimited { reason: String },
    /// It isn't there, or no longer.
    #[error("{reason}")]
    NotFound { reason: String },
    /// The service won't do it for this account, or takes Opium for a robot.
    #[error("{reason}")]
    Refused { reason: String },
    /// It plays only with a subscription the account doesn't have.
    #[error("{reason}")]
    SubscriptionNeeded { reason: String },
    /// It doesn't play in the user's country.
    #[error("{reason}")]
    NotInCountry { reason: String },
    /// The service doesn't do this.
    #[error("{reason}")]
    NotOffered { reason: String },
    /// It comes encrypted, with nothing in the core to open it.
    #[error("{reason}")]
    Encrypted { reason: String },
    /// The service's answer isn't understood.
    #[error("{reason}")]
    Protocol { reason: String },
    /// The sound couldn't be made ready.
    #[error("{reason}")]
    Playback { reason: String },
    /// Something else, of the app's own.
    #[error("{reason}")]
    Failed { reason: String },
    /// Navidrome wants the password again for this change (its own API's
    /// session ended, or there was none): see `navidrome_open_session`.
    #[error("Navidrome needs your password")]
    PasswordNeeded,
    /// The service was signed out of while this ran: what it got is not
    /// used (ADR-0058).
    #[error("signed out of the service meanwhile")]
    SignedOut,
}

/// Run `work` on the runtime's threads (several: see `async-compat` in the
/// manifest). A future runs where it is polled,
/// and Kotlin polls where it waits, often Android's main thread: the TLS
/// (whose certificate check may go to the network) and the parsing belong
/// elsewhere.
async fn off<T: Send + 'static>(
    work: impl std::future::Future<Output = Result<T, OpiumError>> + Send + 'static,
) -> Result<T, OpiumError> {
    tokio::spawn(work).await.map_err(|e| OpiumError::Failed {
        reason: e.to_string(),
    })?
}

/// A service's failure on its way to the app: said in the log, with its kind.
impl From<opium_core::Error> for OpiumError {
    fn from(e: opium_core::Error) -> Self {
        tracing::warn!("{}: {e}", e.kind());
        Self::of(e)
    }
}

/// As the conversion above, for a connect to `service`, which the error may not name.
fn unconnected(service: &str) -> impl FnOnce(opium_core::Error) -> OpiumError {
    move |e| {
        tracing::warn!("{service}: {}: {e}", e.kind());
        OpiumError::of(e)
    }
}

impl OpiumError {
    /// `e` as the app gets it: its kind and its text.
    fn of(e: opium_core::Error) -> Self {
        use opium_core::Error;
        let reason = e.to_string();
        match e {
            Error::NotSignedIn => Self::NotSignedIn,
            Error::Network(_) => Self::Network { reason },
            Error::Unavailable(_) => Self::Unavailable { reason },
            Error::RateLimited(_) => Self::RateLimited { reason },
            Error::NotFound(_) => Self::NotFound { reason },
            Error::Refused(_) => Self::Refused { reason },
            Error::SubscriptionNeeded(_) => Self::SubscriptionNeeded { reason },
            Error::NotInCountry(_) => Self::NotInCountry { reason },
            Error::NotOffered(_) => Self::NotOffered { reason },
            Error::Encrypted(_) => Self::Encrypted { reason },
            Error::Protocol(_) => Self::Protocol { reason },
            Error::Playback(_) => Self::Playback { reason },
        }
    }
}

/// Keep the log in `dir`, its first line naming `system`, what the phone is and runs
/// ([ADR-0093](../../../docs/adr/0093-the-log.md)). The app calls it once, before anything else of
/// the core's.
#[uniffi::export]
pub fn start_log(dir: String, system: String) {
    logging::start(Some(Path::new(&dir)), false, &system);
}

/// Say `line` in the log: what went wrong in the app's own half. No secret goes in it.
#[uniffi::export]
pub fn log_warning(line: String) {
    tracing::warn!("{line}");
}

/// Write the whole log in the file `to`, in place of the last one, for the user to share.
///
/// # Errors
///
/// The log isn't kept, can't be read, or `to` can't be written.
#[uniffi::export]
pub fn save_log(to: String) -> Result<(), OpiumError> {
    logging::whole()
        .and_then(|log| write_whole(Path::new(&to), &log, Mode::Private))
        .map_err(|e| OpiumError::Failed {
            reason: e.to_string(),
        })
}

/// A page of a list, and where the next one starts (`None` at the end).
#[derive(uniffi::Record)]
pub struct TrackPage {
    pub items: Vec<Track>,
    pub next: Option<String>,
}

#[derive(uniffi::Record)]
pub struct AlbumPage {
    pub items: Vec<Album>,
    pub next: Option<String>,
}

#[derive(uniffi::Record)]
pub struct ArtistPage {
    pub items: Vec<Artist>,
    pub next: Option<String>,
}

#[derive(uniffi::Record)]
pub struct PlaylistPage {
    pub items: Vec<Playlist>,
    pub next: Option<String>,
}

#[derive(uniffi::Record)]
pub struct CollectionPage {
    pub items: Vec<Collection>,
    pub next: Option<String>,
}

/// An album and its songs.
#[derive(uniffi::Record)]
pub struct AlbumDetail {
    pub album: Album,
    pub tracks: Vec<Track>,
}

#[derive(Debug, Clone, Copy, uniffi::Enum)]
pub enum SearchScope {
    /// Apple Music's and SoundCloud's catalogues, and the server.
    Catalog,
    /// The library: Apple Music's, and the server.
    Library,
}

/// The lyrics sites, in the order they are asked.
#[derive(Debug, Clone, Copy, uniffi::Enum)]
pub enum LyricsSite {
    Lrclib,
    NetEase,
    KuGou,
}

impl From<LyricsSite> for lyrics::Source {
    fn from(site: LyricsSite) -> Self {
        match site {
            LyricsSite::Lrclib => lyrics::Source::Lrclib,
            LyricsSite::NetEase => lyrics::Source::NetEase,
            LyricsSite::KuGou => lyrics::Source::KuGou,
        }
    }
}

fn cursor(next: Option<String>) -> Option<Cursor> {
    next.map(Cursor)
}

fn next(page_next: Option<Cursor>) -> Option<String> {
    page_next.map(|c| c.0)
}

/// The services the app is signed in to, as one: what Kotlin asks of the
/// core goes through here.
#[derive(uniffi::Object)]
pub struct Session {
    services: RwLock<Services>,
    /// Each service's sign-outs, which make every effect of work started
    /// before one of them void (ADR-0058).
    sign_outs: services::SignOuts,
    finder: lyrics::Finder,
    /// Opium's own playlists, kept with the other devices: see [`Session::own`].
    own: Arc<RwLock<Option<Arc<Connect>>>>,
    /// Where the app keeps its own: see [`Session::keep_in`].
    dir: RwLock<Option<std::path::PathBuf>>,
}

impl Session {
    fn services(&self) -> Services {
        self.services
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    fn update(&self, change: impl FnOnce(&mut Services)) {
        change(&mut self.services.write().unwrap_or_else(|e| e.into_inner()));
    }

    /// The fence of work started when `kind` had been signed out of
    /// `sign_outs` times.
    fn fence_since(&self, kind: ProviderKind, sign_outs: u64) -> services::Fence {
        self.sign_outs.fence_since(kind, sign_outs)
    }

    /// `change` made to the services unless `fence` fell: a service
    /// connected for a sign-in signed out of since is never put back.
    fn install(
        &self,
        fence: &services::Fence,
        change: impl FnOnce(&mut Services),
    ) -> Result<(), OpiumError> {
        fence
            .unless_signed_out(|| self.update(change))
            .ok_or(OpiumError::SignedOut)
    }

    fn provider(&self, kind: ProviderKind) -> Result<Arc<dyn Provider>, OpiumError> {
        self.services()
            .provider(kind)
            .ok_or_else(|| OpiumError::Failed {
                reason: format!("{kind:?} isn't connected"),
            })
    }

    async fn service_lyrics(&self, track: &Track) -> Option<Lyrics> {
        let provider = self.services().of(&track.id)?;
        provider.lyrics(&track.id).await.ok().flatten()
    }

    async fn site_lyrics(&self, track: &Track, sites: &[LyricsSite]) -> Option<Lyrics> {
        let query = lyrics::Query {
            title: track.title.clone(),
            artist: services::first_artist(&track.artists),
            album: track.album.clone(),
            duration: track.duration,
        };
        let sources: Vec<lyrics::Source> = sites.iter().map(|&s| s.into()).collect();
        self.finder.find(&query, &sources).await.map(|(l, _)| l)
    }

    fn connect(&self) -> Result<Arc<Connect>, OpiumError> {
        self.own
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
            .ok_or_else(|| OpiumError::Failed {
                reason: "Opium's playlists aren't there yet".into(),
            })
    }

    fn own_playlist(&self, id: &ItemId) -> Result<synced::Playlist, OpiumError> {
        self.connect()?
            .1
            .playlist(&id.id)
            .ok_or_else(|| OpiumError::Failed {
                reason: "This playlist was deleted".into(),
            })
    }

    fn apple(&self) -> Result<Arc<AppleMusic>, OpiumError> {
        self.services().apple.ok_or_else(|| OpiumError::Failed {
            reason: "Apple Music isn't connected".into(),
        })
    }
}

#[uniffi::export(async_runtime = "tokio")]
impl Session {
    #[uniffi::constructor]
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            services: RwLock::default(),
            sign_outs: services::SignOuts::default(),
            finder: lyrics::Finder::new(),
            own: Arc::default(),
            dir: RwLock::default(),
        })
    }

    /// Keep in `dir` what the services' sign-ins need kept: when Apple's
    /// newest songs were first seen, for Recently Added.
    ///
    /// The app calls it once, as it starts, with its files folder: first,
    /// nothing being written there yet, the partial files a crash left are
    /// removed from `dir`, from its folder of the library's lists
    /// (`library`) and from that of the playlists' covers
    /// ([`opium_core::files::sweep_partials`]).
    ///
    /// # Errors
    ///
    /// A newer Opium wrote one of the app's files, at a version this one
    /// doesn't read: nothing was changed, and the app must stop there,
    /// before it writes anything ([ADR-0087]).
    ///
    /// [ADR-0087]: ../../../docs/adr/0087-the-files-formats-and-versions.md
    pub fn keep_in(&self, dir: String) -> Result<(), OpiumError> {
        let dir = std::path::PathBuf::from(dir);
        lists::refuse_newer(&dir).map_err(|newer| {
            tracing::error!("Opium can't start: {newer}");
            OpiumError::Failed {
                reason: newer.to_string(),
            }
        })?;
        for folder in [
            dir.join(KEPT_LISTS),
            dir.join(synced::COVERS_FOLDER),
            dir.clone(),
        ] {
            opium_core::files::sweep_partials(&folder);
        }
        *self.dir.write().unwrap_or_else(|e| e.into_inner()) = Some(dir);
        Ok(())
    }

    /// Opium's own playlists, as `connect` keeps them, answered with the
    /// services' as `ProviderKind::Opium`.
    pub fn own(&self, connect: Arc<Connect>) {
        *self.own.write().unwrap_or_else(|e| e.into_inner()) = Some(connect);
    }

    /// Sign in to Apple Music with the `media-user-token` its sign-in page
    /// left; its storefront, as `fr`. `sign_outs`: Apple's, as
    /// [`Session::sign_outs`] said when the sign-in began; one since, and
    /// nothing is used ([`OpiumError::SignedOut`]).
    pub async fn connect_apple(
        self: Arc<Self>,
        user_token: String,
        sign_outs: u64,
    ) -> Result<String, OpiumError> {
        let fence = self.fence_since(ProviderKind::AppleMusic, sign_outs);
        off(async move {
            let connected = AppleMusic::connect(&user_token).await;
            let apple = Arc::new(connected.map_err(unconnected("Apple Music"))?);
            if let Some(dir) = self.dir.read().unwrap_or_else(|e| e.into_inner()).clone() {
                apple.keep_seen_in(
                    dir.join(apple_music::seen::FORMAT.file),
                    Some(Arc::new(SeenShared(self.own.clone()))),
                );
            }
            let storefront = apple.storefront().to_owned();
            let warming = apple.clone();
            self.install(&fence, |s| s.apple = Some(apple))?;
            tracing::info!("Apple Music: connected, storefront {storefront}");
            tokio::spawn(async move { warming.warm().await });
            Ok(storefront)
        })
        .await
    }

    /// Where to fetch the cover at `url` from: signed, if it is the
    /// server's (kept and shown, its address carries no sign-in).
    pub fn signed_cover(&self, url: String) -> String {
        self.services()
            .navidrome
            .and_then(|nd| nd.sign(&url))
            .unwrap_or(url)
    }

    /// What the app keeps to sign in to a Navidrome server again: the
    /// address, the user and a salted token, never the password, as JSON.
    pub fn navidrome_credentials(
        &self,
        url: String,
        user: String,
        password: String,
    ) -> Result<String, OpiumError> {
        let credentials = navidrome::Credentials::new(&url, &user, &password)?;
        drop(password);
        serde_json::to_string(&credentials).map_err(|e| OpiumError::Failed {
            reason: e.to_string(),
        })
    }

    /// Sign in to the server with what `navidrome_credentials` made; the
    /// user's name. `sign_outs` as for [`Session::connect_apple`].
    pub async fn connect_navidrome(
        self: Arc<Self>,
        credentials: String,
        sign_outs: u64,
    ) -> Result<String, OpiumError> {
        let fence = self.fence_since(ProviderKind::Navidrome, sign_outs);
        off(async move {
            let credentials: navidrome::Credentials =
                serde_json::from_str(&credentials).map_err(|e| OpiumError::Failed {
                    reason: e.to_string(),
                })?;
            let connected = Navidrome::connect(credentials).await;
            let server = Arc::new(connected.map_err(unconnected("Navidrome"))?);
            let user = server.user().to_owned();
            self.install(&fence, |s| s.navidrome = Some(server))?;
            tracing::info!("Navidrome: connected");
            Ok(user)
        })
        .await
    }

    /// Sign in to SoundCloud with the web player's tokens; the user's name.
    /// `keeper` is told the tokens each time they are renewed, under the
    /// sign-outs' lock and never once this sign-in is signed out of; `browser`
    /// sends the changes, which SoundCloud turns away from any other client.
    /// `sign_outs` as for [`Session::connect_apple`].
    pub async fn connect_soundcloud(
        self: Arc<Self>,
        oauth: String,
        refresh: Option<String>,
        keeper: Arc<dyn TokenKeeper>,
        browser: Arc<dyn SoundCloudBrowser>,
        sign_outs: u64,
    ) -> Result<String, OpiumError> {
        let fence = self.fence_since(ProviderKind::SoundCloud, sign_outs);
        off(async move {
            let keeping = fence.clone();
            let on_tokens: soundcloud::OnTokens = Box::new(move |t: &soundcloud::Tokens| {
                keeping.unless_signed_out(|| keeper.keep(t.oauth.clone(), t.refresh.clone()));
            });
            let tokens = soundcloud::Tokens { oauth, refresh };
            let browser: Arc<dyn soundcloud::Browser> = Arc::new(ForeignBrowser(browser));
            let connected = soundcloud::SoundCloud::connect(tokens, on_tokens, Some(browser)).await;
            let sc = Arc::new(connected.map_err(unconnected("SoundCloud"))?);
            let user = sc.username().to_owned();
            self.install(&fence, |s| s.soundcloud = Some(sc))?;
            tracing::info!("SoundCloud: connected");
            Ok(user)
        })
        .await
    }

    /// Where a SoundCloud track plays from: the uploader's file when
    /// `original` and they allow it, else the best stream.
    pub async fn soundcloud_stream(
        self: Arc<Self>,
        track: ItemId,
        original: bool,
    ) -> Result<Arc<SoundCloudStream>, OpiumError> {
        off(async move {
            let sc = self
                .services()
                .soundcloud
                .ok_or_else(|| OpiumError::Failed {
                    reason: "SoundCloud isn't connected".into(),
                })?;
            let playable = sc.playable(&track, original).await?;
            Ok(Arc::new(SoundCloudStream { sc, playable }))
        })
        .await
    }

    /// Where a Navidrome song's file streams from, as it is on the server.
    /// Signed with the account's token: never shown or logged.
    pub fn navidrome_stream_url(&self, track: ItemId) -> Result<String, OpiumError> {
        let server = self
            .services()
            .navidrome
            .ok_or_else(|| OpiumError::Failed {
                reason: "Navidrome isn't connected".into(),
            })?;
        Ok(server.stream_url(&track))
    }

    /// The phone's music files, as its media index has them in the folders
    /// chosen: the library's files from now on; none, no files.
    pub fn set_local_files(&self, files: Vec<LocalFile>) {
        let files: Vec<local::Entry> = files.into_iter().map(Into::into).collect();
        self.update(|s| {
            s.local = (!files.is_empty()).then(|| Arc::new(local::Local::from_entries(files)))
        });
    }

    /// How many times `kind` was signed out of so far: what work notes as it
    /// starts, and passes back to have its effects checked
    /// ([`Session::while_signed_in`], the `connect_` functions).
    pub fn sign_outs(&self, kind: ProviderKind) -> u64 {
        self.sign_outs.count(kind)
    }

    /// Sign out of `kind`: counted, so that nothing started before takes
    /// effect after ([ADR-0058](../../../docs/adr/0058-sign-outs-made-final-by-one-count-per-service.md)),
    /// and the service no longer used, at once. The app deletes its sign-in
    /// after.
    pub fn sign_out(&self, kind: ProviderKind) {
        // At one instant: no work sees the service still there once counted.
        self.sign_outs.sign_out_and(kind, || self.disconnect(kind));
    }

    /// `write` run, under the sign-outs' lock, unless `kind` was signed out
    /// of since its count was `sign_outs`: whether it ran. For what the app
    /// keeps of a sign-in (the vault, the library's lists), so that a
    /// sign-out never falls between the check and the write. `write` must
    /// not call the session: it would wait on itself.
    pub fn while_signed_in(
        &self,
        kind: ProviderKind,
        sign_outs: u64,
        write: Arc<dyn SignedInWrite>,
    ) -> bool {
        self.fence_since(kind, sign_outs)
            .unless_signed_out(|| write.write())
            .is_some()
    }

    /// Stop using a service; its sign-in stays where the app keeps it.
    pub fn disconnect(&self, kind: ProviderKind) {
        self.update(|s| match kind {
            ProviderKind::AppleMusic => s.apple = None,
            ProviderKind::SoundCloud => s.soundcloud = None,
            ProviderKind::Navidrome => s.navidrome = None,
            ProviderKind::Local => s.local = None,
            ProviderKind::Opium => {}
        });
    }

    /// Every connected service's results, each song and album once; or
    /// `only` that service's, all of them.
    pub async fn search(
        self: Arc<Self>,
        scope: SearchScope,
        query: String,
        only: Option<ProviderKind>,
    ) -> Result<SearchResults, OpiumError> {
        off(async move {
            let scope = match scope {
                SearchScope::Catalog => services::Scope::Catalog,
                SearchScope::Library => services::Scope::Library,
            };
            self.services()
                .search(scope, &query, only)
                .await
                .map_err(|reason| OpiumError::Failed { reason })
        })
        .await
    }

    /// Every Apple Music library song at once: its pages are asked for many
    /// at a time, where one after another takes half a minute.
    pub async fn apple_library_tracks(self: Arc<Self>) -> Result<Vec<Track>, OpiumError> {
        off(async move {
            let mut all = Vec::new();
            self.apple()?
                .each_library_track(|page, _| all.extend(page))
                .await?;
            Ok(all)
        })
        .await
    }

    /// Every Apple Music library song at once, the latest added first.
    pub async fn apple_library_tracks_newest(self: Arc<Self>) -> Result<Vec<Track>, OpiumError> {
        off(async move {
            let mut all = Vec::new();
            self.apple()?
                .each_newest_library_track(|page, _| all.extend(page))
                .await?;
            Ok(all)
        })
        .await
    }

    /// Every Apple Music library album at once, as [`Self::apple_library_tracks`].
    pub async fn apple_library_albums(self: Arc<Self>) -> Result<Vec<Album>, OpiumError> {
        off(async move {
            let mut all = Vec::new();
            self.apple()?
                .each_library_album(|page, _| all.extend(page))
                .await?;
            Ok(all)
        })
        .await
    }

    /// Every Apple Music library artist at once, as [`Self::apple_library_tracks`].
    pub async fn apple_library_artists(self: Arc<Self>) -> Result<Vec<Artist>, OpiumError> {
        off(async move {
            let mut all = Vec::new();
            self.apple()?
                .each_library_artist(|page, _| all.extend(page))
                .await?;
            Ok(all)
        })
        .await
    }

    pub async fn library_tracks(
        self: Arc<Self>,
        kind: ProviderKind,
        page: Option<String>,
    ) -> Result<TrackPage, OpiumError> {
        off(async move {
            let page = self
                .provider(kind)?
                .library_tracks(cursor(page).as_ref())
                .await?;
            Ok(TrackPage {
                items: page.items,
                next: next(page.next),
            })
        })
        .await
    }

    /// The saved songs, the latest added first.
    pub async fn library_tracks_newest(
        self: Arc<Self>,
        kind: ProviderKind,
        page: Option<String>,
    ) -> Result<TrackPage, OpiumError> {
        off(async move {
            let page = self
                .provider(kind)?
                .library_tracks_newest(cursor(page).as_ref())
                .await?;
            Ok(TrackPage {
                items: page.items,
                next: next(page.next),
            })
        })
        .await
    }

    pub async fn library_albums(
        self: Arc<Self>,
        kind: ProviderKind,
        page: Option<String>,
    ) -> Result<AlbumPage, OpiumError> {
        off(async move {
            let page = self
                .provider(kind)?
                .library_albums(cursor(page).as_ref())
                .await?;
            Ok(AlbumPage {
                items: page.items,
                next: next(page.next),
            })
        })
        .await
    }

    pub async fn library_artists(
        self: Arc<Self>,
        kind: ProviderKind,
        page: Option<String>,
    ) -> Result<ArtistPage, OpiumError> {
        off(async move {
            let page = self
                .provider(kind)?
                .library_artists(cursor(page).as_ref())
                .await?;
            Ok(ArtistPage {
                items: page.items,
                next: next(page.next),
            })
        })
        .await
    }

    pub async fn library_playlists(
        self: Arc<Self>,
        kind: ProviderKind,
        page: Option<String>,
    ) -> Result<PlaylistPage, OpiumError> {
        // Off the caller's thread: they may still be on their way from disk.
        if kind == ProviderKind::Opium {
            return off(async move {
                Ok(PlaylistPage {
                    items: self
                        .connect()?
                        .1
                        .playlists()
                        .iter()
                        .map(synced::Playlist::model)
                        .collect(),
                    next: None,
                })
            })
            .await;
        }
        off(async move {
            let page = self
                .provider(kind)?
                .library_playlists(cursor(page).as_ref())
                .await?;
            Ok(PlaylistPage {
                items: page.items,
                next: next(page.next),
            })
        })
        .await
    }

    pub async fn recently_added(
        self: Arc<Self>,
        kind: ProviderKind,
        page: Option<String>,
    ) -> Result<CollectionPage, OpiumError> {
        off(async move {
            let page = self
                .provider(kind)?
                .recently_added(cursor(page).as_ref())
                .await?;
            Ok(CollectionPage {
                items: page.items,
                next: next(page.next),
            })
        })
        .await
    }

    pub async fn album(self: Arc<Self>, id: ItemId) -> Result<AlbumDetail, OpiumError> {
        off(async move {
            let provider = self.provider(id.provider)?;
            let (album, tracks) =
                tokio::try_join!(provider.album(&id), provider.album_tracks(&id))?;
            Ok(AlbumDetail { album, tracks })
        })
        .await
    }

    /// The album's animated cover, without its songs: Now Playing's
    /// background.
    pub async fn album_motion(self: Arc<Self>, id: ItemId) -> Result<Option<String>, OpiumError> {
        off(async move { Ok(self.provider(id.provider)?.album(&id).await?.motion) }).await
    }

    pub async fn artist(self: Arc<Self>, id: ItemId) -> Result<ArtistDetail, OpiumError> {
        off(async move { Ok(self.provider(id.provider)?.artist(&id).await?) }).await
    }

    pub async fn playlist_tracks(
        self: Arc<Self>,
        id: ItemId,
        page: Option<String>,
    ) -> Result<TrackPage, OpiumError> {
        if id.provider == ProviderKind::Opium {
            return off(async move {
                Ok(TrackPage {
                    items: self.own_playlist(&id)?.tracks(),
                    next: None,
                })
            })
            .await;
        }
        off(async move {
            let page = self
                .provider(id.provider)?
                .playlist_tracks(&id, cursor(page).as_ref())
                .await?;
            Ok(TrackPage {
                items: page.items,
                next: next(page.next),
            })
        })
        .await
    }

    /// Add to the favourites, or take out. `id` names the catalog item.
    pub async fn set_favourite(
        self: Arc<Self>,
        kind: FavouriteKind,
        id: ItemId,
        on: bool,
    ) -> Result<(), OpiumError> {
        off(async move {
            Ok(self
                .provider(id.provider)?
                .set_favourite(kind, &id, on)
                .await?)
        })
        .await
    }

    /// Whether `id` is a favourite, when the service can say.
    pub async fn is_favourite(
        self: Arc<Self>,
        kind: FavouriteKind,
        id: ItemId,
    ) -> Result<Option<bool>, OpiumError> {
        off(async move { Ok(self.provider(id.provider)?.is_favourite(kind, &id).await?) }).await
    }

    /// Ask for less like `id`, or take that back. `id` names the catalog item.
    pub async fn suggest_less(
        self: Arc<Self>,
        kind: FavouriteKind,
        id: ItemId,
        on: bool,
    ) -> Result<(), OpiumError> {
        off(async move {
            Ok(self
                .provider(id.provider)?
                .suggest_less(kind, &id, on)
                .await?)
        })
        .await
    }

    /// Whether less like `id` was asked for, when the service can say.
    pub async fn suggests_less(
        self: Arc<Self>,
        kind: FavouriteKind,
        id: ItemId,
    ) -> Result<Option<bool>, OpiumError> {
        off(async move { Ok(self.provider(id.provider)?.suggests_less(kind, &id).await?) }).await
    }

    /// The page of `id` on its service's website, to share.
    pub async fn share_link(
        self: Arc<Self>,
        kind: FavouriteKind,
        id: ItemId,
    ) -> Result<Option<String>, OpiumError> {
        off(async move { Ok(self.provider(id.provider)?.share_link(kind, &id).await?) }).await
    }

    pub async fn add_to_library(
        self: Arc<Self>,
        kind: FavouriteKind,
        id: ItemId,
    ) -> Result<(), OpiumError> {
        off(async move {
            Ok(self
                .provider(id.provider)?
                .add_to_library(kind, &id)
                .await?)
        })
        .await
    }

    /// Take a song out of the library, by its library id.
    pub async fn remove_from_library(
        self: Arc<Self>,
        library_id: ItemId,
    ) -> Result<(), OpiumError> {
        off(async move {
            Ok(self
                .provider(library_id.provider)?
                .remove_from_library(&library_id)
                .await?)
        })
        .await
    }

    pub async fn create_playlist(
        self: Arc<Self>,
        kind: ProviderKind,
        name: String,
        description: String,
        tracks: Vec<Track>,
    ) -> Result<Playlist, OpiumError> {
        if kind == ProviderKind::Opium {
            // Off the caller's thread as the reads are: it waits on the
            // playlists being read from disk, and writes the cover.
            return off(async move {
                let own = self.connect()?;
                let (id, change) = own.1.create_playlist(name, description, tracks);
                own.changed(change);
                Ok(self
                    .own_playlist(&ItemId::new(ProviderKind::Opium, id))?
                    .model())
            })
            .await;
        }
        let tracks: Vec<ItemId> = tracks.into_iter().map(|t| t.id).collect();
        off(async move {
            Ok(self
                .provider(kind)?
                .create_playlist(&name, &description, &tracks)
                .await?)
        })
        .await
    }

    pub async fn edit_playlist(
        self: Arc<Self>,
        playlist: ItemId,
        name: String,
        description: String,
    ) -> Result<(), OpiumError> {
        if playlist.provider == ProviderKind::Opium {
            return off(async move {
                let own = self.connect()?;
                own.changed(own.1.edit_playlist(&playlist.id, name, description));
                Ok(())
            })
            .await;
        }
        off(async move {
            Ok(self
                .provider(playlist.provider)?
                .edit_playlist(&playlist, &name, &description)
                .await?)
        })
        .await
    }

    /// `playlist`'s cover `jpeg` (square, as the app made it), or none for
    /// the one it had: Opium's own, on every device; a Navidrome server's.
    pub async fn set_playlist_cover(
        self: Arc<Self>,
        playlist: ItemId,
        jpeg: Option<Vec<u8>>,
    ) -> Result<(), OpiumError> {
        off(async move {
            match playlist.provider {
                ProviderKind::Opium => {
                    let own = self.connect()?;
                    own.changed(own.1.cover_playlist(&playlist.id, jpeg.as_deref()));
                    Ok(())
                }
                ProviderKind::Navidrome => {
                    let server = self.services().navidrome.ok_or(OpiumError::NotSignedIn)?;
                    if server.set_playlist_cover(&playlist.id, jpeg).await? {
                        Ok(())
                    } else {
                        Err(OpiumError::PasswordNeeded)
                    }
                }
                _ => Err(OpiumError::Failed {
                    reason: "This service's playlists keep their own covers".into(),
                }),
            }
        })
        .await
    }

    /// A session on the Navidrome server's own API, for `password`, kept
    /// with the sign-in (see `navidrome_kept`): whether it was given.
    pub async fn navidrome_open_session(
        self: Arc<Self>,
        password: String,
    ) -> Result<bool, OpiumError> {
        off(async move {
            let server = self.services().navidrome.ok_or(OpiumError::NotSignedIn)?;
            Ok(server.open_session(&password).await?)
        })
        .await
    }

    /// The Navidrome sign-in as it stands now, its session renewed, as
    /// JSON: to keep in place of the last.
    pub fn navidrome_kept(&self) -> Option<String> {
        let server = self.services().navidrome?;
        serde_json::to_string(&server.credentials()).ok()
    }

    pub async fn delete_playlist(self: Arc<Self>, playlist: ItemId) -> Result<(), OpiumError> {
        if playlist.provider == ProviderKind::Opium {
            return off(async move {
                let own = self.connect()?;
                own.changed(own.1.delete_playlist(&playlist.id));
                Ok(())
            })
            .await;
        }
        off(async move {
            Ok(self
                .provider(playlist.provider)?
                .delete_playlist(&playlist)
                .await?)
        })
        .await
    }

    /// Take a song out of a playlist, by its row's id there; out of one of
    /// Opium's, by its own, every time it is in.
    pub async fn remove_from_playlist(
        self: Arc<Self>,
        playlist: ItemId,
        entry: ItemId,
    ) -> Result<(), OpiumError> {
        if playlist.provider == ProviderKind::Opium {
            return off(async move {
                let entries = self.own_playlist(&playlist)?.entries_of(&entry);
                let own = self.connect()?;
                own.changed(own.1.remove_from_playlist(&playlist.id, &entries));
                Ok(())
            })
            .await;
        }
        off(async move {
            Ok(self
                .provider(playlist.provider)?
                .remove_from_playlist(&playlist, &entry)
                .await?)
        })
        .await
    }

    pub async fn add_to_playlist(
        self: Arc<Self>,
        playlist: ItemId,
        tracks: Vec<Track>,
    ) -> Result<(), OpiumError> {
        if playlist.provider == ProviderKind::Opium {
            return off(async move {
                let own = self.connect()?;
                own.changed(own.1.add_to_playlist(&playlist.id, tracks));
                Ok(())
            })
            .await;
        }
        let tracks: Vec<ItemId> = tracks.into_iter().map(|t| t.id).collect();
        off(async move {
            Ok(self
                .provider(playlist.provider)?
                .add_to_playlist(&playlist, &tracks)
                .await?)
        })
        .await
    }

    /// The next `count` songs of a station.
    pub async fn station_tracks(
        self: Arc<Self>,
        station: ItemId,
        count: u32,
    ) -> Result<Vec<Track>, OpiumError> {
        off(async move {
            Ok(self
                .provider(station.provider)?
                .station_tracks(&station, count as usize)
                .await?)
        })
        .await
    }

    /// A song's artist and station, to open from it.
    pub async fn song_links(self: Arc<Self>, song: ItemId) -> Result<SongLinks, OpiumError> {
        off(async move { Ok(self.provider(song.provider)?.song_links(&song).await?) }).await
    }

    /// A library artist's releases in the library: Apple Music's from its
    /// library, the other services' from their artist pages.
    pub async fn library_artist_albums(
        self: Arc<Self>,
        id: ItemId,
    ) -> Result<Vec<Album>, OpiumError> {
        off(async move {
            if id.provider == ProviderKind::AppleMusic {
                return Ok(self.apple()?.library_artist_albums(&id).await?);
            }
            let artist = self.provider(id.provider)?.artist(&id).await?;
            Ok([artist.albums, artist.singles, artist.compilations].concat())
        })
        .await
    }

    /// The account's profile on Apple Music, where it has made one.
    pub async fn apple_profile(self: Arc<Self>) -> Result<Option<AppleProfile>, OpiumError> {
        off(async move {
            Ok(self.apple()?.profile().await?.map(|p| AppleProfile {
                name: p.name,
                handle: p.handle,
                picture: p.picture,
            }))
        })
        .await
    }

    /// Whether the Apple Music subscription is active; none when Apple
    /// doesn't say. The songs downloaded through it play while it was in
    /// the last 30 days.
    pub async fn apple_subscribed(self: Arc<Self>) -> Result<Option<bool>, OpiumError> {
        off(async move { Ok(self.apple()?.subscribed().await?) }).await
    }

    /// A catalog album's other editions and its songs' music videos.
    pub async fn album_extras(self: Arc<Self>, id: ItemId) -> Result<AlbumExtras, OpiumError> {
        off(async move { Ok(self.apple()?.album_extras(&id).await?) }).await
    }

    /// Apple Music's Home, New and Radio pages, shelf by shelf.
    /// Home, as `source` recommends it (each service its own way).
    pub async fn home(self: Arc<Self>, source: ProviderKind) -> Result<Vec<Shelf>, OpiumError> {
        off(async move { Ok(self.provider(source)?.home().await?) }).await
    }

    pub async fn new_music(
        self: Arc<Self>,
        source: ProviderKind,
    ) -> Result<Vec<Shelf>, OpiumError> {
        off(async move { Ok(self.provider(source)?.new_music().await?) }).await
    }

    /// `source`'s genres, to browse from Search.
    pub async fn genres(
        self: Arc<Self>,
        source: ProviderKind,
    ) -> Result<Vec<opium_core::model::Genre>, OpiumError> {
        off(async move { Ok(self.provider(source)?.genres().await?) }).await
    }

    /// A genre of `source`'s, as shelves.
    pub async fn genre_charts(
        self: Arc<Self>,
        source: ProviderKind,
        genre: String,
    ) -> Result<Vec<Shelf>, OpiumError> {
        off(async move { Ok(self.provider(source)?.genre_charts(&genre).await?) }).await
    }

    pub async fn radio(self: Arc<Self>, source: ProviderKind) -> Result<Vec<Shelf>, OpiumError> {
        off(async move { Ok(self.provider(source)?.radio().await?) }).await
    }

    /// A song's synced lyrics: its service's, else the sites', in `sites`
    /// order (or the sites first, when `sites_first`). Synced lyrics from
    /// either beat plain ones from the other.
    pub async fn lyrics(
        self: Arc<Self>,
        track: Track,
        sites: Vec<LyricsSite>,
        sites_first: bool,
    ) -> Result<Option<Lyrics>, OpiumError> {
        off(async move {
            let first = if sites_first {
                self.site_lyrics(&track, &sites).await
            } else {
                self.service_lyrics(&track).await
            };
            if first.as_ref().is_some_and(|l| l.synced) {
                return Ok(first);
            }
            let second = if sites_first {
                self.service_lyrics(&track).await
            } else {
                self.site_lyrics(&track, &sites).await
            };
            Ok(match (first, second) {
                (_, Some(s)) if s.synced => Some(s),
                (f, s) => f.or(s),
            })
        })
        .await
    }

    /// An Apple song's encrypted file, for the player's own CDM: with
    /// `spatial`, a song mixed in Dolby Atmos as Spatial Audio.
    pub async fn protected(
        self: Arc<Self>,
        song: ItemId,
        spatial: bool,
    ) -> Result<Option<Arc<ProtectedTrack>>, OpiumError> {
        off(async move {
            let apple = self.apple()?;
            Ok(apple
                .protected(&song, spatial)
                .await?
                .map(|protected| ProtectedTrack::new(apple.clone(), protected)))
        })
        .await
    }

    /// A station that streams (on air, or an episode), to tune in to.
    pub async fn live_station(
        self: Arc<Self>,
        station: ItemId,
    ) -> Result<Arc<LiveStation>, OpiumError> {
        off(async move {
            let apple = self.apple()?;
            let asset = apple.live_asset(&station).await?;
            let (init, key_uri) = apple.live_parts(&asset.master).await?;
            Ok(Arc::new(LiveStation {
                apple,
                asset,
                init,
                key_uri,
            }))
        })
        .await
    }
}

/// Told SoundCloud's tokens each time they are renewed, to keep them. Runs
/// under the sign-outs' lock: it must not call the session.
#[uniffi::export(with_foreign)]
pub trait TokenKeeper: Send + Sync {
    fn keep(&self, oauth: String, refresh: Option<String>);
}

/// A write of what the app keeps of a sign-in, run by
/// [`Session::while_signed_in`] under the sign-outs' lock: it must not call
/// the session.
#[uniffi::export(with_foreign)]
pub trait SignedInWrite: Send + Sync {
    fn write(&self);
}

/// A browser sending SoundCloud's changes (likes, follows, playlists), as
/// its bot guard takes only a browser's; when the guard asks for a check,
/// it has the user pass it and sends again.
#[uniffi::export(with_foreign)]
#[async_trait::async_trait]
pub trait SoundCloudBrowser: Send + Sync {
    /// `method` on `url` with `headers` (the user's token among them) and a
    /// JSON `body`; what came back, or status 0 and why not.
    async fn send(
        &self,
        method: String,
        url: String,
        headers: std::collections::HashMap<String, String>,
        body: Option<String>,
    ) -> SoundCloudAnswer;
}

#[derive(uniffi::Record)]
pub struct SoundCloudAnswer {
    pub status: u16,
    pub body: String,
}

struct ForeignBrowser(Arc<dyn SoundCloudBrowser>);

#[async_trait::async_trait]
impl soundcloud::Browser for ForeignBrowser {
    async fn send(&self, change: soundcloud::Change) -> opium_core::Result<soundcloud::Answer> {
        let answer = self
            .0
            .send(
                change.method,
                change.url,
                change.headers.into_iter().collect(),
                change.body,
            )
            .await;
        if answer.status == 0 {
            return Err(opium_core::Error::Network(format!(
                "SoundCloud: {}",
                answer.body
            )));
        }
        // A page's script can't read the guard's header: its body says it.
        Ok(soundcloud::Answer {
            status: answer.status,
            guard_header: false,
            body: answer.body,
        })
    }
}

/// A SoundCloud track as Android's player plays it: an HLS playlist or the
/// uploader's file, and an encrypted stream's licences.
#[derive(uniffi::Object)]
pub struct SoundCloudStream {
    sc: Arc<soundcloud::SoundCloud>,
    playable: soundcloud::Playable,
}

#[uniffi::export(async_runtime = "tokio")]
impl SoundCloudStream {
    pub fn url(&self) -> String {
        self.playable.url.clone()
    }

    /// An HLS playlist; else the uploader's file, whole.
    pub fn hls(&self) -> bool {
        self.playable.hls
    }

    pub fn encrypted(&self) -> bool {
        self.playable.license_token.is_some()
    }

    pub fn original(&self) -> bool {
        self.playable.original
    }

    pub fn quality(&self) -> Option<opium_core::model::AudioQuality> {
        self.playable.quality.clone()
    }

    /// A Widevine licence for `challenge`.
    pub async fn license(self: Arc<Self>, challenge: Vec<u8>) -> Result<Vec<u8>, OpiumError> {
        off(async move {
            let token = self
                .playable
                .license_token
                .clone()
                .ok_or_else(|| OpiumError::Failed {
                    reason: "the stream isn't encrypted".into(),
                })?;
            Ok(self.sc.widevine_license(&token, challenge).await?)
        })
        .await
    }
}

/// A station's stream, played by Android's player: its HLS playlist, and
/// the licences for its Widevine keys.
#[derive(uniffi::Object)]
pub struct LiveStation {
    apple: Arc<AppleMusic>,
    asset: apple_music::LiveAsset,
    /// Its init segment, and its key's line, as it started.
    init: Option<String>,
    key_uri: Option<String>,
}

#[uniffi::export(async_runtime = "tokio")]
impl LiveStation {
    pub fn master(&self) -> String {
        self.asset.master.clone()
    }

    /// Its init segment's address, which `fix_init` reads.
    pub fn init_uri(&self) -> Option<String> {
        self.init.clone()
    }

    /// The init segment, with the key id an episode leaves out put in.
    pub fn fix_init(&self, init: Vec<u8>) -> Vec<u8> {
        let mut init = init;
        if let Some(uri) = &self.key_uri {
            apple_music::name_the_key(&mut init, uri);
        }
        init
    }

    /// Whether its segments are encrypted (Apple's own stations are).
    pub fn encrypted(&self) -> bool {
        self.asset.key_server.is_some()
    }

    /// A licence for `challenge`, for the key the stream uses now: the key
    /// server names keys by the playlist's key line, which a challenge
    /// doesn't carry.
    pub async fn license(self: Arc<Self>, challenge: Vec<u8>) -> Result<Vec<u8>, OpiumError> {
        off(async move {
            let key_server =
                self.asset
                    .key_server
                    .as_deref()
                    .ok_or_else(|| OpiumError::Failed {
                        reason: "the station isn't encrypted".into(),
                    })?;
            let key_uri = self
                .apple
                .live_key_uri(&self.asset.master)
                .await?
                .ok_or_else(|| OpiumError::Failed {
                    reason: "the station's playlist names no key".into(),
                })?;
            Ok(self
                .apple
                .live_license(key_server, &key_uri, &challenge)
                .await?)
        })
        .await
    }
}

/// The best copy among `songs` of `track`, another device's file: the
/// phone's own file, the server's, a service's.
#[uniffi::export]
pub fn copy_of(track: Track, songs: Vec<Track>) -> Option<Track> {
    opium_core::dedupe::Copies::of(&songs).best(&track).cloned()
}

/// The positions of `songs` to leave out of a list of every service's: the
/// copies of a song another service has a better copy of.
#[uniffi::export]
pub fn songs_left_out(songs: Vec<Track>) -> Vec<u32> {
    sorted(opium_core::dedupe::songs(&songs))
}

/// Every service's Recently Added in one list, by when each item was added.
#[uniffi::export]
pub fn recent_in_time(items: Vec<Collection>) -> Vec<Collection> {
    opium_core::recent::in_time_order(items)
}

#[uniffi::export]
pub fn albums_left_out(albums: Vec<Album>) -> Vec<u32> {
    sorted(opium_core::dedupe::albums(&albums))
}

#[uniffi::export]
pub fn artists_left_out(artists: Vec<Artist>) -> Vec<u32> {
    sorted(opium_core::dedupe::artists(&artists))
}

/// The folder, in the app's files folder, of the library's lists that
/// [`keep`] writes, swept by [`Session::keep_in`]. It must match the name
/// the app gives it (`android/…/data/Core.kt`, `kept`): renamed there and
/// not here, its partial files would stay.
const KEPT_LISTS: &str = "library";

/// A list of the library's as last read, kept in the app's files whole or not
/// at all ([`write_whole`](opium_core::files::write_whole)), however many
/// keep one at once: shown at once at the next launch while the services are
/// asked again, a cache, read again from them when lost, or when another
/// version wrote it ([`from_cache`]).
fn keep<T: serde::Serialize>(path: &str, items: &[T]) {
    let Ok(bytes) = kept::cached(&items) else {
        return;
    };
    if let Err(e) = write_whole(Path::new(path), &bytes, Mode::Cache) {
        tracing::warn!("{path} isn't kept: {e}");
    }
}

/// The list kept at `path`: nothing if nothing readable was.
fn kept<T: serde::de::DeserializeOwned>(path: &str) -> Vec<T> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| kept::from_cache(&navidrome::scrub_kept(&text)))
        .unwrap_or_default()
}

/// The account as others see it on Apple Music: its name, its handle
/// (without the `@`) and its picture.
#[derive(uniffi::Record)]
pub struct AppleProfile {
    pub name: Option<String>,
    pub handle: Option<String>,
    pub picture: Option<opium_core::model::Artwork>,
}

/// What was opened or played from a search, as Recently Searched lists it.
#[derive(Clone, serde::Serialize, serde::Deserialize, uniffi::Enum)]
pub enum Searched {
    AlbumOpened { album: Album },
    ArtistOpened { artist: Artist },
    SongPlayed { track: Track },
    PlaylistOpened { playlist: Playlist },
}

/// A search's find, and whether it was found in the library.
#[derive(Clone, serde::Serialize, serde::Deserialize, uniffi::Record)]
pub struct RecentlySearched {
    pub item: Searched,
    pub library: bool,
}

/// Which of `others` are copies of `album` on other services, by their
/// title and artist: their indices.
#[uniffi::export]
pub fn album_twins(album: Album, others: Vec<Album>) -> Vec<u32> {
    let key = opium_core::dedupe::album_key(&album);
    others
        .iter()
        .enumerate()
        .filter(|(_, a)| {
            a.id.provider != album.id.provider && opium_core::dedupe::album_key(a) == key
        })
        .map(|(i, _)| i as u32)
        .collect()
}

/// An album whole from its copies: each song from the best copy that has
/// it (the server's first), the others filling in what it lacks.
#[uniffi::export]
pub fn whole_album(copies: Vec<Vec<Track>>) -> Vec<Track> {
    let slices: Vec<&[Track]> = copies.iter().map(Vec::as_slice).collect();
    opium_core::dedupe::album_tracks(&slices)
}

/// The songs played, as kept before the devices shared them, the last first.
fn history_before(path: &str) -> Vec<Track> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&navidrome::scrub_kept(&text)).ok())
        .unwrap_or_default()
}

/// What played when the app last closed, as kept before the devices shared
/// it, if anything did.
fn kept_session(path: String) -> Option<connect::Handoff> {
    serde_json::from_str(&navidrome::scrub_kept(&std::fs::read_to_string(path).ok()?)).ok()
}

#[uniffi::export]
pub fn keep_tracks(path: String, items: Vec<Track>) {
    keep(&path, &items);
}

/// The version of the library's lists [`kept_tracks`] and its like read: none
/// of theirs is left once it changes, and the library is to be asked for
/// again.
#[uniffi::export]
pub fn kept_lists_version() -> u32 {
    opium_core::kept::CACHE
}

#[uniffi::export]
pub fn kept_tracks(path: String) -> Vec<Track> {
    kept(&path)
}

#[uniffi::export]
pub fn keep_albums(path: String, items: Vec<Album>) {
    keep(&path, &items);
}

#[uniffi::export]
pub fn kept_albums(path: String) -> Vec<Album> {
    kept(&path)
}

#[uniffi::export]
pub fn keep_artists(path: String, items: Vec<Artist>) {
    keep(&path, &items);
}

#[uniffi::export]
pub fn kept_artists(path: String) -> Vec<Artist> {
    kept(&path)
}

#[uniffi::export]
pub fn keep_collections(path: String, items: Vec<Collection>) {
    keep(&path, &items);
}

#[uniffi::export]
pub fn kept_collections(path: String) -> Vec<Collection> {
    kept(&path)
}

#[uniffi::export]
pub fn keep_playlists(path: String, items: Vec<Playlist>) {
    keep(&path, &items);
}

#[uniffi::export]
pub fn kept_playlists(path: String) -> Vec<Playlist> {
    kept(&path)
}

fn sorted(set: std::collections::HashSet<usize>) -> Vec<u32> {
    let mut v: Vec<u32> = set.into_iter().map(|i| i as u32).collect();
    v.sort_unstable();
    v
}

/// What plays after the current song ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum QueueRepeat {
    Off,
    All,
    One,
}

/// A queue's songs in their own order, the play order over them, and where
/// in that the song playing is.
#[derive(uniffi::Record)]
pub struct QueueSnapshot {
    pub tracks: Vec<Track>,
    pub order: Vec<u32>,
    pub at: u32,
}

/// Where the music last stopped, and on which device; `device` and `at` say
/// which stop it is.
#[derive(uniffi::Record)]
pub struct LastSession {
    pub handoff: connect::Handoff,
    pub here: bool,
    pub device: String,
    pub at: u64,
}

/// What Opium Connect says, told to the app as it comes; from the node's
/// own threads.
#[uniffi::export(with_foreign)]
pub trait ConnectListener: Send + Sync {
    fn heard(&self, event: connect::Event);
}

/// Apple's newest songs as first seen, kept in common with the other
/// devices once Opium Connect is there.
struct SeenShared(Arc<RwLock<Option<Arc<Connect>>>>);

impl SeenShared {
    fn connect(&self) -> Option<Arc<Connect>> {
        self.0.read().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

impl apple_music::SeenElsewhere for SeenShared {
    fn known(&self, ids: &[String]) -> std::collections::HashMap<String, u64> {
        self.connect().map(|c| c.1.seen(ids)).unwrap_or_default()
    }

    fn seen_here(&self, times: Vec<(String, u64)>) {
        if let Some(c) = self.connect() {
            c.0.share(c.1.first_seen(times));
        }
    }
}

/// This phone on the network, as Opium Connect: see the `connect` crate;
/// and what it keeps in common with the other devices: see `synced`.
#[derive(uniffi::Object)]
pub struct Connect(connect::Node, synced::Kept, Arc<dyn ConnectListener>);

impl Connect {
    /// `change` made here: told the devices, and the app as theirs are.
    fn changed(&self, change: synced::Shared) {
        self.0.share(change);
        self.2.heard(connect::Event::Synced);
    }
}

#[uniffi::export]
impl Connect {
    /// Go on the network as `name`, keeping the pairings and what is kept
    /// in common in `dir`, away from home through `relay` (n0's when
    /// `None`); the songs played and where the music stopped as kept before
    /// in `history` and `session` are taken in.
    #[uniffi::constructor]
    pub fn new(
        name: String,
        dir: String,
        history: String,
        session: String,
        relay: Option<String>,
        listener: Arc<dyn ConnectListener>,
    ) -> Arc<Self> {
        let dir = std::path::Path::new(&dir);
        let kept = synced::Kept::open(dir, || history_before(&history));
        if kept.session().is_none() {
            let at = std::fs::metadata(&session)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok());
            if let (Some(old), Some(at)) = (kept_session(session), at) {
                kept.take_old_session(old, at.as_millis() as u64);
            }
        }
        let node = connect::Node::start(
            name,
            connect::DeviceKind::Phone,
            dir,
            kept.clone(),
            relay,
            {
                let listener = listener.clone();
                move |event| listener.heard(event)
            },
        );
        Arc::new(Self(node, kept, listener))
    }

    /// The songs played lately, here and on the other devices, the last
    /// first.
    pub fn history(&self) -> Vec<Track> {
        self.1.history()
    }

    /// `track` played here: in the history, and told the devices.
    pub fn played(&self, track: Track) {
        self.0.share(self.1.played(track));
    }

    /// The history cleared, on every device.
    pub fn clear_history(&self) {
        self.0.share(self.1.clear_history());
    }

    /// Where the music last stopped, here or on another device.
    pub fn session(&self) -> Option<LastSession> {
        let me = self.1.me();
        self.1.session().map(|(handoff, stamp)| LastSession {
            handoff,
            here: stamp.device == me,
            device: stamp.device,
            at: stamp.at,
        })
    }

    /// The music stopped here, or moved on, at `session`: told the devices,
    /// and on disk before this returns, the app being maybe on its way out.
    pub fn left(&self, session: connect::Handoff) {
        self.0.share(self.1.left(session));
        self.1.flush();
    }

    /// The settings alike on every device, by name, as text.
    pub fn settings(&self) -> std::collections::HashMap<String, String> {
        self.1.settings().into_iter().collect()
    }

    /// Setting `name` set to `value` here: told the devices.
    pub fn set_setting(&self, name: String, value: String) {
        self.0.share(self.1.set_setting(&name, value));
    }

    /// Setting `name` as set here before the devices shared it: taken if
    /// none is shared yet.
    pub fn offer_setting(&self, name: String, value: String) {
        self.0.share(self.1.offer_setting(&name, value));
    }

    /// The playlists songs were last added to, on any device, by id, the
    /// last first.
    pub fn used_playlists(&self) -> Vec<String> {
        self.1.used()
    }

    /// Songs added now to the playlists `ids`, the first last of all: told
    /// the devices.
    pub fn use_playlists(&self, ids: Vec<String>) {
        self.0.share(self.1.use_playlists(&ids));
    }

    /// Reachable away from home, and reaching the devices away, or not.
    pub fn set_away(&self, on: bool) {
        self.0.set_away(on);
    }

    pub fn me(&self) -> connect::Device {
        self.0.me()
    }

    pub fn peers(&self) -> Vec<connect::Peer> {
        self.0.peers()
    }

    pub fn publish(&self, playing: connect::Playing) {
        self.0.publish(playing);
    }

    pub fn publish_upcoming(&self, upcoming: Vec<Track>) {
        self.0.publish_upcoming(upcoming);
    }

    pub fn send(&self, to: String, command: connect::Command) -> bool {
        self.0.send(&to, command)
    }

    pub fn hand_off(&self, to: String, handoff: connect::Handoff) -> bool {
        self.0.hand_off(&to, handoff)
    }

    pub fn pair(&self, id: String) {
        self.0.pair(&id);
    }

    pub fn enter_code(&self, code: String) {
        self.0.enter_code(code);
    }

    pub fn cancel_pairing(&self) {
        self.0.cancel_pairing();
    }

    pub fn forget(&self, id: String) {
        self.0.forget(&id);
    }
}

/// The play queue, the desktop's own: tracks in their order, a play order
/// over them for shuffle, repeat.
#[derive(uniffi::Object, Default)]
pub struct PlayQueue(std::sync::Mutex<opium_core::Queue>);

impl PlayQueue {
    fn with<T>(&self, f: impl FnOnce(&mut opium_core::Queue) -> T) -> T {
        f(&mut self.0.lock().unwrap_or_else(|e| e.into_inner()))
    }
}

#[uniffi::export]
impl PlayQueue {
    #[uniffi::constructor]
    pub fn new() -> Arc<Self> {
        Arc::default()
    }

    /// Play `tracks`, from `start`.
    pub fn replace(&self, tracks: Vec<Track>, start: u32) {
        self.with(|q| q.replace(tracks, start as usize));
    }

    pub fn current(&self) -> Option<Track> {
        self.with(|q| q.current().cloned())
    }

    /// What follows the current song, in play order.
    pub fn upcoming(&self) -> Vec<Track> {
        self.with(|q| q.upcoming().cloned().collect())
    }

    /// Next, as the user asks: wraps around unless repeat is off.
    pub fn skip_next(&self) -> Option<Track> {
        self.with(|q| q.skip_next().cloned())
    }

    pub fn skip_previous(&self) -> Option<Track> {
        self.with(|q| q.skip_previous().cloned())
    }

    /// The current song played to its end: what plays now.
    pub fn track_finished(&self) -> Option<Track> {
        self.with(|q| q.track_finished().cloned())
    }

    /// What `track_finished` would move to, without moving.
    pub fn peek_finished(&self) -> Option<Track> {
        self.with(|q| q.peek_finished().cloned())
    }

    pub fn add_next(&self, track: Track) {
        self.with(|q| q.add_next(track));
    }

    pub fn add_last(&self, track: Track) {
        self.with(|q| q.add_last(track));
    }

    pub fn remove_upcoming(&self, k: u32) {
        self.with(|q| q.remove_upcoming(k as usize));
    }

    pub fn clear_upcoming(&self) {
        self.with(|q| q.clear_upcoming());
    }

    /// Move the `from`-th upcoming song to be the `to`-th.
    pub fn move_upcoming(&self, from: u32, to: u32) {
        self.with(|q| q.move_upcoming(from as usize, to as usize));
    }

    /// Make the `k`-th upcoming song current.
    pub fn jump(&self, k: u32) -> Option<Track> {
        self.with(|q| q.jump(k as usize).cloned())
    }

    pub fn shuffle(&self) -> bool {
        self.with(|q| q.shuffle())
    }

    pub fn set_shuffle(&self, on: bool) {
        self.with(|q| q.set_shuffle(on));
    }

    pub fn repeat(&self) -> QueueRepeat {
        match self.with(|q| q.repeat()) {
            opium_core::Repeat::Off => QueueRepeat::Off,
            opium_core::Repeat::All => QueueRepeat::All,
            opium_core::Repeat::One => QueueRepeat::One,
        }
    }

    /// The whole queue, for another device to play on from here.
    pub fn snapshot(&self) -> QueueSnapshot {
        self.with(|q| {
            let (tracks, order, at) = q.snapshot();
            QueueSnapshot {
                tracks,
                order: order.into_iter().map(|i| i as u32).collect(),
                at: at as u32,
            }
        })
    }

    /// Take over a queue another device played.
    pub fn restore(&self, tracks: Vec<Track>, order: Vec<u32>, at: u32, shuffle: bool) {
        let order = order.into_iter().map(|i| i as usize).collect();
        self.with(|q| q.restore(tracks, order, at as usize, shuffle));
    }

    pub fn set_repeat(&self, repeat: QueueRepeat) {
        self.with(|q| {
            q.set_repeat(match repeat {
                QueueRepeat::Off => opium_core::Repeat::Off,
                QueueRepeat::All => opium_core::Repeat::All,
                QueueRepeat::One => opium_core::Repeat::One,
            })
        });
    }
}

/// Where Apple Music's song files are, for the player to connect to ahead.
#[uniffi::export]
pub fn apple_asset_host() -> String {
    apple_music::ASSET_HOST.to_owned()
}

/// A cover's three colours, best first, as `0xrrggbb`, from its encoded
/// image.
#[uniffi::export]
pub fn cover_palette(image: Vec<u8>) -> Option<Vec<u32>> {
    let rgb = |[r, g, b]: [u8; 3]| u32::from(r) << 16 | u32::from(g) << 8 | u32::from(b);
    opium_core::palette::from_image(&image).map(|p| p.iter().copied().map(rgb).collect())
}

/// The three colours of Now Playing's wash, from a cover: its palette,
/// pulled into the theme's band so a dark cover still gives colour and a
/// vivid one never glares. As `0xrrggbb`.
#[uniffi::export]
pub fn wash_colours(image: Vec<u8>, light: bool) -> Option<Vec<u32>> {
    use opium_core::palette::{fit, from_image};
    let rgb = |[r, g, b]: [u8; 3]| u32::from(r) << 16 | u32::from(g) << 8 | u32::from(b);
    from_image(&image).map(|p| p.iter().map(|&c| rgb(fit(c, light))).collect())
}

/// The colour of a page tinted by a cover from top to bottom: the most
/// colourful of the cover's three, dim enough on dark (bright enough on
/// light) for text to keep its contrast. As `0xrrggbb`.
#[uniffi::export]
pub fn page_colour(image: Vec<u8>, light: bool) -> Option<u32> {
    use opium_core::palette::{Band, fit_in, from_image, most_colourful};
    let palette = from_image(&image)?;
    let band = if light {
        Band::LIGHT_PAGE
    } else {
        Band::DARK_PAGE
    };
    let [r, g, b] = fit_in(most_colourful(&palette), band);
    Some(u32::from(r) << 16 | u32::from(g) << 8 | u32::from(b))
}

/// An encrypted song, for the player's own CDM to license.
#[derive(uniffi::Object)]
pub struct ProtectedTrack {
    apple: Arc<AppleMusic>,
    protected: Protected,
    /// The padding once read: kept for every asker, one given up on (a
    /// timeout) included.
    padding: tokio::sync::watch::Receiver<Option<u32>>,
}

impl ProtectedTrack {
    fn new(apple: Arc<AppleMusic>, protected: Protected) -> Arc<Self> {
        let (found, padding) = tokio::sync::watch::channel(None);
        {
            let (apple, protected) = (apple.clone(), protected.clone());
            tokio::spawn(async move {
                let _ = found.send(Some(apple.padding(&protected).await));
            });
        }
        Arc::new(Self {
            apple,
            protected,
            padding,
        })
    }
}

#[uniffi::export(async_runtime = "tokio")]
impl ProtectedTrack {
    pub fn url(&self) -> String {
        self.protected.url.clone()
    }

    /// The `pssh` box the file lacks, to add to it.
    pub fn pssh(&self) -> Vec<u8> {
        self.protected.pssh.clone()
    }

    /// The media playlist, with the key as players read Widevine CENC.
    pub fn playlist(&self) -> String {
        self.protected.playlist.clone()
    }

    pub fn kbps(&self) -> u32 {
        self.protected.kbps
    }

    /// Spatial Audio: Apple's binaural rendering of the song's Dolby Atmos
    /// mix, AAC 256 kbps at 48 kHz.
    pub fn spatial(&self) -> bool {
        self.protected.spatial
    }

    /// The init segment the playlist names `init.mp4`, beside it, with its
    /// key ids written in: Spatial Audio's only.
    pub fn init(&self) -> Option<Vec<u8>> {
        self.protected.init.clone()
    }

    /// The frames the encoder put before the music, to leave out.
    pub fn priming(&self) -> u32 {
        apple_music::PRIMING
    }

    /// The frames after the music in the last frame, to leave out: read
    /// in the background from the start, as the song needn't wait for it.
    pub async fn padding(&self) -> u32 {
        // Its work runs in a task of its own already.
        let mut padding = self.padding.clone();
        match padding.wait_for(Option::is_some).await {
            Ok(found) => found.unwrap_or(0),
            Err(_) => 0,
        }
    }

    /// The encode's real bit rate when it is less than the usual 256 kbps:
    /// `None` for the usual.
    pub async fn lesser_kbps(self: Arc<Self>) -> Option<u32> {
        off(async move { Ok(self.apple.lesser_kbps(&self.protected).await) })
            .await
            .unwrap_or(None)
    }

    /// The licence, in answer to the CDM's challenge.
    pub async fn license(self: Arc<Self>, challenge: Vec<u8>) -> Result<Vec<u8>, OpiumError> {
        off(async move { Ok(self.apple.license(&self.protected, &challenge).await?) }).await
    }
}

/// TLS checks certificates against Android's own store, which needs the
/// app's context: called once, before any request, from `Tls.init`.
#[cfg(target_os = "android")]
// SAFETY: the name is JNI's for `Tls.init` alone, so no other symbol has it,
// and the signature is the one the JVM calls it with: `Tls.kt` declares it
// `@JvmStatic external fun init(context: Context)`, a static method, given
// its class and then the context.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_honeyslatt_opium_core_Tls_init<'caller>(
    mut env: jni::EnvUnowned<'caller>,
    _class: jni::objects::JClass<'caller>,
    context: jni::objects::JObject<'caller>,
) {
    env.with_env(|env| rustls_platform_verifier::android::init_with_env(env, context))
        .resolve::<jni::errors::ThrowRuntimeExAndDefault>()
}

/// A theme the app comes with.
#[derive(uniffi::Record)]
pub struct BuiltInTheme {
    pub id: String,
    pub file: opium_core::theme::ThemeFile,
}

/// The themes that come with the app: Stock, then Spotify. M3E is the
/// desktop's alone until the phone's is designed.
#[uniffi::export]
pub fn built_in_themes() -> Vec<BuiltInTheme> {
    opium_core::theme::BUILT_IN
        .iter()
        .filter_map(|(id, _)| {
            Some(BuiltInTheme {
                id: id.to_string(),
                file: opium_core::theme::built_in(id)?,
            })
        })
        .collect()
}

/// A theme's tonal roles (M3E's), what it leaves out derived from its
/// accent as the desktop derives them.
#[uniffi::export]
pub fn tonal(palette: opium_core::theme::Palette) -> opium_core::theme::Tonal {
    palette.tonal()
}

/// A theme file imported or sent from the desktop, read; what is wrong with
/// it if it can't be.
#[uniffi::export]
pub fn parse_theme(source: String) -> Result<opium_core::theme::ThemeFile, OpiumError> {
    opium_core::theme::parse(&source).map_err(|reason| OpiumError::Failed { reason })
}

/// A music file's tags as the Info sheet shows them, an empty text for none.
#[derive(uniffi::Record)]
pub struct FileTags {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub album_artist: String,
    pub genre: String,
    pub track: Option<u32>,
    pub disc: Option<u32>,
    pub year: Option<u16>,
}

/// What a file's cover becomes.
#[derive(uniffi::Enum)]
pub enum FileCover {
    Kept,
    Removed,
    /// A JPEG, the front cover from now on.
    Set {
        jpeg: Vec<u8>,
    },
}

/// What to change in a file's tags: each text given is written (empty
/// clears it), each number with `set_` true (none clears it).
#[derive(uniffi::Record)]
pub struct FileTagEdit {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub genre: Option<String>,
    pub set_track: bool,
    pub track: Option<u32>,
    pub set_disc: bool,
    pub disc: Option<u32>,
    pub set_year: bool,
    pub year: Option<u16>,
    pub cover: FileCover,
}

/// The file `fd` is open on (read), handed over, then closed: its tags.
#[uniffi::export]
pub fn read_file_tags(fd: i32) -> Option<FileTags> {
    let mut file = owned_file(fd)?;
    let tags = local::read_tags_from(&mut file)?;
    Some(FileTags {
        title: tags.title,
        artist: tags.artist,
        album: tags.album,
        album_artist: tags.album_artist,
        genre: tags.genre,
        track: tags.track,
        disc: tags.disc,
        year: tags.year,
    })
}

/// Write `edit` into the file `fd` is open on (read and write), handed
/// over, then closed. The copies are kept in `work`, a folder of the app's
/// own that the system never clears, while the file is replaced; `uri`
/// names the file again for [`unfinished_tag_writes`]. An error leaves the
/// file as it was, or says it will be put back once Opium can open it again:
/// at the next start, or before that file's next write.
#[uniffi::export]
pub fn write_file_tags(
    fd: i32,
    edit: FileTagEdit,
    work: String,
    uri: String,
) -> Result<(), OpiumError> {
    let mut file = owned_file(fd).ok_or_else(|| OpiumError::Failed {
        reason: "the file couldn't be opened".into(),
    })?;
    let edit = local::TagEdit {
        title: edit.title,
        artist: edit.artist,
        album: edit.album,
        album_artist: edit.album_artist,
        genre: edit.genre,
        track: edit.set_track.then_some(edit.track),
        disc: edit.set_disc.then_some(edit.disc),
        year: edit.set_year.then_some(edit.year),
        cover: match edit.cover {
            FileCover::Kept => local::Cover::Kept,
            FileCover::Removed => local::Cover::Removed,
            FileCover::Set { jpeg } => local::Cover::Set(jpeg),
        },
    };
    local::write_tags_over(&mut file, &edit, std::path::Path::new(&work), &uri)
        .map_err(|reason| OpiumError::Failed { reason })
}

/// A tag write cut short while it replaced its file (the app killed): the
/// file's `uri`, and the `id` that [`undo_tag_write`] puts it back with.
#[derive(uniffi::Record)]
pub struct UnfinishedTagWrite {
    pub id: String,
    pub uri: String,
}

/// The tag writes in `work` cut short while they replaced their file, asked
/// when the app starts and before a file is written; copies of writes that
/// finished are removed then.
#[uniffi::export]
pub fn unfinished_tag_writes(work: String) -> Vec<UnfinishedTagWrite> {
    local::unfinished_tag_writes(std::path::Path::new(&work))
        .into_iter()
        .map(|write| UnfinishedTagWrite {
            id: write.id,
            uri: write.key,
        })
        .collect()
}

/// Put back as it was the file `fd` is open on (read and write), handed
/// over, then closed: the one of the unfinished write `id` in `work`.
#[uniffi::export]
pub fn undo_tag_write(fd: i32, work: String, id: String) -> Result<(), OpiumError> {
    let mut file = owned_file(fd).ok_or_else(|| OpiumError::Failed {
        reason: "the file couldn't be opened".into(),
    })?;
    local::undo_tag_write(&mut file, std::path::Path::new(&work), &id)
        .map_err(|reason| OpiumError::Failed { reason })
}

/// The lyrics in the tags of the file `fd` is open on (read), handed over,
/// then closed; `title` is left out of them where a site would put it.
#[uniffi::export]
pub fn file_lyrics(fd: i32, title: String) -> Option<Lyrics> {
    local::lyrics_from(&mut owned_file(fd)?, &title)
}

/// The file `fd` names, owned from now on: closed once dropped. `None` for a
/// negative `fd`. Every caller takes `fd` from Kotlin, which hands it over.
fn owned_file(fd: i32) -> Option<std::fs::File> {
    use std::os::fd::FromRawFd;
    // SAFETY: `fd` is open and owned by nobody else: Kotlin takes it from a
    // `ParcelFileDescriptor` with `detachFd`, which gives up its ownership,
    // and passes it to one call only, so the `File` is its one owner and
    // closes it once.
    (fd >= 0).then(|| unsafe { std::fs::File::from_raw_fd(fd) })
}

#[cfg(test)]
mod format_tests;
#[cfg(test)]
mod tests {
    use super::*;

    /// The screens show an error's text: each kind reaches them with the one it has in the core,
    /// alone (ADR-0092).
    #[test]
    fn each_kind_reaches_the_app_with_its_text() {
        use opium_core::Error;
        let why = || "why".to_owned();
        for (error, same_kind) in [
            (
                Error::Network(why()),
                (|e| matches!(e, OpiumError::Network { .. })) as fn(&OpiumError) -> bool,
            ),
            (Error::Unavailable(why()), |e| {
                matches!(e, OpiumError::Unavailable { .. })
            }),
            (Error::RateLimited(why()), |e| {
                matches!(e, OpiumError::RateLimited { .. })
            }),
            (Error::NotFound(why()), |e| {
                matches!(e, OpiumError::NotFound { .. })
            }),
            (Error::Refused(why()), |e| {
                matches!(e, OpiumError::Refused { .. })
            }),
            (Error::SubscriptionNeeded(why()), |e| {
                matches!(e, OpiumError::SubscriptionNeeded { .. })
            }),
            (Error::NotInCountry(why()), |e| {
                matches!(e, OpiumError::NotInCountry { .. })
            }),
            (Error::NotOffered(why()), |e| {
                matches!(e, OpiumError::NotOffered { .. })
            }),
            (Error::Encrypted(why()), |e| {
                matches!(e, OpiumError::Encrypted { .. })
            }),
            (Error::Protocol(why()), |e| {
                matches!(e, OpiumError::Protocol { .. })
            }),
            (Error::Playback(why()), |e| {
                matches!(e, OpiumError::Playback { .. })
            }),
            (Error::NotSignedIn, |e| matches!(e, OpiumError::NotSignedIn)),
        ] {
            let text = error.to_string();
            let told = OpiumError::from(error);
            assert_eq!(told.to_string(), text);
            assert!(same_kind(&told), "{told:?}");
        }
    }

    /// What a test's `SignedInWrite` did.
    struct Counted(std::sync::atomic::AtomicUsize);

    impl SignedInWrite for Counted {
        fn write(&self) {
            self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }
    }

    /// SEC-1, ADR-0058: a connect under way as the user signs out puts no
    /// service back, and what the app would keep of it is refused; a sign-in
    /// made since connects as usual.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_connect_under_way_at_a_sign_out_puts_nothing_back() {
        let server = navidrome::fake::Server::start();
        let session = Session::new();
        let credentials = session
            .navidrome_credentials(server.url(), "someone".into(), "anything".into())
            .unwrap();
        server.hold("ping");
        let since = session.sign_outs(ProviderKind::Navidrome);
        let connecting = tokio::spawn(
            session
                .clone()
                .connect_navidrome(credentials.clone(), since),
        );
        let waiting = tokio::task::spawn_blocking(move || {
            server.wait_for("ping", 1);
            server
        });
        let server = waiting.await.unwrap();
        session.sign_out(ProviderKind::Navidrome);
        server.release("ping");

        let connected = connecting.await.unwrap();
        assert!(
            matches!(connected, Err(OpiumError::SignedOut)),
            "{connected:?}"
        );
        assert!(session.services().navidrome.is_none(), "the server is back");
        let vault = Arc::new(Counted(std::sync::atomic::AtomicUsize::new(0)));
        assert!(!session.while_signed_in(ProviderKind::Navidrome, since, vault.clone()));
        assert_eq!(
            vault.0.load(std::sync::atomic::Ordering::SeqCst),
            0,
            "kept after it"
        );

        // Signed in again: connected, and kept.
        let since = session.sign_outs(ProviderKind::Navidrome);
        let user = session
            .clone()
            .connect_navidrome(credentials, since)
            .await
            .expect("connected again");
        assert_eq!(user, "someone");
        assert!(session.services().navidrome.is_some());
        assert!(session.while_signed_in(ProviderKind::Navidrome, since, vault.clone()));
        assert_eq!(vault.0.load(std::sync::atomic::Ordering::SeqCst), 1);
    }

    // Stage 1 audit, W11: the phone's caches shared one partial file per list.
    /// A list kept by two threads at once, as when two pages keep theirs, is kept whole: one
    /// list or the other, and every read meanwhile finds one whole too.
    #[test]
    fn a_list_kept_by_two_threads_at_once_is_kept_whole() {
        let dir = std::env::temp_dir().join(format!("opium-ffi-keep-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("tracks.json").to_string_lossy().into_owned();
        // Of two lengths, so that one written into the other's file would not read.
        let long: Vec<String> = (0..2000).map(|i| format!("song {i}")).collect();
        let short = vec!["one song".to_owned()];
        keep(&path, &short);
        let writing = std::sync::atomic::AtomicUsize::new(2);
        let mut torn = 0;
        std::thread::scope(|scope| {
            for list in [&long, &short] {
                let (path, writing) = (&path, &writing);
                scope.spawn(move || {
                    for _ in 0..200 {
                        keep(path, list);
                    }
                    writing.fetch_sub(1, std::sync::atomic::Ordering::Relaxed);
                });
            }
            while writing.load(std::sync::atomic::Ordering::Relaxed) > 0 {
                let read: Vec<String> = kept(&path);
                if read != long && read != short {
                    torn += 1;
                }
            }
        });
        let last: Vec<String> = kept(&path);
        let left = std::fs::read_dir(&dir).unwrap().count();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(torn, 0, "reads that found neither list whole");
        assert!(
            last == long || last == short,
            "the list kept doesn't read whole"
        );
        assert_eq!(left, 1, "a partial file was left beside the list");
    }

    /// As the app starts, the partial files a crash left in the folders the
    /// core writes whole go; the downloads', and every other file, stay.
    #[test]
    fn the_partial_files_a_crash_left_go_as_the_app_starts() {
        let dir = std::env::temp_dir().join(format!("opium-ffi-sweep-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let left = [
            dir.join("recently-searched.json.part"),
            dir.join(".0123456789abcdef.part"),
            dir.join("library/songs-APPLE_MUSIC.json.part"),
            dir.join("covers/p.1-00ff00ff00ff00ff.part"),
        ];
        let kept = [
            dir.join("recently-searched.json"),
            dir.join("downloads/0123456789abcdef.part"),
            dir.join("vault/apple-music.part"),
        ];
        for file in left.iter().chain(&kept) {
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, "x").unwrap();
        }
        Session::new()
            .keep_in(dir.to_string_lossy().into_owned())
            .unwrap();
        let gone: Vec<bool> = left.iter().map(|file| !file.exists()).collect();
        let stayed: Vec<bool> = kept.iter().map(|file| file.exists()).collect();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(gone, [true; 4], "{left:?}");
        assert_eq!(stayed, [true; 3], "{kept:?}");
    }
}
