//! The Phalanx authority for the browser (spec 6.5; design-m2-m3 section 3): a game session behind a
//! message API. Requests arrive as numbers and notation; replies and events leave as JSON text, so the
//! crate needs no serialisation library.
#![deny(missing_docs)]
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::todo,
    clippy::unimplemented,
    clippy::unreachable
)]

mod authority;
mod json;
mod protocol;

pub use authority::{Authority, Out, Refusal};
