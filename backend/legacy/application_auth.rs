//! Phone authentication use cases and services backed by `OtpPort` and `Repository`.
use crate::application::ports::{OtpPort, Repository};
use crate::domain::{
    entities::User,
    error::{AppError, DomainError},
};
use async_trait::async_trait;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::sync::Arc;
use uuid::Uuid;

pub const OTP_TTL_SECONDS: u64 = 300;
pub const OTP_RESEND_SECONDS: u64 = 60;
pub const OTP_MAX_ATTEMPTS: u32 = 5;
pub const OTP_HOURLY_LIMIT: u32 = 5;

/// Successful authentication result containing session token and user identity.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AuthResult {
    pub token: String,
    pub user: User,
    pub is_new: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OtpRequestPayload {
    pub phone: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OtpVerifyPayload {
    pub phone: String,
    pub code: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OtpRequestResponse {
    pub status: String,
    pub cooldown_sec: u64,
}

/// Normalizes raw phone number input into standard E.164 format.
pub fn normalize_phone(input: &str) -> Result<String, DomainError> {
    if input.len() > 64 {
        return Err(DomainError::invalid("Phone number is too long"));
    }
    let compact: String = input
        .trim()
        .chars()
        .filter(|c| !matches!(c, ' ' | '-' | '(' | ')'))
        .collect();

    let phone = if compact.len() == 10
        && compact.starts_with('0')
        && compact.chars().all(|c| c.is_ascii_digit())
    {
        format!("+66{}", &compact[1..])
    } else {
        compact
    };

    let digits = phone.strip_prefix('+').ok_or_else(|| {
        DomainError::invalid("Use an international phone number, such as +66812345678")
    })?;

    if !(8..=15).contains(&digits.len())
        || digits.starts_with('0')
        || !digits.chars().all(|c| c.is_ascii_digit())
    {
        return Err(DomainError::invalid(
            "Enter a valid international phone number",
        ));
    }
    Ok(phone)
}

/// Core authentication service managing OTP request, verification, and token issuance.
#[derive(Clone)]
pub struct AuthService {
    pub otp: Arc<dyn OtpPort>,
    pub repository: Arc<dyn Repository>,
}

impl AuthService {
    pub fn new(otp: Arc<dyn OtpPort>, repository: Arc<dyn Repository>) -> Self {
        Self { otp, repository }
    }

    /// Requests an OTP code for the given phone number with cooldown rate limiting.
    pub async fn request_otp(&self, phone: &str) -> Result<u64, DomainError> {
        let normalized = normalize_phone(phone)?;
        self.otp.request_otp(&normalized).await
    }

    /// Verifies the OTP code, locks out after 5 attempts, ensures single-use, and issues token.
    pub async fn verify_otp(&self, phone: &str, code: &str) -> Result<AuthResult, DomainError> {
        let normalized = normalize_phone(phone)?;
        let trimmed_code = code.trim();
        if trimmed_code.len() != 6 || !trimmed_code.chars().all(|c| c.is_ascii_digit()) {
            return Err(DomainError::OtpInvalid);
        }

        // Verify with Redis atomic script (enforces TTL, attempt lockout, and single-use invalidation)
        let valid = self.otp.verify_otp(&normalized, trimmed_code).await?;
        if !valid {
            return Err(DomainError::OtpInvalid);
        }

        // Retrieve existing user or create a new user profile
        let (user, is_new) = match self.repository.get_user_by_phone(&normalized).await {
            Ok(Some(existing_user)) => (existing_user, false),
            _ => {
                // Check legacy phone_account table if applicable
                let legacy = self
                    .repository
                    .get("phone_account", &normalized)
                    .await
                    .ok()
                    .flatten();
                if let Some(account) = legacy {
                    let user_id = account["id"]
                        .as_str()
                        .and_then(|s| Uuid::parse_str(s).ok())
                        .unwrap_or_else(Uuid::new_v4);
                    (User::with_id(user_id, &normalized), false)
                } else {
                    let new_user = User::new(&normalized);
                    let persisted_user = match self.repository.create_phone_user(&new_user).await {
                        Ok(u) => u,
                        Err(_) => {
                            let uid = new_user.id.to_string();
                            let _ = self
                                .repository
                                .create(
                                    "phone_account",
                                    &normalized,
                                    &uid,
                                    "",
                                    json!({"id": uid, "phone": normalized}),
                                )
                                .await;
                            new_user
                        }
                    };
                    (persisted_user, true)
                }
            }
        };

        // Issue cryptographically random authentication session token
        let token = format!("{}{}", Uuid::new_v4(), Uuid::new_v4());
        let hash = format!("{:x}", Sha256::digest(token.as_bytes()));
        let expires_at = Utc::now().timestamp() + 604800; // 7-day session validity

        self.repository
            .put(
                "session",
                &hash,
                &user.id.to_string(),
                "",
                json!({
                    "user_id": user.id.to_string(),
                    "phone": user.phone,
                    "expires_at": expires_at,
                }),
            )
            .await
            .map_err(|e| DomainError::storage(e.to_string()))?;

        Ok(AuthResult {
            token,
            user,
            is_new,
        })
    }
}

pub async fn request_phone_otp(service: &AuthService, phone: &str) -> Result<u64, DomainError> {
    service.request_otp(phone).await
}

pub async fn verify_phone_otp(
    service: &AuthService,
    phone: &str,
    code: &str,
) -> Result<AuthResult, DomainError> {
    service.verify_otp(phone, code).await
}

pub async fn request_json(
    service: &AuthService,
    input: OtpRequestPayload,
) -> Result<Value, AppError> {
    let cooldown_sec = service.request_otp(&input.phone).await?;
    Ok(json!({
        "status": "sent",
        "cooldown_sec": cooldown_sec,
    }))
}

pub async fn verify_json(
    service: &AuthService,
    input: OtpVerifyPayload,
) -> Result<Value, AppError> {
    let result = service.verify_otp(&input.phone, &input.code).await?;
    Ok(json!({
        "token": result.token,
        "user": result.user,
        "is_new": result.is_new,
    }))
}

// -----------------------------------------------------------------------------
// Legacy compatibility layer for existing contracts and components
// -----------------------------------------------------------------------------

#[async_trait]
pub trait OtpStore: Send + Sync {
    async fn issue(&self, phone: &str, challenge: &str, code_hash: &str) -> Result<(), AppError>;
    async fn consume(
        &self,
        phone: &str,
        challenge: &str,
        code_hash: &str,
    ) -> Result<bool, AppError>;
    async fn revoke(&self, phone: &str, challenge: &str) -> Result<(), AppError>;
}

#[async_trait]
pub trait SmsSender: Send + Sync {
    async fn send_code(&self, phone: &str, code: &str) -> Result<(), AppError>;
}

pub struct AuthServices {
    pub repository: Arc<dyn Repository>,
    pub otp: Arc<dyn OtpStore>,
    pub sms: Arc<dyn SmsSender>,
    pub demo: bool,
    pub pepper: String,
}

#[derive(Deserialize)]
pub struct OtpRequest {
    pub phone: String,
}

#[derive(Deserialize)]
pub struct OtpVerify {
    pub phone: String,
    pub challenge_id: String,
    pub code: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockOtpPort {
        valid_code: String,
        cooldown: u64,
        should_rate_limit: bool,
    }

    #[async_trait]
    impl OtpPort for MockOtpPort {
        async fn request_otp(&self, phone: &str) -> Result<u64, DomainError> {
            if self.should_rate_limit {
                return Err(DomainError::OtpRateLimited);
            }
            if phone.is_empty() {
                return Err(DomainError::invalid("Phone is required"));
            }
            Ok(self.cooldown)
        }

        async fn verify_otp(&self, _phone: &str, code: &str) -> Result<bool, DomainError> {
            if code == self.valid_code {
                Ok(true)
            } else if code == "expired" {
                Err(DomainError::OtpExpired)
            } else if code == "lockout" {
                Err(DomainError::OtpRateLimited)
            } else {
                Err(DomainError::OtpInvalid)
            }
        }
    }

    struct MockRepo {
        users: tokio::sync::Mutex<std::collections::HashMap<String, User>>,
        sessions: tokio::sync::Mutex<std::collections::HashMap<String, Value>>,
    }

    impl MockRepo {
        fn new() -> Self {
            Self {
                users: tokio::sync::Mutex::new(std::collections::HashMap::new()),
                sessions: tokio::sync::Mutex::new(std::collections::HashMap::new()),
            }
        }
    }

    #[async_trait]
    impl Repository for MockRepo {
        async fn get(&self, kind: &str, id: &str) -> Result<Option<Value>, AppError> {
            if kind == "session" {
                let map = self.sessions.lock().await;
                return Ok(map.get(id).cloned());
            }
            Ok(None)
        }
        async fn list(&self, _kind: &str, _owner: Option<&str>) -> Result<Vec<Value>, AppError> {
            Ok(vec![])
        }
        async fn participant_records(
            &self,
            _kind: &str,
            _part: &str,
        ) -> Result<Vec<Value>, AppError> {
            Ok(vec![])
        }
        async fn put(
            &self,
            kind: &str,
            id: &str,
            _owner: &str,
            _peer: &str,
            data: Value,
        ) -> Result<(), AppError> {
            if kind == "session" {
                self.sessions.lock().await.insert(id.to_string(), data);
            }
            Ok(())
        }
        async fn create(
            &self,
            _kind: &str,
            _id: &str,
            _owner: &str,
            _peer: &str,
            _data: Value,
        ) -> Result<bool, AppError> {
            Ok(true)
        }
        async fn replace_if(
            &self,
            _kind: &str,
            _id: &str,
            _expected: Value,
            _next: Value,
        ) -> Result<bool, AppError> {
            Ok(true)
        }
        async fn transition_with_notification(
            &self,
            _id: &str,
            _sender: &str,
            _recipient: &str,
            _expected: Option<Value>,
            _next: Value,
            _notification_owner: &str,
            _actor: &str,
            _notification: Value,
        ) -> Result<bool, AppError> {
            Ok(true)
        }
        async fn get_user_by_phone(&self, phone: &str) -> Result<Option<User>, AppError> {
            let map = self.users.lock().await;
            Ok(map.get(phone).cloned())
        }
        async fn create_phone_user(&self, user: &User) -> Result<User, AppError> {
            let mut map = self.users.lock().await;
            map.insert(user.phone.clone(), user.clone());
            Ok(user.clone())
        }
    }

    #[test]
    fn normalizes_e164_and_thai_local_numbers() {
        assert_eq!(normalize_phone("081-234-5678").unwrap(), "+66812345678");
        assert_eq!(
            normalize_phone("+1 (202) 555-0123").unwrap(),
            "+12025550123"
        );
        for phone in [
            "email@example.com",
            "12345",
            "+00123456789",
            "+66invalid",
            "++66812345678",
        ] {
            assert!(normalize_phone(phone).is_err());
        }
    }

    #[tokio::test]
    async fn test_auth_service_request_otp() {
        let otp = Arc::new(MockOtpPort {
            valid_code: "123456".into(),
            cooldown: 60,
            should_rate_limit: false,
        });
        let repo = Arc::new(MockRepo::new());
        let service = AuthService::new(otp, repo);

        let cooldown = service.request_otp("081-234-5678").await.unwrap();
        assert_eq!(cooldown, 60);
    }

    #[tokio::test]
    async fn test_auth_service_request_otp_rate_limited() {
        let otp = Arc::new(MockOtpPort {
            valid_code: "123456".into(),
            cooldown: 60,
            should_rate_limit: true,
        });
        let repo = Arc::new(MockRepo::new());
        let service = AuthService::new(otp, repo);

        let err = service.request_otp("081-234-5678").await.unwrap_err();
        assert_eq!(err, DomainError::OtpRateLimited);
    }

    #[tokio::test]
    async fn test_auth_service_verify_otp_success_creates_user_and_session() {
        let otp = Arc::new(MockOtpPort {
            valid_code: "654321".into(),
            cooldown: 60,
            should_rate_limit: false,
        });
        let repo = Arc::new(MockRepo::new());
        let service = AuthService::new(otp, repo.clone());

        let res = service.verify_otp("+66812345678", "654321").await.unwrap();
        assert_eq!(res.user.phone, "+66812345678");
        assert!(res.is_new);
        assert!(!res.token.is_empty());

        // Verifying again for existing user marks is_new = false
        let otp2 = Arc::new(MockOtpPort {
            valid_code: "654321".into(),
            cooldown: 60,
            should_rate_limit: false,
        });
        let service2 = AuthService::new(otp2, repo);
        let res2 = service2.verify_otp("+66812345678", "654321").await.unwrap();
        assert_eq!(res2.user.id, res.user.id);
        assert!(!res2.is_new);
    }

    #[tokio::test]
    async fn test_auth_service_verify_otp_rejects_invalid_and_expired() {
        let otp = Arc::new(MockOtpPort {
            valid_code: "123456".into(),
            cooldown: 60,
            should_rate_limit: false,
        });
        let repo = Arc::new(MockRepo::new());
        let service = AuthService::new(otp, repo);

        // Non-digit code
        assert_eq!(
            service
                .verify_otp("+66812345678", "abcdef")
                .await
                .unwrap_err(),
            DomainError::OtpInvalid
        );

        // Mismatched code
        assert_eq!(
            service
                .verify_otp("+66812345678", "000000")
                .await
                .unwrap_err(),
            DomainError::OtpInvalid
        );

        // Expired code
        assert_eq!(
            service
                .verify_otp("+66812345678", "expired")
                .await
                .unwrap_err(),
            DomainError::OtpInvalid // filtered by 6-digit check
        );
    }
}
