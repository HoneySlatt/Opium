//! A device made of the wire alone, which says and hears what a test chooses.

use super::*;

/// A device as the test drives it: what a phone does, or a thief's.
pub(super) struct Raw {
    stream: Conn,
    keys: wire::Keys,
    sent: u64,
    got: u64,
}

impl Raw {
    /// Calls `node` as `me`, with the key it is paired by.
    pub(super) async fn calls(node: &Node, me: Device, key: [u8; 32], is_for: For) -> Self {
        Self::over(reached(node).await, me, key, is_for, || {}).await
    }

    /// The same over `stream`, with something done once the two have greeted each other and before
    /// it proves its key.
    pub(super) async fn over(
        mut stream: Conn,
        me: Device,
        key: [u8; 32],
        is_for: For,
        meanwhile: impl FnOnce(),
    ) -> Self {
        let ours = Hello::new(me, SPOKEN, is_for).bytes().unwrap();
        wire::write_plain(&mut stream, &ours).await.unwrap();
        let theirs = wire::read_plain(&mut stream).await.unwrap();
        meanwhile();
        let bound = greeting::bound(&ours, &theirs);
        let keys = wire::handshake(&mut stream, true, &key, &bound).await;
        Self {
            stream,
            keys: keys.unwrap(),
            sent: 0,
            got: 0,
        }
    }

    pub(super) async fn says(&mut self, message: &impl Serialize) {
        let bytes = serde_json::to_vec(message).unwrap();
        let sent = wire::send(&mut self.stream, &self.keys, &mut self.sent, &bytes);
        sent.await.unwrap();
    }

    /// The next message but a ping, by its name and length; none once the other end left.
    pub(super) async fn hears(&mut self) -> Option<(String, usize)> {
        loop {
            let heard = wire::receive(&mut self.stream, &self.keys, &mut self.got);
            let bytes = heard.await.ok()?;
            if let serde_json::Value::Object(said) = serde_json::from_slice(&bytes).unwrap() {
                return Some((said.keys().next().unwrap().clone(), bytes.len()));
            }
        }
    }

    /// All it hears until the other end leaves.
    pub(super) async fn hears_all(&mut self) -> Vec<(String, usize)> {
        let mut all = Vec::new();
        while let Some(message) = self.hears().await {
            all.push(message);
        }
        all
    }
}

/// A connection to `node` on this machine.
pub(super) async fn reached(node: &Node) -> Conn {
    let at = ("127.0.0.1", node.port);
    Box::new(tokio::net::TcpStream::connect(at).await.unwrap())
}

/// The names of the messages `heard`.
pub(super) fn names(heard: &[(String, usize)]) -> Vec<&str> {
    heard.iter().map(|(name, _)| name.as_str()).collect()
}

pub(super) fn phone() -> Device {
    Device {
        id: "00000000000000aa".into(),
        name: "Phone".into(),
        kind: DeviceKind::Phone,
    }
}

pub(super) const KEY: [u8; 32] = [9; 32];

pub(super) fn runtime() -> tokio::runtime::Runtime {
    let mut builder = tokio::runtime::Builder::new_multi_thread();
    builder.worker_threads(2).enable_all().build().unwrap()
}
