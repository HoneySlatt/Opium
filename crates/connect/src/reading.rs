//! A message from another device, read item by item when it doesn't read
//! whole: a song of a service only a newer build knows mustn't cost the rest
//! of the queue it is in.

use opium_core::Repeat;
use opium_core::kept::{KeptId, KeptTrack};
use opium_core::model::{ItemId, Track};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::{DeviceKind, Message, SHARED_PART, Shared};

/// The longest message read item by item: twice the longest an Opium makes,
/// as the JSON tree this takes is some 25 times the message's length.
const LONGEST: usize = 2 * SHARED_PART;

/// The message `bytes` are, and how many of its items were left out as this
/// build can't read them. No message: a kind only a newer build knows, which
/// is passed over, or, with something left out, one of which nothing is left.
///
/// A song this build knows the service of stays, with what else it holds
/// that this build doesn't know shown as from a file (see [`KeptTrack`]).
pub(crate) fn read(bytes: &[u8]) -> (Option<Message>, usize) {
    if let Ok(message) = serde_json::from_slice(bytes) {
        return (Some(message), 0);
    }
    if bytes.len() > LONGEST {
        return (None, 1);
    }
    let Ok(Value::Object(named)) = serde_json::from_slice(bytes) else {
        return (None, 0);
    };
    let Some((name, mut said)) = named.into_iter().next() else {
        return (None, 0);
    };
    let left_out = match name.as_str() {
        "Shared" => {
            let (shared, left_out) = Shared::from_readable(said);
            return (Some(Message::Shared(shared)), left_out);
        }
        "Playing" => {
            known_or::<Repeat>(&mut said, "repeat", &Repeat::Off);
            song(&mut said, "track")
        }
        "Upcoming" => upcoming(&mut said),
        "Take" => queue(&mut said),
        "Command" => command(&mut said),
        "Introduce" => {
            if let Some(device) = said.get_mut("device") {
                known_or::<DeviceKind>(device, "kind", &DeviceKind::Computer);
            }
            0
        }
        "Forgotten" => ["by_hand", "with_one"]
            .map(|kind| marks(&mut said, kind))
            .into_iter()
            .sum(),
        _ => return (None, 0),
    };
    let message = Message::deserialize(Value::from_iter([(name, said)])).ok();
    (message, left_out)
}

/// `said`'s field `name` as `other` if it doesn't read as a `T`.
fn known_or<T: DeserializeOwned>(said: &mut Value, name: &str, other: &impl serde::Serialize) {
    if let Some(field) = said.get_mut(name)
        && T::deserialize(&*field).is_err()
    {
        *field = serde_json::to_value(other).unwrap_or_default();
    }
}

/// `song` as the apps show it, if this build knows its service.
fn shown(song: &Value) -> Option<Value> {
    let song: Track = KeptTrack::deserialize(song).ok()?.track()?;
    serde_json::to_value(song).ok()
}

/// `said`'s song `name`, or none if it isn't one to show: 1 then.
fn song(said: &mut Value, name: &str) -> usize {
    match said.get_mut(name) {
        Some(song) if !song.is_null() => {
            *song = shown(song).unwrap_or_default();
            usize::from(song.is_null())
        }
        _ => 0,
    }
}

/// Of `said`'s marks of one `kind`, those whose time reads.
fn marks(said: &mut Value, kind: &str) -> usize {
    let Some(Value::Object(marks)) = said.get_mut(kind) else {
        return 0;
    };
    let all = marks.len();
    marks.retain(|_, at| at.is_u64());
    all - marks.len()
}

/// The songs coming up, to the first that isn't one to show: commands name
/// them by their place, which a song missing before them would shift.
fn upcoming(songs: &mut Value) -> usize {
    let Some(all) = songs.as_array() else {
        return 0;
    };
    let kept: Vec<Value> = all.iter().map_while(shown).collect();
    let left_out = all.len() - kept.len();
    *songs = kept.into();
    left_out
}

/// A command's songs kept if they read, and a list played from the song
/// asked for, or the next one that reads.
fn command(said: &mut Value) -> usize {
    let mut left_out = 0;
    for name in ["PlayList", "PlayNext", "AddToQueue"] {
        let Some(list) = said.get_mut(name) else {
            continue;
        };
        let kept = list.get_mut("tracks").map(keep_shown);
        let kept = kept.unwrap_or_default();
        if let Some(start) = list.get("start").and_then(Value::as_u64) {
            list["start"] = place_after(&kept, start as usize).into();
        }
        left_out += gone(&kept);
        // Nothing to play: no command, rather than one that empties a queue.
        if left_out == kept.len() {
            *said = Value::Null;
            break;
        }
    }
    left_out
}

/// A queue handed over: its songs kept if they read, its order over those,
/// and its place in it at the song playing, or the start of the next one.
fn queue(said: &mut Value) -> usize {
    let kept = said.get_mut("tracks").map(keep_shown);
    let kept = kept.unwrap_or_default();
    known_or::<Repeat>(said, "repeat", &Repeat::Off);
    let station = station(said);
    let left_out = gone(&kept);
    if left_out == 0 {
        return station;
    }
    if left_out == kept.len() {
        *said = Value::Null;
        return left_out + station;
    }
    let order: Vec<usize> = said
        .get("order")
        .and_then(|order| Vec::deserialize(order).ok())
        .unwrap_or_default();
    let in_order: Vec<bool> = order
        .iter()
        .map(|&song| kept.get(song) == Some(&true))
        .collect();
    let at = said.get("at").and_then(Value::as_u64).unwrap_or(0) as usize;
    said["at"] = place_after(&in_order, at).into();
    if in_order.get(at) == Some(&false) {
        said["position_ms"] = 0.into();
    }
    let order = order.into_iter().zip(&in_order);
    said["order"] = order
        .filter(|(_, kept)| **kept)
        .map(|(song, _)| gone_before(&kept, song))
        .collect();
    left_out + station
}

/// Of `songs`, those to show stay: which did.
fn keep_shown(songs: &mut Value) -> Vec<bool> {
    let Some(all) = songs.as_array() else {
        return Vec::new();
    };
    let shown: Vec<Option<Value>> = all.iter().map(shown).collect();
    let kept = shown.iter().map(Option::is_some).collect();
    *songs = shown.into_iter().flatten().collect();
    kept
}

/// `said`'s station, or none if its service isn't known: 1 then.
fn station(said: &mut Value) -> usize {
    match said.get_mut("station") {
        Some(station) if !station.is_null() => {
            let id: Option<ItemId> = KeptId::deserialize(&*station).ok().and_then(|id| id.id());
            *station = serde_json::to_value(id).unwrap_or_default();
            usize::from(station.is_null())
        }
        _ => 0,
    }
}

fn gone(kept: &[bool]) -> usize {
    kept.iter().filter(|kept| !**kept).count()
}

/// Where the item that was `at` is once those not `kept` are gone.
fn gone_before(kept: &[bool], at: usize) -> usize {
    kept.iter().take(at).filter(|kept| **kept).count()
}

/// Where the item that was `at` is, or the next one kept, or the last.
fn place_after(kept: &[bool], at: usize) -> usize {
    let left = kept.len() - gone(kept);
    gone_before(kept, at).min(left.saturating_sub(1))
}

#[cfg(test)]
mod tests {
    use opium_core::{Handoff, Repeat};
    use serde_json::json;

    use super::*;
    use crate::{Command, Playing};

    /// Songs by their ids, `?` for one of a service only a newer build knows.
    fn songs(ids: &str) -> Value {
        ids.chars()
            .map(|id| {
                json!({
                    "id": {"provider": if id == '?' { "Tidal" } else { "AppleMusic" }, "id": id},
                    "title": "Song", "artists": [], "album": null, "album_id": null,
                    "duration": null, "track_number": null, "disc_number": null,
                    "artwork": null, "explicit": false, "quality": null, "in_library": false,
                    "library_id": null,
                })
            })
            .collect()
    }

    fn ids(tracks: &[Track]) -> String {
        tracks.iter().map(|t| t.id.id.as_str()).collect()
    }

    fn heard(message: Value) -> (Option<Message>, usize) {
        read(message.to_string().as_bytes())
    }

    /// Commands name them by their place there: none may shift.
    #[test]
    fn songs_coming_up_stop_at_the_one_not_known() {
        let (message, left_out) = heard(json!({"Upcoming": songs("ab?d")}));
        let Some(Message::Upcoming(tracks)) = message else {
            panic!("not read");
        };
        assert_eq!((ids(&tracks).as_str(), left_out), ("ab", 2));
    }

    /// A song of a service this build knows stays, whatever else a newer build says of it.
    #[test]
    fn a_song_whose_codec_is_not_known_stays() {
        let mut list = songs("ab");
        list[0]["quality"] = json!({"codec": "Opus2", "sample_rate": null, "bit_depth": null,
            "bitrate_kbps": null});
        list[1]["album_id"] = json!({"provider": "Tidal", "id": "9"});
        let (message, left_out) = heard(json!({"Command": {"PlayNext": {"tracks": list}}}));
        let Some(Message::Command(Command::PlayNext { tracks })) = message else {
            panic!("not read");
        };
        assert_eq!((ids(&tracks).as_str(), left_out), ("ab", 0));
        assert_eq!(tracks[1].album_id, None);
    }

    /// The phone takes the themes sent for all there are, and deletes the others.
    #[test]
    fn themes_that_do_not_all_read_change_nothing() {
        let themes = json!([{"id": "a", "source": "x"}, {"id": "b"}]);
        assert!(heard(json!({"Themes": themes})).0.is_none());
    }

    #[test]
    fn a_device_of_a_kind_not_known_is_introduced() {
        let device = json!({"id": "aa", "name": "Watch", "kind": "Watch"});
        let (message, left_out) =
            heard(json!({"Introduce": {"device": device, "key": "00", "away": null}}));
        assert!(matches!(message, Some(Message::Introduce { .. })));
        assert_eq!(left_out, 0);
    }

    #[test]
    fn a_device_playing_a_song_not_known_still_says_it_plays() {
        let playing = json!({
            "track": songs("?")[0], "playing": true, "position_ms": 5, "duration_ms": null,
            "shuffle": false, "repeat": "Twice", "volume": null, "live": false,
        });
        let (message, left_out) = heard(json!({"Playing": playing}));
        let Some(Message::Playing(Playing { track, playing, .. })) = message else {
            panic!("not read");
        };
        assert_eq!((track, playing, left_out), (None, true, 1));
    }

    #[test]
    fn a_list_plays_from_the_song_asked_for_or_the_next() {
        for (sent, start, kept, from, gone) in [
            ("a?cd", 2, "acd", 1, 1),
            ("a?cd", 1, "acd", 1, 1),
            ("?bcd", 0, "bcd", 0, 1),
            ("ab??", 3, "ab", 1, 2),
        ] {
            let list = json!({"tracks": songs(sent), "start": start});
            let (message, left_out) = heard(json!({"Command": {"PlayList": list}}));
            let Some(Message::Command(Command::PlayList { tracks, start })) = message else {
                panic!("not read: {sent}");
            };
            assert_eq!((ids(&tracks).as_str(), start, left_out), (kept, from, gone));
        }
        for name in ["PlayNext", "AddToQueue"] {
            let list = json!({"tracks": songs("a?c")});
            let (message, left_out) = heard(json!({"Command": {name: list}}));
            let Some(Message::Command(
                Command::PlayNext { tracks } | Command::AddToQueue { tracks },
            )) = message
            else {
                panic!("not read: {name}");
            };
            assert_eq!((ids(&tracks).as_str(), left_out), ("ac", 1));
        }
    }

    #[test]
    fn a_queue_handed_over_keeps_its_order_and_its_place() {
        let handed = |sent: &str, order: Value, at: u32| {
            let (message, left_out) = heard(json!({"Take": {
                "tracks": songs(sent), "order": order, "at": at, "shuffle": true,
                "repeat": "Twice", "position_ms": 900, "playing": true, "station": null,
            }}));
            let Some(Message::Take(handoff)) = message else {
                panic!("not read: {sent}");
            };
            let Handoff {
                tracks,
                order,
                at,
                position_ms,
                repeat,
                ..
            } = handoff;
            assert_eq!(repeat, Repeat::Off, "a way to repeat not known");
            let played: Vec<Track> = order.iter().map(|&i| tracks[i as usize].clone()).collect();
            (ids(&played), at, position_ms, left_out)
        };
        // Played d, ?, a, c; at a, then at the one not known, then past the last known.
        let order = json!([3, 1, 0, 2]);
        assert_eq!(handed("a?cd", order.clone(), 2), ("dac".into(), 1, 900, 1));
        assert_eq!(handed("a?cd", order, 1), ("dac".into(), 1, 0, 1));
        assert_eq!(handed("ab?", json!([0, 1, 2]), 2), ("ab".into(), 1, 0, 1));
        // An order that names no song is left as the queue reads it.
        assert_eq!(handed("a?", json!([0, 7]), 0), ("a".into(), 0, 900, 1));
    }

    /// Nothing left of it: no message, so that no empty queue replaces the one here.
    #[test]
    fn a_message_of_which_nothing_reads_is_none() {
        let take = json!({
            "tracks": songs("??"), "order": [0, 1], "at": 0, "shuffle": false,
            "repeat": "Off", "position_ms": 0, "playing": true, "station": null,
        });
        for message in [
            json!({"Command": {"PlayList": {"tracks": songs("?"), "start": 0}}}),
            json!({"Command": {"PlayNext": {"tracks": songs("??")}}}),
            json!({"Take": take}),
        ] {
            let (message, left_out) = heard(message);
            assert!(message.is_none() && left_out > 0);
        }
    }

    /// A message, or a command, that a newer build added: passed over, with nothing to say of it.
    #[test]
    fn a_message_not_known_is_passed_over() {
        for message in [
            json!({"Lyrics": {"at": 3}}),
            json!({"Command": {"Crossfade": {"s": 4}}}),
            json!({"Command": "Dance"}),
            json!("Pong"),
            json!([1]),
            json!({}),
        ] {
            let (message, left_out) = heard(message);
            assert!(message.is_none());
            assert_eq!(left_out, 0);
        }
        assert!(read(b"\xff{").0.is_none());
    }
}
