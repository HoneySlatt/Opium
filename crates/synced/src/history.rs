//! The songs played lately, on any of the devices: each song once, at its
//! last play.

use std::collections::BTreeMap;

use opium_core::kept::{KeptTrack, More};
use opium_core::model::{ItemId, Track};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::Stamp;
use crate::sift::Sift;

/// How many songs the history keeps, the latest played.
pub const KEPT: usize = 100;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct History {
    /// Each song's last play, by the song's id.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    played: BTreeMap<String, Play>,
    /// The history was cleared then: what was played until then is gone,
    /// on every device, however late they hear of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cleared: Option<Stamp>,
    #[serde(flatten)]
    more: More,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Play {
    at: Stamp,
    track: KeptTrack,
    #[serde(flatten)]
    more: More,
}

impl History {
    /// Take out of `sent`, a history as JSON, the plays that don't read.
    pub(crate) fn sift(sift: &mut Sift, sent: &mut Value) {
        sift.entries::<Play>(sent, "played", |_, _| {});
        sift.field::<Stamp>(sent, "cleared");
    }

    /// The song of `id`, kept as `track`, played `at`, as a change to send.
    pub(crate) fn play(id: &ItemId, track: KeptTrack, at: Stamp) -> Self {
        let play = Play {
            at,
            track,
            more: More::default(),
        };
        Self {
            played: BTreeMap::from([(id.to_string(), play)]),
            ..Self::default()
        }
    }

    /// Cleared `at`, as a change to send.
    pub(crate) fn clear(at: Stamp) -> Self {
        Self {
            cleared: Some(at),
            ..Self::default()
        }
    }

    /// The row of the song of `id`, and when it was played.
    pub(crate) fn row(&self, id: &ItemId) -> Option<(&Stamp, &KeptTrack)> {
        let play = self.played.get(&id.to_string())?;
        Some((&play.at, &play.track))
    }

    /// The songs, the last played first; those of a service this build
    /// doesn't know are kept, and not among them.
    pub fn tracks(&self) -> Vec<Track> {
        let mut plays: Vec<&Play> = self.played.values().collect();
        plays.sort_by(|a, b| b.at.cmp(&a.at));
        plays.into_iter().filter_map(|p| p.track.track()).collect()
    }

    /// The latest change it holds.
    pub(crate) fn newest(&self) -> Option<&Stamp> {
        self.played
            .values()
            .map(|p| &p.at)
            .chain(&self.cleared)
            .max()
    }

    /// Take `other`'s plays in: whether anything changed.
    pub(crate) fn merge(&mut self, other: History) -> bool {
        let before = self.clone();
        if other.cleared > self.cleared {
            self.cleared = other.cleared;
        }
        for (id, play) in other.played {
            match self.played.get_mut(&id) {
                Some(mine) if mine.at > play.at => {}
                // One play, as two devices have it.
                Some(mine) if mine.at == play.at => {
                    mine.track.merge_unknown(&play.track);
                    mine.more.merge(&play.more);
                }
                _ => {
                    self.played.insert(id, play);
                }
            }
        }
        self.more.merge(&other.more);
        self.settle();
        *self != before
    }

    /// Without what was cleared, and the latest [`KEPT`] only: the same
    /// whichever plays came in first.
    fn settle(&mut self) {
        if let Some(cleared) = &self.cleared {
            self.played.retain(|_, p| p.at > *cleared);
        }
        if self.played.len() > KEPT {
            let mut stamps: Vec<Stamp> = self.played.values().map(|p| p.at.clone()).collect();
            stamps.sort_unstable_by(|a, b| b.cmp(a));
            let oldest_kept = stamps[KEPT - 1].clone();
            self.played.retain(|_, p| p.at >= oldest_kept);
        }
    }
}
