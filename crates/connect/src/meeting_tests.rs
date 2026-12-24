//! Whole nodes meeting on this machine: builds of different versions, and someone on the network
//! between them who changes what they say or says it again.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};

use super::tests::{ALONE, stop, track};
use super::*;

/// A node in a folder of its own, its copy, and what its app hears.
struct Met {
    node: Node,
    kept: Kept,
    heard: Receiver<Event>,
}

/// The folder of one test, removed once its nodes are stopped.
struct Folder(PathBuf);

impl Folder {
    fn new(test: &str) -> Self {
        Self(std::env::temp_dir().join(format!("connect-{test}-{}", std::process::id())))
    }

    fn device(&self, name: &str, kind: DeviceKind, speaks: Versions) -> Met {
        let dir = self.0.join(name);
        let kept = Kept::open(&dir, Vec::new);
        let (tx, heard) = channel();
        let events = Box::new(move |e| {
            let _ = tx.send(e);
        });
        let running = Running { speaks, ..ALONE };
        let node = Node::launch(name.into(), kind, &dir, kept.clone(), None, events, running);
        Met { node, kept, heard }
    }

    fn done(self, met: Vec<Met>) {
        for met in met {
            stop(met.node);
        }
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Whether `it` comes true within ten seconds.
fn soon(mut it: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        if it() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    false
}

impl Met {
    fn id(&self) -> String {
        self.node.me().id
    }

    /// `other` in sight of this one, at `port`, as the network would say.
    fn sees(&self, other: &Met, port: u16) {
        let mut seen = Seen::new(other.node.me());
        seen.addrs = vec![SocketAddr::from(([127, 0, 0, 1], port))];
        lock(&self.node.inner.seen).insert(other.id(), seen);
    }

    fn talks_with(&self, other: &Met) -> bool {
        let id = other.id();
        let peers = self.node.peers();
        peers.iter().any(|p| p.device.id == id && p.connected)
    }

    /// Pair with `other`, reached at `port`, its code typed here: what each says of it.
    fn pairs_with(&self, other: &Met, port: u16) -> [Option<String>; 2] {
        fn next<T>(met: &Met, take: impl Fn(Event) -> Option<T>) -> T {
            let left = Duration::from_secs(10);
            loop {
                if let Some(it) = take(met.heard.recv_timeout(left).expect("no event")) {
                    return it;
                }
            }
        }
        let ended = |e| match e {
            Event::Paired { error, .. } => Some(error),
            _ => None,
        };
        self.sees(other, port);
        self.node.pair(&other.id());
        let code = next(other, |e| match e {
            Event::ShowCode { code, .. } => Some(code),
            _ => None,
        });
        next(self, |e| matches!(e, Event::AskCode { .. }).then_some(()));
        self.node.enter_code(code);
        [next(self, ended), next(other, ended)]
    }

    /// Paired with `other` without the code, as two tests' devices may be.
    fn paired_with(&self, other: &Met) {
        let key = [9; 32];
        lock(&self.node.inner.store).pair(other.node.me(), key, 1);
        lock(&other.node.inner.store).pair(self.node.me(), key, 1);
    }

    fn holds(&self, other: &Met) -> bool {
        lock(&self.node.inner.store).key(&other.id()).is_some()
    }

    /// Paired with `other` as `by` introduced them.
    fn introduced_to(&self, other: &Met, by: &Met) {
        for (one, two) in [(self, other), (other, self)] {
            let mut store = lock(&one.node.inner.store);
            assert!(store.introduced(two.node.me(), "77".repeat(32), None, &by.id()));
        }
    }

    /// Call `other`, and talk with it.
    fn calls(&self, other: &Met) {
        self.sees(other, other.node.port);
        self.node.inner.reach(&other.id());
        assert!(soon(|| self.talks_with(other) && other.talks_with(self)));
    }

    /// The versions this one's log named as behind or ahead.
    fn told(&self) -> usize {
        lock(&self.node.inner.told_behind).len()
    }
}

const TODAY: Versions = SPOKEN;
/// The next build, which still speaks today's version.
const NEXT: Versions = Versions {
    oldest: SPOKEN.latest,
    latest: SPOKEN.latest + 1,
};
/// One of a time when today's version is no longer accepted.
const LATER: Versions = Versions {
    oldest: SPOKEN.latest + 1,
    latest: SPOKEN.latest + 2,
};

/// DON-4: whichever calls the other, they pair with the code, share what they have, and each knows
/// which of the two is behind.
#[test]
fn two_versions_apart_by_one_pair_and_sync() {
    for (name, first, second) in [("older-calls", TODAY, NEXT), ("newer-calls", NEXT, TODAY)] {
        let folder = Folder::new(name);
        let a = folder.device("a", DeviceKind::Phone, first);
        let b = folder.device("b", DeviceKind::Computer, second);
        a.kept.played(track("1"));
        b.kept
            .create_playlist("Mix".into(), String::new(), vec![track("2")]);
        assert_eq!(a.pairs_with(&b, b.node.port), [None, None]);
        assert!(soon(|| a.talks_with(&b) && b.talks_with(&a)));
        assert!(soon(
            || a.kept.playlists().len() == 1 && b.kept.history().len() == 1
        ));
        assert_eq!((a.told(), b.told()), (1, 1));
        folder.done(vec![a, b]);
    }
}

/// Too far apart, they don't talk, and each says so; nor do they pair, and the app is told why
/// before any code is shown.
#[test]
fn two_versions_too_far_apart_each_know_it() {
    let folder = Folder::new("too-far");
    let a = folder.device("a", DeviceKind::Phone, TODAY);
    let b = folder.device("b", DeviceKind::Computer, LATER);
    a.sees(&b, b.node.port);
    a.node.pair(&b.id());
    let Ok(Event::Paired { error, .. }) = a.heard.recv_timeout(Duration::from_secs(10)) else {
        panic!("not told");
    };
    let error = error.unwrap();
    assert!(error.contains("newer Opium: update this one"), "{error}");
    let shown = b.heard.try_iter();
    assert_eq!(
        shown
            .filter(|e| matches!(e, Event::ShowCode { .. }))
            .count(),
        0
    );
    let paused = lock(&b.node.inner.pairing_pause).0;
    assert_eq!(paused, 0, "no wrong code was typed");
    a.paired_with(&b);
    a.sees(&b, b.node.port);
    a.node.inner.reach(&b.id());
    assert!(soon(|| a.told() == 1 && b.told() == 1));
    assert!(!a.talks_with(&b) && !b.talks_with(&a));
    folder.done(vec![a, b]);
}

/// The frame a device sends first, its greeting, and the one after, its half of the handshake.
fn frame(from: &mut impl Read) -> Option<Vec<u8>> {
    let mut len = [0; 4];
    from.read_exact(&mut len).ok()?;
    let mut frame = vec![0; u32::from_be_bytes(len) as usize];
    from.read_exact(&mut frame).ok()?;
    Some(frame)
}

fn send(to: &mut impl Write, frame: &[u8]) -> Option<()> {
    to.write_all(&(frame.len() as u32).to_be_bytes()).ok()?;
    to.write_all(frame).ok()
}

/// What someone in between does to the greeting of the device that calls, and of the one called.
type Changes = (fn(String) -> String, fn(String) -> String);

/// Someone on the network between the devices and the one listening at `port`: the port they are
/// at, each connection's greetings going through `changes`, all the rest as it is.
fn in_between(port: u16, changes: Changes) -> u16 {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let at = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for calling in listener.incoming().flatten() {
            let called = TcpStream::connect(("127.0.0.1", port)).unwrap();
            for (from, to, change) in [
                (&calling, &called, changes.0),
                (&called, &calling, changes.1),
            ] {
                let (mut from, mut to) = (from.try_clone().unwrap(), to.try_clone().unwrap());
                std::thread::spawn(move || {
                    let greeting = String::from_utf8(frame(&mut from)?).ok()?;
                    send(&mut to, change(greeting).as_bytes())?;
                    let _ = std::io::copy(&mut from, &mut to);
                    to.shutdown(std::net::Shutdown::Both).ok()
                });
            }
        }
    });
    at
}

/// DON-4: a greeting changed on the way, by either side, fails the connection and the pairing.
/// Left as they are, the greetings pass the same way, so it is the change that fails.
#[test]
fn a_greeting_changed_on_the_way_fails() {
    let same: fn(String) -> String = |g| g;
    let name: fn(String) -> String = |g| g.replace("\"name\":\"", "\"name\":\"Not ");
    let version: fn(String) -> String = |g| g.replace("\"version\":2", "\"version\":3");
    let added: fn(String) -> String = |g| g.replacen('{', "{\"new\":1,", 1);
    let cases: [(Changes, bool); 7] = [
        ((same, same), true),
        ((name, same), false),
        ((same, name), false),
        ((version, same), false),
        ((same, version), false),
        ((added, same), false),
        ((same, added), false),
    ];
    for (n, (changes, passes)) in cases.into_iter().enumerate() {
        let folder = Folder::new(&format!("changed-{n}"));
        let a = folder.device("a", DeviceKind::Phone, TODAY);
        let b = folder.device("b", DeviceKind::Computer, TODAY);
        let port = in_between(b.node.port, changes);
        let errors = a.pairs_with(&b, port);
        assert_eq!(errors.iter().all(Option::is_none), passes, "case {n}");
        assert!(passes || errors.iter().all(Option::is_some), "case {n}");
        a.paired_with(&b);
        a.sees(&b, port);
        a.node.inner.reach(&b.id());
        if passes {
            assert!(soon(|| a.talks_with(&b) && b.talks_with(&a)));
        } else {
            // Until the call failed, and was counted.
            assert!(soon(|| lock(&a.node.inner.seen)[&b.id()].failures > 0));
            assert!(!a.talks_with(&b) && !b.talks_with(&a), "case {n}");
            let names: Vec<String> = lock(&b.node.inner.store).paired().map(|d| d.name).collect();
            assert_eq!(names, ["a"], "case {n}");
        }
        folder.done(vec![a, b]);
    }
}

/// A connection overheard and said again, the phone gone, doesn't bring it back: the desktop would
/// hand the music over to nobody.
#[test]
fn a_connection_said_again_is_refused() {
    let folder = Folder::new("said-again");
    let a = folder.device("a", DeviceKind::Phone, TODAY);
    let b = folder.device("b", DeviceKind::Computer, TODAY);
    a.paired_with(&b);
    // Overheard: what A sends, its greeting then its half of the handshake.
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    a.sees(&b, listener.local_addr().unwrap().port());
    a.node.inner.reach(&b.id());
    let (mut calling, _) = listener.accept().unwrap();
    let mut called = TcpStream::connect(("127.0.0.1", b.node.port)).unwrap();
    let greeting = frame(&mut calling).unwrap();
    send(&mut called, &greeting).unwrap();
    send(&mut calling, &frame(&mut called).unwrap()).unwrap();
    let half = frame(&mut calling).unwrap();
    send(&mut called, &half).unwrap();
    assert!(soon(|| b.talks_with(&a)), "passed on as it is, it connects");
    drop((calling, called, listener));
    assert!(soon(|| !b.talks_with(&a)));
    let mut again = TcpStream::connect(("127.0.0.1", b.node.port)).unwrap();
    send(&mut again, &greeting).unwrap();
    frame(&mut again).unwrap();
    send(&mut again, &half).unwrap();
    assert_eq!(frame(&mut again), None, "B hangs up");
    assert!(!b.talks_with(&a));
    folder.done(vec![a, b]);
}

/// SEC-4: the user forgets the phone on the desktop; the tablet, connected, forgets it at once, and
/// what it introduced there. The phone is told nothing, and is talked with by neither.
#[test]
fn three_devices_forget_one() {
    let folder = Folder::new("three");
    let desktop = folder.device("desktop", DeviceKind::Computer, TODAY);
    let tablet = folder.device("tablet", DeviceKind::Phone, TODAY);
    let phone = folder.device("phone", DeviceKind::Phone, TODAY);
    let stranger = folder.device("stranger", DeviceKind::Phone, TODAY);
    desktop.paired_with(&tablet);
    desktop.paired_with(&phone);
    tablet.paired_with(&phone);
    tablet.introduced_to(&stranger, &phone);
    desktop.calls(&tablet);
    phone.calls(&desktop);
    phone.calls(&tablet);
    desktop.node.forget(&phone.id());
    assert!(soon(|| !tablet.holds(&phone) && !tablet.holds(&stranger)));
    assert!(soon(
        || !phone.talks_with(&desktop) && !phone.talks_with(&tablet)
    ));
    assert!(tablet.talks_with(&desktop) && desktop.talks_with(&tablet));
    assert!(!lock(&phone.node.inner.store).is_marked(&phone.id()));
    // Calling again, it is refused.
    phone.node.inner.reach(&tablet.id());
    assert!(soon(|| {
        lock(&phone.node.inner.seen)[&tablet.id()].failures > 0
    }));
    assert!(phone.holds(&tablet) && !tablet.talks_with(&phone));
    folder.done(vec![desktop, tablet, phone, stranger]);
}

/// The laptop, which the phone introduced, was off when the phone was forgotten on the desktop: it
/// hears of it as it calls, whether its own pairing with the phone was made with the code or not.
#[test]
fn a_device_that_was_off_is_told_when_it_calls() {
    let folder = Folder::new("was-off");
    let desktop = folder.device("desktop", DeviceKind::Computer, TODAY);
    let laptop = folder.device("laptop", DeviceKind::Computer, TODAY);
    let phone = folder.device("phone", DeviceKind::Phone, TODAY);
    desktop.paired_with(&phone);
    laptop.paired_with(&phone);
    laptop.introduced_to(&desktop, &phone);
    desktop.node.forget(&phone.id());
    assert!(!desktop.holds(&laptop) && laptop.holds(&phone));
    laptop.sees(&desktop, desktop.node.port);
    laptop.node.inner.reach(&desktop.id());
    assert!(soon(|| !laptop.holds(&phone) && !laptop.holds(&desktop)));
    assert!(!laptop.talks_with(&desktop) && !desktop.talks_with(&laptop));
    folder.done(vec![desktop, laptop, phone]);
}

/// The phone, forgotten while it proves its key, is not talked with, nor told anything.
#[test]
fn a_device_forgotten_as_it_connects_is_told_nothing() {
    let folder = Folder::new("as-it-connects");
    let phone = folder.device("phone", DeviceKind::Phone, TODAY);
    let desktop = folder.device("desktop", DeviceKind::Computer, TODAY);
    phone.paired_with(&desktop);
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    phone.sees(&desktop, listener.local_addr().unwrap().port());
    phone.node.inner.reach(&desktop.id());
    let (mut calling, _) = listener.accept().unwrap();
    let mut called = TcpStream::connect(("127.0.0.1", desktop.node.port)).unwrap();
    send(&mut called, &frame(&mut calling).unwrap()).unwrap();
    send(&mut calling, &frame(&mut called).unwrap()).unwrap();
    let half = frame(&mut calling).unwrap();
    desktop.node.forget(&phone.id());
    send(&mut called, &half).unwrap();
    assert!(frame(&mut called).is_some(), "the end of the handshake");
    assert_eq!(frame(&mut called), None, "and nothing after");
    assert!(!desktop.talks_with(&phone));
    folder.done(vec![phone, desktop]);
}

/// Lends a song that never ends.
struct Endless;

#[async_trait::async_trait]
impl Lender for Endless {
    async fn lend(&self, _: Track, _: bool) -> Result<(Lent, Box<dyn Read + Send>), String> {
        let lent = Lent {
            len: u64::MAX,
            extension: "flac".into(),
            priming: 0,
            protected: false,
            kbps: None,
            spatial: false,
        };
        Ok((lent, Box::new(std::io::repeat(7))))
    }
}

/// The phone, forgotten while a song is lent to it, gets no more of it.
#[test]
fn a_song_being_lent_stops_once_its_borrower_is_forgotten() {
    let folder = Folder::new("lent");
    let phone = folder.device("phone", DeviceKind::Phone, TODAY);
    let desktop = folder.device("desktop", DeviceKind::Computer, TODAY);
    phone.paired_with(&desktop);
    phone.sees(&desktop, desktop.node.port);
    *lock(&desktop.node.inner.lender) = Some(Arc::new(Endless));
    let inner = &phone.node.inner;
    let borrowing = inner.clone().borrow(desktop.id(), track("1"), false);
    let (_, mut song) = inner.rt.block_on(borrowing).unwrap();
    song.read_exact(&mut vec![0; 1 << 20]).unwrap();
    desktop.node.forget(&phone.id());
    let left = std::io::copy(&mut song.take(1 << 25), &mut std::io::sink());
    assert!(
        left.is_err(),
        "it ends as cut short, not as whole: {left:?}"
    );
    folder.done(vec![phone, desktop]);
}
