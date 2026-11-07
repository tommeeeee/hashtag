//! HTTP handlers grouped by capability. Each function is a thin boundary adapter.

pub(crate) mod auth;
pub(crate) mod match_history;
pub(crate) mod matching;
pub(crate) mod notifications;
pub(crate) mod persona;
pub(crate) mod profile;
pub(crate) mod social;
pub(crate) mod ws;

pub(crate) mod media;
