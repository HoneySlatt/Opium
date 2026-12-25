//! ADR-0093: the phone's log, from the calls the app makes. Alone in this file, as a process has one
//! log.

use std::path::PathBuf;

use opium_core::model::{ItemId, ProviderKind};
use opium_ffi::{OpiumError, Session, log_warning, save_log, start_log};

struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A Navidrome server that answers `sign_ins` requests as one signed in, then hangs up on every other.
fn hanging_up_after(sign_ins: usize) -> String {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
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

#[tokio::test(flavor = "multi_thread")]
async fn what_fails_is_in_the_log_shared_without_what_signs_in() {
    let folder = Folder(std::env::temp_dir().join(format!("ffi-log-{}", std::process::id())));
    let _ = std::fs::remove_dir_all(&folder.0);
    let shared = folder.0.join("shared.txt");
    std::fs::create_dir_all(&folder.0).unwrap();
    let to = || shared.to_str().unwrap().to_owned();

    assert!(
        matches!(save_log(to()), Err(OpiumError::Failed { .. })),
        "there is none before it starts"
    );
    start_log(
        folder.0.join("log").to_str().unwrap().to_owned(),
        "Android 16, a phone".into(),
    );
    log_warning("the vault: a line of the app's".into());
    // What a crate should never say: the filter alone keeps it out.
    log_warning("the vault: password=hunter2, https://a.org/x?said=words".into());
    tracing::error!(target: "reqwest", "a library's line");

    let session = Session::new();
    let credentials = session
        .navidrome_credentials(
            hanging_up_after(1),
            "someone".into(),
            "correct horse".into(),
        )
        .unwrap();
    let kept: serde_json::Value = serde_json::from_str(&credentials).unwrap();
    let since = session.sign_outs(ProviderKind::Navidrome);
    let signed_in = session.clone().connect_navidrome(credentials, since);
    signed_in.await.unwrap();
    // The error of this request names the address asked, which signs in.
    let album = ItemId::new(ProviderKind::Navidrome, "1");
    let failed = session.clone().album(album).await.err();
    assert!(
        matches!(failed, Some(OpiumError::Network { .. })),
        "{failed:?}"
    );

    // Three services connect at once at the start: the line of one that fails names it.
    let off = session
        .navidrome_credentials(
            hanging_up_after(0),
            "someone".into(),
            "correct horse".into(),
        )
        .unwrap();
    let refused = session.clone().connect_navidrome(off, since).await;
    assert!(
        matches!(refused, Err(OpiumError::Network { .. })),
        "{refused:?}"
    );

    save_log(to()).unwrap();
    let log = std::fs::read_to_string(&shared).unwrap();
    for said in [
        "Android 16, a phone",
        "a line of the app's",
        "offline: network error: Navidrome getAlbum",
        "Navidrome: offline: network error: Nothing answered",
        "https://a.org/x?<hidden>",
    ] {
        assert!(log.contains(said), "{said:?} isn't in the log: {log}");
    }
    for secret in [
        "correct horse",
        "hunter2",
        "words",
        "a library's line",
        kept["token"].as_str().unwrap(),
        kept["salt"].as_str().unwrap(),
    ] {
        assert!(!log.contains(secret), "{secret} is in the log: {log}");
    }
}
