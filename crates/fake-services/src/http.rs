//! A local HTTP/1.1 server: it answers each request with its handler's reply, and a test can hold an
//! answer, make an address fail, or take the server out of reach.
//!
//! It listens on `127.0.0.1` only.

use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// How long [`Server::wait_for`] and [`Server::wait_answered`] wait before they fail the test.
const PATIENCE: Duration = Duration::from_secs(20);

/// A request the server got.
#[derive(Debug, Clone)]
pub struct Request {
    pub method: String,
    /// The path and the query, as sent.
    pub path: String,
    /// The `Host` header: a host and the server's port.
    pub host: String,
    /// Each header, its name in lower case.
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Request {
    /// The first header named `name` (in lower case).
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }

    /// The host the request was sent to, without the port.
    pub fn host_name(&self) -> &str {
        self.host.split(':').next().unwrap_or("")
    }

    /// The port it came to, as the `Host` header says it.
    pub fn port(&self) -> &str {
        self.host.rsplit(':').next().unwrap_or("")
    }

    /// The path, without its query.
    pub fn place(&self) -> &str {
        self.path.split('?').next().unwrap_or("")
    }

    /// The query's value of `name`, its escapes read; none when it isn't there.
    pub fn query(&self, name: &str) -> Option<String> {
        let (_, query) = self.path.split_once('?')?;
        query.split('&').find_map(|pair| {
            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
            (unescaped(key) == name).then(|| unescaped(value))
        })
    }

    /// The bearer token it carried.
    pub fn bearer(&self) -> Option<&str> {
        self.header("authorization")?.strip_prefix("Bearer ")
    }

    /// Its body, as JSON.
    ///
    /// # Panics
    ///
    /// If it is no JSON.
    pub fn json(&self) -> serde_json::Value {
        serde_json::from_slice(&self.body).expect("a JSON body")
    }
}

/// `text` as a query wrote it: `+` a space, `%41` an A.
fn unescaped(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let escape = bytes.get(at + 1..at + 3).and_then(|hex| {
            let hex = std::str::from_utf8(hex).ok()?;
            u8::from_str_radix(hex, 16).ok()
        });
        match (bytes[at], escape) {
            (b'%', Some(byte)) => {
                out.push(byte);
                at += 3;
            }
            (b'+', _) => {
                out.push(b' ');
                at += 1;
            }
            (byte, _) => {
                out.push(byte);
                at += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// What the server answers.
pub struct Reply {
    status: u16,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
    /// Sent in chunks, without a `Content-Length`.
    chunked: bool,
    /// The connection closed without an answer.
    hang_up: bool,
    /// How long the answer is held before it is sent.
    hold: Duration,
}

/// An answer of `status` with `body`.
pub fn reply(status: u16, body: &str) -> Reply {
    Reply {
        status,
        headers: Vec::new(),
        body: body.as_bytes().to_vec(),
        chunked: false,
        hang_up: false,
        hold: Duration::ZERO,
    }
}

/// A 200 answer of `json`.
pub fn json_reply(json: &serde_json::Value) -> Reply {
    reply(200, &json.to_string()).header("Content-Type", "application/json")
}

/// The part of `file` that `request` asks for, or all of it.
pub fn file_reply(request: &Request, file: &[u8], content_type: &str) -> Reply {
    let asked = request
        .header("range")
        .and_then(|range| range.strip_prefix("bytes="))
        .and_then(|range| range.split_once('-'))
        .and_then(|(from, to)| {
            let from: usize = from.parse().ok()?;
            let last = file.len().checked_sub(1)?;
            let to = to.parse().map_or(last, |to: usize| to.min(last));
            (from <= to).then_some((from, to))
        });
    match asked {
        Some((from, to)) => reply(206, "").bytes(file[from..=to].to_vec()).header(
            "Content-Range",
            &format!("bytes {from}-{to}/{}", file.len()),
        ),
        None => reply(200, "").bytes(file.to_vec()),
    }
    .header("Content-Type", content_type)
}

impl Reply {
    pub fn header(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.to_owned(), value.to_owned()));
        self
    }

    pub fn bytes(mut self, body: Vec<u8>) -> Self {
        self.body = body;
        self
    }

    pub fn chunked(mut self) -> Self {
        self.chunked = true;
        self
    }

    /// No answer at all: the connection closes.
    pub fn hang_up() -> Self {
        Reply {
            hang_up: true,
            ..reply(500, "")
        }
    }

    pub fn held(mut self, hold: Duration) -> Self {
        self.hold = hold;
        self
    }
}

type Handler = dyn Fn(&Request) -> Reply + Send + Sync;

/// How a path fails: with `status`, once it has been asked `after` times more.
#[derive(Clone, Copy)]
struct Failing {
    after: usize,
    status: u16,
}

/// What a test asked of the server, and what came to it.
#[derive(Default)]
struct State {
    /// Every request, in the order they came.
    requests: Vec<Request>,
    /// Answers sent, by path.
    answered: HashMap<String, usize>,
    /// The paths whose answers wait for [`Server::release`].
    held: HashSet<String>,
    /// The paths that answer a status and nothing else.
    failing: HashMap<String, Failing>,
    out_of_reach: bool,
    /// Requests being answered now, and the most there were at once.
    active: usize,
    peak: usize,
    stopped: bool,
}

struct Shared {
    state: Mutex<State>,
    changed: Condvar,
    handler: Box<Handler>,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn change(&self, change: impl FnOnce(&mut State)) {
        change(&mut self.lock());
        self.changed.notify_all();
    }
}

/// The server, each request answered on a thread of its own. Stopped when dropped.
///
/// A path, in the methods below, is a request's without its query.
pub struct Server {
    port: u16,
    shared: Arc<Shared>,
    accepting: Option<JoinHandle<()>>,
}

impl Server {
    /// A server on a free port, answering with `handler`.
    ///
    /// # Panics
    ///
    /// If no port can be had: the test cannot run.
    pub fn start(handler: impl Fn(&Request) -> Reply + Send + Sync + 'static) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a local port");
        let port = listener.local_addr().expect("its address").port();
        let shared = Arc::new(Shared {
            state: Mutex::default(),
            changed: Condvar::new(),
            handler: Box::new(handler),
        });
        let serving = shared.clone();
        let accepting = std::thread::spawn(move || {
            for stream in listener.incoming() {
                if serving.lock().stopped {
                    break;
                }
                let Ok(stream) = stream else { continue };
                let shared = serving.clone();
                std::thread::spawn(move || serve(stream, &shared));
            }
        });
        Self {
            port,
            shared,
            accepting: Some(accepting),
        }
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    /// What `url`, an address of the service this server stands for, answers: as a player outside the
    /// app's own code asks for a song.
    ///
    /// # Panics
    ///
    /// If it doesn't answer 200.
    pub fn fetch(&self, url: &str) -> Vec<u8> {
        let (_, rest) = url.split_once("://").expect("an address");
        let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
        let host = host.split(':').next().unwrap_or("");
        let mut stream = TcpStream::connect(("127.0.0.1", self.port)).expect("the server");
        let ask = format!("GET /{path} HTTP/1.1\r\nHost: {host}:{}\r\n\r\n", self.port);
        stream.write_all(ask.as_bytes()).expect("asked");
        let mut answer = Vec::new();
        stream.read_to_end(&mut answer).expect("an answer");
        assert!(answer.starts_with(b"HTTP/1.1 200 "), "{url} didn't answer");
        let head = answer.windows(4).position(|w| w == b"\r\n\r\n");
        answer.split_off(head.expect("a whole answer") + 4)
    }

    /// Every request so far, in the order they came.
    pub fn requests(&self) -> Vec<Request> {
        self.shared.lock().requests.clone()
    }

    /// The requests so far to `path`.
    pub fn requests_to(&self, path: &str) -> Vec<Request> {
        let mut requests = self.requests();
        requests.retain(|r| r.place() == path);
        requests
    }

    /// The most requests that were being answered at once: from the request read to the reply
    /// about to be written.
    pub fn peak_in_flight(&self) -> usize {
        self.shared.lock().peak
    }

    /// Answers to `path` wait from now until [`Server::release`].
    pub fn hold(&self, path: &str) {
        self.shared.change(|s| {
            s.held.insert(path.to_owned());
        });
    }

    /// Answers to `path` go, those waiting and those to come.
    pub fn release(&self, path: &str) {
        self.shared.change(|s| {
            s.held.remove(path);
        });
    }

    /// `path` answers `status` and nothing else from now on.
    pub fn fail(&self, path: &str, status: u16) {
        self.fail_after(path, 0, status);
    }

    /// `path` answers `times` times more, then `status` and nothing else: a list's later page failing.
    pub fn fail_after(&self, path: &str, times: usize, status: u16) {
        let failing = Failing {
            after: times,
            status,
        };
        self.shared.change(|s| {
            s.failing.insert(path.to_owned(), failing);
        });
    }

    /// `path` answers again.
    pub fn mend(&self, path: &str) {
        self.shared.change(|s| {
            s.failing.remove(path);
        });
    }

    /// Whoever comes is hung up on from now on, until [`Server::back`].
    pub fn out_of_reach(&self) {
        self.shared.change(|s| s.out_of_reach = true);
    }

    /// Within reach again.
    pub fn back(&self) {
        self.shared.change(|s| s.out_of_reach = false);
    }

    /// Wait until `path` has been asked `times` times in all.
    ///
    /// # Panics
    ///
    /// After 20 seconds without them: the app never asked.
    pub fn wait_for(&self, path: &str, times: usize) {
        self.wait_until(path, |s| {
            s.requests.iter().filter(|r| r.place() == path).count() >= times
        });
    }

    /// Wait until `path` has been answered `times` times in all.
    ///
    /// # Panics
    ///
    /// After 20 seconds without them.
    pub fn wait_answered(&self, path: &str, times: usize) {
        self.wait_until(path, |s| {
            s.answered.get(path).copied().unwrap_or(0) >= times
        });
    }

    fn wait_until(&self, path: &str, done: impl Fn(&State) -> bool) {
        let deadline = Instant::now() + PATIENCE;
        let mut state = self.shared.lock();
        while !done(&state) {
            let left = deadline.saturating_duration_since(Instant::now());
            assert!(!left.is_zero(), "the fake server waited in vain on {path}");
            state = self
                .shared
                .changed
                .wait_timeout(state, left)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.shared.change(|s| s.stopped = true);
        // Wakes the accepting thread, which then sees it.
        let _ = TcpStream::connect(("127.0.0.1", self.port));
        if let Some(accepting) = self.accepting.take() {
            let _ = accepting.join();
        }
    }
}

/// Answer the one request `stream` brings, then close it.
fn serve(stream: TcpStream, shared: &Shared) {
    if shared.lock().out_of_reach {
        return;
    }
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let Some(request) = read_request(&stream) else {
        return;
    };
    let path = request.place().to_owned();
    shared.change(|s| {
        s.active += 1;
        s.peak = s.peak.max(s.active);
        s.requests.push(request.clone());
    });
    let failing = {
        let mut state = shared.lock();
        while state.held.contains(&path) && !state.stopped {
            state = shared
                .changed
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner);
        }
        match state.failing.get_mut(&path) {
            Some(failing) if failing.after > 0 => {
                failing.after -= 1;
                None
            }
            failing => failing.map(|f| f.status),
        }
    };
    let reply = match failing {
        Some(status) => reply(status, ""),
        None => (shared.handler)(&request),
    };
    std::thread::sleep(reply.hold);
    // Answered once its reply is on its way, not once it is written: a client that has read the
    // reply sends its next request at once, and the count must not still hold this one then.
    shared.lock().active -= 1;
    if !reply.hang_up {
        let _ = write_reply(&stream, &reply);
    }
    let _ = stream.shutdown(std::net::Shutdown::Both);
    shared.change(|s| *s.answered.entry(path).or_default() += 1);
}

fn read_request(stream: &TcpStream) -> Option<Request> {
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    let mut parts = line.split_whitespace();
    let method = parts.next()?.to_owned();
    let path = parts.next()?.to_owned();
    let mut headers = Vec::new();
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).ok()?;
        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        let (name, value) = line.split_once(':')?;
        headers.push((name.trim().to_ascii_lowercase(), value.trim().to_owned()));
    }
    let length = headers
        .iter()
        .find(|(n, _)| n == "content-length")
        .and_then(|(_, v)| v.parse().ok())
        .unwrap_or(0);
    let mut body = vec![0; length];
    reader.read_exact(&mut body).ok()?;
    let host = headers
        .iter()
        .find(|(n, _)| n == "host")
        .map(|(_, v)| v.clone())
        .unwrap_or_default();
    Some(Request {
        method,
        path,
        host,
        headers,
        body,
    })
}

fn write_reply(mut stream: &TcpStream, reply: &Reply) -> std::io::Result<()> {
    let mut head = format!("HTTP/1.1 {} Test\r\nConnection: close\r\n", reply.status);
    for (name, value) in &reply.headers {
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    if reply.chunked {
        head.push_str("Transfer-Encoding: chunked\r\n\r\n");
        stream.write_all(head.as_bytes())?;
        for chunk in reply.body.chunks(1000) {
            stream.write_all(format!("{:x}\r\n", chunk.len()).as_bytes())?;
            stream.write_all(chunk)?;
            stream.write_all(b"\r\n")?;
        }
        stream.write_all(b"0\r\n\r\n")?;
    } else {
        head.push_str(&format!("Content-Length: {}\r\n\r\n", reply.body.len()));
        stream.write_all(head.as_bytes())?;
        stream.write_all(&reply.body)?;
    }
    stream.flush()
}
