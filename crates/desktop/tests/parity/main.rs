//! What Opium does today on the computer, from the window's side: the reference the port to the shared
//! layer is held to ([ADR-0094](../../../../docs/adr/0094-todays-behaviour-recorded-before-the-port.md)).
//!
//! Each test is a scenario, in the app's words, run over the fake services of `fake-services`, in a
//! process and folders of its own. `docs/parity.md` says what is recorded, and what is left out on
//! purpose.

mod app;
mod downloading;
mod leaving;
mod library;
mod playing;
mod searching;
mod services;
mod signing;
