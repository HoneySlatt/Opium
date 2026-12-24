//! What two devices say to each other, as each version of the wire says it: `formats/` holds one
//! line for each thing said, and these tests hold every later build to it. A line that changes is a
//! message an older device may read wrong.

use opium_core::model::{Artwork, AudioQuality, Codec, ItemId, ProviderKind, StationKind};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use super::*;

const MESSAGES: &str = include_str!("../formats/messages.v2.jsonl");

/// A song saying everything a service can say of one.
pub(crate) fn song() -> Track {
    let id = |id: &str| ItemId::new(ProviderKind::AppleMusic, id);
    Track {
        id: id("1440857781"),
        title: "Élégie \"No. 1\"".into(),
        artists: vec!["One".into(), "Two".into()],
        album: Some("Album".into()),
        album_id: Some(id("1440857000")),
        duration: Some(Duration::from_millis(215_250)),
        track_number: Some(3),
        disc_number: Some(1),
        artwork: Some(Artwork {
            url_template: "https://example.org/{size}.jpg".into(),
            background: Some(0x0010_2030),
        }),
        explicit: true,
        quality: Some(AudioQuality {
            codec: Codec::Alac,
            sample_rate: Some(96_000),
            bit_depth: Some(24),
            bitrate_kbps: Some(2_304),
        }),
        in_library: true,
        library_id: Some(id("i.AbC")),
    }
}

fn device() -> Device {
    Device {
        id: "00000000000000aa".into(),
        name: "Phone".into(),
        kind: DeviceKind::Phone,
    }
}

/// What the devices keep in common, with something in each of its parts.
fn shared() -> Shared {
    let stamp = |at: u64| json!({"at": at, "device": "00000000000000aa"});
    let track = json!(song());
    serde_json::from_value(json!({
        "history": {
            "played": {"AppleMusic:1440857781": {"at": stamp(1_700_000_000_000), "track": track}},
            "cleared": stamp(1_600_000_000_000),
        },
        "playlists": {"lists": {
            "0123456789abcdef": {
                "name": {"at": stamp(3), "value": "Mix"},
                "description": {"at": stamp(3), "value": "Of songs"},
                "songs": {
                    "00000000000000e1": {"track": track, "place": {"at": stamp(3), "value": "V"}},
                    "00000000000000e2": {"removed": true},
                },
                "cover": {"at": stamp(4), "value": "/9j/"},
            },
            "fedcba9876543210": {"deleted": stamp(5)},
        }},
        "session": {"at": stamp(6), "value": handoff()},
        "seen": {"i.AbC": 1_700_000_000},
        "used": {"0123456789abcdef": 1_700_000_000_000u64},
        "settings": {"lyrics": {"at": stamp(7), "value": "lrclib"}},
    }))
    .unwrap()
}

fn handoff() -> Handoff {
    Handoff {
        tracks: vec![song()],
        order: vec![0],
        at: 0,
        shuffle: true,
        repeat: Repeat::All,
        position_ms: 61_000,
        playing: true,
        station: Some(ItemId::new(ProviderKind::AppleMusic, "ra.1")),
    }
}

/// Each thing one device says to another, the greeting first.
fn said() -> Vec<String> {
    fn text(value: &impl Serialize) -> String {
        serde_json::to_string(value).unwrap()
    }
    let hello = Hello::new(device(), SPOKEN, For::Borrowing);
    let steps = [
        pair::Step::Spake(vec![1, 2]),
        pair::Step::Confirm(vec![3]),
        pair::Step::Refused,
    ];
    let commands = [
        Command::Play,
        Command::Pause,
        Command::Toggle,
        Command::Next,
        Command::Previous,
        Command::Seek { position_ms: 1500 },
        Command::SetVolume { volume: 0.5 },
        Command::SetShuffle { on: true },
        Command::SetRepeat {
            repeat: Repeat::One,
        },
        Command::Jump { k: 2 },
        Command::RemoveUpcoming { k: 3 },
        Command::MoveUpcoming { from: 4, to: 5 },
        Command::ClearUpcoming,
        Command::PlayList {
            tracks: vec![song()],
            start: 0,
        },
        Command::PlayNext {
            tracks: vec![song()],
        },
        Command::AddToQueue {
            tracks: vec![song()],
        },
        Command::PlayStation {
            station: Station {
                id: ItemId::new(ProviderKind::AppleMusic, "ra.978194965"),
                name: "Apple Music 1".into(),
                description: Some("Live".into()),
                artwork: None,
                kind: StationKind::Live,
            },
        },
        Command::HandOver,
    ];
    let messages = [
        Message::Playing(Playing {
            track: Some(song()),
            playing: true,
            position_ms: 1000,
            duration_ms: Some(215_250),
            shuffle: false,
            repeat: Repeat::Off,
            volume: Some(0.25),
            live: false,
        }),
        Message::Upcoming(vec![song()]),
        Message::Take(handoff()),
        Message::Themes(vec![SharedTheme {
            id: "mine".into(),
            source: "name = \"Mine\"".into(),
        }]),
        Message::Digest(shared().digest()),
        Message::Shared(shared()),
        Message::Away("33".repeat(32)),
        Message::Introduce {
            device: device(),
            key: "44".repeat(32),
            away: None,
        },
        Message::Forgotten(
            serde_json::from_value(json!({
                "by_hand": {"00000000000000ee": 1_700_000_000_000u64},
                "with_one": {"00000000000000ff": 1_700_000_000_001u64},
                "latest": 1_700_000_000_002u64,
            }))
            .unwrap(),
        ),
        Message::Ping,
    ];
    let lending = [
        text(&lend::Ask {
            track: song(),
            original: true,
        }),
        text(&lend::Answer::Coming(Lent {
            len: 9,
            extension: "m4a".into(),
            priming: 2112,
            protected: true,
            kbps: Some(256),
            spatial: false,
        })),
        text(&lend::Answer::Refused("not this one".into())),
    ];
    // The one thing in it that is never twice the same.
    let hello = text(&hello);
    let nonce = &hello[hello.find("nonce").unwrap() + 8..][..32];
    std::iter::once(hello.replace(nonce, &"0".repeat(32)))
        .chain(steps.iter().map(text))
        .chain(messages.iter().map(text))
        .chain(commands.map(|c| text(&Message::Command(c))))
        .chain(lending)
        .collect()
}

#[test]
fn each_message_is_said_as_its_version_says_it() {
    let said = said();
    let kept: Vec<&str> = MESSAGES.lines().collect();
    for (said, kept) in said.iter().zip(&kept) {
        assert_eq!(said, kept);
    }
    assert_eq!(said.len(), kept.len());
}

/// Read, then said again, each comes out as it was: nothing of it is lost on the way in.
#[test]
fn each_message_kept_is_read_whole() {
    fn again<T: Serialize + DeserializeOwned>(line: &str) -> Option<Value> {
        serde_json::to_value(serde_json::from_str::<T>(line).ok()?).ok()
    }
    for line in MESSAGES.lines() {
        let read = again::<Message>(line)
            .or_else(|| again::<Hello>(line))
            .or_else(|| again::<pair::Step>(line))
            .or_else(|| again::<lend::Ask>(line))
            .or_else(|| again::<lend::Answer>(line));
        assert_eq!(read, serde_json::from_str(line).ok(), "{line}");
    }
}

/// Two builds that differ here never meet away from home.
#[test]
fn the_name_on_iroh_is_for_ever() {
    assert_eq!(away::ALPN, b"opium-connect/1");
}
