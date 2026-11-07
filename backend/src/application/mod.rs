//! Application layer.
//!
//! Layering (dependencies point inward):
//! - [`ports`] — dependency-inversion contracts implemented by `infrastructure`.
//! - [`services`] — service layer: the `Services` container and shared primitives.
//! - [`usecases`] — use-case layer: one module per business capability.
//!
//! `presentation::http` calls use cases; `composition` wires concrete adapters.

pub mod ports;
pub mod query_planner;
pub mod services;
pub mod usecases;

#[cfg(test)]
mod tests;
