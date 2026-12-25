//! What the tests share: the crate's own client pointed at a local HTTP server standing in for
//! Apple's hosts, made-up developer tokens, and a seeded generator of damaged inputs.
//!
//! The server listens on `127.0.0.1` only. The client resolves every Apple host the crate
//! names, and `elsewhere.example` (the host a redirect off Apple's goes to), to it, and uses
//! no proxy: nothing a test does leaves the machine.

use std::net::SocketAddr;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;

pub(crate) use fake_services::http::{Reply, Request, Server as TestServer, json_reply, reply};
pub(crate) use fake_services::song_file::encrypted_track;

use crate::{AppleMusic, Hosts};

/// Where the crate finds Apple's hosts on a local server.
pub(crate) trait Local {
    /// Apple's hosts, all at this server.
    fn hosts(&self) -> Hosts;
    /// The web player's address at this server.
    fn web_player(&self) -> String;
}

impl Local for TestServer {
    fn hosts(&self) -> Hosts {
        Hosts::local(self.port())
    }

    fn web_player(&self) -> String {
        self.hosts().web_player
    }
}

/// The hosts the test client sends to the local server.
const LOCAL_HOSTS: [&str; 6] = [
    "amp-api.music.apple.com",
    "music.apple.com",
    "play.music.apple.com",
    "play.itunes.apple.com",
    "aod-ssl.itunes.apple.com",
    "elsewhere.example",
];

/// The user token the tests' accounts have.
pub(crate) const USER_TOKEN: &str = "TEST-USER-TOKEN";

/// The script the local web player names.
pub(crate) const SCRIPT: &str = "/assets/index~t35t.js";

/// The crate's own client, its user agent and redirect policy included, sending Apple's
/// hosts to the local server on `port`.
pub(crate) fn test_client(port: u16) -> reqwest::Client {
    let local = SocketAddr::from(([127, 0, 0, 1], port));
    LOCAL_HOSTS
        .iter()
        .fold(crate::client_builder(), |builder, host| {
            builder.resolve(host, local)
        })
        .no_proxy()
        .build()
        .expect("the test client")
}

/// A made-up developer token, signed ES256 as far as its header says, expiring at `exp`
/// (seconds since 1970).
pub(crate) fn fake_token(exp: u64) -> String {
    let header = r#"{"alg":"ES256","kid":"MADEUPKID1","typ":"JWT"}"#;
    let payload = serde_json::json!({
        "iss": "MADEUPTEAM",
        "iat": exp.saturating_sub(6_000_000),
        "exp": exp,
        "root_https_origin": ["example.org"],
    });
    let signature = [0x5a_u8; 64];
    format!(
        "{}.{}.{}",
        URL_SAFE_NO_PAD.encode(header),
        URL_SAFE_NO_PAD.encode(payload.to_string()),
        URL_SAFE_NO_PAD.encode(signature)
    )
}

/// A token that expires in 70 days.
pub(crate) fn lasting_token() -> String {
    fake_token(seconds_from_now(70 * 24 * 3600))
}

/// The time `seconds` from now, in seconds since 1970.
pub(crate) fn seconds_from_now(seconds: u64) -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("after 1970")
        .as_secs()
        + seconds
}

/// What every account's connection asks the local server: the web player's page and script,
/// holding `token`, and the storefront. `None` for any other request.
pub(crate) fn web_player_and_storefront(request: &Request, token: &str) -> Option<Reply> {
    match (request.host_name(), request.path.as_str()) {
        ("music.apple.com", "/") => Some(reply(
            200,
            &format!("<html><head><script type=\"module\" crossorigin src=\"{SCRIPT}\"></script>"),
        )),
        ("music.apple.com", SCRIPT) => Some(reply(200, &format!("const t=\"{token}\";"))),
        ("amp-api.music.apple.com", "/v1/me/storefront") => Some(json_reply(
            &serde_json::json!({ "data": [{ "id": "zz", "type": "storefronts" }] }),
        )),
        _ => None,
    }
}

/// An account connected through `server`, which must answer as
/// [`web_player_and_storefront`] does.
pub(crate) async fn apple_music(server: &TestServer) -> AppleMusic {
    AppleMusic::connect_through(
        test_client(server.port()),
        server.hosts(),
        USER_TOKEN.into(),
    )
    .await
    .expect("the test account connects")
}

/// A server answering as [`web_player_and_storefront`] with a lasting token, and as
/// `handler` otherwise.
pub(crate) fn apple_server(
    handler: impl Fn(&Request) -> Reply + Send + Sync + 'static,
) -> TestServer {
    let token = lasting_token();
    TestServer::start(move |request| {
        web_player_and_storefront(request, &token).unwrap_or_else(|| handler(request))
    })
}

/// A seeded generator (xorshift64*): the same seed, the same inputs, on every run.
pub(crate) struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed.max(1))
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// A number below `n`, which must not be 0.
    pub fn below(&mut self, n: usize) -> usize {
        (self.next_u64() % n as u64) as usize
    }

    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len())]
    }
}

/// Text that readers find hard: huge numbers, empty and very long strings, and the bytes
/// their formats give a meaning to.
const AWKWARD: [&str; 16] = [
    "",
    "0",
    "-1",
    "18446744073709551616",
    "99999999999999999999999999999",
    "4294967296",
    "1e400",
    ",",
    ".",
    "=",
    "\"",
    "\n",
    "#EXT-X-KEY:METHOD=NONE\n",
    "eyJ",
    "<script type=module src=",
    "%5B",
];

/// The longest a repeat makes a damaged input.
const LARGEST_DAMAGED: usize = 256 * 1024;

/// `seed`, damaged once: bytes flipped, cut short, a part repeated, removed or moved, or
/// awkward text put in.
pub(crate) fn mutate_bytes(rng: &mut Rng, seed: &[u8]) -> Vec<u8> {
    let mut out = seed.to_vec();
    let at = |rng: &mut Rng, len: usize| rng.below(len + 1);
    match rng.below(8) {
        0 if !out.is_empty() => {
            for _ in 0..=rng.below(4) {
                let i = rng.below(out.len());
                out[i] ^= 1 << rng.below(8);
            }
        }
        1 => out.truncate(at(rng, seed.len())),
        2 => {
            let start = at(rng, out.len());
            let end = start + rng.below(out.len() - start + 1);
            let part = out[start..end].to_vec();
            // Up to 64 times, within a quarter of a megabyte: long enough, and the tests stay quick.
            for _ in 0..=rng.below(64) {
                if out.len() + part.len() > LARGEST_DAMAGED {
                    break;
                }
                out.splice(end..end, part.iter().copied());
            }
        }
        3 => {
            let start = at(rng, out.len());
            let end = start + rng.below(out.len() - start + 1);
            out.drain(start..end);
        }
        4 => {
            let text = rng.pick(&AWKWARD).as_bytes().to_vec();
            let i = at(rng, out.len());
            out.splice(i..i, text);
        }
        5 => {
            let long = vec![*rng.pick(b"a9=,.-_\"/"); 1 + rng.below(30_000)];
            let i = at(rng, out.len());
            out.splice(i..i, long);
        }
        6 => {
            let i = at(rng, out.len());
            let random: Vec<u8> = (0..rng.below(16)).map(|_| rng.next_u64() as u8).collect();
            out.splice(i..i, random);
        }
        _ => {
            // Two halves swapped.
            let i = at(rng, out.len());
            out.rotate_left(i);
        }
    }
    out
}

/// `seed` damaged as text, as [`mutate_bytes`] does, invalid UTF-8 replaced.
pub(crate) fn mutate_text(rng: &mut Rng, seed: &str) -> String {
    String::from_utf8_lossy(&mutate_bytes(rng, seed.as_bytes())).into_owned()
}

/// `seed` with one of its values changed: another type, a huge number, an empty or very
/// long string, removed, or repeated.
pub(crate) fn mutate_json(rng: &mut Rng, seed: &serde_json::Value) -> serde_json::Value {
    use serde_json::{Value, json};
    let mut out = seed.clone();
    let pointer = random_pointer(rng, &out);
    let Some(node) = out.pointer_mut(&pointer) else {
        return out;
    };
    match rng.below(12) {
        0 => *node = Value::Null,
        1 => *node = json!(true),
        2 => *node = json!(u64::MAX),
        3 => *node = json!(-1),
        4 => *node = json!(1.5e300),
        5 => *node = json!(""),
        6 => *node = json!("x".repeat(1 + rng.below(30_000))),
        7 => *node = json!([]),
        8 => *node = json!({}),
        9 => *node = json!(rng.pick(&AWKWARD)),
        10 => match node {
            Value::Array(items) if !items.is_empty() => {
                let first = items[0].clone();
                items.extend(std::iter::repeat_n(first, 1 + rng.below(40)));
            }
            other => *other = Value::Array(vec![other.clone(), other.clone()]),
        },
        _ => {
            if let Value::Object(map) = node
                && let Some(key) = map.keys().nth(rng.below(map.len().max(1))).cloned()
            {
                map.remove(&key);
            } else {
                *node = Value::Null;
            }
        }
    }
    out
}

/// A JSON pointer (RFC 6901) to a value of `value`, down a random path.
fn random_pointer(rng: &mut Rng, value: &serde_json::Value) -> String {
    let mut pointer = String::new();
    let mut node = value;
    for _ in 0..rng.below(6) {
        match node {
            serde_json::Value::Object(map) if !map.is_empty() => {
                let Some((key, next)) = map.iter().nth(rng.below(map.len())) else {
                    break;
                };
                pointer.push('/');
                pointer.push_str(&key.replace('~', "~0").replace('/', "~1"));
                node = next;
            }
            serde_json::Value::Array(items) if !items.is_empty() => {
                let i = rng.below(items.len());
                pointer.push_str(&format!("/{i}"));
                node = &items[i];
            }
            _ => break,
        }
    }
    pointer
}

/// Decrypts the tests' tracks: XOR with `MASK`.
pub(crate) fn xor_decrypt() -> cenc::Decrypt {
    Box::new(|bytes, _| {
        bytes
            .iter_mut()
            .for_each(|b| *b ^= fake_services::song_file::MASK);
        Ok(())
    })
}
