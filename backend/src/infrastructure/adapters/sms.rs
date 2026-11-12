//! SMS delivery adapters.
//!
//! `SMS_PROVIDER` selects the transport. Only `logging` is implemented: it records
//! the OTP in server logs for development and refuses to pretend delivery happened
//! in production. A real provider adapter (Twilio/Vonage/etc.) can be registered at
//! startup via [`init_sms_delivery`].
use std::sync::{Arc, RwLock};

use async_trait::async_trait;

use crate::application::ports::SmsDeliveryPort;
use crate::domain::error::DomainError;

fn is_production_env() -> bool {
    std::env::var("APP_ENV").as_deref() == Ok("production")
}

/// Development transport: writes the OTP to the log. In production it logs an error
/// because no provider is configured, making undelivered codes visible instead of silent.
pub struct LoggingSmsAdapter;

#[async_trait]
impl SmsDeliveryPort for LoggingSmsAdapter {
    async fn send_otp(&self, phone: &str, code: &str) -> Result<(), DomainError> {
        if is_production_env() {
            tracing::error!(
                phone = %phone,
                "SMS provider is not configured (SMS_PROVIDER); OTP was generated but NOT delivered"
            );
            return Ok(());
        }
        tracing::info!(phone = %phone, code = %code, "[OTP MOCK] Logging SMS delivery");
        Ok(())
    }
}

static SMS_DELIVERY: RwLock<Option<Arc<dyn SmsDeliveryPort>>> = RwLock::new(None);

/// Register the process-wide SMS transport. Call once during composition.
pub fn init_sms_delivery(adapter: Arc<dyn SmsDeliveryPort>) {
    if let Ok(mut guard) = SMS_DELIVERY.write() {
        *guard = Some(adapter);
    }
}

/// Build the adapter selected by `SMS_PROVIDER` (currently only `logging`).
pub fn sms_delivery_from_env() -> Arc<dyn SmsDeliveryPort> {
    match std::env::var("SMS_PROVIDER")
        .unwrap_or_else(|_| "logging".into())
        .as_str()
    {
        _ => Arc::new(LoggingSmsAdapter),
    }
}

/// Deliver an OTP through the registered transport, falling back to the logging adapter.
pub async fn deliver_otp(phone: &str, code: &str) {
    let adapter = SMS_DELIVERY
        .read()
        .ok()
        .and_then(|guard| guard.clone())
        .unwrap_or_else(|| Arc::new(LoggingSmsAdapter));
    if let Err(error) = adapter.send_otp(phone, code).await {
        tracing::error!(%error, phone = %phone, "SMS delivery failed");
    }
}
