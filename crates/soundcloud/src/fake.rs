//! SoundCloud's hosts replaced by a local server, for the tests of the crates over this one (ADR-0094).
//! Compiled only with the `fake` feature, which no app has, in the place of `reach`.

use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicU16, Ordering};

use reqwest::dns::{Addrs, Name, Resolve, Resolving};

/// The local server's port; until it is told, one where nobody listens, so that a test never reaches
/// SoundCloud.
static PORT: AtomicU16 = AtomicU16::new(9);

/// Every request from now on, in this process, goes to the server on `127.0.0.1` at `port`, in plain
/// HTTP, naming the host of SoundCloud's it is for.
pub fn reach(port: u16) {
    PORT.store(port, Ordering::Relaxed);
}

/// The address to send a request for `url` to: `https://host/path` as `http://host:port/path`. One that
/// is no `https` is a test's own already.
pub(crate) fn at(url: &str) -> String {
    let Some(rest) = url.strip_prefix("https://") else {
        return url.to_owned();
    };
    let (host, path) = rest.split_at(rest.find(['/', '?']).unwrap_or(rest.len()));
    format!("http://{host}:{}{path}", PORT.load(Ordering::Relaxed))
}

/// The client's settings, every name being this machine.
pub(crate) fn client(builder: reqwest::ClientBuilder) -> reqwest::ClientBuilder {
    builder.no_proxy().dns_resolver(Arc::new(ThisMachine))
}

struct ThisMachine;

impl Resolve for ThisMachine {
    fn resolve(&self, _: Name) -> Resolving {
        // The port is the address's own, whatever is given here.
        let here: Addrs = Box::new(std::iter::once(SocketAddr::from(([127, 0, 0, 1], 0))));
        Box::pin(std::future::ready(Ok(here)))
    }
}
