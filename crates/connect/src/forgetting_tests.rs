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

const YEAR: i64 = 365 * 24 * 60 * 60 * 1000;

/// ADR-0091: "the user may pair a forgotten device again: an old piece of news must not undo it",
/// and the devices' clocks may be wrong. The tablet's clock was twenty years ahead the day the user
/// forgot the phone on it; it is right again since.
#[test]
fn old_news_from_a_clock_that_was_far_ahead_does_not_undo_a_new_pairing() {
    let mut devices = Devices::new(&["a", "b", "c"]);
    let (desktop, tablet, phone) = (0, 1, 2);
    devices.pair(desktop, tablet);
    devices.pair(desktop, phone);
    devices.pair(tablet, phone);
    devices.all[tablet].wrong_by = 20 * YEAR;
    devices.forget(tablet, phone);
    devices.all[tablet].wrong_by = 0;
    for _ in 0..3 {
        devices.call(tablet, desktop);
    }
    assert!(!devices.holds(desktop, phone));
    // Paired again with the code: it stays, whenever the tablet calls.
    devices.pair(desktop, phone);
    assert!(devices.holds(desktop, phone));
    devices.call(tablet, desktop);
    assert!(devices.holds(desktop, phone), "unpaired by the old news");
}

/// The same, seen from the marks: hearing twice the same news is no news.
#[test]
fn the_same_absurd_mark_is_news_once() {
    let mut devices = Devices::new(&["a", "b"]);
    let absurd = Marks {
        by_hand: [("zz".to_owned(), u64::MAX)].into(),
        latest: u64::MAX,
        ..Marks::default()
    };
    let mut news = Vec::new();
    for _ in 0..3 {
        let now = devices.clock(0);
        news.push(devices.all[0].store.hear(&absurd, now).1);
    }
    assert_eq!(news, [true, false, false]);
}

/// A device whose clock is at 1970 hears that the phone was forgotten: it is told a time its clock
/// makes forty-six years ahead.
#[test]
fn a_clock_at_1970_still_forgets() {
    let mut devices = Devices::new(&["a", "b", "c"]);
    let (desktop, tablet, phone) = (0, 1, 2);
    devices.pair(desktop, tablet);
    devices.pair(tablet, phone);
    devices.pair(desktop, phone);
    devices.forget(desktop, phone);
    devices.all[tablet].wrong_by = -(START as i64);
    devices.call(desktop, tablet);
    assert!(!devices.holds(tablet, phone), "the news was not taken");
}

/// The code of one typed on the other, each keeping the time `lib.rs`'s `since` gives it.
fn pairs(devices: &mut Devices, a: usize, b: usize) {
    let (now_a, now_b) = (devices.clock(a), devices.clock(b));
    let (of_a, of_b) = (devices.device(a), devices.device(b));
    let key = random::<32>();
    let says_a = devices.all[a].store.next_time(now_a);
    let says_b = devices.all[b].store.next_time(now_b);
    let since = |ours: u64, theirs: u64, now: u64| ours.max(believed(theirs, now));
    devices.all[a]
        .store
        .pair(of_b, key, since(says_a, says_b, now_a));
    devices.all[b]
        .store
        .pair(of_a, key, since(says_b, says_a, now_b));
}

/// Paired with the code by the tablet, whose clock was twenty years ahead that day, the phone is
/// forgotten on the desktop, the clock right again: the tablet forgets it too.
#[test]
fn what_a_clock_far_ahead_paired_is_still_forgotten() {
    let mut devices = Devices::new(&["a", "b", "c"]);
    let (desktop, tablet, phone) = (0, 1, 2);
    pairs(&mut devices, desktop, tablet);
    pairs(&mut devices, desktop, phone);
    devices.all[tablet].wrong_by = 20 * YEAR;
    pairs(&mut devices, tablet, phone);
    devices.all[tablet].wrong_by = 0;
    for _ in 0..3 {
        devices.call(tablet, desktop);
    }
    devices.forget(desktop, phone);
    for _ in 0..3 {
        devices.call(tablet, desktop);
    }
    assert!(!devices.holds(tablet, phone), "the tablet trusts it still");
}

/// The tablet's clock was twenty years ahead once, and the times it gives stay so. Forgotten there,
/// paired again, then forgotten there a second time, the phone goes from the desktop that time too.
#[test]
fn a_clock_that_was_far_ahead_forgets_a_second_time_too() {
    let mut devices = Devices::new(&["a", "b", "c"]);
    let (desktop, tablet, phone) = (0, 1, 2);
    pairs(&mut devices, desktop, tablet);
    devices.all[tablet].wrong_by = 20 * YEAR;
    for time in ["first", "second"] {
        pairs(&mut devices, desktop, phone);
        pairs(&mut devices, tablet, phone);
        devices.forget(tablet, phone);
        devices.all[tablet].wrong_by = 0;
        devices.call(tablet, desktop);
        assert!(!devices.holds(desktop, phone), "the {time} time");
    }
}

/// Devices in memory alone: writing each change would take most of a random test's time.
fn quick(ids: &[&str]) -> Devices {
    let one = |id: &&str| One {
        store: Store {
            path: PathBuf::from("/nonexistent/connect.json"),
            saved: Saved {
                id: (*id).to_owned(),
                ..Saved::default()
            },
            writable: false,
        },
        wrong_by: 0,
    };
    Devices {
        dir: PathBuf::from("/nonexistent"),
        all: ids.iter().map(one).collect(),
        now: START,
    }
}

/// Lives as in `whatever_the_order_a_forgotten_device_is_forgotten`, the clocks wrong for a while and
/// right in the end: they always settle. With right clocks, no device forgotten since is still held,
/// and none paired since is lost; with wrong ones, some are, as ADR-0091 says: how many is printed.
#[test]
fn whatever_the_clocks_say_the_devices_settle() {
    let total = 300;
    for (clocks, wrong) in [
        ("right", [0; 4]),
        (
            "two hours wrong at most",
            [0, 3_600_000, 7_200_000, -7_200_000],
        ),
        ("five years wrong at most", [0, 5 * YEAR, YEAR, -5 * YEAR]),
        (
            "twenty years ahead or at 1970",
            [0, 0, 20 * YEAR, -(START as i64)],
        ),
    ] {
        let (mut unsettled, mut held, mut lost) = (0, 0, 0);
        for seed in 0..total {
            let mut rng = StdRng::seed_from_u64(seed);
            let mut ids = ["a", "b", "c", "d"];
            ids.shuffle(&mut rng);
            let mut devices = quick(&ids);
            let mut typed = [[0; 4]; 4];
            let mut forgotten = [0; 4];
            for step in 1..40 {
                let (a, b) = (rng.gen_range(0..4), rng.gen_range(0..4));
                if rng.gen_bool(0.1) {
                    devices.all[a].wrong_by = wrong[b];
                }
                if a == b {
                    continue;
                }
                match rng.gen_range(0..10) {
                    0..2 => {
                        pairs(&mut devices, a, b);
                        (typed[a][b], typed[b][a]) = (step, step);
                    }
                    2 if devices.holds(a, b) => {
                        devices.forget(a, b);
                        forgotten[b] = step;
                    }
                    _ => devices.call(a, b),
                }
            }
            for d in &mut devices.all {
                d.wrong_by = 0;
            }
            let each = || (0..4).flat_map(|a| (0..4).map(move |b| (a, b)));
            let mut settled = false;
            for _ in 0..20 {
                let before = devices.state();
                for (a, b) in each().filter(|(a, b)| a != b) {
                    devices.news(a, b);
                    devices.call(a, b);
                }
                settled = devices.state() == before;
                if settled {
                    break;
                }
            }
            unsettled += u32::from(!settled);
            let still = |a, b| devices.holds(a, b) && forgotten[b] > typed[a][b];
            held += u32::from(each().any(|(a, b)| still(a, b)));
            let gone = |a, b| !devices.holds(a, b) && typed[a][b] > forgotten[a].max(forgotten[b]);
            lost += u32::from(each().any(|(a, b)| gone(a, b)));
        }
        println!(
            "clocks {clocks}: of {total} lives, {held} still hold a device forgotten since, {lost} \
             lost one paired since"
        );
        assert_eq!(unsettled, 0, "clocks {clocks}: lives that never settle");
        assert!(clocks != "right" || (held, lost) == (0, 0));
    }
}

/// The same clock, and the phone forgotten on that very device: "a new time is later than every time
/// heard of, whatever the device's clock says".
#[test]
fn what_is_forgotten_on_a_device_at_1970_is_forgotten_elsewhere() {
    let mut devices = Devices::new(&["a", "b", "c"]);
    let (desktop, tablet, phone) = (0, 1, 2);
    devices.pair(desktop, tablet);
    devices.pair(desktop, phone);
    devices.pair(tablet, phone);
    devices.all[tablet].wrong_by = -(START as i64);
    devices.all_meet();
    devices.forget(tablet, phone);
    devices.call(tablet, desktop);
    assert!(!devices.holds(desktop, phone), "the desktop keeps it");
}

/// ADR-0090: "a deletion that this build cannot read costs only itself".
#[test]
fn one_mark_that_does_not_read_costs_only_itself() {
    let said = br#"{"Forgotten": {"by_hand": {"lost": 5, "odd": {"at": 6}}, "with_one": {}, "latest": 6}}"#;
    let (message, left_out) = crate::reading::read(said);
    let Some(crate::Message::Forgotten(marks)) = message else {
        panic!("all of it lost, {left_out} said left out");
    };
    assert_eq!((marks.of("lost"), left_out), (Some(5), 1));
}

/// As `an_absurd_time_uses_up_nothing`, which passes with any time believed: a device is forgotten a
/// second time, which only a time later than the first says.
#[test]
fn an_absurd_time_leaves_some_for_later() {
    let mut devices = Devices::new(&["a", "b", "c"]);
    let (desktop, tablet, phone) = (0, 1, 2);
    devices.pair(desktop, tablet);
    let absurd = Marks {
        by_hand: [("zz".to_owned(), u64::MAX)].into(),
        latest: u64::MAX,
        ..Marks::default()
    };
    let now = devices.clock(desktop);
    devices.all[desktop].store.hear(&absurd, now);
    for time in ["first", "second"] {
        devices.pair(desktop, phone);
        devices.pair(tablet, phone);
        devices.call(tablet, desktop);
        assert!(devices.holds(tablet, phone));
        devices.forget(desktop, phone);
        devices.call(tablet, desktop);
        assert!(!devices.holds(tablet, phone), "the {time} time");
    }
}

/// "The devices that the forgotten one introduced there go with it [...] even if it stays itself,
/// paired again since."
#[test]
fn those_it_introduced_go_though_it_is_paired_again() {
    let mut devices = Devices::new(&["a", "b", "c", "d"]);
    let (desktop, tablet, phone, stranger) = (0, 1, 2, 3);
    devices.pair(desktop, tablet);
    devices.pair(desktop, phone);
    devices.pair(tablet, phone);
    devices.pair(phone, stranger);
    devices.call(phone, desktop);
    assert!(devices.holds(desktop, stranger));
    devices.forget(tablet, phone);
    devices.pair(desktop, phone);
    devices.call(tablet, desktop);
    assert!(devices.holds(desktop, phone) && !devices.holds(desktop, stranger));
}

/// "The device the user forgot is told nothing": nor is one that first went with another, reached
/// away from home or not.
#[test]
fn a_device_that_went_with_another_then_forgotten_by_hand_is_told_nothing() {
    let mut devices = Devices::new(&["a", "b", "c", "d"]);
    let (desktop, tablet, phone, laptop) = (0, 1, 2, 3);
    devices.pair(desktop, tablet);
    devices.pair(desktop, phone);
    devices.pair(phone, laptop);
    devices.pair(tablet, laptop);
    devices.call(phone, desktop);
    let id = devices.id(laptop);
    let store = &mut devices.all[desktop].store;
    store.set_away(&id, "its id on iroh".into());
    devices.forget(desktop, phone);
    let told = |devices: &Devices| {
        let store = &devices.all[desktop].store;
        (
            store.cut_key(&id).is_some(),
            store.is_cut_away("its id on iroh"),
        )
    };
    assert_eq!(told(&devices), (true, true), "it went with the phone");
    devices.forget(tablet, laptop);
    devices.call(tablet, desktop);
    assert_eq!(told(&devices), (false, false), "forgotten by hand since");
}

/// "A marked device is introduced to nobody, and introduces nobody, even once it is paired again",
/// whatever the devices that introduce do of it: the one told refuses.
#[test]
fn an_introduction_with_a_marked_device_is_refused() {
    let mut devices = Devices::new(&["a", "b", "c", "d"]);
    let (desktop, tablet, phone, other) = (0, 1, 2, 3);
    devices.pair(desktop, tablet);
    devices.pair(desktop, phone);
    devices.pair(phone, tablet);
    devices.forget(desktop, phone);
    devices.all_meet();
    devices.pair(desktop, phone);
    devices.pair(tablet, phone);
    devices.call(phone, desktop);
    for (told, by, of) in [
        (desktop, phone, other),
        (desktop, tablet, phone),
        (phone, tablet, other),
    ] {
        let (device, by) = (devices.device(of), devices.id(by));
        let store = &mut devices.all[told].store;
        let taken = store.introduced(device, "77".repeat(32), None, &by);
        assert!(!taken, "{told} takes {of} from {by}");
    }
}

/// Forgotten on one device at the very time it was paired on another: the safer of the two stands.
#[test]
fn forgotten_at_the_time_it_was_paired_it_goes() {
    let mut devices = Devices::new(&["a", "b"]);
    let phone = devices.device(1);
    let marks = Marks {
        by_hand: [(phone.id.clone(), START)].into(),
        latest: START,
        ..Marks::default()
    };
    let store = &mut devices.all[0].store;
    store.pair(phone.clone(), [1; 32], START);
    assert_eq!(store.hear(&marks, START).0, [phone.id]);
}

/// What the user does after a pairing is later than it, though the other device's clock was ahead.
#[test]
fn what_follows_a_pairing_is_later() {
    let mut devices = Devices::new(&["a", "b"]);
    let phone = devices.device(1);
    let store = &mut devices.all[0].store;
    let ahead = START + 3_600_000;
    store.pair(phone, [1; 32], ahead);
    assert!(store.next_time(START) > ahead);
}

/// What a newer build says beside the marks is kept, and passed on.
#[test]
fn what_is_not_known_of_the_marks_is_passed_on() {
    let mut devices = Devices::new(&["a"]);
    let said = r#"{"by_hand": {"zz": 5}, "with_one": {}, "latest": 5, "why": {"zz": "lost"}}"#;
    let store = &mut devices.all[0].store;
    let (_, news) = store.hear(&serde_json::from_str(said).unwrap(), START);
    assert!(news);
    let passed_on = serde_json::to_value(store.marks()).unwrap();
    assert_eq!(
        passed_on,
        serde_json::from_str::<serde_json::Value>(said).unwrap()
    );
}

/// ADR-0090's bound: a message longer than twice the longest an Opium makes isn't read item by item,
/// for what it would take of memory; it is said to be left out.
#[test]
fn a_message_too_long_is_not_read_item_by_item() {
    let said = |len: usize| {
        let odd = "x".repeat(len);
        let said = serde_json::json!({"Shared": {"settings": {"odd": odd}}});
        let (message, left_out) = crate::reading::read(said.to_string().as_bytes());
        (message.is_some(), left_out)
    };
    assert_eq!(said(1 << 20), (true, 1));
    assert_eq!(said(8 << 20), (false, 1));
}
