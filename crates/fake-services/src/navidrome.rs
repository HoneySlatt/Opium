//! A Navidrome server: the slice of the Subsonic API that Opium asks for.

use std::collections::HashMap;
use std::ops::Deref;
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};

use crate::http::{Reply, Request, Server, file_reply, json_reply, reply};
use crate::{Library, Song, lock};

/// The server, with an account a user name. It takes any password of a user it knows.
pub struct Navidrome {
    server: Server,
    accounts: Arc<Mutex<HashMap<String, Library>>>,
}

impl Deref for Navidrome {
    type Target = Server;

    fn deref(&self) -> &Server {
        &self.server
    }
}

impl Navidrome {
    /// A server where `user` has `library`.
    pub fn start(user: &str, library: Library) -> Self {
        let accounts = Arc::new(Mutex::new(HashMap::from([(user.to_owned(), library)])));
        let known = accounts.clone();
        Self {
            server: Server::start(move |request| answer(request, &lock(&known))),
            accounts,
        }
    }

    /// The address to sign in with.
    pub fn url(&self) -> String {
        format!("http://127.0.0.1:{}", self.port())
    }

    /// `user` has `library` from now on.
    pub fn account(&self, user: &str, library: Library) {
        lock(&self.accounts).insert(user.to_owned(), library);
    }

    /// `user`'s sign-in is refused from now on, as after a password changed on the server.
    pub fn refuse(&self, user: &str) {
        lock(&self.accounts).remove(user);
    }

    /// Where the server answers `view`, as `getPlaylists`: to hold it, or to make it fail.
    pub fn view(view: &str) -> String {
        format!("/rest/{view}.view")
    }

    /// The file of the song `id`, as the server keeps it.
    pub fn file(id: u64) -> Vec<u8> {
        let mut file = b"fLaC".to_vec();
        file.extend((0..40_000_u64).map(|i| (i * id % 251) as u8));
        file
    }
}

fn answer(request: &Request, accounts: &HashMap<String, Library>) -> Reply {
    let Some(view) = request
        .place()
        .strip_prefix("/rest/")
        .and_then(|view| view.strip_suffix(".view"))
    else {
        // Not the Subsonic API (the server's own, for a session): absent.
        return reply(404, "");
    };
    let user = request.query("u").unwrap_or_default();
    let Some(library) = accounts.get(&user) else {
        return said(json!({
            "status": "failed",
            "error": { "code": 40, "message": "Wrong username or password" },
        }));
    };
    let id = request.query("id").unwrap_or_default();
    let id = |kind: &str| id.strip_prefix(kind).and_then(|id| id.parse::<u64>().ok());
    let number = |name: &str| request.query(name).and_then(|n| n.parse::<usize>().ok());
    let missing = || {
        said(json!({ "status": "failed", "error": { "code": 70, "message": "data not found" } }))
    };
    let body = match view {
        "ping" => json!({}),
        "getPlaylists" => {
            json!({ "playlists": { "playlist": library.playlists.iter().map(|p| json!({
            "id": format!("pl-{}", p.id), "name": p.name, "owner": user, "songCount": p.songs.len(),
        })).collect::<Vec<_>>() }})
        }
        "getPlaylist" => {
            let Some(songs) = id("pl-").and_then(|id| library.playlist_songs(id)) else {
                return missing();
            };
            json!({ "playlist": { "id": request.query("id"), "name": "", "entry": listed(library, &songs) }})
        }
        "search3" => {
            let words = request.query("query").unwrap_or_default();
            let songs = library.matching(&words);
            let (from, count) = (number("songOffset"), number("songCount"));
            let page: Vec<&Song> = songs
                .into_iter()
                .skip(from.unwrap_or(0))
                .take(count.unwrap_or(20))
                .collect();
            json!({ "searchResult3": { "song": listed(library, &page) }})
        }
        "getAlbumList2" => {
            let mut albums = library.albums();
            if request.query("type").as_deref() == Some("newest") {
                albums.reverse();
            }
            let albums: Vec<Value> = albums
                .iter()
                .skip(number("offset").unwrap_or(0))
                .take(number("size").unwrap_or(10))
                .map(|(id, songs)| album(*id, songs))
                .collect();
            json!({ "albumList2": { "album": albums }})
        }
        "getAlbum" => {
            let found = id("al-").and_then(|id| Some((id, library.album(id)?)));
            let Some((id, songs)) = found else {
                return missing();
            };
            let mut album = album(id, &songs);
            album["song"] = listed(library, &songs);
            json!({ "album": album })
        }
        "getArtists" => {
            let artists: Vec<Value> = library
                .artists()
                .iter()
                .map(|name| json!({ "id": format!("ar-{name}"), "name": name }))
                .collect();
            json!({ "artists": { "index": [{ "name": "A", "artist": artists }] }})
        }
        "getStarred2" => json!({ "starred2": {} }),
        "stream" => {
            let Some(song) = id("so-").and_then(|id| library.song(id)) else {
                return missing();
            };
            return file_reply(request, &Navidrome::file(song.id), "audio/flac");
        }
        _ => return missing(),
    };
    let mut body = body;
    body["status"] = "ok".into();
    said(body)
}

fn said(mut body: Value) -> Reply {
    body["version"] = "1.16.1".into();
    json_reply(&json!({ "subsonic-response": body }))
}

fn listed(library: &Library, songs: &[&Song]) -> Value {
    let albums = library.albums();
    songs
        .iter()
        .map(|s| {
            let album = albums.iter().find(|(_, songs)| songs[0].album == s.album);
            json!({
                "id": format!("so-{}", s.id), "title": s.title, "artist": s.artist, "album": s.album,
                "albumId": album.map(|(id, _)| format!("al-{id}")), "suffix": "flac",
                "duration": 200,
            })
        })
        .collect()
}

fn album(id: u64, songs: &[&Song]) -> Value {
    json!({
        "id": format!("al-{id}"), "name": songs[0].album, "artist": songs[0].artist,
        "songCount": songs.len(),
    })
}
