//! What a device keeps: its own id, its key away from home, and the
//! devices paired with it, each with the key they share and where to reach
//! it away from home; the keys it gave two of them to know each other by,
//! and the marks of the devices the user forgot, here or on another device
//! ([ADR-0091](../../../docs/adr/0091-how-the-news-of-a-forgotten-device-travels.md)).

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};

use opium_core::files::{Mode, put_aside};
use opium_core::kept::{self, Format, More, Open};
use rand::RngCore;
use serde::{Deserialize, Serialize};

use crate::{Device, DeviceKind};

/// The file of the store, at the version this build writes.
pub const FORMAT: Format = Format {
    file: "connect.json",
    version: 1,
};

/// What a newer build says that this one doesn't know is kept and written
/// back: fields here and of a pairing or its device, a kind of device.
#[derive(Serialize, Deserialize, Default)]
struct Saved {
    /// [`FORMAT`]'s, once written.
    #[serde(default, deserialize_with = "kept::version_judged")]
    version: u32,
    id: String,
    /// This device's secret key on iroh, in hex: see `away`.
    #[serde(default)]
    away: String,
    paired: Vec<Paired>,
    /// The keys made for two paired devices to know each other by, by
    /// their ids, the smaller first: given again alike each time.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    made: BTreeMap<String, String>,
    /// The devices with a mark that aren't paired, for a build from before
    /// the marks: it never takes them from an introduction.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    forgotten: BTreeSet<String>,
    #[serde(default, skip_serializing_if = "Marks::is_empty")]
    marks: Marks,
    /// The devices unpaired with one that introduced them, which may not
    /// know it: each gets the marks when it calls.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    cut: Vec<Cut>,
    #[serde(flatten)]
    more: More,
}

/// The devices forgotten, by id, each with when, in ms since 1970 by the
/// rule of [`Store::next_time`]. Never deleted: of two devices' marks, the
/// later time of each stays, whatever order they meet in.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Marks {
    /// The user forgot it, on one of the devices.
    #[serde(default)]
    by_hand: BTreeMap<String, u64>,
    /// It went with one the user forgot, which had introduced it.
    #[serde(default)]
    with_one: BTreeMap<String, u64>,
    /// The latest time known of, of a mark or of a pairing.
    #[serde(default)]
    latest: u64,
    #[serde(flatten)]
    more: More,
}

impl Marks {
    fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// The later of `id`'s times, if it has a mark.
    fn of(&self, id: &str) -> Option<u64> {
        self.by_hand.get(id).max(self.with_one.get(id)).copied()
    }
}

/// `mark` at `at`, if that is later than its time there: whether it is.
fn later(marks: &mut BTreeMap<String, u64>, id: &str, at: u64) -> bool {
    let new = marks.get(id).is_none_or(|known| at > *known);
    if new {
        marks.insert(id.to_owned(), at);
    }
    new
}

/// How far ahead of this device's clock a time may be: a thousand years,
/// further than any clock, even right beside one at 1970, but not so far that
/// a device could use up all the times there are.
const AHEAD: u64 = 1000 * 365 * 24 * 60 * 60 * 1000;

/// The most marks kept on devices this one knows nothing else of, and the
/// longest, written, what else a newer build says with them may be: what two
/// devices say first must fit in a message, whatever a third told them.
const MOST: usize = 10_000;
const LONGEST: usize = 64 << 10;

/// Whether `id` is one an Opium makes ([`Store::open`]).
pub(crate) fn is_id(id: &str) -> bool {
    id.len() == 16 && id.bytes().all(|b| b.is_ascii_hexdigit())
}

/// `at`, a time another device says, as far ahead of `now` as it may be.
pub(crate) fn believed(at: u64, now: u64) -> u64 {
    at.min(now.saturating_add(AHEAD))
}

#[derive(Serialize, Deserialize)]
struct Cut {
    id: String,
    key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    away: Option<String>,
    #[serde(flatten)]
    more: More,
}

/// A [`Device`] as kept.
#[derive(Serialize, Deserialize)]
pub(crate) struct KeptDevice {
    pub(crate) id: String,
    name: String,
    kind: Open<DeviceKind>,
    #[serde(flatten)]
    more: More,
}

impl From<Device> for KeptDevice {
    fn from(device: Device) -> Self {
        Self {
            id: device.id,
            name: device.name,
            kind: Open::Known(device.kind),
            more: More::default(),
        }
    }
}

impl KeptDevice {
    /// The device as shown: one of a kind this build doesn't know as a
    /// computer, still paired and told apart by its id.
    pub(crate) fn device(&self) -> Device {
        Device {
            id: self.id.clone(),
            name: self.name.clone(),
            kind: self.kind.known().copied().unwrap_or(DeviceKind::Computer),
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Paired {
    device: KeptDevice,
    /// The key shared at pairing, in hex.
    key: String,
    /// Its id on iroh, as it told once connected.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    away: Option<String>,
    /// The device that introduced it, paired with both; none if paired
    /// here by hand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    by: Option<String>,
    /// When it was paired here with the code, by the rule of
    /// [`Store::next_time`]: a mark from before doesn't unpair it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    since: Option<u64>,
    /// The key another introduction replaced: the other end may still know
    /// this device by that one alone. Gone once a connection was made under
    /// `key`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    before: Option<Before>,
    #[serde(flatten)]
    more: More,
}

#[derive(Serialize, Deserialize)]
struct Before {
    key: String,
    /// The device that had made it.
    by: String,
    #[serde(flatten)]
    more: More,
}

pub(crate) struct Store {
    path: PathBuf,
    saved: Saved,
    /// Whether `path` may be written: not when a file there comes from a
    /// newer Opium, or didn't read and couldn't be put aside.
    writable: bool,
}

impl Store {
    /// The store in `dir`, made with a new id the first time.
    ///
    /// A `connect.json` that doesn't read is put aside, as
    /// `connect.json.bad` or, when taken, `connect.json.bad.1`, `.2`…, and
    /// the store starts anew; one that can't be put aside is left as it is
    /// and never written over, the store then keeping its changes in memory
    /// only. So is a newer Opium's, whose profile the apps refuse before
    /// they open it ([`kept::refuse_newer`]). Each is said on the standard
    /// error.
    pub fn open(dir: &Path) -> Self {
        let path = dir.join(FORMAT.file);
        let read = std::fs::read(&path);
        let newer = read.as_ref().ok().and_then(|bytes| {
            kept::not_newer(&path, kept::json_version(bytes), FORMAT.version).err()
        });
        let missing = read
            .as_ref()
            .is_err_and(|e| e.kind() == io::ErrorKind::NotFound);
        let saved = read
            .ok()
            .filter(|_| newer.is_none())
            .and_then(|b| serde_json::from_slice::<Saved>(&b).ok())
            .filter(|s| !s.id.is_empty());
        // There but unreadable: put aside rather than written over, its
        // pairings being worth more than a fresh start.
        let writable = match &newer {
            Some(newer) => {
                tracing::error!("{newer}");
                false
            }
            None => saved.is_some() || missing || set_aside(&path),
        };
        let mut saved = saved.unwrap_or_else(|| Saved {
            id: hex::encode(random::<8>()),
            ..Saved::default()
        });
        saved.version = FORMAT.version;
        let mut store = Self {
            saved,
            path,
            writable,
        };
        if store.secret().is_none() {
            store.saved.away = hex::encode(random::<32>());
        }
        store.bring_up(crate::now());
        store.save();
        store
    }

    /// Give what a build from before the marks wrote what it lacks: a mark,
    /// as of now, to a device it forgot; to one it paired with the code, a
    /// time after its mark, if it was forgotten before.
    fn bring_up(&mut self, now: u64) {
        let listed = std::mem::take(&mut self.saved.forgotten);
        for id in listed {
            if self.saved.marks.of(&id).is_none() {
                let at = self.next_time(now);
                self.saved.marks.by_hand.insert(id, at);
            }
        }
        for paired in &mut self.saved.paired {
            if paired.by.is_none() && paired.since.is_none() {
                let mark = self.saved.marks.of(&paired.device.id);
                paired.since = Some(mark.map_or(0, |at| at.saturating_add(1)));
            }
        }
        let paired = &self.saved.paired;
        let gone = |c: &Cut| paired.iter().all(|p| p.device.id != c.id);
        self.saved.cut.retain(gone);
    }

    /// A time for what the user does `now`, by this device's clock in ms:
    /// later than every time heard of, whatever that clock says.
    pub fn next_time(&mut self, now: u64) -> u64 {
        let latest = &mut self.saved.marks.latest;
        *latest = now.max(latest.saturating_add(1));
        *latest
    }

    pub fn marks(&self) -> &Marks {
        &self.saved.marks
    }

    /// Whether `id`, which may be this device, was forgotten, here or
    /// elsewhere, be it paired again since: it is introduced to nobody, and
    /// introduces nobody.
    pub fn is_marked(&self, id: &str) -> bool {
        self.saved.marks.of(id).is_some()
    }

    /// The key of a device unpaired with the one that introduced it, for it
    /// to be told.
    pub fn cut_key(&self, id: &str) -> Option<[u8; 32]> {
        let cut = self.saved.cut.iter().find(|c| c.id == id)?;
        hex::decode(&cut.key).ok()?.try_into().ok()
    }

    /// Whether such a device is reached away from home as `away`.
    pub fn is_cut_away(&self, away: &str) -> bool {
        let mut cut = self.saved.cut.iter();
        cut.any(|c| c.away.as_deref() == Some(away))
    }

    pub fn id(&self) -> &str {
        &self.saved.id
    }

    /// This device's secret key on iroh.
    pub fn secret(&self) -> Option<[u8; 32]> {
        hex::decode(&self.saved.away).ok()?.try_into().ok()
    }

    /// Where `id` is reached away from home, once it said.
    pub fn away(&self, id: &str) -> Option<&str> {
        self.saved
            .paired
            .iter()
            .find(|p| p.device.id == id)?
            .away
            .as_deref()
    }

    /// `id` said where it is reached away from home.
    pub fn set_away(&mut self, id: &str, away: String) {
        if let Some(p) = self.saved.paired.iter_mut().find(|p| p.device.id == id)
            && p.away.as_ref() != Some(&away)
        {
            p.away = Some(away);
            self.save();
        }
    }

    /// The paired device reached away from home as `away`.
    pub fn away_of(&self, away: &str) -> Option<Device> {
        self.saved
            .paired
            .iter()
            .find(|p| p.away.as_deref() == Some(away))
            .map(|p| p.device.device())
    }

    pub fn key(&self, id: &str) -> Option<[u8; 32]> {
        let paired = self.saved.paired.iter().find(|p| p.device.id == id)?;
        hex::decode(&paired.key).ok()?.try_into().ok()
    }

    /// The keys to reach `id` by, the one in force first; then the one it
    /// replaced, unless the device that had made that one was forgotten.
    pub fn keys(&self, id: &str) -> Vec<[u8; 32]> {
        let mut paired = self.saved.paired.iter();
        let Some(paired) = paired.find(|p| p.device.id == id) else {
            return Vec::new();
        };
        let before = paired.before.iter().filter(|b| !self.is_marked(&b.by));
        std::iter::once(&paired.key)
            .chain(before.map(|b| &b.key))
            .filter_map(|key| hex::decode(key).ok()?.try_into().ok())
            .collect()
    }

    /// A connection to `id` was made under the key in force: both ends have
    /// it.
    pub fn settled(&mut self, id: &str) {
        let mut paired = self.saved.paired.iter_mut();
        if let Some(p) = paired.find(|p| p.device.id == id)
            && p.before.take().is_some()
        {
            self.save();
        }
    }

    pub fn paired(&self) -> impl Iterator<Item = Device> {
        self.saved.paired.iter().map(|p| p.device.device())
    }

    /// Paired with `device` with the code: `since` is the later of the
    /// times both had for it ([`Store::next_time`]), the same on each.
    pub fn pair(&mut self, device: Device, key: [u8; 32], since: u64) {
        self.saved.paired.retain(|p| p.device.id != device.id);
        self.saved.cut.retain(|c| c.id != device.id);
        self.saved.marks.latest = self.saved.marks.latest.max(since);
        self.saved.paired.push(Paired {
            device: device.into(),
            key: hex::encode(key),
            away: None,
            by: None,
            since: Some(since),
            before: None,
            more: More::default(),
        });
        self.save();
    }

    /// The key for paired devices `a` and `b` to know each other by, made
    /// the first time.
    pub fn introduction(&mut self, a: &str, b: &str) -> String {
        let pair = if a < b {
            format!("{a} {b}")
        } else {
            format!("{b} {a}")
        };
        if let Some(key) = self.saved.made.get(&pair) {
            return key.clone();
        }
        let key = hex::encode(random::<32>());
        self.saved.made.insert(pair, key.clone());
        self.save();
        key
    }

    /// `by`, paired with this device and with `device`, introduced them
    /// with `key`: whether they are paired now as it says. Not if one of
    /// the three has a mark, nor one paired by hand; of two devices introducing the same
    /// one, the smaller id wins, on both sides alike.
    pub fn introduced(
        &mut self,
        device: Device,
        key: String,
        away: Option<String>,
        by: &str,
    ) -> bool {
        let marked = [by, &device.id, self.id()].map(|id| self.is_marked(id));
        if marked.contains(&true) || hex::decode(&key).map_or(true, |k| k.len() != 32) {
            return false;
        }
        match self
            .saved
            .paired
            .iter_mut()
            .find(|p| p.device.id == device.id)
        {
            Some(p) => {
                let Some(before) = &p.by else {
                    return false;
                };
                if p.key == key || by > before.as_str() {
                    return false;
                }
                let key = std::mem::replace(&mut p.key, key);
                if let Some(by) = p.by.replace(by.to_owned()) {
                    p.before.get_or_insert(Before {
                        key,
                        by,
                        more: More::default(),
                    });
                }
                if away.is_some() {
                    p.away = away;
                }
            }
            None => self.saved.paired.push(Paired {
                device: device.into(),
                key,
                away,
                by: Some(by.to_owned()),
                since: None,
                before: None,
                more: More::default(),
            }),
        }
        self.save();
        true
    }

    /// A paired device came back under another name, or as another kind.
    pub fn update(&mut self, device: &Device) {
        if let Some(p) = self
            .saved
            .paired
            .iter_mut()
            .find(|p| p.device.id == device.id)
            && p.device.device() != *device
        {
            p.device.name = device.name.clone();
            p.device.kind = Open::Known(device.kind);
            self.save();
        }
    }

    /// Forget `id`, as the user asks `now`, and with it every device it
    /// introduced, those introduced by them in turn, along the whole chain:
    /// each is unpaired, marked, and never introduced again. A device paired
    /// with the code stays, wherever it sits in the chain
    /// ([ADR-0077](../../../docs/adr/0077-a-forgotten-device-and-those-it-introduced.md)).
    /// The ids unpaired, in the order the chain reached them.
    pub fn forget(&mut self, id: &str, now: u64) -> Vec<String> {
        let at = self.next_time(now);
        later(&mut self.saved.marks.by_hand, id, at);
        let gone = self.unpair_chain(id, at, false);
        self.save();
        gone
    }

    /// Take out of `marks`, said by another device, those this one doesn't
    /// keep: of an id no Opium makes; of a device it knows nothing of, once
    /// it keeps [`MOST`] marks. How many are left out.
    pub fn leave_out(&self, marks: &mut Marks) -> usize {
        let mine = &self.saved.marks;
        let known: BTreeSet<&str> = std::iter::once(&self.saved.id)
            .chain(self.saved.paired.iter().map(|p| &p.device.id))
            .chain(mine.by_hand.keys().chain(mine.with_one.keys()))
            .map(String::as_str)
            .collect();
        let mut room = MOST.saturating_sub(mine.by_hand.len() + mine.with_one.len());
        let mut left_out = 0;
        for marks in [&mut marks.by_hand, &mut marks.with_one] {
            let all = marks.len();
            marks.retain(|id, _| {
                let kept = is_id(id) && (known.contains(id.as_str()) || room > 0);
                if kept && !known.contains(id.as_str()) {
                    room -= 1;
                }
                kept
            });
            left_out += all - marks.len();
        }
        left_out
    }

    /// Take in the marks of another device, `now`: the ids they unpair here,
    /// and whether anything was news.
    ///
    /// A device introduced here is unpaired by any mark; one paired with the
    /// code, only by a `by_hand` one no earlier than its pairing. Those that
    /// the marked device introduced go in either case. A mark on this very
    /// device unpairs, here, those it unpairs this device from there: the two
    /// ends always agree.
    pub fn hear(&mut self, theirs: &Marks, now: u64) -> (Vec<String>, bool) {
        let before = self.saved.marks.clone();
        let mut unpaired = Vec::new();
        for (marks, by_hand) in [(&theirs.by_hand, true), (&theirs.with_one, false)] {
            for (id, at) in marks {
                let said = *at;
                let at = believed(said, now);
                let mine = &mut self.saved.marks;
                let kept = if by_hand {
                    &mut mine.by_hand
                } else {
                    &mut mine.with_one
                };
                // A time not believed is news once: what stands for it moves
                // with this clock.
                let again = said != at && kept.contains_key(id);
                if again || !later(kept, id, at) {
                    continue;
                }
                mine.latest = mine.latest.max(at);
                let undone =
                    |p: &Paired| p.by.is_some() || (by_hand && at >= p.since.unwrap_or_default());
                if *id == self.saved.id {
                    let gone = self.saved.paired.extract_if(.., |p| undone(p));
                    unpaired.extend(gone.map(|p| p.device.id));
                    continue;
                }
                let mut paired = self.saved.paired.iter();
                let stays = paired.any(|p| p.device.id == *id && !undone(p));
                unpaired.extend(self.unpair_chain(id, at, stays));
            }
        }
        let mine = &mut self.saved.marks;
        if believed(theirs.latest, now) == theirs.latest {
            mine.latest = mine.latest.max(theirs.latest);
        }
        let mut more = mine.more.clone();
        more.merge(&theirs.more);
        if serde_json::to_vec(&more).is_ok_and(|more| more.len() <= LONGEST) {
            mine.more = more;
        }
        let news = *mine != before;
        if news {
            self.save();
        }
        (unpaired, news)
    }

    /// Unpair `id`, unless it `stays`, and those it introduced along their
    /// chain, which are marked at `at`: the ids unpaired. Those not forgotten
    /// by hand are kept in mind, to be told.
    fn unpair_chain(&mut self, id: &str, at: u64, stays: bool) -> Vec<String> {
        let mut gone = vec![id.to_owned()];
        // Breadth first; a device already gone ends a loop of introducers.
        let mut next = 0;
        while let Some(introducer) = gone.get(next).cloned() {
            for paired in &self.saved.paired {
                if paired.by.as_deref() == Some(introducer.as_str())
                    && !gone.contains(&paired.device.id)
                {
                    gone.push(paired.device.id.clone());
                }
            }
            next += 1;
        }
        for with_it in &gone[1..] {
            later(&mut self.saved.marks.with_one, with_it, at);
        }
        if stays {
            gone.remove(0);
        }
        // In the chain's order, without those that weren't paired.
        gone.retain(|id| {
            let mut paired = self.saved.paired.iter();
            let Some(at) = paired.position(|p| p.device.id == *id) else {
                return false;
            };
            let p = self.saved.paired.remove(at);
            self.saved.cut.push(Cut {
                id: p.device.id,
                key: p.key,
                away: p.away,
                more: More::default(),
            });
            true
        });
        let by_hand = &self.saved.marks.by_hand;
        self.saved.cut.retain(|c| !by_hand.contains_key(&c.id));
        gone
    }

    /// Written whole or not at all, readable by the user alone
    /// ([`kept::write`]); never over a file that may not be written.
    fn save(&mut self) {
        let marks = &self.saved.marks;
        let paired = |id: &String| self.saved.paired.iter().any(|p| p.device.id == *id);
        let marked = marks.by_hand.keys().chain(marks.with_one.keys());
        self.saved.forgotten = marked.filter(|id| !paired(id)).cloned().collect();
        if !self.writable {
            return;
        }
        let written = serde_json::to_vec_pretty(&self.saved)
            .map_err(io::Error::from)
            .and_then(|bytes| {
                self.path.parent().map_or(Ok(()), std::fs::create_dir_all)?;
                kept::write(&self.path, &bytes, Mode::Private, FORMAT.version)
            });
        if let Err(e) = written {
            tracing::error!("the pairings aren't saved: {e}");
        }
    }
}

/// `path`, which doesn't read, put aside: whether it was, and so whether
/// it may be written anew.
fn set_aside(path: &Path) -> bool {
    match put_aside(path, &path.with_extension("json.bad")) {
        Ok(aside) => {
            tracing::error!(
                "{} doesn't read: put aside as {}",
                path.display(),
                aside.display()
            );
            true
        }
        Err(e) => {
            tracing::error!(
                "{} doesn't read, and can't be put aside ({e}): left as it is, \
                 never written over; the pairings made are kept in memory only until Opium closes",
                path.display()
            );
            false
        }
    }
}

pub(crate) fn random<const N: usize>() -> [u8; N] {
    let mut bytes = [0; N];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    bytes
}

#[cfg(test)]
#[path = "format_tests.rs"]
mod format_tests;

#[cfg(test)]
#[path = "forgetting_tests.rs"]
mod forgetting_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DeviceKind;

    fn dir() -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("connect-store-{}", hex::encode(random::<8>())));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn phone() -> Device {
        Device {
            id: "0123456789abcdef".into(),
            name: "Phone".into(),
            kind: DeviceKind::Phone,
        }
    }

    /// L5: each `connect.json` put aside keeps a name of its own, and the
    /// store starts anew beside them.
    #[test]
    fn a_second_copy_put_aside_keeps_the_first() {
        let dir = dir();
        for (copy, aside) in [
            ("{ first", "connect.json.bad"),
            ("{ second", "connect.json.bad.1"),
        ] {
            std::fs::write(dir.join("connect.json"), copy).unwrap();
            let id = Store::open(&dir).id().to_owned();
            assert_eq!(std::fs::read_to_string(dir.join(aside)).unwrap(), copy);
            assert_eq!(Store::open(&dir).id(), id, "written anew, and read again");
        }
        assert_eq!(
            std::fs::read_to_string(dir.join("connect.json.bad")).unwrap(),
            "{ first"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// L5: a `connect.json` that doesn't read and can't be put aside is
    /// never written over; its pairings go on in memory.
    #[cfg(unix)]
    #[test]
    fn a_copy_that_cant_be_put_aside_is_never_written_over() {
        use std::os::unix::fs::PermissionsExt;
        let dir = dir();
        std::fs::write(dir.join("connect.json"), b"{ damaged").unwrap();
        let mode = |m| std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(m)).unwrap();
        mode(0o500);
        assert!(
            std::fs::write(dir.join("probe"), b"").is_err(),
            "the folder refuses to be written (a test run as root can't check this)"
        );
        let mut store = Store::open(&dir);
        // Writable again: the store still mustn't replace what is there.
        mode(0o700);
        store.pair(phone(), [1; 32], 1);
        assert_eq!(store.key(&phone().id), Some([1; 32]), "paired in memory");
        let kept = std::fs::read_to_string(dir.join("connect.json"));
        let _ = std::fs::remove_dir_all(&dir);
        // Not printed: it would hold the keys.
        assert!(
            kept.unwrap() == "{ damaged",
            "connect.json was written over"
        );
    }

    /// A device forgotten here loses its key, and is kept in mind as forgotten, once; the others
    /// stay paired. The test before (`devices_paired_with_one_are_with_each_other`, in `lib.rs`)
    /// checks only that a forgotten device isn't introduced again, which a `forget` that unpaired
    /// every other device and kept the forgotten one passes: a lost phone would stay paired.
    ///
    /// Catches `!=` replaced by `==` where `Store::forget` keeps the other devices.
    #[test]
    fn a_device_forgotten_loses_its_key_and_the_others_keep_theirs() {
        let dir = dir();
        let device = |id: &str| Device {
            id: id.into(),
            name: id.into(),
            kind: DeviceKind::Phone,
        };
        let mut store = Store::open(&dir);
        store.pair(device("lost"), [1; 32], 1);
        store.pair(device("kept"), [2; 32], 1);
        store.forget("lost", 2);
        store.forget("lost", 2);
        assert_eq!(store.key("lost"), None);
        assert_eq!(store.key("kept"), Some([2; 32]));
        let again = Store::open(&dir);
        assert!(again.saved.forgotten.iter().eq(["lost"]));
        assert_eq!(again.key("kept"), Some([2; 32]));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// SEC-4, ADR-0077: forgetting a device forgets here the chain of
    /// devices it introduced, but not one paired with the code, nor one
    /// another device introduced; none of those forgotten comes back
    /// through a later introduction.
    #[test]
    fn a_device_forgotten_takes_the_chain_it_introduced_with_it() {
        let dir = dir();
        let device = |id: &str| Device {
            id: id.into(),
            name: id.into(),
            kind: DeviceKind::Phone,
        };
        let key = |n: u8| hex::encode([n; 32]);
        let mut store = Store::open(&dir);
        store.pair(device("lost"), [1; 32], 1);
        store.pair(device("tablet"), [2; 32], 1);
        // The lost phone introduced an intruder, which introduced another.
        assert!(store.introduced(device("intruder"), key(3), None, "lost"));
        assert!(store.introduced(device("second"), key(4), None, "intruder"));
        // Introduced by a device that stays.
        assert!(store.introduced(device("laptop"), key(5), None, "tablet"));
        // Paired with the code after an introduction: it stays.
        assert!(store.introduced(device("watch"), key(6), None, "lost"));
        store.pair(device("watch"), [6; 32], 1);

        let gone = store.forget("lost", 2);

        assert_eq!(gone, ["lost", "intruder", "second"]);
        for gone in ["lost", "intruder", "second"] {
            assert_eq!(store.key(gone), None, "{gone} still paired");
        }
        for kept in ["tablet", "laptop", "watch"] {
            assert!(store.key(kept).is_some(), "{kept} unpaired");
        }
        // Introduced again by a device that stays: refused.
        assert!(!store.introduced(device("intruder"), key(7), None, "tablet"));
        assert!(!store.introduced(device("second"), key(8), None, "laptop"));
        let again = Store::open(&dir);
        assert!(
            again
                .saved
                .forgotten
                .iter()
                .eq(["intruder", "lost", "second"])
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
