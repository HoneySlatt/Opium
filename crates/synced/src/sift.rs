//! What another device sent, read item by item when it doesn't read whole: a
//! part of the shared state holds thousands of songs, plays and deletions,
//! and one that a newer build says in a way this one can't read mustn't cost
//! the others.

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::{History, KeptSession, Latest, Playlists, Shared};

/// Takes out of a JSON value the items that don't read, and counts them.
#[derive(Default)]
pub(crate) struct Sift {
    pub(crate) left_out: usize,
}

impl Sift {
    /// `object`'s field `name`, if there, kept only if it reads as a `T`.
    pub(crate) fn field<T: DeserializeOwned>(&mut self, object: &mut Value, name: &str) {
        if let Some(fields) = object.as_object_mut()
            && fields.get(name).is_some_and(|v| !reads::<Option<T>>(v))
        {
            fields.remove(name);
            self.left_out += 1;
        }
    }

    /// Of the entries of `object`'s field `name`, those that read as a `T`,
    /// once `within` took out of one that doesn't what it could.
    pub(crate) fn entries<T: DeserializeOwned>(
        &mut self,
        object: &mut Value,
        name: &str,
        within: impl Fn(&mut Self, &mut Value),
    ) {
        if let Some(Value::Object(entries)) = object.get_mut(name) {
            entries.retain(|_, entry| {
                if reads::<T>(entry) {
                    return true;
                }
                within(self, entry);
                let kept = reads::<T>(entry);
                self.left_out += usize::from(!kept);
                kept
            });
        } else {
            self.field::<serde_json::Map<String, Value>>(object, name);
        }
    }
}

fn reads<T: DeserializeOwned>(value: &Value) -> bool {
    T::deserialize(value).is_ok()
}

impl Shared {
    /// What reads of `sent`, a [`Shared`] that doesn't read whole, and how
    /// many items were left out: a play, a song in a playlist, a playlist's
    /// name or its deletion, a setting… each on its own. The others merge as
    /// if those had never been sent; the devices' digests then still differ,
    /// and the device that sent them says them again at the next meeting.
    pub fn from_readable(mut sent: Value) -> (Self, usize) {
        let mut sift = Sift::default();
        let whole = |_: &mut Sift, _: &mut Value| {};
        if let Some(history) = sent.get_mut("history") {
            History::sift(&mut sift, history);
        }
        if let Some(playlists) = sent.get_mut("playlists") {
            Playlists::sift(&mut sift, playlists);
        }
        sift.field::<History>(&mut sent, "history");
        sift.field::<Playlists>(&mut sent, "playlists");
        sift.field::<Latest<KeptSession>>(&mut sent, "session");
        sift.entries::<u64>(&mut sent, "seen", whole);
        sift.entries::<u64>(&mut sent, "used", whole);
        sift.entries::<Latest<String>>(&mut sent, "settings", whole);
        match Self::deserialize(sent) {
            Ok(read) => (read, sift.left_out),
            Err(_) => (Self::default(), sift.left_out + 1),
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// Something in every place an item stands, twice where there may be two: `good`, which stays,
    /// and `odd`, which a test makes unreadable.
    fn sent() -> Value {
        let track = |id: &str| {
            let mut track: Value =
                serde_json::from_str::<Vec<Value>>(include_str!("../formats/history.v1.json"))
                    .unwrap()
                    .remove(0);
            track["id"]["id"] = id.into();
            track
        };
        let at = |at: u64| json!({"at": at, "device": "d"});
        let given = |v: &str| json!({"at": at(5), "value": v});
        let song = |id: &str| json!({"track": track(id), "place": given("V")});
        let list = json!({
            "name": given("Mix"),
            "description": given("Of songs"),
            "cover": given("/9j/"),
            "songs": {"good": song("1"), "odd": song("2"), "out": {"removed": true}},
        });
        json!({
            "history": {
                "played": {
                    "good": {"at": at(9), "track": track("1")},
                    "odd": {"at": at(8), "track": track("2")},
                },
                "cleared": at(1),
            },
            "playlists": {"lists": {
                "aa": list, "bb": {"deleted": at(3)}, "cc": {"deleted": at(4)},
            }},
            "session": {"at": at(6), "value": {
                "tracks": [track("1")], "order": [0], "at": 0, "shuffle": false,
                "repeat": "Off", "position_ms": 0, "playing": false, "station": null,
            }},
            "seen": {"good": 1_700_000_000, "odd": 1_700_000_001},
            "used": {"good": 1_700_000_000_000u64, "odd": 1_700_000_000_001u64},
            "settings": {"good": given("a"), "odd": given("b")},
        })
    }

    #[test]
    fn what_reads_whole_is_left_as_it_is() {
        let whole: Shared = serde_json::from_value(sent()).unwrap();
        assert_eq!(Shared::from_readable(sent()), (whole, 0));
    }

    /// DON-3: each item in turn as a build of another time might say it. It alone is left out.
    #[test]
    fn an_item_that_does_not_read_costs_no_other() {
        for item in [
            "/history/played/odd",
            "/history/cleared",
            "/playlists/lists/cc",
            "/playlists/lists/aa/songs/odd",
            "/playlists/lists/aa/name",
            "/playlists/lists/aa/description",
            "/playlists/lists/aa/cover",
            "/playlists/lists/bb/deleted",
            "/session",
            "/seen/odd",
            "/used/odd",
            "/settings/odd",
            "/history",
            "/playlists",
            "/seen",
        ] {
            let mut said = sent();
            *said.pointer_mut(item).unwrap() = json!(1.5);
            assert!(
                serde_json::from_value::<Shared>(said.clone()).is_err(),
                "{item} still reads whole: the test proves nothing"
            );
            let mut without = sent();
            let (parent, name) = item.rsplit_once('/').unwrap();
            without
                .pointer_mut(parent)
                .and_then(Value::as_object_mut)
                .unwrap()
                .remove(name);
            let expected: Shared = serde_json::from_value(without).unwrap();
            assert_eq!(Shared::from_readable(said), (expected, 1), "{item}");
        }
    }

    /// Something deep inside an item leaves out the item, not what holds it.
    #[test]
    fn a_field_that_does_not_read_costs_its_item() {
        let mut said = sent();
        let playlist = "/playlists/lists/aa/songs/odd/track";
        said.pointer_mut(playlist).unwrap()["duration"] = "3:35".into();
        said.pointer_mut("/history/played/odd/track").unwrap()["title"] = 1.into();
        let (read, left_out) = Shared::from_readable(said);
        assert_eq!(left_out, 2);
        assert_eq!(read.history.tracks().len(), 1);
        let mix = read.playlists.get("aa").unwrap();
        assert_eq!((mix.name.as_str(), mix.songs.len()), ("Mix", 1));
    }

    #[test]
    fn what_is_no_shared_state_gives_nothing() {
        for said in [json!(null), json!([1]), json!("Ping"), json!(3)] {
            assert_eq!(Shared::from_readable(said), (Shared::default(), 1));
        }
    }
}
