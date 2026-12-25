//! Apple Music: the web player's page, the API, the playback service, the licence server and the songs'
//! files, each under Apple's own host name, told apart by the `Host` header.

use std::collections::{HashMap, HashSet};
use std::ops::Deref;
use std::sync::{Arc, Mutex};

use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use serde_json::{Value, json};

use crate::http::{Reply, Request, Server, file_reply, json_reply, reply};
use crate::song_file::{KEY_ID, encrypted_track};
use crate::{Library, Song, lock};

/// Items a page of a list holds: few, so that a short library takes several.
const PAGE: usize = 2;
const SCRIPT: &str = "/assets/index~t35t.js";
const LICENCE: &str = "/WebObjects/MZPlay.woa/wa/acquireWebPlaybackLicense";
const PLAYBACK: &str = "/WebObjects/MZPlay.woa/wa/webPlayback";

/// Apple Music, with an account a user token. Its storefront is `zz`.
///
/// The catalog has every account's songs. A song's catalog id is its number, its library id `i.` and
/// its number.
pub struct AppleMusic {
    server: Server,
    state: Arc<Mutex<State>>,
}

#[derive(Default)]
struct State {
    accounts: HashMap<String, Library>,
    subscribed: HashSet<String>,
    /// Songs the catalog no longer plays, though a library does.
    withdrawn: HashSet<u64>,
}

impl Deref for AppleMusic {
    type Target = Server;

    fn deref(&self) -> &Server {
        &self.server
    }
}

impl AppleMusic {
    /// Asked for the licence of a song.
    pub const LICENCE: &str = LICENCE;
    /// Asked for how a song plays.
    pub const PLAYBACK: &str = PLAYBACK;
    /// Asked whether the subscription is active.
    pub const SUBSCRIPTION: &str = "/v1/me/account";
    /// Asked by every sign-in.
    pub const STOREFRONT: &str = "/v1/me/storefront";
    /// The library's songs.
    pub const SONGS: &str = "/v1/me/library/songs";
    /// The catalog's search.
    pub const SEARCH: &str = "/v1/catalog/zz/search";

    /// Apple Music, where the account of `token` has `library` and a subscription.
    pub fn start(token: &str, library: Library) -> Self {
        let state = Arc::new(Mutex::new(State::default()));
        let known = state.clone();
        let apple = Self {
            server: Server::start(move |request| answer(request, &lock(&known))),
            state,
        };
        apple.account(token, library);
        apple
    }

    /// The account of `token` has `library` from now on, and a subscription.
    pub fn account(&self, token: &str, library: Library) {
        let mut state = lock(&self.state);
        state.accounts.insert(token.to_owned(), library);
        state.subscribed.insert(token.to_owned());
    }

    /// The account of `token` isn't let in from now on: its sign-in lapsed.
    pub fn refuse(&self, token: &str) {
        lock(&self.state).accounts.remove(token);
    }

    /// The subscription of `token`'s account ends.
    pub fn unsubscribe(&self, token: &str) {
        lock(&self.state).subscribed.remove(token);
    }

    /// The catalog no longer plays the song `id`; a library that has it still does.
    pub fn withdraw(&self, id: u64) {
        lock(&self.state).withdrawn.insert(id);
    }

    /// The file of the song `id`, as Apple serves it: encrypted.
    pub fn sealed(id: u64) -> Vec<u8> {
        file(id).0
    }

    /// What a player reads of the song `id` once decrypted.
    pub fn heard(id: u64) -> Vec<u8> {
        file(id).1
    }
}

/// The file of the song `id`, encrypted, and as a player should read it: its samples' size tells one
/// song from another.
fn file(id: u64) -> (Vec<u8>, Vec<u8>) {
    encrypted_track(2, 3, 100 + (id % 500) as u32)
}

/// A developer token, signed ES256 as far as its header says, good for ten years from 2026.
fn developer_token() -> String {
    let part = |json: Value| URL_SAFE_NO_PAD.encode(json.to_string());
    format!(
        "{}.{}.{}",
        part(json!({ "alg": "ES256", "kid": "MADEUPKID1", "typ": "JWT" })),
        part(json!({ "iss": "MADEUPTEAM", "exp": 2_082_758_400_u64 })),
        URL_SAFE_NO_PAD.encode([0x5a_u8; 64]),
    )
}

fn answer(request: &Request, state: &State) -> Reply {
    let token = request
        .header("media-user-token")
        .or_else(|| request.header("x-apple-music-user-token"));
    let account = token.and_then(|token| Some((token, state.accounts.get(token)?)));
    match request.host_name() {
        "music.apple.com" => match request.place() {
            "/" => reply(
                200,
                &format!(r#"<script type="module" src="{SCRIPT}"></script>"#),
            ),
            SCRIPT => reply(200, &format!("const t=\"{}\";", developer_token())),
            _ => reply(404, ""),
        },
        "amp-api.music.apple.com" => {
            if request.bearer().is_none() {
                return reply(401, "");
            }
            let Some((token, library)) = account else {
                return reply(403, "");
            };
            match api(request, state, token, library) {
                Some(json) => json_reply(&json),
                None => reply(404, ""),
            }
        }
        "play.music.apple.com" if request.place() == PLAYBACK => match account {
            Some((_, library)) => playback(request, state, library),
            None => reply(403, ""),
        },
        "play.itunes.apple.com" if request.place() == LICENCE => match account {
            // The fake CDM of `widevine` takes a key's id for its licence.
            Some(_) => json_reply(&json!({ "license": STANDARD.encode(KEY_ID) })),
            None => reply(403, ""),
        },
        "aod-ssl.itunes.apple.com" => {
            let Some((name, kind)) = request.place()[1..].split_once('.') else {
                return reply(404, "");
            };
            let id = name.parse().unwrap_or(0);
            match kind {
                "m3u8" => reply(200, &playlist(id)),
                _ => file_reply(request, &file(id).0, "video/mp4"),
            }
        }
        _ => reply(404, ""),
    }
}

fn playlist(id: u64) -> String {
    let key = STANDARD.encode(KEY_ID);
    format!(
        "#EXTM3U\n#EXT-X-TARGETDURATION:10\n\
         #EXT-X-KEY:METHOD=ISO-23001-7,URI=\"skd://made-up.example/k,{key}\"\n\
         #EXT-X-MAP:URI=\"{id}.mp4\",BYTERANGE=\"700@0\"\n#EXTINF:9.9,\n\
         #EXT-X-BYTERANGE:5000@700\n{id}.mp4\n#EXT-X-ENDLIST\n"
    )
}

/// How a song plays: asked by its catalog id, or by its library's.
fn playback(request: &Request, state: &State, library: &Library) -> Reply {
    let asked = request.json();
    let catalog = asked["salableAdamId"]
        .as_str()
        .and_then(|id| id.parse().ok());
    let owned = asked["universalLibraryId"]
        .as_str()
        .and_then(|id| id.strip_prefix("i.")?.parse().ok());
    let id = match (catalog, owned) {
        (Some(id), _) => {
            Some(id).filter(|id| find(state, *id).is_some() && !state.withdrawn.contains(id))
        }
        (None, Some(id)) => library.song(id).map(|s| s.id),
        (None, None) => None,
    };
    let Some(id) = id else {
        return json_reply(&json!({ "failureType": "3077" }));
    };
    json_reply(&json!({ "songList": [{ "songId": id, "assets": [{
        "flavor": "28:ctrp256",
        "URL": format!("http://aod-ssl.itunes.apple.com:{}/{id}.m3u8", request.port()),
    }]}]}))
}

/// The song `id` of the catalog.
fn find(state: &State, id: u64) -> Option<&Song> {
    state.accounts.values().find_map(|library| library.song(id))
}

/// What the API answers; none for what it doesn't have.
fn api(request: &Request, state: &State, token: &str, library: &Library) -> Option<Value> {
    let path = request.place();
    if let Some(mine) = path.strip_prefix("/v1/me/library/") {
        return my_library(request, mine, library);
    }
    match path {
        "/v1/me/storefront" => Some(json!({ "data": [{ "id": "zz", "type": "storefronts" }] })),
        "/v1/me/account" => Some(json!({
            "data": [], "meta": { "subscription": { "active": state.subscribed.contains(token) } },
        })),
        "/v1/catalog/zz/songs" => {
            let ids = request.query("ids")?;
            let songs: Vec<Value> = ids
                .split(',')
                .filter_map(|id| find(state, id.parse().ok()?))
                .map(catalog_song)
                .collect();
            Some(json!({ "data": songs }))
        }
        "/v1/catalog/zz/search" => {
            let words = request.query("term")?;
            let mut songs: Vec<&Song> = Vec::new();
            for song in state.accounts.values().flat_map(|l| l.matching(&words)) {
                if !songs.iter().any(|s| s.id == song.id) {
                    songs.push(song);
                }
            }
            songs.sort_by_key(|s| s.id);
            let songs: Vec<Value> = songs.into_iter().map(catalog_song).collect();
            Some(json!({ "results": { "songs": { "data": songs } } }))
        }
        _ => None,
    }
}

fn my_library(request: &Request, path: &str, library: &Library) -> Option<Value> {
    let newest_first = request.query("sort").as_deref() == Some("-dateAdded");
    match path {
        "songs" => {
            let mut songs: Vec<&Song> = library.songs.iter().collect();
            if newest_first {
                songs.reverse();
            }
            Some(paged(request, all_songs(library, &songs)))
        }
        "albums" => Some(paged(request, all_albums(library))),
        "artists" => {
            let artists = library.artists().into_iter().enumerate();
            Some(paged(
                request,
                artists
                    .map(|(n, name)| {
                        json!({ "id": format!("r.{n}"), "type": "library-artists",
                            "attributes": { "name": name } })
                    })
                    .collect(),
            ))
        }
        "playlists" => Some(paged(
            request,
            library
                .playlists
                .iter()
                .map(|p| {
                    json!({ "id": format!("p.{}", p.id), "type": "library-playlists",
                        "attributes": { "name": p.name, "canEdit": true } })
                })
                .collect(),
        )),
        "recently-added" => {
            let mut albums = all_albums(library);
            albums.reverse();
            Some(paged(request, albums))
        }
        "search" => {
            let songs = library.matching(&request.query("term")?);
            let songs = all_songs(library, &songs);
            Some(json!({ "results": { "library-songs": { "data": songs } } }))
        }
        _ => {
            if let Some(id) = path
                .strip_prefix("playlists/p.")
                .and_then(|rest| rest.strip_suffix("/tracks"))
            {
                let songs = library.playlist_songs(id.parse().ok()?)?;
                return Some(paged(request, all_songs(library, &songs)));
            }
            let album = path.strip_prefix("albums/l.")?;
            let (id, tracks) = match album.strip_suffix("/tracks") {
                Some(id) => (id, true),
                None => (album, false),
            };
            let id = id.parse().ok()?;
            let songs = library.album(id)?;
            Some(match tracks {
                true => paged(request, all_songs(library, &songs)),
                false => json!({ "data": [library_album(id, &songs)] }),
            })
        }
    }
}

/// The page of `items` that `request` asks for, with where the next one starts.
fn paged(request: &Request, items: Vec<Value>) -> Value {
    let from: usize = request
        .query("offset")
        .and_then(|n| n.parse().ok())
        .unwrap_or(0);
    let total = items.len();
    let page: Vec<Value> = items.into_iter().skip(from).take(PAGE).collect();
    let mut body = json!({ "data": page, "meta": { "total": total } });
    if from + PAGE < total {
        body["next"] = format!("{}?offset={}", request.place(), from + PAGE).into();
    }
    body
}

fn catalog_song(song: &Song) -> Value {
    json!({ "id": song.id.to_string(), "type": "songs", "attributes": {
        "name": song.title, "artistName": song.artist, "albumName": song.album,
        "durationInMillis": 200_000,
    }})
}

fn all_songs(library: &Library, songs: &[&Song]) -> Vec<Value> {
    let albums = library.albums();
    songs
        .iter()
        .map(|song| {
            let mut row = catalog_song(song);
            row["id"] = format!("i.{}", song.id).into();
            row["type"] = "library-songs".into();
            row["attributes"]["playParams"] = json!({ "catalogId": song.id.to_string() });
            if let Some((album, _)) = albums
                .iter()
                .find(|(_, songs)| songs[0].album == song.album)
            {
                row["relationships"] =
                    json!({ "albums": { "data": [{ "id": format!("l.{album}") }] } });
            }
            row
        })
        .collect()
}

fn all_albums(library: &Library) -> Vec<Value> {
    let albums = library.albums().into_iter();
    albums
        .map(|(id, songs)| library_album(id, &songs))
        .collect()
}

fn library_album(id: u64, songs: &[&Song]) -> Value {
    json!({ "id": format!("l.{id}"), "type": "library-albums", "attributes": {
        "name": songs[0].album, "artistName": songs[0].artist, "trackCount": songs.len(),
    }})
}
