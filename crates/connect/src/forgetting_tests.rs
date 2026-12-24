//! A device forgotten on one of the user's devices, on all of them (ADR-0077, ADR-0091), in every
//! order the news, the introductions and the user's acts come in.

use rand::rngs::StdRng;
use rand::seq::SliceRandom;
use rand::{Rng, SeedableRng};

use super::*;

/// The time the tests start at, far enough for a clock to be behind.
const START: u64 = 1_800_000_000_000;

/// A device: its store, and how far its clock is from the true time, in ms.
struct One {
    store: Store,
    wrong_by: i64,
}

/// The user's devices, and a clock that is right.
struct Devices {
    dir: PathBuf,
    all: Vec<One>,
    now: u64,
}

impl Devices {
    fn new(ids: &[&str]) -> Self {
        let name = format!("connect-forgetting-{}", hex::encode(random::<8>()));
        let dir = std::env::temp_dir().join(name);
        let one = |id: &&str| {
            let dir = dir.join(id);
            std::fs::create_dir_all(&dir).unwrap();
            let file = format!("{{\"id\": \"{id}\", \"paired\": []}}");
            std::fs::write(dir.join(FORMAT.file), file).unwrap();
            One {
                store: Store::open(&dir),
                wrong_by: 0,
            }
        };
        let all = ids.iter().map(one).collect();
        Self {
            dir,
            all,
            now: START,
        }
    }

    /// The time on `a`'s clock, a minute later than whatever came before.
    fn clock(&mut self, a: usize) -> u64 {
        self.now += 60_000;
        self.now.saturating_add_signed(self.all[a].wrong_by)
    }

    fn id(&self, a: usize) -> String {
        self.all[a].store.id().to_owned()
    }

    fn device(&self, a: usize) -> Device {
        Device {
            id: self.id(a),
            name: self.id(a),
            kind: DeviceKind::Phone,
        }
    }

    fn holds(&self, a: usize, b: usize) -> bool {
        self.all[a].store.key(&self.id(b)).is_some()
    }

    /// The code of one typed on the other.
    fn pair(&mut self, a: usize, b: usize) {
        let (at_a, at_b) = (self.clock(a), self.clock(b));
        let (of_a, of_b) = (self.device(a), self.device(b));
        let key = random::<32>();
        let since = self.all[a].store.next_time(at_a);
        let since = since.max(self.all[b].store.next_time(at_b));
        self.all[a].store.pair(of_b, key, since);
        self.all[b].store.pair(of_a, key, since);
    }

    fn forget(&mut self, a: usize, b: usize) {
        let (now, id) = (self.clock(a), self.id(b));
        self.all[a].store.forget(&id, now);
    }

    fn news(&mut self, from: usize, to: usize) {
        let (marks, now) = (self.all[from].store.marks().clone(), self.clock(to));
        self.all[to].store.hear(&marks, now);
    }

    /// `caller` calls `called`, as `Inner::answer` and `Inner::talk` have them do.
    fn call(&mut self, caller: usize, called: usize) {
        let (from, to) = (self.id(caller), self.id(called));
        let Some(key) = self.all[caller].store.key(&to) else {
            return;
        };
        let theirs = &self.all[called].store;
        if theirs.key(&from) != Some(key) {
            if theirs.cut_key(&from) == Some(key) {
                self.news(called, caller);
            }
            return;
        }
        self.news(called, caller);
        self.news(caller, called);
        for (by, peer) in [(caller, called), (called, caller)] {
            self.introduce(by, peer);
        }
    }

    /// `by` introduces `peer` and the devices it is paired with to each other.
    fn introduce(&mut self, by: usize, peer: usize) {
        for other in 0..self.all.len() {
            let (id, others) = (self.id(peer), self.id(other));
            let store = &mut self.all[by].store;
            let paired = |id: &str| store.key(id).is_some() && !store.is_marked(id);
            if store.is_marked(store.id())
                || other == peer
                || other == by
                || !paired(&id)
                || !paired(&others)
            {
                continue;
            }
            let key = store.introduction(&id, &others);
            for (told, of) in [(peer, other), (other, peer)] {
                let device = self.device(of);
                // Told only over a connection both ends hold.
                if self.holds(told, by) {
                    let by = self.id(by);
                    self.all[told]
                        .store
                        .introduced(device, key.clone(), None, &by);
                }
            }
        }
    }

    /// Every device calls every other, until nothing changes.
    fn all_meet(&mut self) {
        for _ in 0..20 {
            let before = self.state();
            for a in 0..self.all.len() {
                for b in 0..self.all.len() {
                    if a != b {
                        self.call(a, b);
                    }
                }
            }
            if self.state() == before {
                return;
            }
        }
        panic!("the devices never agree");
    }

    fn state(&self) -> Vec<(Vec<Device>, Marks)> {
        let one = |d: &One| (d.store.paired().collect(), d.store.marks().clone());
        self.all.iter().map(one).collect()
    }
}

impl Drop for Devices {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// The phone, paired with the code with both, introduced them. Lost and forgotten on the desktop
/// while the laptop is off, it is forgotten on the laptop too once that one calls, whichever id is
/// the smallest: though the laptop went with the phone, and isn't listened to any more.
#[test]
fn a_device_that_went_with_the_lost_one_learns_it_too() {
    for ids in [
        ["a", "b", "c"],
        ["a", "c", "b"],
        ["b", "a", "c"],
        ["b", "c", "a"],
        ["c", "a", "b"],
        ["c", "b", "a"],
    ] {
        let mut devices = Devices::new(&ids);
        let (desktop, laptop, phone) = (0, 1, 2);
        devices.pair(desktop, phone);
        devices.pair(laptop, phone);
        devices.all_meet();
        assert!(devices.holds(desktop, laptop) && devices.holds(laptop, desktop));
        devices.forget(desktop, phone);
        assert!(devices.holds(laptop, phone), "off, it doesn't know");
        devices.call(laptop, desktop);
        assert!(!devices.holds(laptop, phone), "{ids:?}");
        assert!(
            !devices.holds(laptop, desktop),
            "{ids:?}: they pair again with the code"
        );
        devices.all_meet();
        assert!(!devices.holds(laptop, phone) && !devices.holds(desktop, phone));
        // With the code, the two are paired again, and the phone stays out.
        devices.pair(desktop, laptop);
        devices.all_meet();
        assert!(devices.holds(desktop, laptop) && devices.holds(laptop, desktop));
        assert!(!devices.holds(laptop, phone) && !devices.holds(desktop, phone));
    }
}

/// Paired again with the code after it was forgotten, a device stays, whatever old news comes; and
/// is paired with the others only once the code is typed there too.
#[test]
fn old_news_does_not_undo_a_new_pairing() {
    let mut devices = Devices::new(&["a", "b", "c"]);
    let (desktop, tablet, phone) = (0, 1, 2);
    devices.pair(desktop, phone);
    devices.pair(desktop, tablet);
    devices.all_meet();
    devices.forget(desktop, phone);
    devices.all_meet();
    assert!(!devices.holds(tablet, phone));
    devices.pair(desktop, phone);
    devices.all_meet();
    assert!(devices.holds(desktop, phone) && devices.holds(phone, desktop));
    assert!(!devices.holds(tablet, phone) && !devices.holds(phone, tablet));
    devices.pair(tablet, phone);
    devices.all_meet();
    assert!(devices.holds(tablet, phone) && devices.holds(phone, tablet));
    // Forgotten a second time, it goes everywhere again.
    devices.forget(tablet, phone);
    devices.all_meet();
    assert!(!devices.holds(tablet, phone) && !devices.holds(desktop, phone));
}

/// The laptop's clock is an hour late: what the user does there still comes after what the laptop
/// heard of.
#[test]
fn a_clock_that_is_late_keeps_nobody() {
    let mut devices = Devices::new(&["a", "b", "c"]);
    let (desktop, laptop, phone) = (0, 1, 2);
    devices.all[laptop].wrong_by = -3_600_000;
    devices.pair(desktop, laptop);
    devices.pair(desktop, phone);
    devices.all_meet();
    devices.forget(laptop, phone);
    devices.all_meet();
    assert!(!devices.holds(desktop, phone));
}

/// A device that says the end of time can't keep the others from forgetting after it.
#[test]
fn an_absurd_time_uses_up_nothing() {
    let mut devices = Devices::new(&["a", "b", "c"]);
    devices.pair(0, 1);
    devices.pair(0, 2);
    let absurd = Marks {
        by_hand: [("zz".to_owned(), u64::MAX)].into(),
        latest: u64::MAX,
        ..Marks::default()
    };
    let now = devices.clock(0);
    devices.all[0].store.hear(&absurd, now);
    devices.all_meet();
    devices.pair(1, 2);
    devices.all_meet();
    devices.forget(0, 2);
    devices.all_meet();
    assert!(!devices.holds(1, 2) && !devices.holds(0, 2));
}

/// How many random lives of four devices are tried.
const SEEDS: u64 = 500;

/// Whatever the user does on four devices, in whatever order they meet, some never for long: once
/// all have met, each device forgotten is held by none but those the user typed its code on after,
/// and by none through an introduction; and of two paired with the code, both hold the other or
/// neither does.
#[test]
fn whatever_the_order_a_forgotten_device_is_forgotten() {
    let all = 0..4usize;
    for seed in 0..SEEDS {
        let mut rng = StdRng::seed_from_u64(seed);
        let mut ids = ["a", "b", "c", "d"];
        ids.shuffle(&mut rng);
        let mut devices = Devices::new(&ids);
        // In memory alone: writing each change would take most of the test's time.
        devices
            .all
            .iter_mut()
            .for_each(|d| d.store.writable = false);
        // When each pair last typed the code, and each device was last forgotten, in the order the
        // user did it.
        let mut typed = [[0; 4]; 4];
        let mut forgotten = [0; 4];
        for step in 1..40 {
            let (a, b) = (rng.gen_range(all.clone()), rng.gen_range(all.clone()));
            if a == b {
                continue;
            }
            match rng.gen_range(0..10) {
                0..2 => {
                    devices.pair(a, b);
                    (typed[a][b], typed[b][a]) = (step, step);
                }
                2 if devices.holds(a, b) => {
                    devices.forget(a, b);
                    forgotten[b] = step;
                }
                _ => devices.call(a, b),
            }
        }
        // Each hears of every mark: what the devices still connected would bring in the end.
        for a in all.clone() {
            for b in all.clone() {
                devices.news(a, b);
            }
        }
        devices.all_meet();
        for a in all.clone() {
            for b in all.clone().filter(|&b| b != a && devices.holds(a, b)) {
                assert!(
                    forgotten[b] <= typed[a][b],
                    "seed {seed}: {a} still holds {b}, forgotten since"
                );
                let paired = &devices.all[a].store.saved.paired;
                let held = paired
                    .iter()
                    .find(|p| p.device.id == devices.id(b))
                    .unwrap();
                assert!(
                    held.by.is_some() || devices.holds(b, a),
                    "seed {seed}: {a} alone is paired with {b} with the code"
                );
                assert!(
                    held.by.is_none() || !devices.all[a].store.is_marked(&devices.id(b)),
                    "seed {seed}: {b}, forgotten, was introduced to {a}"
                );
            }
        }
    }
}

/// Through the build from before the marks, and back (`connect.json` stays at version 1): what that
/// one forgot is marked, and what it paired again stays.
#[test]
fn a_profile_that_went_through_an_older_build_is_brought_up() {
    let mut devices = Devices::new(&["a", "b", "c", "d"]);
    for other in 1..4 {
        devices.pair(0, other);
    }
    devices.forget(0, 1);
    let path = devices.all[0].store.path.clone();
    let mut file: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(
        file["forgotten"],
        serde_json::json!(["b"]),
        "it reads this list"
    );
    // It pairs b again, and forgets c.
    let pair = serde_json::json!({
        "device": {"id": "b", "name": "b", "kind": "Phone"}, "key": "22".repeat(32),
    });
    let paired = file["paired"].as_array_mut().unwrap();
    paired.retain(|p| p["device"]["id"] != "c");
    paired.push(pair);
    file["forgotten"] = serde_json::json!(["c"]);
    std::fs::write(&path, file.to_string()).unwrap();
    let mut store = Store::open(path.parent().unwrap());
    assert!(store.is_marked("c") && !store.is_marked("d"));
    let since = |store: &Store, id: &str| {
        let paired = store.saved.paired.iter().find(|p| p.device.id == id);
        paired.unwrap().since.unwrap()
    };
    let mark = store.marks().of("b").unwrap();
    assert!(since(&store, "b") > mark, "its old mark says nothing of it");
    let heard = store.marks().clone();
    assert_eq!(store.hear(&heard, START), (Vec::new(), false));
    // Opened again, nothing moves.
    let again = Store::open(path.parent().unwrap());
    assert_eq!(again.marks(), store.marks());
}
