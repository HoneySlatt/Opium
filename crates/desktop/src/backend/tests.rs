//! The place where requests wait on a connect (`Connects`), the sign-outs
//! that make a connect stale (`SignOuts`), which requests wait at all, and
//! Apple Music's fetches and warms called off or held (`AppleFetches`,
//! `warm_until_played`). The backend's loop itself runs here in a child
//! process with folders of its own, without a keyring, a session bus or a
//! CDM (`a_sign_out_is_final_for_work_started_before_it`).

use opium_core::model::{ItemId, ProviderKind};
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::sync::oneshot;

use super::{
    AppleFetches, Arrived, Asked, Connection, Connects, Ended, Request, SignOuts,
    keep_soundcloud_cookie_while_signed_in, list_copy, waits_on, warm_until_played,
};
use crate::SearchScope;

const APPLE: ProviderKind = ProviderKind::AppleMusic;
const NAVIDROME: ProviderKind = ProviderKind::Navidrome;

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .build()
        .expect("a runtime for the test")
}

fn connects() -> (Connects, UnboundedReceiver<Arrived>, SignOuts) {
    let (arrived, came) = tokio::sync::mpsc::unbounded_channel();
    let sign_outs = SignOuts::default();
    (Connects::new(arrived, sign_outs.clone()), came, sign_outs)
}

/// A connect of `provider` that ends, unconnected, once `finish` is sent.
fn pending_connect(connects: &mut Connects, provider: ProviderKind) -> oneshot::Sender<()> {
    let (finish, finished) = oneshot::channel::<()>();
    connects.start(provider, true, async move {
        let _ = finished.await;
        let connection = match provider {
            ProviderKind::AppleMusic => Connection::Apple(None),
            ProviderKind::SoundCloud => Connection::SoundCloud(None),
            _ => Connection::Navidrome(None),
        };
        Ended {
            failed: None,
            connection,
            told: None,
        }
    });
    finish
}

fn lyrics_of(provider: ProviderKind) -> Request {
    Request::Lyrics(ItemId::new(provider, "1"))
}

fn handed_back(connects: &mut Connects) -> Vec<Asked> {
    std::iter::from_fn(|| connects.next()).collect()
}

#[test]
fn what_waits_on_a_connect_is_handed_back_in_order_once_it_ends() {
    runtime().block_on(async {
        let (mut connects, mut came, _) = connects();
        let finish = pending_connect(&mut connects, APPLE);
        assert!(connects.under_way(APPLE));
        assert!(!connects.under_way(NAVIDROME));
        connects.hold(APPLE, lyrics_of(APPLE), None);
        connects.hold(APPLE, Request::LibraryAlbums, Some(APPLE));
        assert!(connects.next().is_none(), "nothing before the connect ends");

        let _ = finish.send(());
        let arrived = came.recv().await.expect("the connect comes back");
        assert_eq!(arrived.provider, APPLE);
        assert!(arrived.load);
        assert!(matches!(
            arrived.ended,
            Some(Ended {
                connection: Connection::Apple(None),
                told: None,
                ..
            })
        ));
        connects.ended(arrived.provider, arrived.sign_outs);

        assert!(!connects.under_way(APPLE));
        let back = handed_back(&mut connects);
        assert_eq!(back.len(), 2);
        assert!(matches!(back[0].request, Request::Lyrics(_)) && back[0].only.is_none());
        assert!(matches!(back[1].request, Request::LibraryAlbums) && back[1].only == Some(APPLE));
    });
}

#[test]
fn what_waits_is_handed_back_once_every_connect_of_its_service_has_ended() {
    runtime().block_on(async {
        let (mut connects, mut came, _) = connects();
        let first = pending_connect(&mut connects, NAVIDROME);
        let second = pending_connect(&mut connects, NAVIDROME);
        connects.hold(NAVIDROME, lyrics_of(NAVIDROME), None);

        let _ = first.send(());
        let arrived = came.recv().await.expect("the first comes back");
        connects.ended(arrived.provider, arrived.sign_outs);
        assert!(connects.under_way(NAVIDROME));
        assert!(
            connects.next().is_none(),
            "another connect is still under way"
        );

        let _ = second.send(());
        let arrived = came.recv().await.expect("the second comes back");
        connects.ended(arrived.provider, arrived.sign_outs);
        assert_eq!(handed_back(&mut connects).len(), 1);
    });
}

#[test]
fn a_service_turned_off_or_signed_out_of_hands_back_what_waits_at_once() {
    runtime().block_on(async {
        let (mut connects, mut came, _) = connects();
        let finish = pending_connect(&mut connects, APPLE);
        connects.hold(APPLE, lyrics_of(APPLE), None);
        connects.hold(NAVIDROME, lyrics_of(NAVIDROME), None);

        connects.release(APPLE);
        let back = handed_back(&mut connects);
        assert_eq!(back.len(), 1, "only what waits on that service");
        assert!(matches!(&back[0].request, Request::Lyrics(id) if id.provider == APPLE));

        // Its connect ending later hands back nothing twice.
        let _ = finish.send(());
        let arrived = came.recv().await.expect("the connect comes back");
        connects.ended(arrived.provider, arrived.sign_outs);
        assert!(connects.next().is_none());
    });
}

#[test]
fn a_connect_that_panics_still_comes_back_so_that_nothing_waits_for_ever() {
    runtime().block_on(async {
        let (mut connects, mut came, _) = connects();
        // Without the panic hook, so that the test's output stays quiet.
        connects.start(APPLE, false, async {
            std::panic::resume_unwind(Box::new("a connect that failed badly"))
        });
        connects.hold(APPLE, lyrics_of(APPLE), None);
        let arrived = came.recv().await.expect("the connect comes back");
        assert!(arrived.ended.is_none(), "it changes nothing");
        connects.ended(arrived.provider, arrived.sign_outs);
        assert_eq!(handed_back(&mut connects).len(), 1);
    });
}

#[test]
fn a_connect_started_before_a_sign_out_comes_back_counted_before_it() {
    runtime().block_on(async {
        let (mut connects, mut came, sign_outs) = connects();
        let before = pending_connect(&mut connects, APPLE);
        sign_outs.sign_out(APPLE);
        let after = pending_connect(&mut connects, APPLE);

        let _ = before.send(());
        let stale = came.recv().await.expect("the first comes back");
        let _ = after.send(());
        let fresh = came.recv().await.expect("the second comes back");
        // The loop drops the one whose count is no longer the service's.
        assert_ne!(stale.sign_outs, sign_outs.count(APPLE));
        assert_eq!(fresh.sign_outs, sign_outs.count(APPLE));
    });
}

/// SoundCloud's bot-guard cookie, renewed by the answer to a change still
/// under way as the user signs out, is not written back once the sign-out
/// has deleted it: the sign-in is gone (the count itself is tested in
/// `services`).
#[test]
fn the_bot_guards_cookie_is_kept_only_while_the_sign_in_it_was_renewed_for_is_there() {
    let dir = std::env::temp_dir().join(format!("desktop-datadome-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let path = dir.join("soundcloud").join("datadome");
    let sign_outs = SignOuts::default();
    let keep = keep_soundcloud_cookie_while_signed_in(&sign_outs, path.clone());
    keep("first");
    let first = std::fs::read(&path).ok();

    // Another service's sign-out changes nothing.
    sign_outs.sign_out(APPLE);
    keep("second");
    let second = std::fs::read(&path).ok();

    // Signed out of: counted, then the cookie deleted, as `forget_sign_in` does.
    sign_outs.sign_out(ProviderKind::SoundCloud);
    let _ = std::fs::remove_file(&path);
    keep("renewed after the sign-out");
    let written_back = path.exists();

    // A sign-in made since keeps its own.
    keep_soundcloud_cookie_while_signed_in(&sign_outs, path.clone())("a new sign-in's");
    let new = std::fs::read(&path).ok();
    let _ = std::fs::remove_dir_all(&dir);

    assert_eq!(first.as_deref(), Some(&b"first"[..]));
    assert_eq!(second.as_deref(), Some(&b"second"[..]));
    assert!(!written_back, "renewed after the sign-out: written back");
    assert_eq!(new.as_deref(), Some(&b"a new sign-in's"[..]));
}

#[test]
fn what_one_service_answers_waits_on_it_and_lists_of_several_are_asked_in_parts() {
    let fetch = |track: ItemId| Request::Fetch {
        token: 1,
        track,
        fallback: None,
        original: false,
        spatial: false,
        next: false,
    };
    let warm = Request::Warm {
        token: 2,
        track: ItemId::new(APPLE, "1"),
        fallback: None,
        original: false,
        spatial: false,
    };
    assert_eq!(waits_on(&fetch(ItemId::new(APPLE, "1"))), Some(APPLE));
    assert_eq!(waits_on(&lyrics_of(NAVIDROME)), Some(NAVIDROME));
    assert_eq!(
        waits_on(&Request::Home(ProviderKind::SoundCloud)),
        Some(ProviderKind::SoundCloud)
    );
    assert_eq!(
        waits_on(&Request::Motion {
            url: String::new(),
            size: 1
        }),
        Some(APPLE)
    );
    // Warmed ahead: answered at once, fetched again if played, so that an
    // old warming handed back never calls off a newer one.
    assert_eq!(waits_on(&warm), None);
    // A file never waits: the files have no connect.
    assert_eq!(
        waits_on(&fetch(ItemId::new(ProviderKind::Local, "/a.flac"))),
        Some(ProviderKind::Local)
    );

    let search = |source| Request::Search(SearchScope::Library, source, "query".into());
    assert_eq!(waits_on(&search(Some(NAVIDROME))), Some(NAVIDROME));
    assert!(list_copy(&search(Some(NAVIDROME))).is_none());
    assert_eq!(waits_on(&search(None)), None);
    assert!(matches!(
        list_copy(&search(None)),
        Some(Request::Search(SearchScope::Library, None, query)) if query == "query"
    ));
    for list in [
        Request::LibraryAlbums,
        Request::LibraryArtists,
        Request::RecentlyAdded,
        Request::NewestSongs,
        Request::Playlists,
    ] {
        assert_eq!(waits_on(&list), None);
        assert!(list_copy(&list).is_some());
    }
    // The library shows what was kept at once, and loads each service's own
    // as it connects.
    assert!(waits_on(&Request::Library).is_none() && list_copy(&Request::Library).is_none());
}

/// A song of `provider` to download.
fn song(provider: ProviderKind, id: &str) -> opium_core::model::Track {
    opium_core::model::Track {
        id: ItemId::new(provider, id),
        title: id.into(),
        artists: Vec::new(),
        album: None,
        album_id: None,
        duration: None,
        track_number: None,
        disc_number: None,
        artwork: None,
        explicit: false,
        quality: None,
        in_library: false,
        library_id: None,
    }
}

#[test]
fn a_connect_started_before_a_sign_out_holds_nothing_once_signed_in_again() {
    runtime().block_on(async {
        let (mut connects, mut came, sign_outs) = connects();
        // A start connect that stalls; the user signs out, then in again.
        let stale = pending_connect(&mut connects, APPLE);
        sign_outs.sign_out(APPLE);
        connects.release(APPLE);
        assert!(
            !connects.under_way(APPLE),
            "the stale connect waits on nothing"
        );
        let fresh = pending_connect(&mut connects, APPLE);
        connects.hold(APPLE, lyrics_of(APPLE), None);

        let _ = fresh.send(());
        let arrived = came.recv().await.expect("the new connect comes back");
        connects.ended(arrived.provider, arrived.sign_outs);
        assert_eq!(
            handed_back(&mut connects).len(),
            1,
            "answered once the new connect ends, the stale one still under way"
        );
        drop(stale);
    });
}

#[test]
fn songs_waiting_to_be_downloaded_are_called_off_by_a_removal_or_a_sign_out() {
    runtime().block_on(async {
        let (mut connects, _came, _) = connects();
        let _apple = pending_connect(&mut connects, APPLE);
        let _navidrome = pending_connect(&mut connects, NAVIDROME);
        let download = |provider, ids: &[&str]| Request::Download {
            tracks: ids.iter().map(|id| song(provider, id)).collect(),
            original: false,
        };
        connects.hold(APPLE, download(APPLE, &["1", "2"]), None);
        connects.hold(APPLE, lyrics_of(APPLE), None);
        connects.hold(NAVIDROME, download(NAVIDROME, &["3"]), None);

        connects.remove_downloads(&[ItemId::new(APPLE, "1"), ItemId::new(NAVIDROME, "3")]);
        assert!(
            connects.forget_downloads(NAVIDROME).is_empty(),
            "its one song was removed"
        );
        connects.release(APPLE);
        connects.release(NAVIDROME);
        let back = handed_back(&mut connects);
        assert_eq!(
            back.len(),
            2,
            "Apple's song 2 and its lyrics, nothing of Navidrome's"
        );
        assert!(matches!(&back[0].request,
            Request::Download { tracks, .. } if tracks.len() == 1 && tracks[0].id.id == "2"));

        let (mut connects, _came, _) = super::tests::connects();
        let _apple = pending_connect(&mut connects, APPLE);
        connects.hold(APPLE, download(APPLE, &["1"]), None);
        connects.hold(APPLE, lyrics_of(APPLE), None);
        assert_eq!(
            connects.forget_downloads(APPLE),
            [ItemId::new(APPLE, "1")],
            "the songs called off, to be told so"
        );
        connects.release(APPLE);
        let back = handed_back(&mut connects);
        assert_eq!(back.len(), 1, "a sign-out calls the songs off");
        assert!(matches!(back[0].request, Request::Lyrics(_)));
    });
}

/// A secret (Apple's user token, SoundCloud's tokens and cookie, Navidrome's sign-in, the
/// settings) is written readable by the user alone, in a folder only the user opens, and
/// replaced whole (through `opium_core::files::write_whole`): AGENTS.md's "Tokens in user-only
/// files (`desktop::backend::write_private`)", which no test checked.
///
/// Shown to catch `write_private` replaced by `Ok(())`, and `private_dir` without its
/// `set_permissions`.
#[test]
fn a_secret_is_written_for_the_user_alone_and_whole() {
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;

    use super::write_private;

    let dir = std::env::temp_dir().join(format!("desktop-private-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let folder = dir.join("apple-music");
    let path = folder.join("media-user-token");
    let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;

    write_private(&path, b"first").unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), b"first");
    assert_eq!(mode(&path), 0o600);
    assert_eq!(mode(&folder), 0o700);

    // Again: replaced whole, nothing left beside it.
    write_private(&path, b"second, and longer").unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), b"second, and longer");
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);

    // A folder opened to others meanwhile is the user's alone again.
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o755)).unwrap();
    write_private(&path, b"third").unwrap();
    assert_eq!(mode(&folder), 0o700);

    std::fs::remove_dir_all(&dir).unwrap();
}

/// No other device: nothing first seen elsewhere.
struct NothingSeen;

impl apple_music::SeenElsewhere for NothingSeen {
    fn known(&self, _: &[String]) -> std::collections::HashMap<String, u64> {
        std::collections::HashMap::new()
    }
    fn seen_here(&self, _: Vec<(String, u64)>) {}
}

/// Set in the child process that runs the backend's loop for
/// [`a_sign_out_is_final_for_work_started_before_it`].
const SIGN_OUT_CHILD: &str = "OPIUM_TEST_SIGN_OUT_CHILD";

/// The backend's loop, against a fake Navidrome that holds its answers
/// while the user signs out (SEC-2, ADR-0058): nothing the work started
/// before brings comes back after, neither a reply, a cache file, nor the
/// sign-in. The loop reads the profile's folders from the environment, so
/// it runs in a child process given folders of its own under the temporary
/// folder; there, no folder for downloads (so no keyring is asked), no
/// session bus and no CDM.
#[test]
fn a_sign_out_is_final_for_work_started_before_it() {
    let dir = std::env::temp_dir().join(format!("desktop-sign-out-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let status = std::process::Command::new(std::env::current_exe().expect("the test binary"))
        .args(["--exact", "backend::tests::sign_out_child", "--ignored"])
        .args(["--nocapture", "--test-threads", "1"])
        .env(SIGN_OUT_CHILD, "1")
        .env("XDG_CONFIG_HOME", dir.join("config"))
        .env("XDG_CACHE_HOME", dir.join("cache"))
        .env("XDG_DATA_HOME", "")
        .env("HOME", "")
        .env("WIDEVINE_CDM", dir.join("no-cdm"))
        .env("DBUS_SESSION_BUS_ADDRESS", "unix:path=/nonexistent")
        .env_remove("OPIUM_BROWSER")
        .status()
        .expect("the child test runs");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(status.success(), "the child test failed: {status}");
}

/// The child of [`a_sign_out_is_final_for_work_started_before_it`]; does
/// nothing elsewhere, never against the user's own folders.
#[test]
#[ignore = "run by a_sign_out_is_final_for_work_started_before_it, in folders of its own"]
fn sign_out_child() {
    use std::sync::Arc;
    use std::time::Duration;

    use navidrome::fake::{PLAYLIST, Server};

    use super::{Replies, Reply, SIGNED_OUT_MEANWHILE, navidrome_file, run};

    if std::env::var_os(SIGN_OUT_CHILD).is_none() {
        return;
    }

    let server = Server::start();
    let runtime = tokio::runtime::Runtime::new().expect("a runtime for the backend");
    let (requests, asked) = tokio::sync::mpsc::unbounded_channel();
    let (tx, replies) = std::sync::mpsc::channel();
    // Only the server: Apple Music, SoundCloud and the files stay off.
    let off = vec![APPLE, ProviderKind::SoundCloud, ProviderKind::Local];
    runtime.spawn(run(
        asked,
        requests.clone(),
        Replies::new(tx, Arc::new(|| {})),
        off,
        Arc::new(NothingSeen),
        |_| {},
    ));
    let send = |request| requests.send(request).expect("the backend runs");
    // Every reply until the loop has taken every request sent before: it
    // answers them in order, and this one at once.
    let all_so_far = || {
        send(Request::OpenFiles(Vec::new()));
        let mut came = Vec::new();
        loop {
            match replies.recv_timeout(Duration::from_secs(20)) {
                Ok(Reply::Opened(_)) => return came,
                Ok(reply) => came.push(reply),
                Err(e) => panic!("the backend stopped answering: {e}"),
            }
        }
    };
    let sign_in = || Request::SignInNavidrome {
        url: server.url(),
        user: "someone".into(),
        password: "anything".into(),
    };
    let cache = crate::cache::dir().expect("a cache folder");
    // The stale work is let go, until the server has answered each view so
    // many times in all, then given time to do what it would.
    let let_go = |views: &[(&str, usize)]| {
        for &(view, answers) in views {
            server.release(view);
            server.wait_answered(view, answers);
        }
        std::thread::sleep(Duration::from_millis(500));
    };

    // A sign-in under way as the user signs out: it keeps nothing and says
    // so; the server never shows as connected.
    server.hold("ping");
    send(sign_in());
    server.wait_for("ping", 1);
    send(Request::SignOut(NAVIDROME));
    all_so_far();
    let_go(&[("ping", 1)]);
    let after = all_so_far();
    assert!(!navidrome_file().exists(), "the sign-in was kept");
    let mut told = false;
    for reply in &after {
        match reply {
            Reply::Navidrome(Ok(Some(_))) => panic!("shown connected after the sign-out"),
            Reply::SignedInNavidrome(result) => {
                assert_eq!(
                    result.as_ref().map_err(String::as_str),
                    Err(SIGNED_OUT_MEANWHILE)
                );
                told = true;
            }
            _ => {}
        }
    }
    assert!(told, "the sign-in never said how it ended");

    // Signed in again: its playlists come, as they would without a sign-out.
    send(sign_in());
    loop {
        match replies.recv_timeout(Duration::from_secs(20)) {
            Ok(Reply::Navidrome(Ok(Some(_)))) => break,
            Ok(_) => {}
            Err(e) => panic!("never connected: {e}"),
        }
    }
    assert!(navidrome_file().exists(), "the second sign-in is kept");
    // Answered off the loop: waited for, not only taken.
    send(Request::Playlists);
    loop {
        match replies.recv_timeout(Duration::from_secs(20)) {
            Ok(Reply::Playlists {
                provider,
                playlists,
            }) if provider == NAVIDROME && playlists.iter().any(|p| p.name == PLAYLIST) => {
                break;
            }
            Ok(_) => {}
            Err(e) => panic!("the server's playlists never came: {e}"),
        }
    }

    // Work no one tracks, under way as the user signs out: its replies and
    // what it would keep in the cache never come; a song it was fetching is
    // answered as failed, so that the window doesn't wait on it for ever.
    server.hold("getPlaylists");
    server.hold("search3");
    server.hold("stream");
    send(Request::Playlists);
    send(Request::NewestSongs);
    send(Request::Fetch {
        token: 7,
        track: ItemId::new(NAVIDROME, "song-1"),
        fallback: None,
        original: false,
        spatial: false,
        next: false,
    });
    server.wait_for("getPlaylists", 2);
    server.wait_for("search3", 1);
    server.wait_for("stream", 1);
    send(Request::SignOut(NAVIDROME));
    // Its lists, emptied, after anything it sent before the sign-out.
    let emptied = all_so_far().iter().any(|reply| {
        matches!(reply, Reply::Playlists { provider, playlists }
            if *provider == NAVIDROME && playlists.is_empty())
    });
    assert!(emptied, "the lists weren't emptied at the sign-out");
    let_go(&[("getPlaylists", 2), ("search3", 1), ("stream", 1)]);
    let mut fetch_answered = false;
    for reply in all_so_far() {
        match reply {
            Reply::Playlists { provider, .. } | Reply::NewestSongs { provider, .. } => {
                assert_ne!(provider, NAVIDROME, "a reply came after the sign-out")
            }
            Reply::Navidrome(Ok(Some(_))) => panic!("shown connected after the sign-out"),
            Reply::Fetched { token, result } => {
                assert_eq!(token, 7);
                assert_eq!(result.err().as_deref(), Some(SIGNED_OUT_MEANWHILE));
                fetch_answered = true;
            }
            _ => {}
        }
    }
    assert!(fetch_answered, "the song under way was never answered");
    let kept: Vec<_> = std::fs::read_dir(&cache)
        .map(|files| files.flatten().map(|f| f.file_name()).collect())
        .unwrap_or_default();
    assert!(
        kept.is_empty(),
        "the cache kept {kept:?} after the sign-out"
    );
    assert!(!navidrome_file().exists(), "the sign-in came back");
}

/// A fetch that never ends on its own, for `AppleFetches`.
fn pending_fetch() -> tokio::task::JoinHandle<()> {
    tokio::spawn(std::future::pending::<()>())
}

/// Time for the tasks called off to end.
async fn settle() {
    for _ in 0..4 {
        tokio::task::yield_now().await;
    }
}

/// ADR-0052, ADR-0060: a newer fetch calls off the older ones of its kind
/// only; a lined-up song that becomes the one to play is kept from the next
/// ones that follow.
#[test]
fn a_newer_apple_fetch_calls_off_only_the_older_ones_of_its_kind() {
    runtime().block_on(async {
        let mut fetches = AppleFetches::default();
        let first_play = pending_fetch();
        fetches.start(1, false, first_play.abort_handle());
        let first_next = pending_fetch();
        fetches.start(2, true, first_next.abort_handle());
        let skipped_to = pending_fetch();
        fetches.start(3, false, skipped_to.abort_handle());
        settle().await;
        assert!(first_play.is_finished(), "a play superseded runs on");
        assert!(!first_next.is_finished(), "a next one called off by a play");

        // The lined-up song becomes the one to play, then another is lined up.
        fetches.play(2);
        let second_next = pending_fetch();
        fetches.start(4, true, second_next.abort_handle());
        settle().await;
        assert!(skipped_to.is_finished(), "the play it replaced runs on");
        assert!(!first_next.is_finished(), "the song to play was called off");
        assert!(!second_next.is_finished());

        // Said to play before its fetch started: it starts as one to play.
        fetches.play(5);
        let held = pending_fetch();
        fetches.start(5, true, held.abort_handle());
        let third_next = pending_fetch();
        fetches.start(6, true, third_next.abort_handle());
        settle().await;
        assert!(!held.is_finished(), "the song to play was called off");
        assert!(first_next.is_finished(), "a play superseded runs on");
    });
}

/// ADR-0052: a warm asks for its licence only once played, says at once
/// what it could not read, and asks nothing if never played.
#[test]
fn a_warm_asks_for_its_licence_only_once_played() {
    runtime().block_on(async {
        let licences = std::sync::atomic::AtomicUsize::new(0);
        let license = |read: u32| {
            licences.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            async move { Ok::<_, String>(read * 2) }
        };

        let (played, play) = oneshot::channel();
        let warm = warm_until_played(async { Ok(21) }, play, license);
        let waiting = async {
            tokio::task::yield_now().await;
            assert_eq!(licences.load(std::sync::atomic::Ordering::SeqCst), 0);
            played.send(()).unwrap();
        };
        let (result, ()) = tokio::join!(warm, waiting);
        assert_eq!(result, Some(Ok(42)));
        assert_eq!(licences.load(std::sync::atomic::Ordering::SeqCst), 1);

        let (_never, play) = oneshot::channel::<()>();
        let failed = warm_until_played(async { Err::<u32, _>("gone".to_owned()) }, play, license);
        assert_eq!(failed.await, Some(Err("gone".to_owned())));

        let (unplayed, play) = oneshot::channel::<()>();
        drop(unplayed);
        assert_eq!(
            warm_until_played(async { Ok(1) }, play, license).await,
            None
        );
        assert_eq!(licences.load(std::sync::atomic::Ordering::SeqCst), 1);
    });
}

/// Set in the child process that runs the backend's loop for
/// [`what_fails_is_in_the_log_with_its_kind_and_no_secret`].
const LOG_CHILD: &str = "OPIUM_TEST_LOG_CHILD";
const PASSWORD: &str = "correct horse";
const TOKEN: &str = "0cc175b9c0f1b6a831c399e269772661";
const SALT: &str = "c19b6e";

/// ADR-0092, ADR-0093: what fails is in the log with its kind, whichever way the window is told, and no
/// secret with it: the errors of the requests name the addresses asked, which sign in.
#[test]
fn what_fails_is_in_the_log_with_its_kind_and_no_secret() {
    let dir = std::env::temp_dir().join(format!("desktop-log-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let child = std::process::Command::new(std::env::current_exe().expect("the test binary"))
        .args(["--exact", "backend::tests::log_child", "--ignored"])
        .args(["--nocapture", "--test-threads", "1"])
        .env(LOG_CHILD, "1")
        .env("XDG_CONFIG_HOME", dir.join("config"))
        .env("XDG_CACHE_HOME", dir.join("cache"))
        .env("XDG_STATE_HOME", dir.join("state"))
        .env("XDG_DATA_HOME", "")
        .env("HOME", "")
        .env("WIDEVINE_CDM", dir.join("no-cdm"))
        .env("DBUS_SESSION_BUS_ADDRESS", "unix:path=/nonexistent")
        .output()
        .expect("the child test runs");
    let log = std::fs::read_to_string(dir.join("state/opium/opium.log"));
    let _ = std::fs::remove_dir_all(&dir);
    let terminal = String::from_utf8_lossy(&child.stderr);
    assert!(child.status.success(), "the child test failed: {terminal}");
    let log = log.expect("the log is kept in the state folder");
    for (said, times) in [
        // The sign-in kept, tried twice: said once.
        ("Navidrome: offline: network error: Nothing answered", 1),
        // The one typed, by its own reply.
        (" offline: network error: Nothing answered", 2),
        ("SoundCloud's sign-in isn't kept: ", 1),
        ("offline: network error: Navidrome getAlbum: ", 1),
        ("the search on Navidrome: offline: network error: ", 1),
        ("offline: Couldn't delete the playlist: network error: ", 1),
        // Its kind and its song on one line, though its id looks like a secret.
        (
            "couldn't play Navidrome:4tZrNPnFM2xqvfYQGzXPKB: offline: network error: ",
            1,
        ),
        ("couldn't lend SoundCloud:1: SoundCloud isn't connected", 1),
        ("Navidrome stream: ", 1),
        // The folder of its sign-in taken away before the one typed that works.
        ("Navidrome's sign-in isn't kept: ", 1),
    ] {
        assert_eq!(log.matches(said).count(), times, "{said:?}: {log}");
        assert!(terminal.contains(said), "{said:?} isn't on standard error");
    }
    for secret in [PASSWORD, "correct+horse", "correct%20horse", TOKEN, SALT] {
        assert!(!log.contains(secret), "{secret} is in the log: {log}");
    }
}

/// The child of [`what_fails_is_in_the_log_with_its_kind_and_no_secret`]; does nothing
/// elsewhere.
#[test]
#[ignore = "run by what_fails_is_in_the_log_with_its_kind_and_no_secret, in folders of its own"]
fn log_child() {
    use std::sync::Arc;
    use std::time::Duration;

    use super::{Replies, Reply, keep_navidrome, keep_soundcloud_tokens, run};

    if std::env::var_os(LOG_CHILD).is_none() {
        return;
    }
    crate::log::start();
    let off = navidrome_answering(0);
    keep_navidrome(&navidrome::Credentials {
        url: off.clone(),
        user: "someone".into(),
        salt: SALT.into(),
        token: TOKEN.into(),
        session: None,
    })
    .expect("the sign-in kept");
    // ERR-1: a file where its folder should be, so that SoundCloud's can't be.
    std::fs::write(crate::settings::dir().join("soundcloud"), "").expect("a file");
    keep_soundcloud_tokens(&soundcloud::Tokens {
        oauth: TOKEN.into(),
        refresh: None,
    });

    let runtime = tokio::runtime::Runtime::new().expect("a runtime for the backend");
    let (requests, asked) = tokio::sync::mpsc::unbounded_channel();
    let (tx, replies) = std::sync::mpsc::channel();
    runtime.spawn(run(
        asked,
        requests.clone(),
        Replies::new(tx, Arc::new(|| {})),
        vec![APPLE, ProviderKind::SoundCloud, ProviderKind::Local],
        Arc::new(NothingSeen),
        |_| {},
    ));
    let until = |wanted: fn(&Reply) -> bool| {
        while !wanted(
            &replies
                .recv_timeout(Duration::from_secs(20))
                .expect("the backend answers"),
        ) {}
    };
    let ask = |request| requests.send(request).expect("the backend runs");
    until(|reply| matches!(reply, Reply::Navidrome(Err(_))));
    ask(Request::ReconnectNavidrome);
    until(|reply| matches!(reply, Reply::Navidrome(Err(_))));
    let sign_in = |url| Request::SignInNavidrome {
        url,
        user: "someone".into(),
        password: PASSWORD.into(),
    };
    ask(sign_in(off));
    until(|reply| matches!(reply, Reply::SignedInNavidrome(Err(_))));

    // Its sign-in passes, then nothing does; and it can't be kept, a file being where its folder was.
    let folder = crate::settings::dir().join("navidrome");
    std::fs::remove_dir_all(&folder).expect("its folder gone");
    std::fs::write(&folder, "").expect("a file");
    ask(sign_in(navidrome_answering(1)));
    until(|reply| matches!(reply, Reply::Navidrome(Ok(Some(_)))));
    let id = |id| ItemId::new(NAVIDROME, id);
    ask(Request::Album(id("a1")));
    until(|reply| matches!(reply, Reply::Album { result: Err(_), .. }));
    ask(Request::Search(
        SearchScope::AppleMusic,
        None,
        "words".into(),
    ));
    until(|reply| matches!(reply, Reply::Search { result: Err(_), .. }));
    ask(Request::DeletePlaylist(id("p1")));
    until(|reply| matches!(reply, Reply::PlaylistDeleted { result: Err(_), .. }));
    ask(Request::Fetch {
        token: 1,
        track: id("4tZrNPnFM2xqvfYQGzXPKB"),
        fallback: None,
        original: false,
        spatial: false,
        next: false,
    });
    until(|reply| matches!(reply, Reply::Fetched { result: Err(_), .. }));

    let (tx, _told) = std::sync::mpsc::channel();
    let lent = runtime.block_on(async {
        let downloads = super::downloading::Downloads::open(Replies::new(tx, Arc::new(|| {})));
        downloads.lender().lend(track("1"), false).await
    });
    assert!(lent.is_err(), "lent by a service that isn't connected");
}

fn track(id: &str) -> opium_core::model::Track {
    opium_core::model::Track {
        id: ItemId::new(ProviderKind::SoundCloud, id),
        title: format!("song {id}"),
        artists: Vec::new(),
        album: None,
        album_id: None,
        duration: None,
        track_number: None,
        disc_number: None,
        artwork: None,
        explicit: false,
        quality: None,
        in_library: true,
        library_id: None,
    }
}

/// A Navidrome server that answers `sign_ins` requests as one signed in, then hangs up on whoever
/// comes.
fn navidrome_answering(sign_ins: usize) -> String {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a local port");
    let url = format!("http://{}", listener.local_addr().expect("its address"));
    std::thread::spawn(move || {
        for (n, mut stream) in listener.incoming().flatten().enumerate() {
            if n < sign_ins {
                let _ = stream.read(&mut [0; 4096]);
                let ok = r#"{"subsonic-response":{"status":"ok"}}"#;
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{ok}",
                    ok.len()
                );
            }
        }
    });
    url
}
