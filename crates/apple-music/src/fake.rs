//! Apple's hosts replaced by a local server, for the tests of the crates over this one (ADR-0094).
//! Compiled only with the `fake` feature, which no app has.

use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicU16, Ordering};

use reqwest::dns::{Addrs, Name, Resolve, Resolving};

use crate::Hosts;

/// The local server's port; until it is told, one where nobody listens, so that a test never reaches
/// Apple.
static PORT: AtomicU16 = AtomicU16::new(9);

/// Every account connected from now on, in this process, talks to the server on `127.0.0.1` at `port`,
/// in plain HTTP, each request naming the host of Apple's it is for.
pub fn reach(port: u16) {
    PORT.store(port, Ordering::Relaxed);
}

/// `client`, to which every name is this machine, and `_apple` at the local server.
pub(crate) fn reached(
    client: reqwest::ClientBuilder,
    _apple: Hosts,
) -> (reqwest::ClientBuilder, Hosts) {
    (
        client.no_proxy().dns_resolver(Arc::new(ThisMachine)),
        Hosts::local(PORT.load(Ordering::Relaxed)),
    )
}

struct ThisMachine;

impl Resolve for ThisMachine {
    fn resolve(&self, _: Name) -> Resolving {
        // The port is the address's own, whatever is given here.
        let here: Addrs = Box::new(std::iter::once(SocketAddr::from(([127, 0, 0, 1], 0))));
        Box::pin(std::future::ready(Ok(here)))
    }
}
