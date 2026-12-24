//! Songs and queues as they are kept and sent between devices, apart from
//! [`Track`] and [`Handoff`], which the apps show: a build that doesn't know
//! a field, a service or a value reads the rest, and writes all of it back
//! as it was.
//!
//! What they write, for what this build knows, is what the files hold since
//! their first version, key for key and in the same order: devices compare
//! digests of it.

use std::cmp::Ordering;
use std::time::Duration;

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value};

use crate::model::{Artwork, AudioQuality, Codec, ItemId, ProviderKind, Track};
use crate::queue::{Handoff, Repeat};

/// A value of `T`'s, or one a newer build added to it, kept as read.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Open<T> {
    Known(T),
    Unknown(Box<Value>),
}

impl<T> Open<T> {
    /// The value, if this build knows it.
    pub fn known(&self) -> Option<&T> {
        match self {
            Self::Known(value) => Some(value),
            Self::Unknown(_) => None,
        }
    }
}

/// The fields of a kept thing this build doesn't know, by name, as read;
/// written after the others (`#[serde(flatten)]`). None takes one pointer.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct More(Option<Box<Map<String, Value>>>);

impl Serialize for More {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.collect_map(self.0.iter().flat_map(|fields| fields.iter()))
    }
}

impl<'de> Deserialize<'de> for More {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let fields = Map::deserialize(from)?;
        Ok(Self((!fields.is_empty()).then(|| Box::new(fields))))
    }
}

impl More {
    pub fn is_empty(&self) -> bool {
        self.0.is_none()
    }

    /// Take in another device's: a field only one has is kept; of two values
    /// of one field, the one with the later stamp, else the greater as text.
    /// The same whatever order devices meet in, and however often.
    pub fn merge(&mut self, other: Self) {
        for (name, theirs) in other.0.into_iter().flat_map(|fields| *fields) {
            let mine = self.0.get_or_insert_default();
            let later = mine
                .get(&name)
                .is_none_or(|mine| by_stamp_then_text(&theirs, mine) == Ordering::Greater);
            if later {
                mine.insert(name, theirs);
            }
        }
    }

    /// Take, of `older`'s, the fields these lack.
    fn keep_from(&mut self, older: &Self) {
        for (name, value) in older.0.iter().flat_map(|fields| fields.iter()) {
            self.0
                .get_or_insert_default()
                .entry(name.as_str())
                .or_insert_with(|| value.clone());
        }
    }
}

/// `a` against `b`, two values of a field this build doesn't know: by the
/// stamp each holds as `at`, or is, as the shared state's changes do; then,
/// or without one, by their JSON, so that every device picks the same.
fn by_stamp_then_text(a: &Value, b: &Value) -> Ordering {
    fn stamp(value: &Value) -> Option<(u64, &str)> {
        let stamp = value.get("at").filter(|at| at.is_object()).unwrap_or(value);
        Some((stamp.get("at")?.as_u64()?, stamp.get("device")?.as_str()?))
    }
    stamp(a)
        .cmp(&stamp(b))
        .then_with(|| a.to_string().cmp(&b.to_string()))
}

/// An [`ItemId`] as kept, its service perhaps one this build doesn't know.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KeptId {
    provider: Open<ProviderKind>,
    id: String,
    #[serde(flatten)]
    more: More,
}

impl KeptId {
    /// The id, if this build knows its service.
    pub fn id(&self) -> Option<ItemId> {
        Some(ItemId::new(*self.provider.known()?, self.id.clone()))
    }
}

impl From<ItemId> for KeptId {
    fn from(id: ItemId) -> Self {
        Self {
            provider: Open::Known(id.provider),
            id: id.id,
            more: More::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct KeptArtwork {
    url_template: String,
    background: Option<u32>,
    #[serde(flatten)]
    more: More,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct KeptQuality {
    codec: Open<Codec>,
    sample_rate: Option<u32>,
    bit_depth: Option<u8>,
    bitrate_kbps: Option<u32>,
    #[serde(flatten)]
    more: More,
}

/// A [`Track`] as kept: in the history, the playlists, the last session, the
/// downloads.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KeptTrack {
    id: KeptId,
    title: String,
    artists: Vec<String>,
    album: Option<String>,
    album_id: Option<KeptId>,
    duration: Option<Duration>,
    track_number: Option<u32>,
    disc_number: Option<u32>,
    artwork: Option<KeptArtwork>,
    explicit: bool,
    quality: Option<KeptQuality>,
    in_library: bool,
    library_id: Option<KeptId>,
    #[serde(flatten)]
    more: More,
}

impl From<Track> for KeptTrack {
    fn from(track: Track) -> Self {
        Self {
            id: track.id.into(),
            title: track.title,
            artists: track.artists,
            album: track.album,
            album_id: track.album_id.map(Into::into),
            duration: track.duration,
            track_number: track.track_number,
            disc_number: track.disc_number,
            artwork: track.artwork.map(|a| KeptArtwork {
                url_template: a.url_template,
                background: a.background,
                more: More::default(),
            }),
            explicit: track.explicit,
            quality: track.quality.map(|q| KeptQuality {
                codec: Open::Known(q.codec),
                sample_rate: q.sample_rate,
                bit_depth: q.bit_depth,
                bitrate_kbps: q.bitrate_kbps,
                more: More::default(),
            }),
            in_library: track.in_library,
            library_id: track.library_id.map(Into::into),
            more: More::default(),
        }
    }
}

impl KeptTrack {
    /// `track` as kept, with what `older`, a row of the same song, holds
    /// that this build doesn't know: a song played again by an older build
    /// loses nothing a newer one said of it.
    pub fn keeping(track: Track, older: Option<&Self>) -> Self {
        let Some(older) = older.filter(|older| older.id.id().as_ref() == Some(&track.id)) else {
            return track.into();
        };
        if older.track().as_ref() == Some(&track) {
            return older.clone();
        }
        let mut row = Self::from(track);
        row.more.keep_from(&older.more);
        row.id.more.keep_from(&older.id.more);
        // An id of a service not known was not shown: its absence says nothing.
        for (id, older) in [
            (&mut row.album_id, &older.album_id),
            (&mut row.library_id, &older.library_id),
        ] {
            if id.is_none() && older.as_ref().is_some_and(|older| older.id().is_none()) {
                id.clone_from(older);
            }
        }
        if let (Some(artwork), Some(older)) = (&mut row.artwork, &older.artwork) {
            artwork.more.keep_from(&older.more);
        }
        if let (Some(quality), Some(older)) = (&mut row.quality, &older.quality) {
            quality.more.keep_from(&older.more);
            if quality.codec.known() == Some(&codec(&older.codec)) {
                quality.codec = older.codec.clone();
            }
        }
        row
    }

    /// The song as the apps show it; `None` when its service isn't one this
    /// build knows. Another value it doesn't know is left out, but for the
    /// codec's name, shown as it is.
    pub fn track(&self) -> Option<Track> {
        let id = |id: &Option<KeptId>| id.as_ref().and_then(KeptId::id);
        Some(Track {
            id: self.id.id()?,
            title: self.title.clone(),
            artists: self.artists.clone(),
            album: self.album.clone(),
            album_id: id(&self.album_id),
            duration: self.duration,
            track_number: self.track_number,
            disc_number: self.disc_number,
            artwork: self.artwork.as_ref().map(|a| Artwork {
                url_template: a.url_template.clone(),
                background: a.background,
            }),
            explicit: self.explicit,
            quality: self.quality.as_ref().map(|q| AudioQuality {
                codec: codec(&q.codec),
                sample_rate: q.sample_rate,
                bit_depth: q.bit_depth,
                bitrate_kbps: q.bitrate_kbps,
            }),
            in_library: self.in_library,
            library_id: id(&self.library_id),
        })
    }

    /// Whether [`KeptTrack::track`] gives a song.
    pub fn is_shown(&self) -> bool {
        self.id.provider.known().is_some()
    }

    /// Whether [`KeptTrack::track`], made a row again, would lose something
    /// of this one.
    pub fn holds_unknown(&self) -> bool {
        let in_id = |id: &KeptId| !id.more.is_empty() || id.provider.known().is_none();
        !self.more.is_empty()
            || in_id(&self.id)
            || self.album_id.as_ref().is_some_and(in_id)
            || self.library_id.as_ref().is_some_and(in_id)
            || self.artwork.as_ref().is_some_and(|a| !a.more.is_empty())
            || self
                .quality
                .as_ref()
                .is_some_and(|q| !q.more.is_empty() || q.codec.known().is_none())
    }
}

/// `kept`, or a codec this build doesn't know as [`Codec::Other`], by the
/// name it is kept under.
fn codec(kept: &Open<Codec>) -> Codec {
    match kept {
        Open::Known(codec) => codec.clone(),
        Open::Unknown(value) => Codec::Other(match &**value {
            Value::String(name) => name.clone(),
            Value::Object(named) => named.keys().next().cloned().unwrap_or_default(),
            _ => String::new(),
        }),
    }
}

/// A [`Handoff`] as kept: where the music last stopped.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KeptSession {
    tracks: Vec<KeptTrack>,
    order: Vec<u32>,
    at: u32,
    shuffle: bool,
    repeat: Open<Repeat>,
    position_ms: u64,
    playing: bool,
    station: Option<KeptId>,
    #[serde(flatten)]
    more: More,
}

impl KeptSession {
    /// `session` as kept, each of its songs as `row` keeps it.
    pub fn of(session: Handoff, row: impl FnMut(Track) -> KeptTrack) -> Self {
        Self {
            tracks: session.tracks.into_iter().map(row).collect(),
            order: session.order,
            at: session.at,
            shuffle: session.shuffle,
            repeat: Open::Known(session.repeat),
            position_ms: session.position_ms,
            playing: session.playing,
            station: session.station.map(Into::into),
            more: More::default(),
        }
    }

    /// The session to take up; `None` when this build can't play all of it:
    /// a song or its station of a service it doesn't know. A way to repeat
    /// it doesn't know is off.
    pub fn handoff(&self) -> Option<Handoff> {
        let tracks: Option<Vec<Track>> = self.tracks.iter().map(KeptTrack::track).collect();
        let station = match &self.station {
            Some(station) => Some(station.id()?),
            None => None,
        };
        Some(Handoff {
            tracks: tracks?,
            order: self.order.clone(),
            at: self.at,
            shuffle: self.shuffle,
            repeat: self.repeat.known().copied().unwrap_or_default(),
            position_ms: self.position_ms,
            playing: self.playing,
            station,
        })
    }

    /// The row of the song of `id` in its queue.
    pub fn row(&self, id: &ItemId) -> Option<&KeptTrack> {
        self.tracks
            .iter()
            .find(|row| row.id.id == id.id && row.id.provider.known() == Some(&id.provider))
    }
}
