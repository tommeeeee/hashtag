use crate::domain::error::AppError;
use async_trait::async_trait;

/// Interprets a chart without exposing provider/HTTP details to use cases.
#[async_trait]
pub trait BirthChartInterpreter: Send + Sync {
    async fn interpret(
        &self,
        image: &str,
        birth_date: Option<&str>,
        file_name: Option<&str>,
    ) -> Result<crate::domain::birth_chart::NatalChartInterpretation, AppError>;
}
