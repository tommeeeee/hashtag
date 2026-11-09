//! Structured birth-chart reading returned by an interpretation provider.
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NatalChartInterpretation {
    pub sun_sign: String,
    pub moon_sign: String,
    pub rising_sign: String,
    pub venus_sign: String,
    pub mars_sign: String,
    pub dominant_element: String,
    pub compatible_signs: Vec<String>,
    pub compatible_elements: Vec<String>,
    pub summary_text: String,
}
