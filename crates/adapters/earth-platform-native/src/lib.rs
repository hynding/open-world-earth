//! The platform adapter for desktop computers and servers.
//!
//! It finds out what the machine offers and provides [`PacedHost`], a frame
//! loop with no window for the dedicated server. It needs nothing beyond the
//! standard library.

mod paced_host;
mod probe;

pub use paced_host::PacedHost;
pub use probe::probe;
