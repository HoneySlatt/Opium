//! What a forgotten device, and one that went with it, still hear, and how the news of it goes
//! between whole devices (ADR-0091).

use std::pin::Pin;
use std::task::{Context, Poll, ready};

use tokio::io::{AsyncRead, AsyncWrite, DuplexStream, ReadBuf};

use super::wire_device::*;
use super::*;

/// About 40 MB of playlists.
fn fill(kept: &Kept) {
    let long = |i: u32| Track {
        title: "x".repeat(2000),
        ..track(&i.to_string())
    };
    for p in 0..4 {
        let songs = (p * 5000..(p + 1) * 5000).map(long).collect();
        kept.create_playlist(format!("Mix {p}"), String::new(), songs);
    }
}

/// ADR-0091: "The device the user forgot is told nothing." Forgotten while the desktop makes the
/// digest of its library (here, while the test holds `local`), it hears nothing.
#[test]
fn a_device_forgotten_as_the_talk_begins_is_told_nothing() {
    let folder = Folder::new("begins");
    let desktop = folder.device("desktop", DeviceKind::Computer, TODAY);
    lock(&desktop.node.inner.store).pair(phone(), KEY, 1);
    let rt = runtime();
    let busy = lock(&desktop.node.inner.local);
    let calling = Raw::calls(&desktop.node, phone(), KEY, For::Talking);
    let mut raw = rt.block_on(calling);
    assert!(soon(|| {
        let seen = lock(&desktop.node.inner.seen);
        seen.get(&phone().id).is_some_and(|s| s.link.is_some())
    }));
    desktop.node.forget(&phone().id);
    drop(busy);
    let after = rt.block_on(raw.hears_all());
    folder.done(vec![desktop]);
    assert!(after.is_empty(), "told {:?}", names(&after));
}

/// The same with playlists under way: "What is under way stops".
#[test]
fn a_device_forgotten_gets_nothing_of_what_waited_for_it() {
    let folder = Folder::new("queue");
    let desktop = folder.device("desktop", DeviceKind::Computer, TODAY);
    fill(&desktop.kept);
    lock(&desktop.node.inner.store).pair(phone(), KEY, 1);
    let after = runtime().block_on(async {
        let mut raw = Raw::calls(&desktop.node, phone(), KEY, For::Talking).await;
        raw.says(&Message::Digest(Digest::default())).await;
        // Until the first part of the playlists came: the others wait in the desktop.
        while raw.hears().await.unwrap().0 != "Shared" {}
        desktop.node.forget(&phone().id);
        tokio::time::sleep(Duration::from_secs(1)).await;
        raw.hears_all().await
    });
    folder.done(vec![desktop]);
    let bytes: usize = after.iter().map(|(_, len)| len).sum();
    // What the system already held for the socket may still come: a message or two.
    assert!(
        bytes < 12 << 20,
        "{} messages, {bytes} bytes, read by a device forgotten a second before",
        after.len()
    );
}

/// The same, the forgotten device silent for a while: the connection is over, not kept for it.
#[test]
fn a_connection_with_a_forgotten_device_ends() {
    let folder = Folder::new("lingers");
    let desktop = folder.device("desktop", DeviceKind::Computer, TODAY);
    fill(&desktop.kept);
    lock(&desktop.node.inner.store).pair(phone(), KEY, 1);
    let after = runtime().block_on(async {
        let mut raw = Raw::calls(&desktop.node, phone(), KEY, For::Talking).await;
        raw.says(&Message::Digest(Digest::default())).await;
        while raw.hears().await.unwrap().0 != "Shared" {}
        desktop.node.forget(&phone().id);
        // It says something, so that the desktop hears it is forgotten, and reads nothing for longer
        // than the desktop gives its last words (5 s), then its leaving (5 s).
        raw.says(&Message::Ping).await;
        tokio::time::sleep(Duration::from_secs(14)).await;
        raw.hears_all().await
    });
    folder.done(vec![desktop]);
    let bytes: usize = after.iter().map(|(_, len)| len).sum();
    assert!(
        bytes < 12 << 20,
        "{bytes} bytes read 14 s after it was forgotten"
    );
}

/// Lends a song once the app has fetched it, which takes a while.
struct Slow;

#[async_trait::async_trait]
impl Lender for Slow {
    async fn lend(&self, _: Track, _: bool) -> Result<(Lent, Box<dyn Read + Send>), String> {
        tokio::time::sleep(Duration::from_secs(1)).await;
        let lent = Lent {
            len: 3,
            extension: "flac".into(),
            priming: 0,
            protected: false,
            kbps: None,
            spatial: false,
        };
        Ok((lent, Box::new(std::io::repeat(7).take(3))))
    }
}

/// Forgotten while the desktop gets the song it asked for, the phone isn't told of it.
#[test]
fn a_device_forgotten_while_its_song_is_fetched_is_told_nothing() {
    let folder = Folder::new("fetched");
    let desktop = folder.device("desktop", DeviceKind::Computer, TODAY);
    lock(&desktop.node.inner.store).pair(phone(), KEY, 1);
    *lock(&desktop.node.inner.lender) = Some(Arc::new(Slow));
    let after = runtime().block_on(async {
        let mut raw = Raw::calls(&desktop.node, phone(), KEY, For::Borrowing).await;
        let track = track("1");
        let original = false;
        raw.says(&lend::Ask { track, original }).await;
        tokio::time::sleep(Duration::from_millis(300)).await;
        desktop.node.forget(&phone().id);
        raw.hears_all().await
    });
    folder.done(vec![desktop]);
    assert!(after.is_empty(), "told {after:?}");
}

/// Someone on the network who knows the phone's id, which mDNS announces, but not its key: nothing
/// it says of itself goes in the log, nor uses up the one time the real phone is named there.
#[test]
fn a_stranger_names_nobody_in_the_log() {
    let folder = Folder::new("stranger");
    let desktop = folder.device("desktop", DeviceKind::Computer, TODAY);
    lock(&desktop.node.inner.store).pair(phone(), KEY, 1);
    runtime().block_on(async {
        let mut stream = reached(&desktop.node).await;
        let me = Device {
            name: "Your phone\nopium connect: anything a stranger likes".into(),
            ..phone()
        };
        let hello = Hello::new(me, NEXT, For::Talking).bytes().unwrap();
        wire::write_plain(&mut stream, &hello).await.unwrap();
        let theirs = wire::read_plain(&mut stream).await.unwrap();
        let bound = greeting::bound(&hello, &theirs);
        let proved = wire::handshake(&mut stream, true, &[1; 32], &bound).await;
        assert!(proved.is_err());
    });
    let told = desktop.told();
    folder.done(vec![desktop]);
    assert_eq!(told, 0, "named by a stranger");
}

/// Whether `it` holds within `seconds`: longer than `soon` waits.
fn within(seconds: u64, it: impl Fn() -> bool) -> bool {
    let deadline = Instant::now() + Duration::from_secs(seconds);
    while Instant::now() < deadline {
        if it() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    false
}

/// One device paired, taken over, says two marks whose ids are megabytes long: the two others still
/// talk. With 15 MiB each they do; with 17, what the desktop says first passes the 32 MiB a device
/// would take, at every connection, for ever.
#[test]
fn marks_without_end_keep_no_two_devices_apart() {
    let mut shared = Vec::new();
    for mib in [15, 17] {
        let folder = Folder::new(&format!("marks-{mib}"));
        let desktop = folder.device("desktop", DeviceKind::Computer, TODAY);
        let tablet = folder.device("tablet", DeviceKind::Phone, TODAY);
        let songs = vec![track("1")];
        desktop
            .kept
            .create_playlist("Mix".into(), String::new(), songs);
        lock(&desktop.node.inner.store).pair(phone(), KEY, 1);
        desktop.paired_with(&tablet);
        let rt = runtime();
        let _raw = rt.block_on(async {
            let mut raw = Raw::calls(&desktop.node, phone(), KEY, For::Talking).await;
            for name in ["a", "b"] {
                let id = name.repeat(mib << 20);
                let marks = serde_json::json!({"with_one": {id: 1}, "latest": 1});
                raw.says(&serde_json::json!({ "Forgotten": marks })).await;
            }
            // Heard once those before it were.
            raw.says(&Message::Command(Command::Pause)).await;
            raw
        });
        let asked = |e| matches!(e, Event::Asked { .. });
        assert!(within(120, || desktop.heard.try_iter().any(asked)));
        tablet.sees(&desktop, desktop.node.port);
        tablet.node.inner.reach(&desktop.id());
        let came = within(60, || !tablet.kept.playlists().is_empty());
        shared.push((mib, came));
        folder.done(vec![desktop, tablet]);
    }
    assert_eq!(shared, [(15, true), (17, true)], "MiB, whether they talk");
}

/// ADR-0091: "Marks only grow: about 40 bytes for each device ever forgotten." One device paired,
/// taken over, can't grow them past what one message holds, whichever way it goes about it: ids of
/// megabytes, more devices than anyone has, fields no build knows. What it says of a device paired
/// here still counts.
#[test]
fn what_one_device_says_of_the_forgotten_is_bounded() {
    let folder = Folder::new("bounded");
    let tablet = Device {
        id: "00000000000000bb".into(),
        ..phone()
    };
    let mut over = Vec::new();
    for way in ["long ids", "many ids", "unknown fields"] {
        let desktop = folder.device(way, DeviceKind::Computer, TODAY);
        for device in [phone(), tablet.clone()] {
            lock(&desktop.node.inner.store).pair(device, KEY, 1);
        }
        let rt = runtime();
        let _raw = rt.block_on(async {
            let mut raw = Raw::calls(&desktop.node, phone(), KEY, For::Talking).await;
            for n in 0..3 {
                let long = n.to_string().repeat(3 << 20);
                let many = (0..100_000).map(|i| (format!("{:016x}", n * 100_000 + i), 1.into()));
                let marks = match way {
                    "long ids" => serde_json::json!({"with_one": {long: 1}, "latest": 1}),
                    "many ids" => {
                        let many: serde_json::Map<_, serde_json::Value> = many.collect();
                        serde_json::json!({"with_one": many, "latest": 1})
                    }
                    _ => serde_json::json!({"latest": 1, format!("field {n}"): long}),
                };
                raw.says(&serde_json::json!({ "Forgotten": marks })).await;
            }
            let lost = serde_json::json!({"by_hand": {&tablet.id: 2}, "latest": 2});
            raw.says(&serde_json::json!({ "Forgotten": lost })).await;
            raw
        });
        let holds = || lock(&desktop.node.inner.store).key(&tablet.id).is_some();
        assert!(within(60, || !holds()), "{way}: the tablet stays");
        let len = {
            let store = lock(&desktop.node.inner.store);
            serde_json::to_vec(store.marks()).unwrap().len()
        };
        if len > SHARED_PART {
            over.push((way, len));
        }
        stop(desktop.node);
    }
    folder.done(Vec::new());
    assert!(
        over.is_empty(),
        "bytes said first at each meeting: {over:?}"
    );
}

impl Folder {
    /// `name`'s node, with the id `id`.
    fn device_of_id(&self, name: &str, id: &str, kind: DeviceKind) -> Met {
        let dir = self.0.join(name);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("connect.json");
        if !file.exists() {
            std::fs::write(file, format!("{{\"id\": \"{id}\", \"paired\": []}}")).unwrap();
        }
        self.device(name, kind, TODAY)
    }
}

/// ADR-0091: "A device that went with another is told so [...] when it calls". The laptop, which the
/// phone introduced to the desktop, was away with the tablet when the phone was forgotten at home.
/// Whichever id is the smaller, the phone's or the tablet's, it learns of it as it comes back.
#[test]
fn the_laptop_back_from_a_trip_with_the_tablet_is_told_of_the_lost_phone() {
    let mut untold = Vec::new();
    for tablet_id in ["00000000000000e0", "00000000000000a0"] {
        let folder = Folder::new(&format!("trip-{tablet_id}"));
        let desktop = folder.device_of_id("desktop", "00000000000000d0", DeviceKind::Computer);
        let laptop = folder.device_of_id("laptop", "00000000000000c0", DeviceKind::Computer);
        let phone = folder.device_of_id("phone", "00000000000000b0", DeviceKind::Phone);
        let tablet = folder.device_of_id("tablet", tablet_id, DeviceKind::Phone);
        // The codes typed, the phone introduces the two computers to each other.
        desktop.paired_with(&phone);
        laptop.paired_with(&phone);
        phone.calls(&desktop);
        phone.calls(&laptop);
        assert!(soon(|| desktop.holds(&laptop) && laptop.holds(&desktop)));
        // On the trip, the tablet is paired with the laptop, which tells it of the desktop.
        laptop.paired_with(&tablet);
        tablet.calls(&laptop);
        assert!(soon(|| tablet.holds(&desktop)));
        // The phone is lost, and forgotten at home.
        let lost = phone.id();
        stop(phone.node);
        desktop.node.forget(&lost);
        // The tablet closed and opened again, the two meet once more.
        stop(tablet.node);
        let tablet = folder.device_of_id("tablet", tablet_id, DeviceKind::Phone);
        tablet.calls(&laptop);
        std::thread::sleep(Duration::from_millis(500));
        // Home again: the laptop calls the desktop.
        laptop.sees(&desktop, desktop.node.port);
        laptop.node.inner.reach(&desktop.id());
        if !soon(|| lock(&laptop.node.inner.store).key(&lost).is_none()) {
            let refused = lock(&laptop.node.inner.seen)[&desktop.id()].failures;
            untold.push((tablet_id, refused));
        }
        folder.done(vec![desktop, laptop, tablet]);
    }
    assert!(
        untold.is_empty(),
        "the laptop still trusts the lost phone (the tablet's id, its calls home refused): {untold:?}"
    );
}

/// The most ordinary case: the tablet was off as the phone was forgotten on the desktop. It hears of
/// it as it connects, and the two go on talking.
#[test]
fn a_device_that_was_off_hears_of_it_as_it_connects() {
    let folder = Folder::new("off");
    let desktop = folder.device("desktop", DeviceKind::Computer, TODAY);
    let tablet = folder.device("tablet", DeviceKind::Phone, TODAY);
    let phone = folder.device("phone", DeviceKind::Phone, TODAY);
    for (one, other) in [(&desktop, &tablet), (&desktop, &phone), (&tablet, &phone)] {
        one.paired_with(other);
    }
    desktop.node.forget(&phone.id());
    tablet.calls(&desktop);
    assert!(soon(|| !tablet.holds(&phone)));
    assert!(tablet.talks_with(&desktop) && desktop.talks_with(&tablet));
    folder.done(vec![desktop, tablet, phone]);
}

/// "A device that learns something passes it on": the laptop hears of it from the tablet, never
/// having met the desktop.
#[test]
fn the_news_goes_through_a_device_in_between() {
    let folder = Folder::new("between");
    let desktop = folder.device("desktop", DeviceKind::Computer, TODAY);
    let tablet = folder.device("tablet", DeviceKind::Phone, TODAY);
    let laptop = folder.device("laptop", DeviceKind::Computer, TODAY);
    let phone = folder.device("phone", DeviceKind::Phone, TODAY);
    desktop.paired_with(&tablet);
    laptop.paired_with(&tablet);
    for other in [&desktop, &tablet, &laptop] {
        other.paired_with(&phone);
    }
    desktop.calls(&tablet);
    laptop.calls(&tablet);
    desktop.node.forget(&phone.id());
    assert!(soon(|| !laptop.holds(&phone)));
    folder.done(vec![desktop, tablet, laptop, phone]);
}

/// "The marks go first when two devices connect": before what plays, the digests and the
/// introductions.
#[test]
fn the_marks_are_said_first() {
    let folder = Folder::new("first");
    let desktop = folder.device("desktop", DeviceKind::Computer, TODAY);
    let tablet = folder.device("tablet", DeviceKind::Phone, TODAY);
    desktop.paired_with(&tablet);
    lock(&desktop.node.inner.store).pair(phone(), KEY, 1);
    let heard = runtime().block_on(async {
        let mut raw = Raw::calls(&desktop.node, phone(), KEY, For::Talking).await;
        let mut heard = Vec::new();
        while !names(&heard).contains(&"Introduce") {
            heard.push(raw.hears().await.unwrap());
        }
        heard
    });
    folder.done(vec![desktop, tablet]);
    assert_eq!(
        names(&heard),
        ["Forgotten", "Upcoming", "Digest", "Introduce"]
    );
}

/// The tablet, which the lost phone had introduced, is connected as the phone is forgotten: it is
/// told at once, last of all, and the connection ends. Told as it calls again would be 5 s later.
#[test]
fn a_device_connected_that_goes_with_the_lost_one_is_told_at_once() {
    let folder = Folder::new("goes");
    let desktop = folder.device("desktop", DeviceKind::Computer, TODAY);
    let lost = folder.device("lost", DeviceKind::Phone, TODAY);
    desktop.paired_with(&lost);
    let key = hex::encode(KEY);
    assert!(lock(&desktop.node.inner.store).introduced(phone(), key, None, &lost.id()));
    let (before, after) = runtime().block_on(async {
        let mut raw = Raw::calls(&desktop.node, phone(), KEY, For::Talking).await;
        let mut before = Vec::new();
        while !names(&before).contains(&"Introduce") {
            before.push(raw.hears().await.unwrap());
        }
        desktop.node.forget(&lost.id());
        (before, raw.hears_all().await)
    });
    folder.done(vec![desktop, lost]);
    assert_eq!(names(&after), ["Forgotten"], "after {:?}", names(&before));
}

/// The phone, forgotten while it proves its key, hears nothing.
#[test]
fn a_device_forgotten_as_it_proves_itself_hears_nothing() {
    let folder = Folder::new("proves");
    let desktop = folder.device("desktop", DeviceKind::Computer, TODAY);
    lock(&desktop.node.inner.store).pair(phone(), KEY, 1);
    let heard = runtime().block_on(async {
        let stream = reached(&desktop.node).await;
        let forget = || desktop.node.forget(&phone().id);
        let mut raw = Raw::over(stream, phone(), KEY, For::Talking, forget).await;
        raw.hears_all().await
    });
    folder.done(vec![desktop]);
    assert!(heard.is_empty(), "told {heard:?}");
}

/// The phone, forgotten then paired again with the code on the desktop, "is introduced to nobody":
/// it is told of no other device, nor is the tablet of it.
#[test]
fn a_device_paired_again_is_told_of_no_other() {
    let folder = Folder::new("again");
    let desktop = folder.device("desktop", DeviceKind::Computer, TODAY);
    let tablet = Device {
        id: "00000000000000bb".into(),
        ..phone()
    };
    desktop.node.forget(&phone().id);
    for device in [phone(), tablet.clone()] {
        let mut store = lock(&desktop.node.inner.store);
        let since = store.next_time(now());
        store.pair(device, KEY, since);
    }
    let heard = runtime().block_on(async {
        let mut heard = Vec::new();
        for me in [phone(), tablet] {
            let mut raw = Raw::calls(&desktop.node, me, KEY, For::Talking).await;
            // All that is said on connecting comes at once.
            while let Ok(said) = timeout(Duration::from_millis(500), raw.hears()).await {
                heard.push(said.unwrap());
            }
        }
        heard
    });
    folder.done(vec![desktop]);
    assert_eq!(names(&heard), ["Forgotten", "Upcoming", "Digest"].repeat(2));
}

/// A second connection of the phone takes the place of the first: what the phone still says on the
/// first is heard.
#[test]
fn what_a_replaced_connection_says_is_heard() {
    let folder = Folder::new("replaced");
    let desktop = folder.device("desktop", DeviceKind::Computer, TODAY);
    lock(&desktop.node.inner.store).pair(phone(), KEY, 1);
    let asked = runtime().block_on(async {
        let mut first = Raw::calls(&desktop.node, phone(), KEY, For::Talking).await;
        first.hears().await.unwrap();
        let mut second = Raw::calls(&desktop.node, phone(), KEY, For::Talking).await;
        second.hears().await.unwrap();
        // The desktop has nothing more to say on the first.
        tokio::time::sleep(Duration::from_millis(200)).await;
        first.says(&Message::Command(Command::Pause)).await;
        soon(|| {
            let mut heard = desktop.heard.try_iter();
            heard.any(|e| matches!(e, Event::Asked { .. }))
        })
    });
    folder.done(vec![desktop]);
    assert!(asked);
}

/// The phone's clock is an hour ahead as it is paired with the desktop, whichever of the two asks:
/// both keep the same time for it, and the tablet, connected, learns of that time, so that the user
/// forgetting the phone there a moment later comes after it.
#[test]
fn a_pairing_by_a_clock_ahead_is_undone_by_a_later_forgetting() {
    for asks in ["phone", "desktop"] {
        let folder = Folder::new(&format!("ahead-{asks}"));
        let desktop = folder.device("desktop", DeviceKind::Computer, TODAY);
        let tablet = folder.device("tablet", DeviceKind::Phone, TODAY);
        let phone = folder.device("phone", DeviceKind::Phone, TODAY);
        desktop.paired_with(&tablet);
        tablet.paired_with(&phone);
        tablet.calls(&desktop);
        let ahead = now() + 3_600_000;
        lock(&phone.node.inner.store).next_time(ahead);
        let typed = match asks {
            "phone" => phone.pairs_with(&desktop, desktop.node.port),
            _ => desktop.pairs_with(&phone, phone.node.port),
        };
        assert_eq!(typed, [None, None]);
        // As kept, each of its own.
        let since = |name: &str, other: &Met| {
            let file = std::fs::read(folder.0.join(name).join("connect.json")).unwrap();
            let file: serde_json::Value = serde_json::from_slice(&file).unwrap();
            let paired = file["paired"].as_array().unwrap().iter();
            let mut with = paired.filter(|p| p["device"]["id"] == other.id());
            with.next().unwrap()["since"].as_u64().unwrap()
        };
        let (here, there) = (since("desktop", &phone), since("phone", &desktop));
        assert!(here == there && here > ahead, "{asks}: {here}, {there}");
        let known = || {
            let marks = serde_json::to_value(lock(&tablet.node.inner.store).marks()).unwrap();
            marks["latest"].as_u64().unwrap() >= here
        };
        assert!(soon(known), "{asks}: the tablet never learns of that time");
        tablet.node.forget(&phone.id());
        assert!(soon(|| !desktop.holds(&phone)), "{asks}");
        folder.done(vec![desktop, tablet, phone]);
    }
}

/// A device that says the end of time as it pairs can't use up the times there are.
#[test]
fn the_time_of_a_pairing_is_believed_so_far() {
    let hello = Hello::new(phone(), SPOKEN, For::Pairing(u64::MAX));
    let a_thousand_years = 1000 * 365 * 24 * 3_600_000;
    assert!(since(5, &hello) <= now() + a_thousand_years);
    let hello = Hello::new(phone(), SPOKEN, For::Pairing(7));
    assert_eq!((since(5, &hello), since(9, &hello)), (7, 9), "the later");
}

/// A connection that sends what is written once it is read or ended, and loses it when dropped, as
/// one through iroh may.
struct Held {
    stream: DuplexStream,
    held: Vec<u8>,
}

impl Held {
    fn let_go(&mut self, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        while !self.held.is_empty() {
            let sent = ready!(Pin::new(&mut self.stream).poll_write(cx, &self.held))?;
            self.held.drain(..sent);
        }
        Poll::Ready(Ok(()))
    }
}

impl AsyncRead for Held {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        ready!(self.let_go(cx))?;
        Pin::new(&mut self.stream).poll_read(cx, buf)
    }
}

impl AsyncWrite for Held {
    fn poll_write(
        mut self: Pin<&mut Self>,
        _: &mut Context<'_>,
        bytes: &[u8],
    ) -> Poll<io::Result<usize>> {
        self.held.extend(bytes);
        Poll::Ready(Ok(bytes.len()))
    }

    fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        ready!(self.let_go(cx))?;
        Pin::new(&mut self.stream).poll_shutdown(cx)
    }
}

/// `node` reached over such a connection.
fn reached_away(node: &Node) -> Conn {
    let (ours, stream) = tokio::io::duplex(1 << 20);
    let held = Vec::new();
    let theirs = Box::new(Held { stream, held });
    node.inner.rt.spawn(node.inner.clone().answer(theirs, true));
    Box::new(ours)
}

/// What is said last comes, away from home too: to a device that went with another, as it calls and
/// as it is connected, and to one whose version is too far apart.
#[test]
fn what_is_said_last_comes_away_from_home_too() {
    let folder = Folder::new("last");
    let desktop = folder.device("desktop", DeviceKind::Computer, TODAY);
    let lost = folder.device("lost", DeviceKind::Phone, TODAY);
    let introduce = |by: &Met| {
        let key = hex::encode(KEY);
        assert!(lock(&desktop.node.inner.store).introduced(phone(), key, None, &by.id()));
    };
    desktop.paired_with(&lost);
    introduce(&lost);
    let (greeted, connected, called) = runtime().block_on(async {
        let mut stream = reached_away(&desktop.node);
        let hello = Hello::new(phone(), LATER, For::Talking).bytes().unwrap();
        wire::write_plain(&mut stream, &hello).await.unwrap();
        let greeted = wire::read_plain(&mut stream).await.is_ok();
        let stream = reached_away(&desktop.node);
        let mut raw = Raw::over(stream, phone(), KEY, For::Talking, || {}).await;
        assert!(soon(|| {
            let seen = lock(&desktop.node.inner.seen);
            seen.get(&phone().id).is_some_and(|s| s.link.is_some())
        }));
        desktop.node.forget(&lost.id());
        let connected = raw.hears_all().await;
        let stream = reached_away(&desktop.node);
        let mut raw = Raw::over(stream, phone(), KEY, For::Talking, || {}).await;
        (greeted, connected, raw.hears_all().await)
    });
    folder.done(vec![desktop, lost]);
    assert!(greeted, "the version it can't speak");
    assert_eq!(names(&connected).last(), Some(&"Forgotten"), "connected");
    assert_eq!(names(&called), ["Forgotten"], "as it calls");
}
