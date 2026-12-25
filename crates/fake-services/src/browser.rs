//! A browser to sign in with: a script that Opium starts as it would Chrome, whose "user" is the test.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use serde_json::json;

/// What Opium starts. With its DevTools asked for, it answers the two calls `browser-signin` makes, on
/// the pipes 3 and 4; else it is a window that stays open until it is killed. It ends by itself after
/// two minutes, in case a test failed.
const SCRIPT: &str = r#"#!/usr/bin/env bash
here="${0%/*}"
printf '%s\n' "$*" >> "$here/browser-started"
case " $* " in *' --app='*)
    printf '%s' "$$" > "$here/browser-pid.new"
    mv "$here/browser-pid.new" "$here/browser-pid" ;;
esac
case " $* " in *' --remote-debugging-pipe '*) ;; *) exec sleep 120 ;; esac
while IFS= read -r -t 120 -d '' call <&3; do
    [[ $call =~ \"id\":([0-9]+) ]] || exit 1
    id="${BASH_REMATCH[1]}"
    case "$call" in
        *Storage.getCookies*)
            cookies='[]'
            [ -e "$here/browser-cookies" ] && cookies="$(<"$here/browser-cookies")"
            printf '{"id":%s,"result":{"cookies":%s}}\0' "$id" "$cookies" >&4 ;;
        *)
            printf '{"id":%s,"result":{}}\0' "$id" >&4
            exit 0 ;;
    esac
done
"#;

/// The browser of one folder, and its user.
pub struct Browser {
    dir: PathBuf,
}

impl Browser {
    /// Put the browser in `dir`, as `browser`.
    pub(crate) fn install(dir: &Path) {
        let path = dir.join("browser");
        fs::write(&path, SCRIPT).expect("the fake browser written");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("made executable");
    }

    pub(crate) fn of(dir: &Path) -> Self {
        Self { dir: dir.into() }
    }

    /// The user signs in to Apple Music as the account of `token`: the window closes by itself.
    pub fn sign_in_to_apple(&self, token: &str) {
        self.wait_open();
        // Closed by Opium as it reads the cookie: no window for a later sign-in to find.
        let _ = fs::remove_file(self.dir.join("browser-pid"));
        self.set_cookies(json!([
            { "domain": ".music.apple.com", "name": "media-user-token", "value": token },
        ]));
    }

    /// The user signs in to SoundCloud as `name`, and closes the window.
    pub fn sign_in_to_soundcloud(&self, name: &str) {
        self.wait_open();
        self.set_cookies(json!([
            { "domain": ".soundcloud.com", "name": "oauth_token", "value": format!("{name}-token") },
            { "domain": ".soundcloud.com", "name": "oauth_refresh_token",
              "value": format!("{name}-refresh") },
        ]));
        self.close();
    }

    /// The user closes the window.
    ///
    /// # Panics
    ///
    /// If no window opens within 20 seconds.
    pub fn close(&self) {
        let pid = self.wait_open();
        let _ = fs::remove_file(self.dir.join("browser-pid"));
        let killed = Command::new("kill").arg(pid).status().expect("kill");
        assert!(killed.success(), "the fake browser's window was gone");
    }

    /// Wait for a window to be open, and return its process.
    ///
    /// # Panics
    ///
    /// If none opens within 20 seconds.
    pub fn wait_open(&self) -> String {
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            if let Ok(pid) = fs::read_to_string(self.dir.join("browser-pid")) {
                return pid;
            }
            assert!(Instant::now() < deadline, "no browser was opened");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Whether the browser was ever started.
    pub fn was_started(&self) -> bool {
        self.dir.join("browser-started").exists()
    }

    /// The cookies of its profile, written aside then renamed, as it may read them meanwhile.
    fn set_cookies(&self, cookies: serde_json::Value) {
        let new = self.dir.join("browser-cookies.new");
        fs::write(&new, cookies.to_string()).expect("the cookies written");
        fs::rename(&new, self.dir.join("browser-cookies")).expect("the cookies in place");
    }
}
