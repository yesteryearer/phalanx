//! A game of Phalanx in progress (spec 6.4): whose decision window is open, the hidden target choices
//! committed and then revealed together, what each side may see, undo in local test games, and the game
//! record. Every rule comes from `phalanx-core`; clocks arrive in milestone 3.
#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::todo,
    clippy::unimplemented,
    clippy::unreachable
)]

mod error;
mod ids;
mod session;
mod tree;
mod view;

pub use error::{ConfigError, SessionError};
pub use ids::Ids;
pub use session::{Config, Next, Played, Session, Stage, Update};
pub use tree::{Node, Tree, TreeError};
pub use view::{Seen, View, Viewer};
