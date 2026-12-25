//! A scenario runs in a process of its own, with folders of its own: what Opium keeps goes where the
//! environment says, and an environment belongs to a whole process.

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::browser::Browser;

/// Set in the process a scenario runs in, to its folder.
const IN: &str = "OPIUM_SCENARIO";
/// How long a scenario may last before it is ended and fails. It takes a second or two; this leaves room
/// for a busy machine.
const LIMIT: Duration = Duration::from_secs(120);

/// What a machine has besides Opium.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Machine {
    /// A browser to sign in with.
    pub browser: bool,
    /// The decryption module (CDM) that a browser brings.
    pub cdm: bool,
}

impl Machine {
    /// With both.
    pub const COMPLETE: Self = Self {
        browser: true,
        cdm: true,
    };
}

/// The machine a scenario runs on: folders where nothing of Opium was ever kept.
pub struct World {
    dir: PathBuf,
}

impl World {
    /// The folder of this scenario alone. Opium's own are in it, and it is removed at the end.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The browser Opium finds, and its user.
    pub fn browser(&self) -> Browser {
        Browser::of(&self.dir)
    }
}

/// Run the test this is written in as a scenario, on a [`Machine`] ([`Machine::COMPLETE`] unless another
/// is given).
///
/// It runs the test again in a process of its own, where it gives the [`World`]. In the first process it
/// gives none, once the other has passed: the test then returns.
///
/// ```ignore
/// #[test]
/// fn something_happens() {
///     let Some(world) = scenario!() else { return };
///     // …
/// }
/// ```
#[macro_export]
macro_rules! scenario {
    () => {
        $crate::scenario!($crate::scenario::Machine::COMPLETE)
    };
    ($machine:expr) => {{
        fn here() {}
        $crate::scenario::enter(::std::any::type_name_of_val(&here), $machine)
    }};
}

/// What [`scenario!`](crate::scenario!) calls, with the path of a function inside the test.
///
/// # Panics
///
/// If the scenario fails in its process, or lasts over two minutes, or if this isn't called from a test.
pub fn enter(here: &str, machine: Machine) -> Option<World> {
    if let Some(dir) = std::env::var_os(IN) {
        return Some(World { dir: dir.into() });
    }
    // `parity::signing::a_test::here`: the harness knows it as `signing::a_test`.
    let test = here.strip_suffix("::here").unwrap_or(here);
    let test = test.split_once("::").map_or(test, |(_, test)| test);
    let dir = std::env::temp_dir().join(format!(
        "opium-{}-{}",
        test.replace("::", "-"),
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("runtime")).expect("the scenario's folder");
    let result = run(test, &dir, machine);
    let said = fs::read_to_string(dir.join("said")).unwrap_or_default();
    let _ = fs::remove_dir_all(&dir);
    if let Err(why) = result {
        panic!("{test} {why}:\n{said}");
    }
    // The harness finds nothing wrong with a name that no test has.
    assert!(
        said.contains("test result: ok. 1 passed"),
        "{here} isn't a test: call `scenario!` in the test itself, first"
    );
    None
}

fn run(test: &str, dir: &Path, machine: Machine) -> Result<(), String> {
    let said = File::create(dir.join("said")).expect("the scenario's output");
    let also = said.try_clone().expect("the scenario's output");
    let mut command = Command::new(std::env::current_exe().expect("the test binary"));
    command
        .args(["--exact", test, "--nocapture", "--test-threads=1"])
        .env_clear();
    // What a program needs to run at all, and nothing of the user's.
    for kept in ["LD_LIBRARY_PATH", "TMPDIR", "RUST_BACKTRACE"] {
        if let Some(value) = std::env::var_os(kept) {
            command.env(kept, value);
        }
    }
    if machine.browser {
        Browser::install(dir);
        command.env("OPIUM_BROWSER", dir.join("browser"));
        command.env("PATH", std::env::var_os("PATH").unwrap_or_default());
    } else {
        // No browser is on this one.
        command.env("PATH", dir.join("bin"));
    }
    if machine.cdm {
        fs::write(dir.join("fake-cdm"), "").expect("the fake CDM's place");
    }
    // A name that `widevine`'s `fake` feature knows; where no file is, there is no CDM.
    command.env("WIDEVINE_CDM", dir.join("fake-cdm"));
    for (name, folder) in [
        ("HOME", "home"),
        ("XDG_CONFIG_HOME", "config"),
        ("XDG_CACHE_HOME", "cache"),
        ("XDG_DATA_HOME", "data"),
        ("XDG_STATE_HOME", "state"),
        ("XDG_RUNTIME_DIR", "runtime"),
    ] {
        command.env(name, dir.join(folder));
    }
    // No session bus, and nothing beyond this machine: a request that no fake takes ends at a port
    // where nobody listens.
    command.env(
        "DBUS_SESSION_BUS_ADDRESS",
        format!("unix:path={}", dir.join("no-bus").display()),
    );
    for proxy in [
        "http_proxy",
        "https_proxy",
        "HTTP_PROXY",
        "HTTPS_PROXY",
        "ALL_PROXY",
    ] {
        command.env(proxy, "http://127.0.0.1:9");
    }
    let mut child = command
        .env("NO_PROXY", "127.0.0.1")
        .env(IN, dir)
        .stdin(Stdio::null())
        .stdout(said)
        .stderr(also)
        .spawn()
        .expect("the scenario's process");
    let deadline = Instant::now() + LIMIT;
    loop {
        match child.try_wait().expect("the scenario's end") {
            Some(end) if end.success() => return Ok(()),
            Some(_) => return Err("failed".into()),
            None if Instant::now() > deadline => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("wasn't done after {LIMIT:?}"));
            }
            None => std::thread::sleep(Duration::from_millis(5)),
        }
    }
}

/// Whether a file under `dir` holds `what`: also one half written.
pub fn holds(dir: &Path, what: impl AsRef<[u8]>) -> bool {
    any_file(dir, &|path| has(path, what.as_ref()))
}

/// Whether `what` is kept under `dir`, to be read again: in a file written whole. Opium writes each aside,
/// in a file whose name has `.part`, then renames it.
pub fn keeps(dir: &Path, what: impl AsRef<[u8]>) -> bool {
    any_file(dir, &|path| {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        !name.contains(".part") && has(path, what.as_ref())
    })
}

fn has(file: &Path, what: &[u8]) -> bool {
    fs::read(file).is_ok_and(|bytes| bytes.windows(what.len()).any(|w| w == what))
}

fn any_file(dir: &Path, is: &dyn Fn(&Path) -> bool) -> bool {
    let entries = fs::read_dir(dir).into_iter().flatten().flatten();
    let mut paths = entries.map(|entry| entry.path());
    paths.any(|path| match path.is_dir() {
        true => any_file(&path, is),
        false => is(&path),
    })
}
