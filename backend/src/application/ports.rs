//! Dependency inversion boundary: use cases know these contracts, never adapters.
//!
//! Contracts are grouped by capability; the re-exports preserve the original
//! `application::ports::*` import path.

pub mod auth;
pub mod cache;
pub mod events;
pub mod matching;
pub mod media;
pub mod persistence;
pub mod providers;

pub use auth::*;
pub use cache::*;
pub use events::*;
pub use matching::*;
pub use media::*;
pub use persistence::*;
pub use providers::*;

#[cfg(test)]
mod tests;
