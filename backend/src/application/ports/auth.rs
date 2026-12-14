use crate::domain::error::{AppError, DomainError};
use async_trait::async_trait;

/// Port for Phone + OTP authentication backed by Redis atomic Lua scripts.
#[async_trait]
pub trait OtpPort: Send + Sync {
    /// Requests an OTP code for the phone. Returns cooldown seconds before next request is permitted.
    async fn request_otp(&self, phone: &str) -> Result<u64, DomainError>;
    /// Verifies the OTP code for the phone. Returns true if valid and consumed.
    async fn verify_otp(&self, phone: &str, code: &str) -> Result<bool, DomainError>;
    /// Demo-mode only: last code issued by a mock transport. Never exposed in production.
    async fn last_mock_code(&self, _phone: &str) -> Option<String> {
        None
    }
}

/// Port for outbound SMS delivery (OTP codes, notifications).
#[async_trait]
pub trait SmsDeliveryPort: Send + Sync {
    /// Deliver an OTP code to the given phone number.
    async fn send_otp(&self, phone: &str, code: &str) -> Result<(), DomainError>;
}

#[async_trait]
pub trait Passwords: Send + Sync {
    async fn hash(&self, password: String) -> Result<String, AppError>;
    async fn verify(&self, password: String, encoded: String) -> Result<bool, AppError>;
}
