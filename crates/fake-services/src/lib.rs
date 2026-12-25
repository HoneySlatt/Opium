//! Apple Music, SoundCloud and Navidrome as small servers on this machine, and a fake browser to sign in
//! with, for the tests of Opium's own code talking to them
//! ([ADR-0094](../../../docs/adr/0094-todays-behaviour-recorded-before-the-port.md)).
//!
//! They answer what Opium expects of the services, no more: a test that passes over them says nothing of
//! the services themselves. Nothing here leaves the machine, and every sign-in, song and key is made up.
//!
//! `apple-music` and `soundcloud`, built with their `fake` feature, send every request to the port given
//! to their `fake::reach`; Navidrome needs none, as the user types its address.

pub mod accounts;
pub mod browser;
pub mod http;
pub mod scenario;
pub mod song_file;

mod apple;
mod navidrome;
mod soundcloud;

pub use apple::AppleMusic;
pub use navidrome::Navidrome;
pub use soundcloud::{Offered, SoundCloud};

/// A song a service has. Its id is a number, which each service writes its own way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Song {
    pub id: u64,
    pub title: String,
    pub artist: String,
    pub album: String,
}

/// The song `id`, titled `title`, by `artist`, on `album`.
pub fn song(id: u64, title: &str, artist: &str, album: &str) -> Song {
    Song {
        id,
        title: title.to_owned(),
        artist: artist.to_owned(),
        album: album.to_owned(),
    }
}

/// A playlist of the account's: its id, its name and the ids of its songs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Playlist {
    pub id: u64,
    pub name: String,
    pub songs: Vec<u64>,
}

/// What an account has in its library, the last added last.
#[derive(Debug, Clone, Default)]
pub struct Library {
    pub songs: Vec<Song>,
    pub playlists: Vec<Playlist>,
}

impl Library {
    pub fn of(songs: impl IntoIterator<Item = Song>) -> Self {
        Self {
            songs: songs.into_iter().collect(),
            playlists: Vec::new(),
        }
    }

    /// This library with the playlist `id`, named `name`, of `songs`.
    pub fn with_playlist(mut self, id: u64, name: &str, songs: &[u64]) -> Self {
        self.playlists.push(Playlist {
            id,
            name: name.to_owned(),
            songs: songs.to_vec(),
        });
        self
    }

    fn song(&self, id: u64) -> Option<&Song> {
        self.songs.iter().find(|s| s.id == id)
    }

    /// The songs of the playlist `id`, in its order; none if there is no such playlist.
    fn playlist_songs(&self, id: u64) -> Option<Vec<&Song>> {
        let playlist = self.playlists.iter().find(|p| p.id == id)?;
        Some(
            playlist
                .songs
                .iter()
                .filter_map(|id| self.song(*id))
                .collect(),
        )
    }

    /// The albums, in the order they came, each with its songs. An album's id is its first song's.
    fn albums(&self) -> Vec<(u64, Vec<&Song>)> {
        let mut albums: Vec<(u64, Vec<&Song>)> = Vec::new();
        for song in &self.songs {
            match albums.iter_mut().find(|(_, s)| s[0].album == song.album) {
                Some((_, songs)) => songs.push(song),
                None => albums.push((song.id, vec![song])),
            }
        }
        albums
    }

    fn album(&self, id: u64) -> Option<Vec<&Song>> {
        let album = self.albums().into_iter().find(|(a, _)| *a == id);
        album.map(|(_, songs)| songs)
    }

    /// The artists, in the order they came, each once.
    fn artists(&self) -> Vec<&str> {
        let mut artists: Vec<&str> = Vec::new();
        for song in &self.songs {
            if !artists.contains(&song.artist.as_str()) {
                artists.push(&song.artist);
            }
        }
        artists
    }

    /// The songs whose title or artist has `words` in it, whatever the case.
    fn matching(&self, words: &str) -> Vec<&Song> {
        let words = words.to_lowercase();
        self.songs
            .iter()
            .filter(|s| {
                s.title.to_lowercase().contains(&words) || s.artist.to_lowercase().contains(&words)
            })
            .collect()
    }
}

fn lock<T>(m: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The number that ends `path` after `before`, as in `/tracks/12`.
fn number_after(path: &str, before: &str) -> Option<u64> {
    path.strip_prefix(before)?.parse().ok()
}
