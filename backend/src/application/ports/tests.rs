use super::*;
use crate::domain::error::DomainError;
use async_trait::async_trait;

struct MockOtpPort;
#[async_trait]
impl OtpPort for MockOtpPort {
    async fn request_otp(&self, phone: &str) -> Result<u64, DomainError> {
        if phone.is_empty() {
            return Err(DomainError::invalid("phone required"));
        }
        Ok(60)
    }
    async fn verify_otp(&self, _phone: &str, code: &str) -> Result<bool, DomainError> {
        if code == "123456" {
            Ok(true)
        } else {
            Err(DomainError::OtpInvalid)
        }
    }
}

struct MockEventBus;
#[async_trait]
impl EventBusPort for MockEventBus {
    async fn publish(&self, _topic: &str, _key: &str, _payload: &[u8]) -> Result<(), DomainError> {
        Ok(())
    }
}

struct MockFanout;
#[async_trait]
impl RealtimeFanoutPort for MockFanout {
    async fn fanout(&self, _channel: &str, _message: &str) -> Result<(), DomainError> {
        Ok(())
    }
}

#[tokio::test]
async fn test_ports_contract() {
    let otp: Box<dyn OtpPort> = Box::new(MockOtpPort);
    assert_eq!(otp.request_otp("+66812345678").await.unwrap(), 60);
    assert!(otp.verify_otp("+66812345678", "123456").await.unwrap());
    assert!(otp.verify_otp("+66812345678", "000000").await.is_err());

    let bus: Box<dyn EventBusPort> = Box::new(MockEventBus);
    assert!(bus.publish("test.topic", "k", b"data").await.is_ok());

    let fanout: Box<dyn RealtimeFanoutPort> = Box::new(MockFanout);
    assert!(fanout.fanout("ch:1", "hello").await.is_ok());
}
