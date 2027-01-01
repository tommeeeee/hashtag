//! Evidence-backed persona model, validation and reciprocal scoring.
mod conversion;
mod culture;
mod defaults;
mod identity;
mod model;
mod ontology;
mod preferences;
mod psychometrics;
mod scoring;
mod semantic;
mod validation;
mod values;

pub use culture::*;
pub use identity::*;
pub use model::*;
pub use ontology::*;
pub use preferences::*;
pub use psychometrics::*;
pub use scoring::*;
pub use semantic::*;
pub use validation::{
    contains_age, dual_layer_relatedness, lexically_grounded, normalize_value, ontology_path,
    promote_gender_requirement, scalar_supported, source_has, validate_persona,
    validate_persona_with_matcher, wu_palmer,
};
pub use values::*;

#[cfg(test)]
mod tests;
