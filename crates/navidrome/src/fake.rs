//! A Navidrome server for other crates' tests, on `127.0.0.1` only: it takes
//! any user and password, has one playlist and one song, and can hold its
//! answers to a view (`ping`, `getPlaylists`…) until a test releases them,
//! as a slow server would. Nothing a test does with it leaves the machine.
//!
//! Built for the crate's own tests and with the `fake` feature, which only
//! test builds of other crates turn on.

use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// The playlist the server has, by name: what a test looks for in what the
/// app shows or keeps.
pub const PLAYLIST: &str = "A playlist of the account signed out of";

/// The song the server has, by title.
pub const SONG: &str = "A song of the account signed out of";

/// How long [`Server::wait_for`] waits before it fails the test.
const PATIENCE: Duration = Duration::from_secs(20);

/// The server, serving until dropped with the test.
pub struct Server {
    addr: SocketAddr,
    state: Arc<(Mutex<State>, Condvar)>,
}

#[derive(Default)]
struct State {
    /// The views whose answers wait for [`Server::release`].
    held: HashSet<String>,
    /// Requests to each view that came, held or not.
    asked: HashMap<String, usize>,
    /// Answers sent to each view.
    answered: HashMap<String, usize>,
}

impl Server {
    /// Listen on a free port of `127.0.0.1`.
    ///
    /// # Panics
    ///
    /// If no port can be had: the test cannot run.
    pub fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a local port for the fake server");
        let addr = listener.local_addr().expect("the fake server's address");
        let state = Arc::new((Mutex::new(State::default()), Condvar::new()));
        let serving = state.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let state = serving.clone();
                std::thread::spawn(move || answer(stream, &state));
            }
        });
        Self { addr, state }
    }

    /// The address to sign in with.
    pub fn url(&self) -> String {
        format!("http://{}", self.addr)
    }

    /// Answers to `view` wait from now until [`Server::release`].
    pub fn hold(&self, view: &str) {
        self.lock().held.insert(view.to_owned());
    }

    /// Answers to `view` go, those waiting and those to come.
    pub fn release(&self, view: &str) {
        self.lock().held.remove(view);
        self.state.1.notify_all();
    }

    /// Wait until `view` has been asked `times` times in all.
    ///
    /// # Panics
    ///
    /// After 20 seconds without them: the app never asked.
    pub fn wait_for(&self, view: &str, times: usize) {
        self.wait_until(view, |state| {
            state.asked.get(view).copied().unwrap_or(0) >= times
        });
    }

    /// Wait until `view` has been answered `times` times in all.
    ///
    /// # Panics
    ///
    /// After 20 seconds without them.
    pub fn wait_answered(&self, view: &str, times: usize) {
        self.wait_until(view, |state| {
            state.answered.get(view).copied().unwrap_or(0) >= times
        });
    }

    fn wait_until(&self, view: &str, done: impl Fn(&State) -> bool) {
        let deadline = Instant::now() + PATIENCE;
        let mut state = self.lock();
        while !done(&state) {
            let left = deadline.saturating_duration_since(Instant::now());
            assert!(
                !left.is_zero(),
                "the fake Navidrome waited in vain on {view}"
            );
            state = self
                .state
                .1
                .wait_timeout(state, left)
                .unwrap_or_else(|e| e.into_inner())
                .0;
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        lock(&self.state)
    }
}

fn lock(state: &(Mutex<State>, Condvar)) -> MutexGuard<'_, State> {
    state.0.lock().unwrap_or_else(|e| e.into_inner())
}

/// One request on `stream`: counted, held while its view is, answered.
fn answer(mut stream: TcpStream, state: &(Mutex<State>, Condvar)) {
    let Some(path) = request_path(&stream) else {
        return;
    };
    let Some(view) = path
        .strip_prefix("/rest/")
        .and_then(|rest| rest.split(['.', '?']).next())
        .map(str::to_owned)
    else {
        // Not the Subsonic API (the server's own, for a session): absent.
        let _ = stream
            .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        return;
    };
    {
        let mut held = lock(state);
        *held.asked.entry(view.clone()).or_default() += 1;
        state.1.notify_all();
        while held.held.contains(&view) {
            held = state.1.wait(held).unwrap_or_else(|e| e.into_inner());
        }
    }
    let body = format!(
        r#"{{"subsonic-response":{{"status":"ok","version":"1.16.1"{}}}}}"#,
        body_of(&view)
    );
    let head = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(body.as_bytes());
    let _ = stream.flush();
    *lock(state).answered.entry(view).or_default() += 1;
    state.1.notify_all();
}

/// What `view` answers beside its status.
fn body_of(view: &str) -> String {
    match view {
        "getPlaylists" => format!(
            r#","playlists":{{"playlist":[{{"id":"pl-1","name":"{PLAYLIST}","songCount":1}}]}}"#
        ),
        "search3" => format!(r#","searchResult3":{{"song":[{{"id":"song-1","title":"{SONG}"}}]}}"#),
        _ => String::new(),
    }
}

/// The path and query of the request on `stream`, its headers read to
/// their end; none if it isn't a request.
fn request_path(stream: &TcpStream) -> Option<String> {
    let mut reader = BufReader::new(stream.try_clone().ok()?);
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    let path = line.split_whitespace().nth(1)?.to_owned();
    loop {
        let mut header = String::new();
        match reader.read_line(&mut header) {
            Ok(0) | Err(_) => break,
            Ok(_) if header == "\r\n" => break,
            Ok(_) => {}
        }
    }
    Some(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Credentials, Navidrome};
    use opium_core::Provider;

    #[tokio::test(flavor = "multi_thread")]
    async fn the_fake_server_signs_in_holds_and_answers() {
        let server = Server::start();
        let credentials = Credentials::new(&server.url(), "someone", "anything").unwrap();
        let nd = Navidrome::connect(credentials).await.expect("signed in");
        server.hold("getPlaylists");
        let playlists = tokio::spawn(async move { nd.library_playlists(None).await });
        tokio::task::spawn_blocking(move || {
            server.wait_for("getPlaylists", 1);
            server.release("getPlaylists");
            server.wait_answered("getPlaylists", 1);
        })
        .await
        .unwrap();
        let page = playlists.await.unwrap().expect("the playlists");
        assert_eq!(page.items.len(), 1);
        assert_eq!(page.items[0].name, PLAYLIST);
    }
}
