//! What a device keeps in common, in short: two devices compare digests to
//! send each other only what differs.
//!
//! A digest doesn't depend on the order of an object's keys, at any depth. A
//! build writes the fields it knows in its own order, and those it doesn't
//! know after them, by name: two builds holding the same thing write it
//! differently, and would otherwise send it to each other at every meeting.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::{self, Write};

use serde::{Deserialize, Serialize};
use serde_json::ser::Formatter;

/// A copy in short: two devices whose digests are alike have it alike, and
/// those meeting send each other only the parts whose digests differ
/// rather than all of it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Digest {
    /// Each part's but the playlists', by name: all those the device knows,
    /// even empty. It has no use for one it doesn't name, which is not sent
    /// to it.
    pub(crate) parts: BTreeMap<String, u64>,
    /// Each playlist's, by id.
    pub(crate) playlists: BTreeMap<String, u64>,
}

/// `value`'s digest, the same on every device whatever order its fields are
/// written in: FNV-1a over its JSON, where an object counts as the sorted
/// digests of its fields, each a key and its value.
pub(crate) fn digest(value: &impl Serialize) -> u64 {
    let state = RefCell::new(State::default());
    let mut json = serde_json::Serializer::with_formatter(Bytes(&state), Fields(&state));
    let _ = value.serialize(&mut json);
    state.into_inner().hash.0
}

struct Fnv(u64);

impl Default for Fnv {
    fn default() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }
}

impl Fnv {
    fn add(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.0 = (self.0 ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3);
        }
    }
}

#[derive(Default)]
struct State {
    /// Of what is being written: the field at hand, or what holds no object.
    hash: Fnv,
    /// The objects being written, the innermost last: the hash each
    /// interrupted, and its fields' digests so far.
    objects: Vec<(Fnv, Vec<u64>)>,
}

/// Takes the JSON's bytes.
struct Bytes<'a>(&'a RefCell<State>);

impl Write for Bytes<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.borrow_mut().hash.add(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Told where each object and field begins and ends.
struct Fields<'a>(&'a RefCell<State>);

impl Formatter for Fields<'_> {
    fn begin_object<W: ?Sized + Write>(&mut self, _: &mut W) -> io::Result<()> {
        let mut state = self.0.borrow_mut();
        let outer = std::mem::take(&mut state.hash);
        state.objects.push((outer, Vec::new()));
        Ok(())
    }

    fn begin_object_key<W: ?Sized + Write>(&mut self, _: &mut W, _: bool) -> io::Result<()> {
        self.0.borrow_mut().hash = Fnv::default();
        Ok(())
    }

    fn end_object_value<W: ?Sized + Write>(&mut self, _: &mut W) -> io::Result<()> {
        let mut state = self.0.borrow_mut();
        let field = state.hash.0;
        if let Some((_, fields)) = state.objects.last_mut() {
            fields.push(field);
        }
        Ok(())
    }

    fn end_object<W: ?Sized + Write>(&mut self, _: &mut W) -> io::Result<()> {
        let mut state = self.0.borrow_mut();
        let Some((mut outer, mut fields)) = state.objects.pop() else {
            return Ok(());
        };
        fields.sort_unstable();
        outer.add(b"{");
        for field in fields {
            outer.add(&field.to_le_bytes());
        }
        outer.add(b"}");
        state.hash = outer;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    /// A thing as the build that knows its fields writes it, in its own order.
    #[derive(Serialize)]
    struct Written {
        title: &'static str,
        more: Inner,
        at: u32,
    }

    #[derive(Serialize)]
    struct Inner {
        z: Vec<u8>,
        a: Option<bool>,
    }

    /// DON-3's other half: an object a build doesn't know comes back sorted by name.
    #[test]
    fn the_order_of_the_keys_changes_nothing_at_any_depth() {
        let written = Written {
            title: "É \"1\"",
            more: Inner {
                z: vec![2, 1],
                a: None,
            },
            at: 3,
        };
        let sorted = serde_json::to_value(&written).unwrap();
        assert_ne!(
            serde_json::to_string(&written).unwrap(),
            sorted.to_string(),
            "the two are written in different orders"
        );
        assert_eq!(digest(&written), digest(&sorted));
    }

    #[test]
    fn whatever_differs_changes_the_digest() {
        let all: Vec<Value> = vec![
            json!({}),
            json!([]),
            json!({"a": {}}),
            json!({"a": {}, "b": 1}),
            json!({"a": {"b": 1}}),
            json!({"a": [1, 2]}),
            json!({"a": [2, 1]}),
            json!([{"a": 1}, {"b": 2}]),
            json!([{"a": 1, "b": 2}]),
            json!([{"b": 2}, {"a": 1}]),
            json!({"a": "1"}),
            json!({"a": 1}),
            json!({"a": null}),
        ];
        for (i, one) in all.iter().enumerate() {
            for other in &all[i + 1..] {
                assert_ne!(digest(one), digest(other), "{one} and {other}");
            }
        }
    }

    /// Two songs that swap their places: a sum of the fields' digests, which FNV-1a alone doesn't
    /// mix enough, takes one pair in 256 for alike.
    #[test]
    fn two_values_swapped_change_the_digest() {
        for n in 0..10_000 {
            let (a, b) = (format!("{n:04x}"), format!("{:04x}", n + 10_000));
            let (one, other) = (json!({&a: "V1", &b: "V2"}), json!({&a: "V2", &b: "V1"}));
            assert_ne!(digest(&one), digest(&other), "{a} and {b}");
        }
    }
}
