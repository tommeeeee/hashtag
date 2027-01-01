//! Use-case layer: one module per business capability.
//!
//! Each use case composes the [`super::services::Services`] container and the ports in
//! `application::ports`. This layer knows the order of side effects (validation → store →
//! outbox → realtime fanout) but not which concrete adapter is installed. HTTP handlers
//! call these functions; they never contain domain flow themselves.

pub mod auth;
pub mod chart_interpretation;
pub mod match_history;
pub mod matching;
pub mod media;
pub mod notifications;
pub mod persona;
pub mod profile;
pub mod profile_details;
pub mod social;
