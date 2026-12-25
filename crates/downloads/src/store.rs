//! Where downloaded songs are kept, and the list of them: each song a
//! sealed file of an opaque name, the list a manifest beside them, written
//! whole each time it changes.
//!
//! A song that came through a service's DRM plays only while that service's
//! subscription was confirmed in the last [`PROTECTED_FOR`]: each time the
//! app is online it is confirmed again, and once the subscription ends, or
//! the service is signed out of, its songs stop playing.
//!
//! Those 30 days are counted from the clock's readings, not read off it: for
//! each service, the store adds up how far the clock moved forward, reading
//! after reading, since that service last confirmed. A clock set back adds
//! nothing, and the time after it counts again, so setting it back, before
//! the 30 days end or after, gains nothing; a confirmation, online, starts
//! the count again ([`Store::subscription`]). The readings are the app's
//! start, each confirmation, and each judgement of a song
//! ([`Store::standing`]).
//! The count is kept in the manifest, at each start and confirmation, once
//! it reaches the 30 days, and each time it grows by an hour; the next start
//! counts on from it.
//!
//! The limit left: a clock set back between two readings hides the time
//! between them, as the second reads no later than the first. The clock is
//! read at each start, confirmation, download and song opened to play, so
//! the time hidden so is the time while the app is closed, or open with
//! nothing downloaded played, and the time counted since the last save. The
//! manifest is plain JSON: a user who edits it can extend offline play too.
//!
//! One store at a time holds its folder ([`Store::open`]), in any process.
//! A kept song's sealed file is deleted when the song is removed or kept
//! again, and otherwise only by the sweep [`Store::open`] makes, under the
//! rule it states, so that no song is lost with a manifest that doesn't
//! read.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use opium_core::files::{Mode, put_aside};
use opium_core::kept::{self, Format, KeptTrack, More};
use opium_core::model::{ItemId, ProviderKind, Track};
use serde::{Deserialize, Serialize};

use crate::lock;
use crate::sealed::{self, Key};

/// How long a song that came through DRM plays without the subscription
/// being confirmed again, in seconds: 30 days, as Apple Music has it.
pub const PROTECTED_FOR: u64 = 30 * 24 * 60 * 60;

/// How far a service's count of the time since its confirmation may grow
/// before the manifest is written with it, in seconds: an hour.
const SAVE_EVERY: u64 = 60 * 60;

const MANIFEST: &str = "manifest.json";
/// The file in the store's folder whose lock a [`Store`] holds, so that one
/// store at a time opens the folder. Empty: only its lock matters.
const LOCK: &str = "store.lock";
/// Where a manifest that doesn't read is put aside: this name, or this name
/// followed by `.1`, `.2`… ([`put_aside`]).
const PUT_ASIDE: &str = "manifest.corrupt.json";
/// What such a file is renamed once its songs are read back and saved: this
/// name, or this name followed by `.1`, `.2`….
const READ_BACK: &str = "manifest.read-back.json";
const VERSION: u32 = 1;
/// The store's list, at the version this build writes.
pub const FORMAT: Format = Format {
    file: MANIFEST,
    version: VERSION,
};

/// A downloaded song. Serialized as a `KeptItem` is.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Item {
    pub track: Track,
    /// Its sealed file, in the store's folder.
    file: String,
    /// How long the song is, in bytes, unsealed.
    pub len: u64,
    /// `m4a`, `flac`…: a hint for the decoder.
    pub extension: String,
    /// Frames the encoder put before the music, which the file doesn't say
    /// (Apple's 2112).
    pub priming: u32,
    /// It came through the service's DRM: it plays while the subscription
    /// is confirmed.
    pub protected: bool,
    pub kbps: Option<u32>,
    pub spatial: bool,
    /// When it was downloaded, in seconds since the epoch.
    pub added: u64,
    /// As the manifest has it, if it says more than this build knows:
    /// written back in place of the rest.
    #[serde(skip)]
    row: Option<Box<KeptItem>>,
}

/// An [`Item`] in the manifest: its song perhaps of a service this build
/// doesn't know, or saying more than it knows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct KeptItem {
    track: KeptTrack,
    file: String,
    len: u64,
    extension: String,
    priming: u32,
    protected: bool,
    kbps: Option<u32>,
    spatial: bool,
    added: u64,
    #[serde(flatten)]
    more: More,
}

impl Item {
    /// This song, its row kept as `track` if that says more than this build
    /// knows.
    fn with_row(mut self, track: KeptTrack) -> Self {
        if track.holds_unknown() {
            self.row = Some(Box::new(KeptItem {
                track,
                file: self.file.clone(),
                len: self.len,
                extension: self.extension.clone(),
                priming: self.priming,
                protected: self.protected,
                kbps: self.kbps,
                spatial: self.spatial,
                added: self.added,
                more: More::default(),
            }));
        }
        self
    }
}

impl KeptItem {
    /// The song, or the row itself when its service isn't one this build
    /// knows.
    fn item(self) -> Result<Item, Box<Self>> {
        let Some(track) = self.track.track() else {
            return Err(Box::new(self));
        };
        let mut item = Item {
            track,
            file: self.file.clone(),
            len: self.len,
            extension: self.extension.clone(),
            priming: self.priming,
            protected: self.protected,
            kbps: self.kbps,
            spatial: self.spatial,
            added: self.added,
            row: None,
        };
        if self.track.holds_unknown() || !self.more.is_empty() {
            item.row = Some(Box::new(self));
        }
        Ok(item)
    }
}

/// What a download says of the song it brought, to keep it.
pub struct Song {
    pub track: Track,
    pub extension: String,
    pub priming: u32,
    pub protected: bool,
    pub kbps: Option<u32>,
    pub spatial: bool,
}

/// The list of the songs kept, in `manifest.json`, written whole each time,
/// with what a newer build said in it that this one doesn't know.
///
/// `elapsed` and `unnamed_songs` came within version 1, and are optional: a
/// build older than them (of 2026-11 at the latest) reads such a manifest
/// whole, ignores them, and drops them when it writes it again; it may then
/// sweep the sealed files `unnamed_songs` kept. A manifest without `elapsed` counts each confirmed service's time
/// from its confirmation, as if the clock was last read then.
#[derive(Default, Serialize, Deserialize)]
struct Manifest {
    #[serde(default, deserialize_with = "kept::version_judged")]
    version: u32,
    items: Vec<KeptItem>,
    /// When each service last confirmed its subscription, in seconds since
    /// the epoch, by its name.
    confirmed: BTreeMap<String, u64>,
    /// By service's name, how far the clock moved forward since that service
    /// last confirmed ([`Elapsed`]).
    #[serde(default)]
    elapsed: BTreeMap<String, Elapsed>,
    /// The folder was once found with sealed files that another manifest than
    /// the one read may name (none was read whole, one was put aside, or an
    /// older one was put back): any sealed file this manifest doesn't name
    /// may be one of its songs, and is never swept. Never cleared, by design:
    /// nothing tells such a file from a leftover.
    #[serde(default)]
    unnamed_songs: bool,
    #[serde(flatten)]
    more: More,
}

/// How far the clock moved forward since a service last confirmed its
/// subscription, counted from the clock's readings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Elapsed {
    /// The last reading, in seconds since the epoch.
    last: u64,
    /// The seconds the clock moved forward, from one reading to the next,
    /// since the confirmation. A reading lower than the last adds nothing.
    progress: u64,
    #[serde(flatten)]
    more: More,
}

impl Elapsed {
    /// As a confirmation at `now` leaves it: nothing counted yet.
    fn confirmed_at(now: u64) -> Self {
        Self {
            last: now,
            progress: 0,
            more: More::default(),
        }
    }

    /// The clock reads `now`: what it moved forward since the last reading,
    /// if anything, is counted.
    fn reading(&mut self, now: u64) {
        self.progress = self.progress.saturating_add(now.saturating_sub(self.last));
        self.last = now;
    }
}

/// Whether a kept song plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    Plays,
    /// Until this time, in seconds since the epoch.
    PlaysUntil(u64),
    /// Its service's subscription wasn't confirmed in time.
    Expired,
}

/// A kept song, opened to play.
pub struct Open {
    pub reader: sealed::Reader<File>,
    pub len: u64,
    pub extension: String,
    pub priming: u32,
    pub kbps: Option<u32>,
    pub spatial: bool,
}

/// The songs kept in a folder, and how their services stand.
pub struct Store {
    dir: PathBuf,
    key: Key,
    items: HashMap<ItemId, Item>,
    /// The songs kept of services this build doesn't know: not shown, their
    /// rows and sealed files left for one that does.
    foreign: Vec<KeptItem>,
    /// What else the manifest says that this build doesn't know.
    more: More,
    confirmed: BTreeMap<String, u64>,
    /// By service's name, how far the clock moved forward since its last
    /// confirmation: an entry for each service `confirmed` names, and no
    /// other. Behind a lock so that judging, through `&self`, counts.
    elapsed: Mutex<BTreeMap<String, Elapsed>>,
    /// Each service's `progress` as the manifest on disk holds it: as read,
    /// or as last written.
    progress_saved: Mutex<BTreeMap<String, u64>>,
    /// Kept in the manifest: [`Manifest::unnamed_songs`].
    unnamed_songs: bool,
    /// [`LOCK`], open, its lock held for as long as the store lives.
    _lock: File,
}

fn service(provider: ProviderKind) -> String {
    provider.name().to_owned()
}

/// A folder only the user can open, made if missing.
fn private_dir(dir: &Path) -> io::Result<()> {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)?;
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))
}

/// [`LOCK`] in `dir`, open, with its exclusive lock held: released as the
/// file closes, and by the kernel when the process ends in any way. The lock
/// belongs to this opening of the file, so a second one fails in this
/// process as in any other.
///
/// # Errors
///
/// [`io::ErrorKind::ResourceBusy`] while another holds it: another Opium on
/// another profile, with the same data folder. Otherwise, the file can't be
/// made or opened, or its file system refuses the lock.
fn lock_folder(dir: &Path) -> io::Result<File> {
    use std::os::unix::fs::OpenOptionsExt;
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(dir.join(LOCK))?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(std::fs::TryLockError::WouldBlock) => Err(io::Error::new(
            io::ErrorKind::ResourceBusy,
            "another Opium, on another profile sharing this data folder, holds them",
        )),
        Err(std::fs::TryLockError::Error(e)) => Err(e),
    }
}

impl Store {
    /// The store in `dir`, made if missing, held by this store alone until
    /// it is dropped: the folder's lock is taken first, before anything is
    /// read or swept.
    ///
    /// A manifest that doesn't read is put aside as `manifest.corrupt.json`,
    /// or that name followed by `.1`, `.2`… when taken. The songs that a
    /// manifest put aside names, now or at an earlier opening, are read
    /// back, whatever else in it is damaged: those whose sealed file is
    /// still there and which no song kept since replaces. Its confirmations
    /// aren't: a sign-out may have ended them since. Once its songs are saved
    /// in the new manifest it is renamed `manifest.read-back.json` (or `.1`,
    /// `.2`…), and not read again: a song removed since stays removed.
    ///
    /// Then the files no kept song names are swept: leftovers of a download
    /// or a save cut short (`.part`) at every opening; sealed files only
    /// when the manifest was read whole, in a folder where no other manifest
    /// was ever found that may name them (`Manifest::unnamed_songs`): one
    /// put aside, or a newer Opium's, this one being an older copy put back
    /// (see `Store::is_put_back`). They then stay for the user to recover.
    ///
    /// # Errors
    ///
    /// [`io::ErrorKind::ResourceBusy`] while another store holds the folder,
    /// in this process or another; the folder's lock can't be taken
    /// otherwise; the folder can't be made or listed; the manifest can't be
    /// read (but for a missing one) or put aside; it comes from a newer
    /// Opium ([`kept::Newer`]), and is left as it is, as are the songs. The
    /// apps refuse such a profile before they come here, which has closed the
    /// folder to other users and made its lock.
    pub fn open(dir: &Path, key: Key) -> io::Result<Self> {
        private_dir(dir)?;
        let lock = lock_folder(dir)?;
        let path = dir.join(MANIFEST);
        let (manifest, read_whole) = match std::fs::read(&path) {
            Ok(bytes) => {
                kept::not_newer(&path, kept::json_version(&bytes), VERSION)?;
                match serde_json::from_slice::<Manifest>(&bytes) {
                    Ok(m) => (m, true),
                    Err(why) => {
                        let aside = put_aside(&path, &dir.join(PUT_ASIDE))?;
                        tracing::warn!(
                            "{} doesn't read ({why}): put aside as {}, the songs \
                             left alone",
                            path.display(),
                            aside.display()
                        );
                        (Manifest::default(), false)
                    }
                }
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => (Manifest::default(), false),
            Err(e) => return Err(e),
        };
        // Listed after the manifest is put aside, so as to see it.
        let names = file_names(dir)?;
        let holds_songs = names.iter().any(|name| name.ends_with(".sealed"));
        let aside: Vec<&String> = names
            .iter()
            .filter(|name| name.starts_with(PUT_ASIDE))
            .collect();
        // Kept on in the manifest, so that a copy put aside, once read back
        // or deleted, doesn't let the sweep take its songs.
        let unnamed_songs =
            manifest.unnamed_songs || !aside.is_empty() || (!read_whole && holds_songs);
        // Each confirmed service's count, as kept, or from its confirmation.
        let elapsed: BTreeMap<String, Elapsed> = manifest
            .confirmed
            .iter()
            .map(|(name, &at)| {
                let kept = manifest.elapsed.get(name).cloned();
                (
                    name.clone(),
                    kept.unwrap_or_else(|| Elapsed::confirmed_at(at)),
                )
            })
            .collect();
        let progress_saved = manifest
            .elapsed
            .iter()
            .map(|(name, elapsed)| (name.clone(), elapsed.progress))
            .collect();
        let mut store = Self {
            dir: dir.to_owned(),
            key,
            items: HashMap::with_capacity(manifest.items.len()),
            foreign: Vec::new(),
            more: manifest.more,
            confirmed: manifest.confirmed,
            elapsed: Mutex::new(elapsed),
            progress_saved: Mutex::new(progress_saved),
            unnamed_songs,
            _lock: lock,
        };
        for row in manifest.items {
            store.hold(row);
        }
        store.unnamed_songs |= store.is_put_back(&names);
        if !aside.is_empty() {
            store.read_back(&names, &aside);
        }
        store.sweep(&names);
        Ok(store)
    }

    /// Whether the manifest is an older copy put back, as the refusal of a
    /// newer Opium's profile says to: the songs downloaded since are then
    /// among `names`, the folder's, and not in it. Told by the copy a newer
    /// Opium made of a manifest of this version, still there, or by a sealed
    /// file no song names, written after the manifest: a song's is always
    /// written before the manifest that names it.
    fn is_put_back(&self, names: &[String]) -> bool {
        let copied = |name: &String| {
            let version = name.strip_prefix(MANIFEST)?.strip_prefix(".v")?;
            version.split('.').next()?.parse::<u32>().ok()
        };
        if names.iter().filter_map(copied).any(|v| v >= VERSION) {
            return true;
        }
        let written = |name: &str| std::fs::metadata(self.dir.join(name))?.modified();
        let Ok(manifest) = written(MANIFEST) else {
            return false;
        };
        self.unnamed(names)
            .into_iter()
            .any(|name| written(name).is_ok_and(|at| at > manifest))
    }

    /// The sealed files among `names`, the folder's, that no song names.
    fn unnamed<'a>(&self, names: &'a [String]) -> HashSet<&'a str> {
        let named = self.files();
        names
            .iter()
            .map(String::as_str)
            .filter(|name| name.ends_with(".sealed") && !named.contains(name))
            .collect()
    }

    /// Hold `row`, from a manifest.
    fn hold(&mut self, row: KeptItem) {
        match row.item() {
            Ok(item) => {
                self.items.insert(item.track.id.clone(), item);
            }
            Err(row) => self.foreign.push(*row),
        }
    }

    /// The sealed files the store's songs are in.
    fn files(&self) -> HashSet<&str> {
        let foreign = self.foreign.iter().map(|row| row.file.as_str());
        let items = self.items.values().map(|item| item.file.as_str());
        items.chain(foreign).collect()
    }

    /// Hold again the songs named by the manifests put `aside`, among
    /// `names`, the folder's, as [`Store::open`] says; of two copies of a
    /// song, the one downloaded last. A newer Opium's are left for it.
    fn read_back(&mut self, names: &[String], aside: &[&String]) {
        let mut rows: Vec<KeptItem> = Vec::new();
        let mut read: Vec<PathBuf> = Vec::new();
        for path in aside.iter().map(|name| self.dir.join(name)) {
            let bytes = std::fs::read(&path).unwrap_or_default();
            if kept::json_version(&bytes) > VERSION {
                continue;
            }
            let named = rows_in(&bytes);
            if !named.is_empty() {
                read.push(path);
                rows.extend(named);
            }
        }
        rows.sort_by(|a, b| (b.added, &b.file).cmp(&(a.added, &a.file)));
        let mut unnamed = self.unnamed(names);
        let mut count = 0;
        for row in rows {
            let kept_since = row
                .track
                .track()
                .is_some_and(|track| self.items.contains_key(&track.id));
            if !kept_since && unnamed.remove(row.file.as_str()) {
                self.hold(row);
                count += 1;
            }
        }
        // Read again at the next opening if they can't be saved.
        if read.is_empty() {
            return;
        }
        if let Err(e) = self.save() {
            tracing::error!("the downloads read back aren't saved: {e}");
            return;
        }
        for path in read {
            if let Err(e) = put_aside(&path, &self.dir.join(READ_BACK)) {
                tracing::warn!("{} isn't put aside: {e}", path.display());
            }
        }
        if count > 0 {
            tracing::info!(
                "{count} songs of a manifest put aside in {} read back",
                self.dir.display()
            );
        }
    }

    /// Delete the folder's file `name`, which nothing names any more; one that stays, said in the
    /// log, is swept at a later opening.
    fn delete(&self, name: &str) {
        let path = self.dir.join(name);
        if let Err(e) = std::fs::remove_file(&path)
            && e.kind() != io::ErrorKind::NotFound
        {
            tracing::warn!("{} isn't deleted: {e}", path.display());
        }
    }

    /// Take away, among `names`, the folder's, the files no song is kept
    /// in: leftovers (`.part`), and sealed files unless they may be songs
    /// ([`Manifest::unnamed_songs`]).
    fn sweep(&self, names: &[String]) {
        let leftovers = names.iter().map(String::as_str);
        let mut gone: Vec<&str> = leftovers.filter(|name| name.ends_with(".part")).collect();
        if !self.unnamed_songs {
            gone.extend(self.unnamed(names));
        }
        for name in gone {
            self.delete(name);
        }
    }

    /// Note that the clock reads `now`, for each confirmed service.
    fn note_reading(&self, now: u64) {
        for elapsed in lock(&self.elapsed).values_mut() {
            elapsed.reading(now);
        }
    }

    fn save(&self) -> io::Result<()> {
        #[cfg(test)]
        tests::SAVES.set(tests::SAVES.get() + 1);
        #[derive(Serialize)]
        #[serde(untagged)]
        enum Row<'a> {
            Known(&'a Item),
            AsRead(&'a KeptItem),
        }
        #[derive(Serialize)]
        struct Out<'a> {
            version: u32,
            items: Vec<Row<'a>>,
            confirmed: &'a BTreeMap<String, u64>,
            elapsed: &'a BTreeMap<String, Elapsed>,
            unnamed_songs: bool,
            #[serde(flatten)]
            more: &'a More,
        }
        let known = self.items.values().map(|item| {
            let row = item.row.as_deref().map_or(Row::Known(item), Row::AsRead);
            ((item.added, item.file.as_str()), row)
        });
        let foreign = self
            .foreign
            .iter()
            .map(|row| ((row.added, row.file.as_str()), Row::AsRead(row)));
        let mut items: Vec<_> = known.chain(foreign).collect();
        items.sort_by_key(|(order, _)| *order);
        let items = items.into_iter().map(|(_, row)| row).collect();
        let elapsed = lock(&self.elapsed).clone();
        let json = serde_json::to_vec(&Out {
            version: VERSION,
            items,
            confirmed: &self.confirmed,
            elapsed: &elapsed,
            unnamed_songs: self.unnamed_songs,
            more: &self.more,
        })
        .map_err(io::Error::other)?;
        kept::write(&self.dir.join(MANIFEST), &json, Mode::Default, VERSION)?;
        *lock(&self.progress_saved) = elapsed
            .into_iter()
            .map(|(name, elapsed)| (name, elapsed.progress))
            .collect();
        Ok(())
    }

    pub fn get(&self, id: &ItemId) -> Option<&Item> {
        self.items.get(id)
    }

    pub fn items(&self) -> impl Iterator<Item = &Item> {
        self.items.values()
    }

    /// How `item` stands when the clock reads `now`, which is counted first
    /// (see the module's head): a song that came without DRM always plays; a
    /// protected one plays until its service's count reaches
    /// [`PROTECTED_FOR`], the time left told from `now`.
    ///
    /// When the count of a service crossed [`PROTECTED_FOR`], or grew by an
    /// hour, since the manifest was last written, it saves the manifest, on
    /// the caller's thread, so that a restart with the clock set back finds
    /// the count as it was; a failed save is said in the log. Where it may not wait,
    /// [`Downloads`](crate::queue::Downloads) judges through `Store::judge`
    /// and makes that write on a blocking thread.
    pub fn standing(&self, item: &Item, now: u64) -> Standing {
        let standing = self.judge(item, now);
        self.keep_progress();
        standing
    }

    /// As [`Store::standing`], without the write: the caller makes it,
    /// through [`Store::keep_progress`], where it may wait.
    pub(crate) fn judge(&self, item: &Item, now: u64) -> Standing {
        self.note_reading(now);
        if !item.protected {
            return Standing::Plays;
        }
        let name = service(item.track.id.provider);
        let Some(progress) = lock(&self.elapsed).get(&name).map(|e| e.progress) else {
            return Standing::Expired;
        };
        if progress < PROTECTED_FOR {
            Standing::PlaysUntil(now.saturating_add(PROTECTED_FOR - progress))
        } else {
            Standing::Expired
        }
    }

    /// Whether a service's count should reach the manifest now: since it was
    /// last written, the count crossed [`PROTECTED_FOR`] (a restart with the
    /// clock set back would bring its protected songs back), or it grew by
    /// [`SAVE_EVERY`] (it would lose that much).
    pub(crate) fn progress_unsaved(&self) -> bool {
        let elapsed = lock(&self.elapsed);
        let saved = lock(&self.progress_saved);
        elapsed.iter().any(|(name, elapsed)| {
            let saved = saved.get(name).copied().unwrap_or(0);
            let crossed = saved < PROTECTED_FOR && PROTECTED_FOR <= elapsed.progress;
            crossed || elapsed.progress >= saved.saturating_add(SAVE_EVERY)
        })
    }

    /// Save the manifest if [`Store::progress_unsaved`]; a failed save is
    /// said in the log, and tried again at the next judgement that needs it.
    pub(crate) fn keep_progress(&self) {
        if self.progress_unsaved()
            && let Err(e) = self.save()
        {
            tracing::warn!("couldn't keep the time counted: {e}");
        }
    }

    /// The song kept as `id`, opened, if it is kept and plays at `now`, as
    /// [`Store::standing`] judges it, with its write. For the tests: the
    /// downloads open through `Downloads::open`, which writes off its
    /// caller's thread.
    #[cfg(test)]
    pub(crate) fn open_song(&self, id: &ItemId, now: u64) -> Option<io::Result<Open>> {
        let item = self.items.get(id)?;
        if self.standing(item, now) == Standing::Expired {
            return None;
        }
        Some(self.open_item(item))
    }

    /// `item`, one of the store's, opened whatever its standing.
    pub(crate) fn open_item(&self, item: &Item) -> io::Result<Open> {
        let file = File::open(self.dir.join(&item.file))?;
        let mut reader = sealed::Reader::new(file, &self.key)?;
        if reader.len() != item.len {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "the kept song isn't whole",
            ));
        }
        reader.opens()?;
        Ok(Open {
            len: reader.len(),
            reader,
            extension: item.extension.clone(),
            priming: item.priming,
            kbps: item.kbps,
            spatial: item.spatial,
        })
    }

    /// A new sealed file to write a song into, kept once
    /// [`Store::keep`] is given it.
    pub fn begin(&self) -> io::Result<Pending> {
        let name = format!("{:032x}", rand::random::<u128>());
        let part = self.dir.join(format!("{name}.part"));
        let file = File::create(&part)?;
        Ok(Pending {
            name,
            part,
            writer: sealed::Writer::new(file, &self.key)?,
            len: 0,
        })
    }

    /// Keep the song written into `pending`, at `now`, in place of one kept
    /// before as the same track, whose file goes once the manifest no longer
    /// names it. A song that came through DRM confirms its service's
    /// subscription, as [`Store::subscription`] does: the service just
    /// licensed it.
    ///
    /// # Errors
    ///
    /// The song can't be sealed whole: its `.part` file stays, swept at the
    /// next opening. The manifest can't be saved: the store then names the
    /// copy kept before, if any, which plays on, and the new sealed file
    /// goes.
    pub fn keep(&mut self, pending: Pending, song: Song, now: u64) -> io::Result<&Item> {
        let (file, len) = pending.finish(&self.dir)?;
        if song.protected {
            self.note_subscription(song.track.id.provider, true, now);
        }
        let id = song.track.id.clone();
        // What a newer build said of the song stays; what it said of the file
        // before, or of its download, isn't true of this one.
        let before = self.items.get(&id).and_then(|item| item.row.as_deref());
        let track = KeptTrack::keeping(song.track.clone(), before.map(|row| &row.track));
        let item = Item {
            track: song.track,
            file,
            len,
            extension: song.extension,
            priming: song.priming,
            protected: song.protected,
            kbps: song.kbps,
            spatial: song.spatial,
            added: now,
            row: None,
        }
        .with_row(track);
        let before = self.items.insert(id.clone(), item);
        if let Err(e) = self.save() {
            // The manifest on disk still names the copy kept before: so does
            // the store, and the new file, which nothing names, goes.
            let new = match before {
                Some(before) => self.items.insert(id, before),
                None => self.items.remove(&id),
            };
            if let Some(new) = new {
                self.delete(&new.file);
            }
            return Err(e);
        }
        if let Some(before) = before {
            self.delete(&before.file);
        }
        Ok(&self.items[&id])
    }

    /// The songs of `ids` no longer kept: the manifest saved once, then
    /// their sealed files gone.
    ///
    /// # Errors
    ///
    /// The manifest can't be saved: they are all still kept.
    pub fn remove(&mut self, ids: &[ItemId]) -> io::Result<()> {
        let gone: Vec<Item> = ids.iter().filter_map(|id| self.items.remove(id)).collect();
        if gone.is_empty() {
            return Ok(());
        }
        if let Err(e) = self.save() {
            let back = gone.into_iter().map(|item| (item.track.id.clone(), item));
            self.items.extend(back);
            return Err(e);
        }
        for item in gone {
            self.delete(&item.file);
        }
        Ok(())
    }

    /// `provider` said whether its subscription is active, at `now`: its
    /// protected songs play for [`PROTECTED_FOR`] more, counted from `now`,
    /// or no longer. A sign-out says it is not.
    ///
    /// `now` is a reading of the clock, counted for every service first. A
    /// confirmation is the service's word, online: it starts that service's
    /// count again from `now`, whatever the clock reads, so that one reading
    /// far ahead, which counts that far, doesn't keep its songs expired for
    /// good; another service's count is left alone.
    ///
    /// # Errors
    ///
    /// The manifest can't be saved; the store keeps what was said, saved
    /// with the next change.
    pub fn subscription(
        &mut self,
        provider: ProviderKind,
        active: bool,
        now: u64,
    ) -> io::Result<()> {
        if self.note_subscription(provider, active, now) {
            self.save()?;
        }
        Ok(())
    }

    /// As [`Store::subscription`], kept in memory until the manifest is
    /// next saved: whether it changed what the manifest holds (a service
    /// said not active that was never confirmed changes nothing).
    pub(crate) fn note_subscription(
        &mut self,
        provider: ProviderKind,
        active: bool,
        now: u64,
    ) -> bool {
        self.note_reading(now);
        let name = service(provider);
        let mut elapsed = lock(&self.elapsed);
        if active {
            self.confirmed.insert(name.clone(), now);
            let more = elapsed.remove(&name).map(|e| e.more).unwrap_or_default();
            elapsed.insert(
                name,
                Elapsed {
                    more,
                    ..Elapsed::confirmed_at(now)
                },
            );
            true
        } else {
            let confirmed = self.confirmed.remove(&name).is_some();
            elapsed.remove(&name).is_some() || confirmed
        }
    }

    /// Note that the clock reads `now`, and save the manifest with each
    /// service's count, so that a restart, a clock set back meanwhile, counts
    /// on from it.
    ///
    /// # Errors
    ///
    /// The manifest can't be saved.
    pub(crate) fn note_time(&self, now: u64) -> io::Result<()> {
        self.note_reading(now);
        self.save()
    }
}

/// The songs' rows that `bytes`, a manifest put aside, still holds whole,
/// whatever is damaged around them.
fn rows_in(bytes: &[u8]) -> Vec<KeptItem> {
    /// How every build so far starts a row; within a text, its quotes would
    /// be escaped.
    const START: &[u8] = br#"{"track":"#;
    let mut rows = Vec::new();
    let mut at = 0;
    while let Some(found) = bytes[at..].windows(START.len()).position(|w| w == START) {
        at += found;
        let mut read = serde_json::Deserializer::from_slice(&bytes[at..]).into_iter();
        match read.next() {
            Some(Ok(row)) => {
                rows.push(row);
                at += read.byte_offset();
            }
            _ => at += START.len(),
        }
    }
    rows
}

/// The names of the files in `dir`; those that aren't UTF-8, none of the
/// store's, are left out.
fn file_names(dir: &Path) -> io::Result<Vec<String>> {
    let mut names = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        // A listing cut short could miss a manifest put aside.
        if let Ok(name) = entry?.file_name().into_string() {
            names.push(name);
        }
    }
    Ok(names)
}

/// A song being written, sealed, into the store.
pub struct Pending {
    name: String,
    part: PathBuf,
    writer: sealed::Writer<File>,
    len: u64,
}

impl Pending {
    /// Seal the end, make it last on the disk, and name it as kept.
    fn finish(self, dir: &Path) -> io::Result<(String, u64)> {
        let file = self.writer.finish()?;
        file.sync_all()?;
        let name = format!("{}.sealed", self.name);
        std::fs::rename(&self.part, dir.join(&name))?;
        Ok((name, self.len))
    }

    /// Give up on it: the file goes.
    pub fn abandon(self) {
        let _ = std::fs::remove_file(&self.part);
    }
}

impl Write for Pending {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let n = self.writer.write(buf)?;
        self.len += n as u64;
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.writer.flush()
    }
}

#[cfg(test)]
#[path = "format_tests.rs"]
mod format_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    thread_local! {
        /// How many times this test's thread saved a manifest.
        pub(super) static SAVES: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    }

    fn track(provider: ProviderKind, id: &str) -> Track {
        Track {
            id: ItemId::new(provider, id),
            title: format!("Song {id}"),
            artists: vec!["Someone".into()],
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

    fn song(provider: ProviderKind, id: &str, protected: bool) -> Song {
        Song {
            track: track(provider, id),
            extension: "m4a".into(),
            priming: 2112,
            protected,
            kbps: Some(256),
            spatial: false,
        }
    }

    struct Dir(PathBuf);
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    fn dir() -> Dir {
        Dir(std::env::temp_dir().join(format!("downloads-{:016x}", rand::random::<u64>())))
    }

    fn keep(store: &mut Store, song: Song, data: &[u8], now: u64) {
        let mut pending = store.begin().unwrap();
        pending.write_all(data).unwrap();
        store.keep(pending, song, now).unwrap();
    }

    #[test]
    fn keeps_a_song_and_plays_it_after_reopening() {
        let dir = dir();
        let key = sealed::new_key();
        let id = ItemId::new(ProviderKind::Navidrome, "1");
        {
            let mut store = Store::open(&dir.0, key).unwrap();
            keep(
                &mut store,
                song(ProviderKind::Navidrome, "1", false),
                b"music",
                10,
            );
        }
        let store = Store::open(&dir.0, key).unwrap();
        let mut open = store.open_song(&id, 99_999_999).unwrap().unwrap();
        assert_eq!(open.len, 5);
        assert_eq!(open.priming, 2112);
        let mut back = Vec::new();
        open.reader.read_to_end(&mut back).unwrap();
        assert_eq!(back, b"music");
        assert!(
            store
                .open_song(&ItemId::new(ProviderKind::Navidrome, "2"), 0)
                .is_none()
        );
    }

    #[test]
    fn a_protected_song_plays_while_the_subscription_is_confirmed() {
        let dir = dir();
        let mut store = Store::open(&dir.0, sealed::new_key()).unwrap();
        let id = ItemId::new(ProviderKind::AppleMusic, "1");
        keep(
            &mut store,
            song(ProviderKind::AppleMusic, "1", true),
            b"x",
            100,
        );
        let item = store.get(&id).unwrap().clone();
        assert_eq!(
            store.standing(&item, 100),
            Standing::PlaysUntil(100 + PROTECTED_FOR)
        );
        assert!(store.open_song(&id, 100 + PROTECTED_FOR - 1).is_some());
        assert!(store.open_song(&id, 100 + PROTECTED_FOR).is_none());
        // Confirmed again later: 30 more days from then.
        store
            .subscription(ProviderKind::AppleMusic, true, 1_000)
            .unwrap();
        assert!(store.open_song(&id, 100 + PROTECTED_FOR).is_some());
        // Ended: no longer.
        store
            .subscription(ProviderKind::AppleMusic, false, 2_000)
            .unwrap();
        assert_eq!(store.standing(&item, 2_000), Standing::Expired);
        // The song is still kept, to play again once subscribed.
        assert!(store.get(&id).is_some());
    }

    #[test]
    fn an_unprotected_song_always_plays() {
        let dir = dir();
        let mut store = Store::open(&dir.0, sealed::new_key()).unwrap();
        keep(
            &mut store,
            song(ProviderKind::Navidrome, "1", false),
            b"x",
            0,
        );
        let item = store.items().next().unwrap().clone();
        assert_eq!(store.standing(&item, u64::MAX / 2), Standing::Plays);
    }

    #[test]
    fn removing_takes_the_file_away() {
        let dir = dir();
        let mut store = Store::open(&dir.0, sealed::new_key()).unwrap();
        keep(
            &mut store,
            song(ProviderKind::AppleMusic, "1", true),
            b"a",
            0,
        );
        keep(
            &mut store,
            song(ProviderKind::Navidrome, "2", false),
            b"b",
            0,
        );
        let files = || {
            std::fs::read_dir(&dir.0)
                .unwrap()
                .filter(|e| e.as_ref().unwrap().path().extension() == Some("sealed".as_ref()))
                .count()
        };
        assert_eq!(files(), 2);
        store
            .remove(&[ItemId::new(ProviderKind::AppleMusic, "1")])
            .unwrap();
        assert_eq!(files(), 1);
        store
            .remove(&[ItemId::new(ProviderKind::Navidrome, "2")])
            .unwrap();
        assert_eq!(files(), 0);
        assert_eq!(store.items().count(), 0);
    }

    /// DON-11: many songs go in one save of the manifest, and when it fails, none goes.
    #[test]
    fn many_songs_are_removed_in_one_save_or_not_at_all() {
        let dir = dir();
        let mut store = Store::open(&dir.0, sealed::new_key()).unwrap();
        let ids: Vec<ItemId> = (0..20)
            .map(|n| {
                let id = n.to_string();
                keep(
                    &mut store,
                    song(ProviderKind::Navidrome, &id, false),
                    b"a",
                    0,
                );
                ItemId::new(ProviderKind::Navidrome, id)
            })
            .collect();
        block_the_manifest(&dir.0);
        assert!(store.remove(&ids).is_err());
        unblock_the_manifest(&dir.0);
        assert_eq!((store.items().count(), sealed_files(&dir.0)), (20, 20));
        SAVES.set(0);
        store.remove(&ids[1..]).unwrap();
        assert_eq!(SAVES.get(), 1);
        assert_eq!((store.items().count(), sealed_files(&dir.0)), (1, 1));
        // None of them kept: nothing to save.
        store.remove(&ids[1..]).unwrap();
        assert_eq!(SAVES.get(), 1);
    }

    #[test]
    fn a_download_cut_short_is_swept_away() {
        let dir = dir();
        let key = sealed::new_key();
        let store = Store::open(&dir.0, key).unwrap();
        let mut pending = store.begin().unwrap();
        pending.write_all(b"half").unwrap();
        drop(pending);
        drop(store);
        Store::open(&dir.0, key).unwrap();
        let left: Vec<String> = std::fs::read_dir(&dir.0)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(left, [LOCK], "nothing but the store's lock");
    }

    #[test]
    fn a_damaged_manifest_is_put_aside() {
        let dir = dir();
        std::fs::create_dir_all(&dir.0).unwrap();
        std::fs::write(dir.0.join(MANIFEST), b"{ not json").unwrap();
        let store = Store::open(&dir.0, sealed::new_key()).unwrap();
        assert_eq!(store.items().count(), 0);
        assert!(dir.0.join("manifest.corrupt.json").exists());
    }

    #[test]
    fn the_folder_is_the_users_only() {
        use std::os::unix::fs::PermissionsExt;
        let dir = dir();
        Store::open(&dir.0, sealed::new_key()).unwrap();
        let mode = std::fs::metadata(&dir.0).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700);
    }
    #[test]
    fn a_manifest_that_doesnt_read_leaves_the_songs_on_disk() {
        let dir = dir();
        let key = sealed::new_key();
        let id = ItemId::new(ProviderKind::Navidrome, "1");
        {
            let mut store = Store::open(&dir.0, key).unwrap();
            keep(
                &mut store,
                song(ProviderKind::Navidrome, "1", false),
                b"music",
                10,
            );
        }
        // JSON still, of another shape.
        std::fs::write(dir.0.join(MANIFEST), br#"{"version":1,"items":{}}"#).unwrap();
        let store = Store::open(&dir.0, key).unwrap();
        assert!(store.get(&id).is_none(), "it says nothing is kept");
        assert!(dir.0.join("manifest.corrupt.json").exists());
        let sealed: Vec<_> = std::fs::read_dir(&dir.0)
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().ends_with(".sealed"))
            .collect();
        assert_eq!(sealed.len(), 1, "the song's file is still there");
    }

    #[test]
    fn a_song_sealed_under_another_key_doesnt_open() {
        let dir = dir();
        let id = ItemId::new(ProviderKind::Navidrome, "1");
        {
            let mut store = Store::open(&dir.0, sealed::new_key()).unwrap();
            keep(
                &mut store,
                song(ProviderKind::Navidrome, "1", false),
                &vec![7u8; 200_000],
                10,
            );
        }
        // The keyring remade: the key is another, the files the same.
        let store = Store::open(&dir.0, sealed::new_key()).unwrap();
        assert!(
            store.open_song(&id, 20).is_some_and(|r| r.is_err()),
            "it fails to open, so the song plays from its service"
        );
    }

    // The stage 1 audit's L1 (a manifest put aside) and S5 (a clock set back).

    fn sealed_files(dir: &Path) -> usize {
        std::fs::read_dir(dir)
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().ends_with(".sealed"))
            .count()
    }

    /// Where the test keeps the manifest while [`block_the_manifest`] holds.
    const BLOCKED: &str = "manifest.json.blocked";

    /// Make every save of the manifest in `dir` fail at its last step: the
    /// test moves the manifest aside and puts a folder in its place, which
    /// no file is renamed over. A real failure (a full disk, an I/O error)
    /// leaves the manifest in place instead; [`unblock_the_manifest`] puts
    /// it back before the store reads it again.
    fn block_the_manifest(dir: &Path) {
        std::fs::rename(dir.join(MANIFEST), dir.join(BLOCKED)).unwrap();
        std::fs::create_dir(dir.join(MANIFEST)).unwrap();
    }

    /// Undo [`block_the_manifest`]: the folder gone, the manifest back in
    /// its place, as a save that failed leaves it.
    fn unblock_the_manifest(dir: &Path) {
        std::fs::remove_dir(dir.join(MANIFEST)).unwrap();
        std::fs::rename(dir.join(BLOCKED), dir.join(MANIFEST)).unwrap();
    }

    #[test]
    fn a_manifest_put_aside_keeps_its_songs_through_the_next_starts() {
        let dir = dir();
        let key = sealed::new_key();
        {
            let mut store = Store::open(&dir.0, key).unwrap();
            keep(
                &mut store,
                song(ProviderKind::Navidrome, "1", false),
                b"music",
                10,
            );
        }
        std::fs::write(dir.0.join(MANIFEST), b"{ damaged").unwrap();
        {
            // The next start: put aside, then anything saved, as a confirmed subscription is
            // (Apple's at each connection on the desktop, each service's on the phone); a
            // SoundCloud confirmation stands in for it here.
            let mut store = Store::open(&dir.0, key).unwrap();
            store
                .subscription(ProviderKind::SoundCloud, true, 20)
                .unwrap();
        }
        // The start after.
        Store::open(&dir.0, key).unwrap();
        assert_eq!(sealed_files(&dir.0), 1, "the song was swept");
    }

    #[test]
    fn a_clock_set_back_doesnt_bring_an_expired_song_back() {
        let dir = dir();
        let mut store = Store::open(&dir.0, sealed::new_key()).unwrap();
        let confirmed = 1_800_000_000;
        keep(
            &mut store,
            song(ProviderKind::AppleMusic, "1", true),
            b"x",
            confirmed,
        );
        let id = ItemId::new(ProviderKind::AppleMusic, "1");
        let expired = confirmed + PROTECTED_FOR;
        assert!(store.open_song(&id, expired).is_none());
        // Offline, the clock set back a year.
        assert!(store.open_song(&id, expired - 365 * 24 * 60 * 60).is_none());
    }

    // The stage 1 audit's L1 (a manifest put aside) and L8 (a song kept again).

    /// ADR-0017: a manifest that doesn't read is put aside "without
    /// sweeping away the files it no longer names", at the start that finds
    /// it and at every start after.
    #[test]
    fn songs_of_a_manifest_put_aside_are_still_there_at_the_next_start() {
        let dir = dir();
        let key = sealed::new_key();
        {
            let mut store = Store::open(&dir.0, key).unwrap();
            keep(
                &mut store,
                song(ProviderKind::Navidrome, "1", false),
                b"music",
                10,
            );
        }
        std::fs::write(dir.0.join(MANIFEST), b"{ damaged").unwrap();
        drop(Store::open(&dir.0, key).unwrap());
        drop(Store::open(&dir.0, key).unwrap());
        assert_eq!(sealed_files(&dir.0), 1, "the song's file is still there");
    }

    /// The same when, in between, a service confirmed its subscription
    /// (each Apple Music connection does), which writes the manifest anew.
    #[test]
    fn songs_of_a_manifest_put_aside_stay_once_a_subscription_is_confirmed() {
        let dir = dir();
        let key = sealed::new_key();
        {
            let mut store = Store::open(&dir.0, key).unwrap();
            keep(
                &mut store,
                song(ProviderKind::Navidrome, "1", false),
                b"music",
                10,
            );
        }
        // JSON still, of another shape.
        std::fs::write(
            dir.0.join(MANIFEST),
            br#"{"version":1,"items":{},"confirmed":{}}"#,
        )
        .unwrap();
        {
            let mut store = Store::open(&dir.0, key).unwrap();
            store
                .subscription(ProviderKind::AppleMusic, true, 20)
                .unwrap();
        }
        drop(Store::open(&dir.0, key).unwrap());
        assert_eq!(sealed_files(&dir.0), 1, "the song's file is still there");
    }

    /// A song kept again as the same track: when the manifest can't be
    /// written, the copy kept before still plays at the next start.
    #[test]
    fn a_song_kept_again_still_plays_when_the_manifest_cant_be_written() {
        let dir = dir();
        let key = sealed::new_key();
        let id = ItemId::new(ProviderKind::Navidrome, "1");
        {
            let mut store = Store::open(&dir.0, key).unwrap();
            keep(
                &mut store,
                song(ProviderKind::Navidrome, "1", false),
                b"first copy",
                10,
            );
            // The next saves of the manifest fail, as on a full disk.
            block_the_manifest(&dir.0);
            let mut pending = store.begin().unwrap();
            pending.write_all(b"second copy").unwrap();
            assert!(
                store
                    .keep(pending, song(ProviderKind::Navidrome, "1", false), 20)
                    .is_err()
            );
        }
        unblock_the_manifest(&dir.0);
        let store = Store::open(&dir.0, key).unwrap();
        assert!(
            store.open_song(&id, 30).is_some_and(|r| r.is_ok()),
            "one copy of the song still opens"
        );
    }

    #[test]
    fn songs_found_without_a_manifest_stay_through_the_next_starts() {
        let dir = dir();
        let key = sealed::new_key();
        {
            let mut store = Store::open(&dir.0, key).unwrap();
            keep(
                &mut store,
                song(ProviderKind::Navidrome, "1", false),
                b"music",
                10,
            );
        }
        std::fs::remove_file(dir.0.join(MANIFEST)).unwrap();
        {
            let mut store = Store::open(&dir.0, key).unwrap();
            assert_eq!(sealed_files(&dir.0), 1, "left alone at the start");
            // A save writes a manifest naming none of them.
            store
                .subscription(ProviderKind::AppleMusic, true, 20)
                .unwrap();
        }
        drop(Store::open(&dir.0, key).unwrap());
        assert_eq!(sealed_files(&dir.0), 1, "left alone at the start after");
    }

    #[test]
    fn a_manifest_put_aside_twice_keeps_both_copies() {
        let dir = dir();
        let key = sealed::new_key();
        std::fs::create_dir_all(&dir.0).unwrap();
        std::fs::write(dir.0.join(MANIFEST), b"{ first").unwrap();
        drop(Store::open(&dir.0, key).unwrap());
        std::fs::write(dir.0.join(MANIFEST), b"{ second").unwrap();
        drop(Store::open(&dir.0, key).unwrap());
        assert_eq!(std::fs::read(dir.0.join(PUT_ASIDE)).unwrap(), b"{ first");
        assert_eq!(
            std::fs::read(dir.0.join(format!("{PUT_ASIDE}.1"))).unwrap(),
            b"{ second"
        );
    }

    #[test]
    fn a_song_that_cant_be_kept_leaves_no_file() {
        let dir = dir();
        let mut store = Store::open(&dir.0, sealed::new_key()).unwrap();
        keep(
            &mut store,
            song(ProviderKind::Navidrome, "1", false),
            b"first copy",
            10,
        );
        block_the_manifest(&dir.0);
        for id in ["1", "2"] {
            let mut pending = store.begin().unwrap();
            pending.write_all(b"again").unwrap();
            let kept = store.keep(pending, song(ProviderKind::Navidrome, id, false), 20);
            assert!(kept.is_err());
        }
        assert_eq!(sealed_files(&dir.0), 1, "the first copy's only");
        assert_eq!(
            store
                .get(&ItemId::new(ProviderKind::Navidrome, "1"))
                .unwrap()
                .added,
            10,
            "the store names the copy kept before"
        );
        assert!(
            store
                .get(&ItemId::new(ProviderKind::Navidrome, "2"))
                .is_none()
        );
    }

    #[test]
    fn a_clock_set_back_before_a_restart_doesnt_bring_an_expired_song_back() {
        let dir = dir();
        let key = sealed::new_key();
        let confirmed = 1_800_000_000;
        let id = ItemId::new(ProviderKind::AppleMusic, "1");
        {
            let mut store = Store::open(&dir.0, key).unwrap();
            keep(
                &mut store,
                song(ProviderKind::AppleMusic, "1", true),
                b"x",
                confirmed,
            );
            store.note_time(confirmed + PROTECTED_FOR).unwrap();
        }
        let store = Store::open(&dir.0, key).unwrap();
        assert!(store.open_song(&id, confirmed + 1).is_none());
    }

    const DAY: u64 = 24 * 60 * 60;

    /// A confirmation trusts the clock it is given, set back or not: the 30
    /// days count from it.
    #[test]
    fn a_subscription_confirmed_with_the_clock_set_back_counts_from_its_own_time() {
        let dir = dir();
        let mut store = Store::open(&dir.0, sealed::new_key()).unwrap();
        let confirmed = 1_800_000_000;
        keep(
            &mut store,
            song(ProviderKind::AppleMusic, "1", true),
            b"x",
            confirmed,
        );
        let item = store.items().next().unwrap().clone();
        let expired = confirmed + PROTECTED_FOR;
        assert_eq!(store.standing(&item, expired), Standing::Expired);
        // Online again, the clock a day behind: confirmed as of that day.
        let back = expired - DAY;
        store
            .subscription(ProviderKind::AppleMusic, true, back)
            .unwrap();
        assert_eq!(
            store.standing(&item, back),
            Standing::PlaysUntil(back + PROTECTED_FOR)
        );
        assert_eq!(
            store.standing(&item, back + PROTECTED_FOR),
            Standing::Expired
        );
    }

    /// One far-future clock reading (a bad clock, a mistyped date) must not
    /// let protected songs play offline for good once confirmed again.
    #[test]
    fn one_far_future_reading_poisons_the_store() {
        let dir = dir();
        let key = sealed::new_key();
        let t = 1_800_000_000;
        let mut store = Store::open(&dir.0, key).unwrap();
        keep(
            &mut store,
            song(ProviderKind::AppleMusic, "1", true),
            b"x",
            t,
        );
        let item = store.items().next().unwrap().clone();
        // The clock reads 2100 once.
        let _ = store.standing(&item, 4_100_000_000);
        // Online the next day, the clock right again: confirmed.
        store
            .subscription(ProviderKind::AppleMusic, true, t + DAY)
            .unwrap();
        drop(store);
        // A year later, offline, after a restart.
        let store = Store::open(&dir.0, key).unwrap();
        const { assert!(PROTECTED_FOR < 365 * DAY) };
        assert_eq!(
            store.standing(&item, t + 365 * DAY),
            Standing::Expired,
            "plays a year after its last confirmation"
        );
    }

    /// One service's confirmation leaves another's count alone: a
    /// SoundCloud sign-in, with the clock set back and Apple out of reach,
    /// doesn't bring Apple's expired songs back.
    #[test]
    fn one_services_confirmation_doesnt_bring_anothers_expired_songs_back() {
        let dir = dir();
        let key = sealed::new_key();
        let t = 1_800_000_000;
        let mut store = Store::open(&dir.0, key).unwrap();
        keep(
            &mut store,
            song(ProviderKind::AppleMusic, "1", true),
            b"x",
            t,
        );
        let item = store.items().next().unwrap().clone();
        assert_eq!(store.standing(&item, t + 40 * DAY), Standing::Expired);
        drop(store);
        let mut store = Store::open(&dir.0, key).unwrap();
        store
            .subscription(ProviderKind::SoundCloud, true, t + DAY)
            .unwrap();
        assert_eq!(store.standing(&item, t + DAY), Standing::Expired);
        drop(store);
        let store = Store::open(&dir.0, key).unwrap();
        assert_eq!(store.standing(&item, t + 2 * DAY), Standing::Expired);
    }

    /// A confirmation made with the clock far ahead holds once the clock is
    /// put right, as any confirmation does: for 30 days of the clock moving
    /// forward from there, not for good. The next confirmation starts the
    /// count again.
    #[test]
    fn a_confirmation_made_with_the_clock_far_ahead_doesnt_hold_for_good() {
        let dir = dir();
        let key = sealed::new_key();
        let t = 1_800_000_000;
        let ahead = 4_100_000_000;
        let mut store = Store::open(&dir.0, key).unwrap();
        keep(
            &mut store,
            song(ProviderKind::AppleMusic, "1", true),
            b"x",
            t,
        );
        let item = store.items().next().unwrap().clone();
        store
            .subscription(ProviderKind::AppleMusic, true, ahead)
            .unwrap();
        drop(store);
        let mut store = Store::open(&dir.0, key).unwrap();
        // Put right, a year after `t`: 30 days from here.
        let right = t + 365 * DAY;
        assert_eq!(
            store.standing(&item, right),
            Standing::PlaysUntil(right + PROTECTED_FOR)
        );
        assert_eq!(
            store.standing(&item, right + PROTECTED_FOR - 1),
            Standing::PlaysUntil(right + PROTECTED_FOR)
        );
        assert_eq!(
            store.standing(&item, right + PROTECTED_FOR),
            Standing::Expired
        );
        let again = right + 40 * DAY;
        store
            .subscription(ProviderKind::AppleMusic, true, again)
            .unwrap();
        assert_eq!(
            store.standing(&item, again + DAY),
            Standing::PlaysUntil(again + PROTECTED_FOR)
        );
    }

    /// Named for the defect it guards against: an expiry judged during a
    /// session reaches the disk, so that a restart with the clock set back
    /// still finds the song `Expired`.
    #[test]
    fn an_expiry_seen_before_a_restart_is_forgotten() {
        let dir = dir();
        let key = sealed::new_key();
        let t = 1_800_000_000;
        let mut store = Store::open(&dir.0, key).unwrap();
        keep(
            &mut store,
            song(ProviderKind::AppleMusic, "1", true),
            b"x",
            t,
        );
        let item = store.items().next().unwrap().clone();
        assert_eq!(store.standing(&item, t + 31 * DAY), Standing::Expired);
        drop(store);
        // Quit, clock set back to day 20, started again.
        let store = Store::open(&dir.0, key).unwrap();
        assert_eq!(
            store.standing(&item, t + 20 * DAY),
            Standing::Expired,
            "plays again after a restart"
        );
    }

    #[test]
    fn songs_of_a_manifest_put_aside_stay_once_the_copy_put_aside_is_deleted() {
        let dir = dir();
        let key = sealed::new_key();
        {
            let mut store = Store::open(&dir.0, key).unwrap();
            keep(
                &mut store,
                song(ProviderKind::Navidrome, "1", false),
                b"music",
                10,
            );
        }
        std::fs::write(dir.0.join(MANIFEST), b"{ damaged").unwrap();
        {
            let mut store = Store::open(&dir.0, key).unwrap();
            store
                .subscription(ProviderKind::AppleMusic, true, 20)
                .unwrap();
        }
        // The user, or a cleaning tool, deletes the copy put aside.
        std::fs::remove_file(dir.0.join(PUT_ASIDE)).unwrap();
        drop(Store::open(&dir.0, key).unwrap());
        assert_eq!(sealed_files(&dir.0), 1, "the song's file is still there");
    }

    /// As an older build leaves the folder: its manifest put aside, then one
    /// naming none of the songs written whole.
    #[test]
    fn songs_beside_a_manifest_put_aside_by_an_older_build_stay() {
        let dir = dir();
        let key = sealed::new_key();
        {
            let mut store = Store::open(&dir.0, key).unwrap();
            keep(
                &mut store,
                song(ProviderKind::Navidrome, "1", false),
                b"music",
                10,
            );
        }
        std::fs::write(dir.0.join(PUT_ASIDE), b"{ damaged").unwrap();
        std::fs::write(
            dir.0.join(MANIFEST),
            br#"{"version":1,"items":[],"confirmed":{}}"#,
        )
        .unwrap();
        drop(Store::open(&dir.0, key).unwrap());
        assert_eq!(sealed_files(&dir.0), 1, "the song's file is still there");
    }

    #[test]
    fn a_manifest_from_an_older_build_reads_whole() {
        let dir = dir();
        let key = sealed::new_key();
        let id = ItemId::new(ProviderKind::Navidrome, "1");
        {
            let mut store = Store::open(&dir.0, key).unwrap();
            keep(
                &mut store,
                song(ProviderKind::Navidrome, "1", false),
                b"music",
                10,
            );
        }
        // As written before the time counted and the unnamed songs.
        let path = dir.0.join(MANIFEST);
        let mut manifest: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        let fields = manifest.as_object_mut().unwrap();
        assert!(fields.remove("elapsed").is_some());
        assert!(fields.remove("unnamed_songs").is_some());
        std::fs::write(&path, serde_json::to_vec(&manifest).unwrap()).unwrap();
        let store = Store::open(&dir.0, key).unwrap();
        assert!(store.open_song(&id, 20).is_some_and(|r| r.is_ok()));
        assert!(!dir.0.join(PUT_ASIDE).exists());
    }

    /// A manifest the system won't let the store read (a folder in its place here; a disk error, a
    /// permission) is neither missing nor damaged: the store fails to open, and sweeps nothing. Were
    /// it taken for a missing one, the store would start empty and sweep every song as nobody's
    /// (`sweep`, called when the manifest "says it all"): the user's downloads, protected songs
    /// included, gone for good (AGENTS.md: "An unreadable downloads manifest is put aside, never
    /// swept").
    ///
    /// Catches the guard `e.kind() == io::ErrorKind::NotFound` in `Store::open` replaced by `true`.
    #[test]
    fn a_manifest_that_cant_be_read_keeps_every_song() {
        let dir = dir();
        let key = sealed::new_key();
        {
            let mut store = Store::open(&dir.0, key).unwrap();
            keep(
                &mut store,
                song(ProviderKind::Navidrome, "1", false),
                b"music",
                10,
            );
        }
        std::fs::remove_file(dir.0.join(MANIFEST)).unwrap();
        std::fs::create_dir(dir.0.join(MANIFEST)).unwrap();
        assert!(Store::open(&dir.0, key).is_err());
        let sealed = std::fs::read_dir(&dir.0)
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().ends_with(".sealed"))
            .count();
        assert_eq!(sealed, 1, "the song's file is still there");
    }

    // The stage 1 audit's L2: two instances on other config folders shared one downloads folder,
    // and each rewrote the manifest from its own copy.

    #[test]
    fn a_second_store_on_one_folder_is_refused_while_the_first_lives() {
        let dir = dir();
        let key = sealed::new_key();
        let mut first = Store::open(&dir.0, key).unwrap();
        keep(
            &mut first,
            song(ProviderKind::Navidrome, "1", false),
            b"music",
            10,
        );
        let Err(refused) = Store::open(&dir.0, key) else {
            panic!("a second store opened on a folder the first holds");
        };
        assert_eq!(refused.kind(), io::ErrorKind::ResourceBusy);
        assert!(
            refused.to_string().contains("another Opium"),
            "says who holds it: {refused}"
        );
        assert_eq!(sealed_files(&dir.0), 1, "the refused store swept nothing");
        drop(first);
        let again = Store::open(&dir.0, key).expect("opened once the first is gone");
        assert!(
            again
                .get(&ItemId::new(ProviderKind::Navidrome, "1"))
                .is_some()
        );
    }

    // The M1.15 review: a clock set back *before* the 30 days end. Each test expects the rule to
    // hold (AGENTS.md: "offline it plays only within 30 days of a confirmed subscription").

    /// In one session: day 29, the clock set back to day 1, then 28 real days more.
    #[test]
    fn a_clock_set_back_before_the_30_days_end_doesnt_make_them_last_longer() {
        let dir = dir();
        let mut store = Store::open(&dir.0, sealed::new_key()).unwrap();
        let t = 1_800_000_000;
        // Downloaded online at `t`: its service confirmed then.
        keep(
            &mut store,
            song(ProviderKind::AppleMusic, "1", true),
            b"music",
            t,
        );
        let item = store.items().next().unwrap().clone();
        // Offline from now on. 29 real days after the confirmation: plays, as it should.
        assert!(matches!(
            store.standing(&item, t + 29 * DAY),
            Standing::PlaysUntil(_)
        ));
        // The user sets the clock back to day 1.
        assert!(matches!(
            store.standing(&item, t + DAY),
            Standing::PlaysUntil(_)
        ));
        // 28 real days pass: the clock reads day 29 again, 57 real days after the confirmation.
        assert_eq!(
            store.standing(&item, t + 29 * DAY),
            Standing::Expired,
            "a protected song plays 57 days after its last confirmation, offline"
        );
    }

    /// The same across restarts, as many times as the user likes: each session of 29 days runs
    /// the clock from day 0 to day 29, and the clock is set back 29 days before the next start.
    /// Named for the defect it guards against.
    #[test]
    fn a_clock_set_back_before_each_start_never_lets_the_song_expire() {
        let dir = dir();
        let key = sealed::new_key();
        let t = 1_800_000_000;
        let item = {
            let mut store = Store::open(&dir.0, key).unwrap();
            keep(
                &mut store,
                song(ProviderKind::AppleMusic, "1", true),
                b"music",
                t,
            );
            store.items().next().unwrap().clone()
        };
        let mut real_days = 0;
        for _ in 0..4 {
            let store = Store::open(&dir.0, key).unwrap();
            for day in 0..=29 {
                let _ = store.standing(&item, t + day * DAY);
            }
            real_days += 29;
        }
        let store = Store::open(&dir.0, key).unwrap();
        assert_eq!(
            store.standing(&item, t + 29 * DAY),
            Standing::Expired,
            "a protected song plays {real_days} days after its last confirmation, offline"
        );
    }

    /// Thirty days from the last confirmation of the subscription, as Apple Music allows, and not
    /// a second more (ADR-0017). The test before reads the bound from `PROTECTED_FOR` itself, so
    /// any value of it passed.
    ///
    /// Shown to catch a `*` of `PROTECTED_FOR` replaced by `+`.
    #[test]
    fn a_protected_song_plays_thirty_days_after_its_confirmation_and_no_more() {
        const DAY: u64 = 24 * 60 * 60;
        let dir = dir();
        let mut store = Store::open(&dir.0, sealed::new_key()).unwrap();
        let id = ItemId::new(ProviderKind::AppleMusic, "1");
        keep(
            &mut store,
            song(ProviderKind::AppleMusic, "1", true),
            b"x",
            0,
        );
        assert!(store.open_song(&id, 29 * DAY).is_some());
        assert!(store.open_song(&id, 30 * DAY - 1).is_some());
        assert!(store.open_song(&id, 30 * DAY).is_none());
    }
}
