//! The greeting: what each device says first on a connection, in clear,
//! before anything proves who it is
//! ([ADR-0090](../../../docs/adr/0090-connects-versions.md)).
//!
//! It settles which version of Opium Connect the two speak. Its shape never
//! changes but by fields added, so that any two builds read each other's.
//! What comes after is bound to both greetings by [`bound`]: one changed on
//! the way, or one of another connection said again, makes it fail.

use std::io;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::store::{KeptDevice, random};
use crate::{Device, failed};

/// The versions this build speaks. The oldest goes up a year after the
/// first release that speaks the one after it, no sooner; at once for a flaw
/// in its security.
pub(crate) const SPOKEN: Versions = Versions {
    oldest: 2,
    latest: 2,
};

/// The versions of Opium Connect a build speaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Versions {
    pub(crate) oldest: u32,
    pub(crate) latest: u32,
}

impl Versions {
    /// The version two devices speak: the latest both know, if neither
    /// refuses it as too old.
    pub(crate) fn common(self, other: Self) -> Option<u32> {
        let common = self.latest.min(other.latest);
        (common >= self.oldest && common >= other.oldest).then_some(common)
    }
}

/// What a connection is for, as the device making it says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum For {
    Talking,
    /// The time the pairing would have on this device: see
    /// `Store::next_time`.
    Pairing(u64),
    /// Borrowing a song: see `lend`.
    Borrowing,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct Hello {
    /// The latest version it speaks.
    version: u32,
    /// The oldest it speaks; version 1 didn't say, and spoke one only.
    #[serde(default)]
    oldest: Option<u32>,
    /// Random, for no two connections to be bound to the same greetings.
    #[serde(default)]
    nonce: String,
    pub(crate) device: KeptDevice,
    pub(crate) pair: bool,
    #[serde(default)]
    pub(crate) borrow: bool,
    /// See [`For::Pairing`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) time: Option<u64>,
}

impl Hello {
    pub(crate) fn new(device: Device, speaks: Versions, is_for: For) -> Self {
        Self {
            version: speaks.latest,
            oldest: Some(speaks.oldest),
            nonce: hex::encode(random::<16>()),
            device: device.into(),
            pair: matches!(is_for, For::Pairing(_)),
            borrow: is_for == For::Borrowing,
            time: match is_for {
                For::Pairing(time) => Some(time),
                For::Talking | For::Borrowing => None,
            },
        }
    }

    pub(crate) fn speaks(&self) -> Versions {
        Versions {
            oldest: self.oldest.unwrap_or(self.version),
            latest: self.version,
        }
    }

    /// The bytes to send, which are what [`bound`] takes.
    pub(crate) fn bytes(&self) -> io::Result<Vec<u8>> {
        serde_json::to_vec(self).map_err(io::Error::other)
    }

    pub(crate) fn read(bytes: &[u8]) -> io::Result<Self> {
        serde_json::from_slice(bytes).map_err(|_| failed("not an Opium"))
    }
}

/// What binds a connection to its two greetings, as sent and as received:
/// the bytes of the device that made it, then those of the one it reached.
pub(crate) fn bound(made: &[u8], reached: &[u8]) -> Vec<u8> {
    let mut hash = Sha256::new();
    for greeting in [made, reached] {
        hash.update((greeting.len() as u64).to_be_bytes());
        hash.update(greeting);
    }
    let mut bound = b"opium-connect greetings ".to_vec();
    bound.extend_from_slice(&hash.finalize());
    bound
}

/// Which of two devices is to be updated, in words: `None` when both speak
/// the same latest version.
pub(crate) fn behind(ours: Versions, theirs: Versions, name: &str) -> Option<String> {
    let apart = ours.common(theirs).is_none();
    let until = if apart {
        ": they can't talk until then"
    } else {
        ""
    };
    match ours.latest.cmp(&theirs.latest) {
        std::cmp::Ordering::Less => {
            Some(format!("{name} has a newer Opium: update this one{until}"))
        }
        std::cmp::Ordering::Greater => {
            Some(format!("{name} has an older Opium: update it there{until}"))
        }
        std::cmp::Ordering::Equal => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DeviceKind;

    fn speaks(oldest: u32, latest: u32) -> Versions {
        Versions { oldest, latest }
    }

    #[test]
    fn two_devices_speak_the_latest_version_both_accept() {
        for (a, b, common) in [
            (speaks(2, 2), speaks(2, 2), Some(2)),
            (speaks(2, 2), speaks(2, 3), Some(2)),
            (speaks(2, 4), speaks(3, 5), Some(4)),
            (speaks(2, 2), speaks(3, 4), None),
            (speaks(2, 2), speaks(1, 1), None),
        ] {
            assert_eq!(a.common(b), common);
            assert_eq!(b.common(a), common);
        }
    }

    #[test]
    fn the_device_behind_is_the_one_to_update() {
        let (old, new) = (speaks(2, 2), speaks(2, 3));
        assert_eq!(behind(new, new, "Phone"), None);
        assert!(behind(old, new, "Phone").unwrap().contains("this one"));
        assert!(behind(new, old, "Phone").unwrap().ends_with("there"));
        let apart = behind(speaks(3, 3), old, "Phone").unwrap();
        assert!(apart.contains("can't talk"));
    }

    /// The greeting of the builds before versions were settled, and one of a later build, both read.
    #[test]
    fn a_greeting_of_another_time_is_read() {
        let first = br#"{"version":1,"device":{"id":"aa","name":"P","kind":"Phone"},"pair":false}"#;
        assert_eq!(Hello::read(first).unwrap().speaks(), speaks(1, 1));
        let later = br#"{"version":9,"oldest":7,"nonce":"00","mood":[1],"pair":true,"borrow":false,
            "device":{"id":"aa","name":"P","kind":"Watch","strap":"red"}}"#;
        let later = Hello::read(later).unwrap();
        assert_eq!(later.speaks(), speaks(7, 9));
        assert_eq!(later.device.device().id, "aa");
        assert!(Hello::read(b"GET / HTTP/1.1").is_err());
    }

    #[test]
    fn no_two_connections_are_bound_alike() {
        let me = || Device {
            id: "aa".into(),
            name: "P".into(),
            kind: DeviceKind::Phone,
        };
        let hello = || Hello::new(me(), SPOKEN, For::Talking).bytes().unwrap();
        let (a, b) = (hello(), hello());
        assert_ne!(a, b, "a greeting said again is another");
        assert_eq!(bound(&a, &b), bound(&a, &b));
        assert_ne!(bound(&a, &b), bound(&b, &a), "who made it counts");
        // The same bytes cut elsewhere are other greetings.
        assert_ne!(bound(b"ab", b"c"), bound(b"a", b"bc"));
    }

    /// Two builds that differ here never meet. The hash is computed apart, with Python's `hashlib`.
    #[test]
    fn what_binds_a_connection_never_changes() {
        let bound = bound(b"made", b"reached");
        let (tag, hash) = bound.split_at(24);
        assert_eq!(tag, b"opium-connect greetings ");
        assert_eq!(
            hex::encode(hash),
            "19299a921a0c074360a671071624ac5b01544e6028c0ba4beee307c164ab5283"
        );
    }
}
