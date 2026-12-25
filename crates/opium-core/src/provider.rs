use async_trait::async_trait;

use crate::model::{
    Album, Artist, ArtistDetail, Collection, Cursor, FavouriteKind, ItemId, Lyrics, Page, Playlist,
    ProviderKind, SearchResults, Shelf, SongLinks, Track,
};

/// Why a service couldn't do what was asked, one variant a kind: what an app does next depends on
/// the kind, never on the text
/// ([ADR-0092](../../../docs/adr/0092-the-errors-kinds.md)).
///
/// The text is what the user reads. `Network`, `Protocol` and `Playback` hold it without its first
/// words; the kinds told apart since hold it whole, first words included, so that the frozen
/// windows show it as they always did ([`Error::answered`] and the others make it).
///
/// No text holds a secret, nor the query of an address, which may be signed or say what was
/// searched ([`without_query`]).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// The session lapsed, or there is none: the user signs in again.
    #[error("not signed in")]
    NotSignedIn,
    /// The service wasn't reached: no network, or nothing answering.
    #[error("network error: {0}")]
    Network(String),
    /// The service says it can't answer now (HTTP 5xx).
    #[error("{0}")]
    Unavailable(String),
    /// The service asks for fewer requests (HTTP 429).
    #[error("{0}")]
    RateLimited(String),
    /// What was asked for isn't there, or no longer.
    #[error("{0}")]
    NotFound(String),
    /// The service won't do it for this account, or takes Opium for a robot (HTTP 403).
    #[error("{0}")]
    Refused(String),
    /// It plays only with a subscription the account doesn't have, or no longer has.
    #[error("{0}")]
    SubscriptionNeeded(String),
    /// It doesn't play in the user's country.
    #[error("{0}")]
    NotInCountry(String),
    /// The service doesn't do this.
    #[error("{0}")]
    NotOffered(String),
    /// It comes only encrypted, and there is no Widevine module here to open it: another device
    /// may bring it.
    #[error("{0}")]
    Encrypted(String),
    /// The service answered something this build doesn't understand.
    #[error("unexpected response: {0}")]
    Protocol(String),
    /// The sound couldn't be made ready, for another reason than those above.
    #[error("playback failed: {0}")]
    Playback(String),
}

impl Error {
    /// The kind in a few plain words, for the log.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::NotSignedIn => "session lapsed",
            Self::Network(_) => "offline",
            Self::Unavailable(_) => "service unavailable",
            Self::RateLimited(_) => "rate limited",
            Self::NotFound(_) => "not found",
            Self::Refused(_) => "refused",
            Self::SubscriptionNeeded(_) => "subscription needed",
            Self::NotInCountry(_) => "not in the user's country",
            Self::NotOffered(_) => "not offered by the service",
            Self::Encrypted(_) => "encrypted",
            Self::Protocol(_) => "not understood",
            Self::Playback(_) => "playback",
        }
    }

    /// The failure status `code` of an answer, told in `what` (`albums: HTTP 503`), as its kind:
    /// [`Protocol`](Self::Protocol) for one that says nothing more. A refused sign-in is the
    /// caller's to tell ([`NotSignedIn`](Self::NotSignedIn)): a 401 or a 403 means one on some
    /// requests only.
    pub fn answered(code: u16, what: impl std::fmt::Display) -> Self {
        let whole = || format!("unexpected response: {what}");
        Self::of_status(code, whole).unwrap_or_else(|| Self::Protocol(what.to_string()))
    }

    /// As [`answered`](Self::answered), for an answer that a song was to play from:
    /// [`Playback`](Self::Playback) for a status that says nothing more.
    pub fn playback_answered(code: u16, what: impl std::fmt::Display) -> Self {
        let whole = || format!("playback failed: {what}");
        Self::of_status(code, whole).unwrap_or_else(|| Self::Playback(what.to_string()))
    }

    fn of_status(code: u16, whole: impl Fn() -> String) -> Option<Self> {
        match code {
            403 => Some(Self::Refused(whole())),
            404 | 410 => Some(Self::NotFound(whole())),
            429 => Some(Self::RateLimited(whole())),
            500..=599 => Some(Self::Unavailable(whole())),
            _ => None,
        }
    }

    /// `what` isn't there: `no such album`.
    pub fn not_found(what: impl std::fmt::Display) -> Self {
        Self::NotFound(format!("unexpected response: {what}"))
    }

    /// The service refuses, as `why` says.
    pub fn refused(why: impl std::fmt::Display) -> Self {
        Self::Refused(format!("unexpected response: {why}"))
    }

    /// The service doesn't do this, as `why` says: `this service has no favourites`.
    pub fn not_offered(why: impl std::fmt::Display) -> Self {
        Self::NotOffered(format!("unexpected response: {why}"))
    }
}

/// Why a song can't be made ready to play or to keep: a service's error, or a reason of the app's own.
/// It keeps the error's kind as far as the one place that knows the song, which says both in the log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotReady {
    /// None for a reason of the app's own.
    kind: Option<&'static str>,
    text: String,
}

impl NotReady {
    /// What the user is shown. The log gets the kind and `song` with it, and what was being `done`
    /// with the song: `play`, `download`, `lend`.
    pub fn said_of(self, done: &str, song: &ItemId) -> String {
        let kind = self.kind.map_or(String::new(), |kind| format!("{kind}: "));
        tracing::warn!("couldn't {done} {song}: {kind}{}", self.text);
        self.text
    }
}

impl From<Error> for NotReady {
    fn from(error: Error) -> Self {
        Self {
            kind: Some(error.kind()),
            text: error.to_string(),
        }
    }
}

impl From<String> for NotReady {
    fn from(text: String) -> Self {
        Self { kind: None, text }
    }
}

impl From<&str> for NotReady {
    fn from(text: &str) -> Self {
        text.to_owned().into()
    }
}

/// `address`, or the path of one, without its query nor its fragment: for an error to name what was
/// asked. A query may be signed, name the client, or say what the user searched.
pub fn without_query(address: &str) -> &str {
    address.split(['?', '#']).next().unwrap_or_default()
}

pub type Result<T> = std::result::Result<T, Error>;

/// One connected music service: browsing, and changes to the user's account
/// (favourites, library, playlists, fewer suggestions like a song). Playback
/// is resolved separately, since each platform plays streams its own way.
#[async_trait]
pub trait Provider: Send + Sync {
    fn kind(&self) -> ProviderKind;

    async fn search(&self, query: &str) -> Result<SearchResults>;

    /// The same search, in the user's library only.
    async fn search_library(&self, query: &str) -> Result<SearchResults>;

    /// The user's saved songs (Apple library songs, SoundCloud likes, Navidrome starred).
    async fn library_tracks(&self, cursor: Option<&Cursor>) -> Result<Page<Track>>;

    /// The saved songs, the latest added first. Services that keep no such
    /// order give theirs.
    async fn library_tracks_newest(&self, cursor: Option<&Cursor>) -> Result<Page<Track>> {
        self.library_tracks(cursor).await
    }

    async fn library_albums(&self, cursor: Option<&Cursor>) -> Result<Page<Album>>;

    async fn library_playlists(&self, cursor: Option<&Cursor>) -> Result<Page<Playlist>>;

    async fn library_artists(&self, cursor: Option<&Cursor>) -> Result<Page<Artist>>;

    /// Albums and playlists, most recently added first.
    async fn recently_added(&self, cursor: Option<&Cursor>) -> Result<Page<Collection>>;

    async fn album(&self, album: &ItemId) -> Result<Album>;

    async fn album_tracks(&self, album: &ItemId) -> Result<Vec<Track>>;

    async fn artist(&self, artist: &ItemId) -> Result<ArtistDetail>;

    /// Add `id` to the user's favourites, or take it out. `id` names the
    /// service's catalog item.
    async fn set_favourite(&self, _kind: FavouriteKind, _id: &ItemId, _on: bool) -> Result<()> {
        Err(Error::not_offered("this service has no favourites"))
    }

    /// Add a catalog song, album or playlist to the user's library.
    async fn add_to_library(&self, _kind: FavouriteKind, _id: &ItemId) -> Result<()> {
        Err(Error::not_offered("this service has no library to add to"))
    }

    /// Which of these catalog albums or playlists are wholly in the library.
    async fn in_library(
        &self,
        _kind: FavouriteKind,
        _ids: &[ItemId],
    ) -> Result<Vec<(ItemId, bool)>> {
        Ok(Vec::new())
    }

    /// A song's artist and station.
    async fn song_links(&self, _song: &ItemId) -> Result<SongLinks> {
        Ok(SongLinks::default())
    }

    /// Take a song or an album out of the user's library, by its library id.
    async fn remove_from_library(&self, _library_id: &ItemId) -> Result<()> {
        Err(Error::not_offered(
            "this service has no library to remove from",
        ))
    }

    /// Make a playlist in the user's library, with `tracks` in it.
    async fn create_playlist(
        &self,
        _name: &str,
        _description: &str,
        _tracks: &[ItemId],
    ) -> Result<Playlist> {
        Err(Error::not_offered("this service's playlists can't be made"))
    }

    /// Give one of the user's playlists a new name and description; an empty
    /// description takes it away.
    async fn edit_playlist(
        &self,
        _playlist: &ItemId,
        _name: &str,
        _description: &str,
    ) -> Result<()> {
        Err(Error::not_offered(
            "this service's playlists can't be edited",
        ))
    }

    /// Take a playlist out of the user's library, for good.
    async fn delete_playlist(&self, _playlist: &ItemId) -> Result<()> {
        Err(Error::not_offered(
            "this service's playlists can't be deleted",
        ))
    }

    /// Take a song out of one of the user's playlists, by its row's id.
    async fn remove_from_playlist(&self, _playlist: &ItemId, _entry: &ItemId) -> Result<()> {
        Err(Error::not_offered(
            "this service's playlists can't be changed",
        ))
    }

    /// Add songs to one of the user's playlists, at its end.
    async fn add_to_playlist(&self, _playlist: &ItemId, _tracks: &[ItemId]) -> Result<()> {
        Err(Error::not_offered(
            "this service's playlists can't be added to",
        ))
    }

    /// Whether `id` is among the user's favourites, when the service can say.
    async fn is_favourite(&self, _kind: FavouriteKind, _id: &ItemId) -> Result<Option<bool>> {
        Ok(None)
    }

    /// Ask for less like `id`, or take that back. `id` names the catalog item.
    async fn suggest_less(&self, _kind: FavouriteKind, _id: &ItemId, _on: bool) -> Result<()> {
        Err(Error::not_offered("this service takes no such wish"))
    }

    /// Whether less like `id` was asked for, when the service can say.
    async fn suggests_less(&self, _kind: FavouriteKind, _id: &ItemId) -> Result<Option<bool>> {
        Ok(None)
    }

    /// The page of `id` on the service's website, to share; none if it has none.
    async fn share_link(&self, _kind: FavouriteKind, _id: &ItemId) -> Result<Option<String>> {
        Ok(None)
    }

    /// The radio page: stations on air, then shelves of stations and shows.
    async fn radio(&self) -> Result<Vec<Shelf>> {
        Ok(Vec::new())
    }

    /// New music, shelf by shelf, as the service's editors show it.
    async fn new_music(&self) -> Result<Vec<Shelf>> {
        Ok(Vec::new())
    }

    /// The catalogue's genres, to browse.
    async fn genres(&self) -> Result<Vec<crate::model::Genre>> {
        Ok(Vec::new())
    }

    /// A genre's charts: its top songs, albums and playlists, as shelves.
    async fn genre_charts(&self, _genre: &str) -> Result<Vec<Shelf>> {
        Ok(Vec::new())
    }

    /// The next songs of a station that plays songs, about `count` of them.
    async fn station_tracks(&self, _station: &ItemId, _count: usize) -> Result<Vec<Track>> {
        Ok(Vec::new())
    }

    /// What the service recommends, shelf by shelf. Not every service has this.
    async fn home(&self) -> Result<Vec<Shelf>> {
        Ok(Vec::new())
    }

    async fn playlist_tracks(
        &self,
        playlist: &ItemId,
        cursor: Option<&Cursor>,
    ) -> Result<Page<Track>>;

    /// Synced lyrics when the service has them. Services without lyrics keep
    /// this default.
    async fn lyrics(&self, _track: &ItemId) -> Result<Option<Lyrics>> {
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::{Error, without_query};

    #[test]
    fn a_failure_status_is_told_as_its_kind_with_the_text_it_always_had() {
        for (code, kind) in [
            (403, "refused"),
            (404, "not found"),
            (410, "not found"),
            (429, "rate limited"),
            (500, "service unavailable"),
            (503, "service unavailable"),
            (599, "service unavailable"),
        ] {
            let said = format!("albums: HTTP {code}");
            let error = Error::answered(code, &said);
            assert_eq!(error.kind(), kind, "{code}");
            assert_eq!(error.to_string(), format!("unexpected response: {said}"));
            let error = Error::playback_answered(code, &said);
            assert_eq!(error.kind(), kind, "{code}");
            assert_eq!(error.to_string(), format!("playback failed: {said}"));
        }
        for code in [0, 302, 400, 401, 418, 600] {
            let said = format!("albums: HTTP {code}");
            assert_eq!(Error::answered(code, &said), Error::Protocol(said.clone()));
            assert_eq!(Error::playback_answered(code, &said), Error::Playback(said));
        }
    }

    #[test]
    fn an_address_is_named_without_its_query() {
        for (address, named) in [
            (
                "/v1/catalog/fr/search?term=my+song&limit=25",
                "/v1/catalog/fr/search",
            ),
            ("https://api.example/x?sig=1?2#y", "https://api.example/x"),
            ("/x#y?z", "/x"),
            ("/x", "/x"),
            ("?a", ""),
            ("", ""),
        ] {
            assert_eq!(without_query(address), named);
        }
    }

    /// The frozen desktop window tells a song that waits for the network by these first words, as
    /// its replies hold no kind until the port.
    #[test]
    fn a_network_error_starts_as_the_frozen_window_expects() {
        let said = Error::Network("albums: timed out".into()).to_string();
        assert!(said.starts_with("network error"), "{said}");
    }
}
