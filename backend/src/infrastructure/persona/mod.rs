//! OpenAI-compatible extraction/embeddings and atomic dual-vector persistence adapters.
use crate::domain::error::{AppError, ErrorKind};
use std::env;

mod ai_provider;
pub mod local;
mod store;

pub use ai_provider::ProviderPersonaAI;
pub use store::PersonaStore;

pub(super) const DIM: usize = 1536;

pub(super) fn unavailable(message: &str) -> AppError {
    AppError(ErrorKind::Unavailable, message.into())
}

#[allow(dead_code)]
pub(super) fn invalid(message: &str) -> AppError {
    AppError(ErrorKind::Invalid, message.into())
}

pub(super) fn setting(name: &str) -> Option<String> {
    env::var(name).ok().filter(|v| !v.trim().is_empty())
}

pub(super) fn validate_vector(vector: &[f32], dim: usize) -> Result<(), AppError> {
    if vector.len() != dim
        || vector.iter().any(|v| !v.is_finite())
        || vector.iter().map(|v| v * v).sum::<f32>() <= 0.0
    {
        Err(unavailable(&format!(
            "Embedding must be a finite nonzero {dim}-dimensional vector"
        )))
    } else {
        Ok(())
    }
}
