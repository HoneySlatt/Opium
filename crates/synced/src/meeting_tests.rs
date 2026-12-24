//! Two devices' copies, brought together as over the wire: digests, then parts.

use rand::rngs::StdRng;
use rand::seq::{IndexedRandom, SliceRandom};
use rand::{RngExt, SeedableRng};

use super::*;

/// What `from` sends `to` as they meet: what differs by the digest `to` said, in parts, each as JSON,
/// taken in any order, one of them twice. How many bytes went.
fn sends(from: &State, to: &mut State, rng: &mut StdRng) -> usize {
    let said = serde_json::to_vec(&to.shared.digest()).unwrap();
    let theirs: Digest = serde_json::from_slice(&said).unwrap();
    let mut parts: Vec<Vec<u8>> = from
        .shared
        .unlike(&theirs)
        .into_parts(700)
        .iter()
        .map(|part| serde_json::to_vec(part).unwrap())
        .collect();
    parts.extend(parts.choose(rng).cloned());
    parts.shuffle(rng);
    let bytes = parts.iter().map(Vec::len).sum();
    for part in parts {
        to.merge(serde_json::from_slice(&part).unwrap());
    }
    bytes
}

/// Whatever two devices did apart, with what a newer build adds to it, one meeting over the wire makes
/// their copies alike, and a second one sends nothing.
#[test]
fn one_meeting_over_the_wire_is_enough() {
    let mut met = 0;
    for seed in 0..400 {
        let mut rng = StdRng::seed_from_u64(seed);
        let mut devices = [device("a"), device("b"), device("c")];
        for step in 0..80u64 {
            let now = 10_000 + (step / 6 + rng.random_range(0..2)) * 1000;
            let device = &mut devices[rng.random_range(0..3)];
            let list = *["p", "q"].choose(&mut rng).unwrap();
            let song = vec![track(rng.random_range(0..8))];
            let songs = device.shared.playlists.get(list).map(|p| p.songs);
            let entries: Vec<String> = songs.into_iter().flatten().map(|s| s.entry).collect();
            let entry = entries.choose(&mut rng).cloned().unwrap_or_default();
            let (change, _) = match rng.random_range(0..22) {
                0..5 => device.played(track(rng.random_range(0..8)), now),
                5 => device.clear_history(now),
                6..8 => device.create_playlist(list, format!("{step}"), String::new(), song, now),
                8 => device.edit_playlist(list, format!("{step}"), "d".into(), now),
                9 => device.cover_playlist(list, Some("/9j/".into()), now),
                10..14 => device.add_to_playlist(list, song, now),
                14..16 => device.remove_from_playlist(list, &[entry]),
                16..19 => device.move_in_playlist(list, &entry, rng.random_range(0..4), now),
                19 => device.delete_playlist(list, now),
                _ => {
                    let (one, other) = (rng.random_range(0..3), rng.random_range(0..3));
                    if one != other {
                        let [one, other] = devices.get_disjoint_mut([one, other]).unwrap();
                        // One after the other; both at once is the test below.
                        sends(one, other, &mut rng);
                        sends(other, one, &mut rng);
                        assert_eq!(one.shared.digest(), other.shared.digest(), "seed {seed}");
                        assert!(one.shared == other.shared, "seed {seed}");
                        assert_eq!(sends(one, other, &mut rng), 0, "seed {seed}");
                        assert_eq!(sends(other, one, &mut rng), 0, "seed {seed}");
                        met += 1;
                    }
                    continue;
                }
            };
            if rng.random_bool(0.3) {
                let newer = with_unknown(&change, now);
                device.merge(newer);
            }
        }
    }
    assert!(met > 1000);
}

/// The same with both saying their digests before either sends: as two nodes do.
#[test]
fn both_sending_at_once_is_enough_too() {
    for seed in 0..400 {
        let mut rng = StdRng::seed_from_u64(seed);
        let (mut a, mut b) = (device("a"), device("b"));
        for step in 0..40u64 {
            let now = 10_000 + step * rng.random_range(0..500);
            let device = if rng.random_bool(0.5) { &mut a } else { &mut b };
            let list = *["p", "q"].choose(&mut rng).unwrap();
            let song = vec![track(rng.random_range(0..8))];
            let (change, _) = match rng.random_range(0..10) {
                0..4 => device.played(track(rng.random_range(0..120)), now),
                4 => device.clear_history(now),
                5..7 => device.create_playlist(list, format!("{step}"), String::new(), song, now),
                7..9 => device.add_to_playlist(list, song, now),
                _ => device.delete_playlist(list, now),
            };
            if rng.random_bool(0.3) {
                device.merge(with_unknown(&change, now));
            }
        }
        let (to_a, to_b) = (
            b.shared.unlike(&a.shared.digest()).into_parts(700),
            a.shared.unlike(&b.shared.digest()).into_parts(700),
        );
        to_a.into_iter().for_each(|part| _ = a.merge(part));
        to_b.into_iter().for_each(|part| _ = b.merge(part));
        assert!(a.shared == b.shared, "seed {seed}");
        assert!(
            a.shared.unlike(&b.shared.digest()).is_empty(),
            "seed {seed}"
        );
        assert!(
            b.shared.unlike(&a.shared.digest()).is_empty(),
            "seed {seed}"
        );
    }
}
