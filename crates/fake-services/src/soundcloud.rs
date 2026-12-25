//! SoundCloud: its web player's page, its API, where tokens are renewed, its streams and its licence
//! server, each under SoundCloud's own host name, told apart by the `Host` header.

use std::collections::HashMap;
use std::ops::Deref;
use std::sync::{Arc, Mutex};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};

use crate::http::{Reply, Request, Server, file_reply, json_reply, reply};
use crate::song_file::{KEY_ID, encrypted_track};
use crate::{Library, Song, lock, number_after};

/// Items a page of a list holds: few, so that a short library takes several.
const PAGE: usize = 2;
const CLIENT_ID: &str = "madeupclientid0madeupclientid000";
const API: &str = "https://api-v2.soundcloud.com";
const MEDIA: &str = "https://media.sndcdn.com";
/// Where a song's encoded file is cut, to come in an init segment and two more.
const CUTS: [usize; 2] = [300, 700];

/// How SoundCloud lets a song be heard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Offered {
    /// A stream.
    #[default]
    Stream,
    /// A stream, and the uploader's own file to download.
    Original,
    /// A stream only a CDM reads.
    Encrypted,
    /// The start of the song only, without a subscription.
    Preview,
}

/// SoundCloud, with an account a token. The library's songs are those the user liked.
pub struct SoundCloud {
    server: Server,
    state: Arc<Mutex<State>>,
}

#[derive(Default)]
struct State {
    accounts: Vec<Account>,
    offered: HashMap<u64, Offered>,
}

struct Account {
    id: u64,
    name: String,
    /// The token that signs in now, and the one that renews it, which serves once.
    token: String,
    refresh: String,
    /// How many times it was renewed.
    renewed: u32,
    library: Library,
}

impl Deref for SoundCloud {
    type Target = Server;

    fn deref(&self) -> &Server {
        &self.server
    }
}

impl SoundCloud {
    /// Where a token is renewed.
    pub const RENEW: &str = "/oauth/token";
    /// Asked by every sign-in.
    pub const ME: &str = "/me";
    /// The catalog's search: of songs, of users, of playlists and of albums.
    pub const SEARCH: [&str; 4] = [
        "/search/tracks",
        "/search/users",
        "/search/playlists_without_albums",
        "/search/albums",
    ];

    /// SoundCloud, where `name` signs in with the token `<name>-token`, renewed with `<name>-refresh`,
    /// and likes the songs of `library`.
    pub fn start(name: &str, library: Library) -> Self {
        let state = Arc::new(Mutex::new(State::default()));
        let known = state.clone();
        let soundcloud = Self {
            server: Server::start(move |request| answer(request, &mut lock(&known))),
            state,
        };
        soundcloud.account(name, library);
        soundcloud
    }

    /// Asked for the songs that `name` likes.
    ///
    /// # Panics
    ///
    /// If `name` has no account.
    pub fn likes(&self, name: &str) -> String {
        let state = lock(&self.state);
        let account = state.accounts.iter().find(|a| a.name == name);
        let id = account.expect("an account of the fake SoundCloud").id;
        format!("/users/{id}/track_likes")
    }

    /// `name` likes the songs of `library` from now on, and has its playlists.
    pub fn account(&self, name: &str, library: Library) {
        let mut state = lock(&self.state);
        if let Some(account) = state.accounts.iter_mut().find(|a| a.name == name) {
            account.library = library;
            return;
        }
        let id = 7_000 + state.accounts.len() as u64;
        state.accounts.push(Account {
            id,
            name: name.to_owned(),
            token: format!("{name}-token"),
            refresh: format!("{name}-refresh"),
            renewed: 0,
            library,
        });
    }

    /// `name`'s token is no longer taken, as each does after a day; the one that renews it still is.
    pub fn lapse(&self, name: &str) {
        self.with(name, |a| a.token = String::new());
    }

    /// Neither of `name`'s tokens is taken any longer: signed out of everywhere.
    pub fn refuse(&self, name: &str) {
        self.with(name, |a| {
            a.token = String::new();
            a.refresh = String::new();
        });
    }

    fn with(&self, name: &str, change: impl FnOnce(&mut Account)) {
        let mut state = lock(&self.state);
        let account = state.accounts.iter_mut().find(|a| a.name == name);
        change(account.expect("an account of the fake SoundCloud"));
    }

    /// How the song `id` is heard from now on.
    pub fn offer(&self, id: u64, offered: Offered) {
        lock(&self.state).offered.insert(id, offered);
    }

    /// The song `id`'s stream as it comes when it is encrypted.
    pub fn sealed(id: u64) -> Vec<u8> {
        song_file(id).0
    }

    /// What a player reads of the song `id`'s stream, decrypted when it has to be.
    pub fn heard(id: u64) -> Vec<u8> {
        song_file(id).1
    }

    /// The uploader's own file of the song `id`.
    pub fn original(id: u64) -> Vec<u8> {
        let mut file = b"RIFF".to_vec();
        file.extend((0..9_000_u64).map(|i| (i * id % 249) as u8));
        file
    }
}

fn song_file(id: u64) -> (Vec<u8>, Vec<u8>) {
    encrypted_track(2, 3, 100 + (id % 500) as u32)
}

fn answer(request: &Request, state: &mut State) -> Reply {
    let path = request.place();
    match request.host_name() {
        "soundcloud.com" => reply(
            200,
            &format!(r#"[{{"hydratable":"apiClient","data":{{"id":"{CLIENT_ID}"}}}}]"#),
        ),
        "secure.soundcloud.com" => renew(request, state),
        "license.media-streaming.soundcloud.cloud" => reply(200, "").bytes(KEY_ID.to_vec()),
        "media.sndcdn.com" => media(request, state),
        "api-v2.soundcloud.com" => {
            let token = request
                .header("authorization")
                .and_then(|t| t.strip_prefix("OAuth "))
                .unwrap_or_default();
            let account = state.accounts.iter().find(|a| a.token == token);
            let known = request.query("client_id").as_deref() == Some(CLIENT_ID);
            let Some(account) = account.filter(|_| known && !token.is_empty()) else {
                return reply(401, "");
            };
            match api(request, path, state, account) {
                Some(json) => json_reply(&json),
                None => reply(404, ""),
            }
        }
        _ => reply(404, ""),
    }
}

/// A new pair of tokens for a refresh token that is good, once.
fn renew(request: &Request, state: &mut State) -> Reply {
    let form = String::from_utf8_lossy(&request.body).into_owned();
    let refresh = form
        .split('&')
        .find_map(|pair| pair.strip_prefix("refresh_token="))
        .unwrap_or_default();
    let account = state.accounts.iter_mut().find(|a| a.refresh == refresh);
    let Some(account) = account.filter(|_| !refresh.is_empty()) else {
        return reply(400, "");
    };
    account.renewed += 1;
    account.token = format!("{}-token-{}", account.name, account.renewed);
    account.refresh = format!("{}-refresh-{}", account.name, account.renewed);
    json_reply(&json!({ "access_token": account.token, "refresh_token": account.refresh }))
}

/// A song's stream: its HLS playlist and its parts, clear or encrypted; or the uploader's file.
fn media(request: &Request, state: &State) -> Reply {
    let name = &request.place()[1..];
    let (id, part) = name.split_once('/').unwrap_or((name, ""));
    let id: u64 = id.parse().unwrap_or(0);
    let encrypted = state.offered.get(&id) == Some(&Offered::Encrypted);
    let (sealed, clear) = song_file(id);
    let file = if encrypted { sealed } else { clear };
    let [a, b] = CUTS;
    match part {
        "original" => file_reply(request, &SoundCloud::original(id), "audio/wav"),
        "init" => file_reply(request, &file[..a], "audio/mp4"),
        "0" => file_reply(request, &file[a..b], "audio/mp4"),
        "1" => file_reply(request, &file[b..], "audio/mp4"),
        "playlist" => {
            let key = match encrypted {
                true => format!(
                    "#EXT-X-KEY:METHOD=SAMPLE-AES-CTR,KEYFORMAT=\"urn:uuid:edef8ba9-79d6-4ace-a3c8-27dcd51d21ed\",URI=\"data:text/plain;base64,{}\"\n",
                    STANDARD.encode("a made-up pssh box")
                ),
                false => String::new(),
            };
            reply(
                200,
                &format!(
                    "#EXTM3U\n{key}#EXT-X-MAP:URI=\"{MEDIA}/{id}/init\"\n#EXTINF:9.9,\n{MEDIA}/{id}/0\n\
                     #EXTINF:9.9,\n{MEDIA}/{id}/1\n#EXT-X-ENDLIST\n"
                ),
            )
        }
        _ => reply(404, ""),
    }
}

/// What the API answers; none for what it doesn't have.
fn api(request: &Request, path: &str, state: &State, account: &Account) -> Option<Value> {
    let mine = format!("/users/{}/", account.id);
    let track = |song: &Song| track(state, song);
    let find = |id| state.accounts.iter().find_map(|a| a.library.song(id));
    if let Some(list) = path.strip_prefix(mine.as_str()) {
        // The last liked first.
        let liked = account.library.songs.iter().rev();
        return Some(match list {
            "track_likes" | "likes" => paged(
                request,
                liked
                    .map(|s| json!({ "created_at": "2026-01-01T00:00:00Z", "track": track(s) }))
                    .collect(),
            ),
            "playlists" => paged(
                request,
                account
                    .library
                    .playlists
                    .iter()
                    .map(|p| {
                        json!({ "id": p.id, "title": p.name, "track_count": p.songs.len(),
                            "user": user(account) })
                    })
                    .collect(),
            ),
            _ => return None,
        });
    }
    if let Some(id) = number_after(path, "/playlists/") {
        let songs = account.library.playlist_songs(id)?;
        let songs: Vec<Value> = songs.into_iter().map(track).collect();
        return Some(json!({ "id": id, "title": "", "tracks": songs, "user": user(account) }));
    }
    if let Some(rest) = path.strip_prefix("/tracks/") {
        return match rest.strip_suffix("/download") {
            Some(id) => Some(json!({ "redirectUri": format!("{MEDIA}/{id}/original") })),
            None => find(rest.parse().ok()?).map(track),
        };
    }
    if let Some(id) = path.strip_prefix("/media/") {
        let mut at = json!({ "url": format!("{MEDIA}/{id}/playlist") });
        if state.offered.get(&id.parse().ok()?) == Some(&Offered::Encrypted) {
            at["licenseAuthToken"] = "made-up-licence-token".into();
        }
        return Some(at);
    }
    match path {
        "/me" => Some(user(account)),
        "/tracks" => {
            let ids = request.query("ids")?;
            let songs = ids.split(',').filter_map(|id| find(id.parse().ok()?));
            Some(songs.map(track).collect())
        }
        "/search/tracks" => {
            let words = request.query("q")?;
            let mut songs: Vec<&Song> = Vec::new();
            for song in state
                .accounts
                .iter()
                .flat_map(|a| a.library.matching(&words))
            {
                if !songs.iter().any(|s| s.id == song.id) {
                    songs.push(song);
                }
            }
            Some(json!({ "collection": songs.into_iter().map(track).collect::<Vec<_>>() }))
        }
        "/search/users" | "/search/playlists_without_albums" | "/search/albums" => {
            Some(json!({ "collection": [] }))
        }
        _ => None,
    }
}

fn user(account: &Account) -> Value {
    json!({ "id": account.id, "username": account.name })
}

fn track(state: &State, song: &Song) -> Value {
    let offered = state.offered.get(&song.id).copied().unwrap_or_default();
    json!({
        "id": song.id, "title": song.title, "duration": 200_000,
        "user": { "id": 1, "username": song.artist },
        "publisher_metadata": { "artist": song.artist, "album_title": song.album },
        "downloadable": offered == Offered::Original,
        "has_downloads_left": offered == Offered::Original,
        "policy": if offered == Offered::Preview { "SNIP" } else { "ALLOW" },
        "media": { "transcodings": [{
            "url": format!("{API}/media/{}", song.id), "preset": "aac_160k", "quality": "sq",
            "snipped": offered == Offered::Preview,
            "format": {
                "protocol": if offered == Offered::Encrypted { "ctr-encrypted-hls" } else { "hls" },
                "mime_type": "audio/mp4; codecs=\"mp4a.40.2\"",
            },
        }]},
    })
}

/// The page of `items` that `request` asks for, with the address of the next one.
fn paged(request: &Request, items: Vec<Value>) -> Value {
    let from: usize = request
        .query("offset")
        .and_then(|n| n.parse().ok())
        .unwrap_or(0);
    let total = items.len();
    let page: Vec<Value> = items.into_iter().skip(from).take(PAGE).collect();
    let next =
        (from + PAGE < total).then(|| format!("{API}{}?offset={}", request.place(), from + PAGE));
    json!({ "collection": page, "next_href": next })
}
