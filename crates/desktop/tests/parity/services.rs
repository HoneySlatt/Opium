//! The services the scenarios run over.

pub use fake_services::accounts::*;
use fake_services::{AppleMusic, Library, Navidrome, SoundCloud};

/// Apple Music, where Ana's account has `library`: what Opium reaches from now on.
pub fn apple(library: Library) -> AppleMusic {
    let service = AppleMusic::start("ana-token", library);
    apple_music::fake::reach(service.port());
    service
}

/// SoundCloud, likewise.
pub fn soundcloud(library: Library) -> SoundCloud {
    let service = SoundCloud::start("ana", library);
    soundcloud::fake::reach(service.port());
    service
}

/// Ana's Navidrome server, likewise.
pub fn navidrome(library: Library) -> Navidrome {
    Navidrome::start("ana", library)
}

/// A music file: a tenth of a second of 16-bit stereo sound, `seed` telling one from another. It has no
/// tags, so its name is its title.
pub fn a_wav(seed: u8) -> Vec<u8> {
    let sound = vec![seed; 4 * 4_410];
    let size = u32::try_from(sound.len()).expect("a short sound");
    let mut file = b"RIFF".to_vec();
    file.extend((36 + size).to_le_bytes());
    file.extend(b"WAVEfmt ");
    file.extend(16_u32.to_le_bytes());
    file.extend([1_u16, 2].map(u16::to_le_bytes).concat());
    file.extend([44_100_u32, 44_100 * 4].map(u32::to_le_bytes).concat());
    file.extend([4_u16, 16].map(u16::to_le_bytes).concat());
    file.extend(b"data");
    file.extend(size.to_le_bytes());
    file.extend(sound);
    file
}
