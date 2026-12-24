//! Away from home: paired devices not on the same network reach each other
//! through iroh, which finds a way between them (straight through the
//! routers when it can, through a relay otherwise: n0's, or the one set)
//! and carries the same connection as at home, which only paired devices
//! can read. What it publishes of a device is the relay it uses, not its
//! address; and only paired devices know its id there.

use std::io;
use std::pin::Pin;
use std::task::{Context, Poll};

use iroh::endpoint::{Connection, Incoming, RecvStream, SendStream};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};

/// What Opium Connect is called on iroh, for ever: it names the greeting,
/// which settles the version (see `greeting`).
pub(crate) const ALPN: &[u8] = b"opium-connect/1";

/// This device on iroh, as `secret`, through `relay` (n0's when `None`).
pub async fn endpoint(secret: [u8; 32], relay: Option<&str>) -> Option<iroh::Endpoint> {
    let mut builder = iroh::Endpoint::builder(iroh::endpoint::presets::N0)
        .secret_key(iroh::SecretKey::from_bytes(&secret))
        .alpns(vec![ALPN.to_vec()]);
    if let Some(relay) = relay {
        match relay.parse::<iroh::RelayUrl>() {
            Ok(url) => builder = builder.relay_mode(iroh::RelayMode::custom([url])),
            Err(e) => eprintln!("opium connect: the relay {relay} isn't an address: {e}"),
        }
    }
    builder
        .bind()
        .await
        .map_err(|e| eprintln!("opium connect: can't go on iroh: {e}"))
        .ok()
}

/// A stream of an iroh connection, which stays open as long as it.
pub struct Quic {
    _connection: Connection,
    send: SendStream,
    recv: RecvStream,
}

/// Reach the device that is `to` on iroh.
pub async fn dial(endpoint: &iroh::Endpoint, to: &str) -> io::Result<Quic> {
    let id: iroh::EndpointId = to.parse().map_err(io::Error::other)?;
    let connection = endpoint.connect(id, ALPN).await.map_err(io::Error::other)?;
    let (send, recv) = connection.open_bi().await.map_err(io::Error::other)?;
    Ok(Quic {
        _connection: connection,
        send,
        recv,
    })
}

/// A device reaching this one on iroh, if `paired` knows it.
pub async fn answer(incoming: Incoming, paired: impl Fn(&str) -> bool) -> io::Result<Quic> {
    let connection = incoming.await.map_err(io::Error::other)?;
    if !paired(&connection.remote_id().to_string()) {
        connection.close(0u8.into(), b"not paired");
        return Err(io::Error::other("not paired"));
    }
    let (send, recv) = connection.accept_bi().await.map_err(io::Error::other)?;
    Ok(Quic {
        _connection: connection,
        send,
        recv,
    })
}

impl AsyncRead for Quic {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        Pin::new(&mut self.recv).poll_read(cx, buf)
    }
}

impl AsyncWrite for Quic {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        AsyncWrite::poll_write(Pin::new(&mut self.send), cx, buf)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.send).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.send).poll_shutdown(cx)
    }
}

#[cfg(test)]
mod tests {
    use std::io::Read;

    use opium_core::model::Track;
    use tokio::io::AsyncReadExt;

    use super::*;
    use crate::{Lender, Lent, lend, wire};

    /// On iroh on this machine alone: no relay, nothing published.
    async fn on_loopback(secret: u8) -> iroh::Endpoint {
        iroh::Endpoint::builder(iroh::endpoint::presets::Minimal)
            .secret_key(iroh::SecretKey::from_bytes(&[secret; 32]))
            .alpns(vec![ALPN.to_vec()])
            .relay_mode(iroh::RelayMode::Disabled)
            .bind()
            .await
            .unwrap()
    }

    /// A connection between two endpoints, the end that made it first; the
    /// endpoints stay up as long as they are held.
    async fn connected() -> ([iroh::Endpoint; 2], Quic, Quic) {
        let (a, b) = (on_loopback(1).await, on_loopback(2).await);
        let sockets = b.bound_sockets();
        let port = sockets.iter().find(|s| s.is_ipv4()).unwrap().port();
        let to = iroh::EndpointAddr::new(b.id()).with_ip_addr(([127, 0, 0, 1], port).into());
        let made = async {
            let connection = a.connect(to, ALPN).await.unwrap();
            let (send, recv) = connection.open_bi().await.unwrap();
            let mut quic = Quic {
                _connection: connection,
                send,
                recv,
            };
            // Nothing is there to accept until something is said.
            wire::write_plain(&mut quic, b"hello").await.unwrap();
            quic
        };
        let reached = async {
            let mut quic = answer(b.accept().await.unwrap(), |_| true).await.unwrap();
            wire::read_plain(&mut quic).await.unwrap();
            quic
        };
        let (made, reached) = tokio::join!(made, reached);
        ([a, b], made, reached)
    }

    struct Lends(Vec<u8>);

    #[async_trait::async_trait]
    impl Lender for Lends {
        async fn lend(&self, _: Track, _: bool) -> Result<(Lent, Box<dyn Read + Send>), String> {
            if self.0.is_empty() {
                return Err("not this one".into());
            }
            let lent = Lent {
                len: self.0.len() as u64,
                extension: "m4a".into(),
                priming: 0,
                protected: false,
                kbps: None,
                spatial: false,
            };
            Ok((lent, Box::new(std::io::Cursor::new(self.0.clone()))))
        }
    }

    /// What `lender` lends over iroh, as the device borrowing gets it.
    async fn borrowed(lender: Lends) -> io::Result<Vec<u8>> {
        let (_endpoints, mut made, mut reached) = connected().await;
        let key = [7; 32];
        let (borrower, lending) = tokio::join!(
            wire::handshake(&mut made, true, &key, b"x"),
            wire::handshake(&mut reached, false, &key, b"x"),
        );
        let (borrower, lending) = (borrower.unwrap(), lending.unwrap());
        let lending =
            tokio::spawn(
                async move { lend::lend(Box::new(reached), lending, Some(&lender)).await },
            );
        let song = crate::message_tests::song();
        let got = lend::borrow(Box::new(made), borrower, song, false).await;
        let got = match got {
            Ok((_, mut song)) => tokio::task::spawn_blocking(move || {
                let mut bytes = Vec::new();
                song.read_to_end(&mut bytes).map(|_| bytes)
            })
            .await
            .unwrap(),
            Err(e) => Err(e),
        };
        lending.await.unwrap().unwrap();
        got
    }

    /// A song borrowed away from home came short each time: the connection was dropped with its end
    /// not sent yet.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_song_borrowed_away_from_home_comes_whole() {
        let song: Vec<u8> = (0..1_000_003u32).map(|i| (i * 7) as u8).collect();
        assert!(borrowed(Lends(song.clone())).await.unwrap() == song);
        let refused = borrowed(Lends(Vec::new())).await.unwrap_err();
        assert_eq!(refused.to_string(), "not this one");
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn what_is_said_last_is_heard() {
        let (_endpoints, mut made, mut reached) = connected().await;
        let said = tokio::spawn(async move {
            wire::write_plain(&mut reached, &[7; 60_000]).await.unwrap();
            wire::hang_up(reached).await;
        });
        assert_eq!(wire::read_plain(&mut made).await.unwrap(), [7; 60_000]);
        assert_eq!(made.read(&mut [0]).await.unwrap(), 0, "it left after");
        drop(made);
        said.await.unwrap();
    }
}
