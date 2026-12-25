//! Where the requests go: to SoundCloud, as they are.

/// The address to send a request for `url` to: `url`.
pub(crate) fn at(url: &str) -> String {
    url.to_owned()
}

/// The client's settings, unchanged.
pub(crate) fn client(builder: reqwest::ClientBuilder) -> reqwest::ClientBuilder {
    builder
}
