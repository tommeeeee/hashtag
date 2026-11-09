//! Multi-aspect RAG chunks and hard-filter metadata extraction.
mod decomposition;
mod metadata;
mod types;

pub use decomposition::*;
pub use metadata::*;
pub use types::*;

#[cfg(test)]
mod tests;
