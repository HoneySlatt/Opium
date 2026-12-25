//! Who has an account at the services in the scenarios of both apps, and their libraries: Ana, and Ben
//! who signs in after her. Every song and playlist of Ana's says so in its title, and no
//! song is both's.

use crate::{Library, song};

/// Ana's library on Apple Music: three songs, of two albums, and a playlist.
pub fn anas_apple() -> Library {
    Library::of([
        song(11, "Ana's Aria", "Alma", "Arias"),
        song(12, "Ana's Ballad", "Alma", "Arias"),
        song(13, "Ana's Coda", "Cato", "Codas"),
    ])
    .with_playlist(1, "Ana's Mornings", &[13, 11])
}

/// Ben's: nothing of Ana's.
pub fn bens_apple() -> Library {
    Library::of([song(21, "Ben's Beat", "Bo", "Beats")]).with_playlist(2, "Ben's Runs", &[21])
}

/// What Ana likes on SoundCloud.
pub fn anas_soundcloud() -> Library {
    Library::of([
        song(31, "Ana's Demo", "Dora", "Demos"),
        song(32, "Ana's Edit", "Dora", "Demos"),
        song(33, "Ana's Flip", "Finn", "Flips"),
    ])
    .with_playlist(3, "Ana's Mixtape", &[31, 33])
}

pub fn bens_soundcloud() -> Library {
    Library::of([song(41, "Ben's Groove", "Gil", "Grooves")])
}

/// What Ana's own server has.
pub fn anas_navidrome() -> Library {
    Library::of([
        song(51, "Ana's Hymn", "Hana", "Hymns"),
        song(52, "Ana's Idyll", "Iris", "Idylls"),
    ])
    .with_playlist(5, "Ana's Sundays", &[52, 51])
}

pub fn bens_navidrome() -> Library {
    Library::of([song(61, "Ben's Jam", "Jo", "Jams")])
}

/// Two "Moon" songs to search for, the first by its number `first`: one that every library made so has,
/// and `own`, this one's.
pub fn moons(first: u64, own: &str) -> Library {
    Library::of([
        song(first, "Moon Shared", "Mona", "Moons"),
        song(first + 1, own, "Mona", "Moons"),
    ])
}
