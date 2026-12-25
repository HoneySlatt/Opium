//! What the host logs: one line per event worth knowing, naming its step.
//! Never a challenge's, a licence's or a sample's bytes. Logging never fails or panics the host, even
//! from a callback of the CDM's.

use std::fmt;

/// Says `what` went wrong.
pub(crate) fn line(what: fmt::Arguments<'_>) {
    tracing::warn!("{what}");
}

/// Says `what` happened as it should: once a run, or once a session.
pub(crate) fn note(what: fmt::Arguments<'_>) {
    tracing::info!("{what}");
}
