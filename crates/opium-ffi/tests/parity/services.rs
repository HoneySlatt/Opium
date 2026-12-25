//! The services the scenarios run over.

pub use fake_services::accounts::*;
use fake_services::{AppleMusic, Library, Navidrome, SoundCloud};

use crate::app::Service;

pub const APPLE: Service = Service::AppleMusic;
pub const SOUNDCLOUD: Service = Service::SoundCloud;
pub const NAVIDROME: Service = Service::Navidrome;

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
