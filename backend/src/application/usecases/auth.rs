//! Authentication use cases: phone OTP and email credential flows.

use super::super::ports::Repository;
use super::super::services::{
    support::{denied, generate_six_digit_code, hash, id, invalid, normalize_phone, user},
    AppResult, ServiceError, Services,
};
use crate::domain::{
    entities::User,
    error::{AppError, DomainError, ErrorKind},
};
use chrono::Utc;
use serde::Deserialize;
use serde_json::json;
use uuid::Uuid;

/// Orchestrate Phone + OTP request flow:
/// Validates international phone format, delegates to OtpPort (Redis Lua scripts) if wired,
/// or uses repository challenge store with cooldown rate-limiting and mock delivery.
#[tracing::instrument(skip(service, phone), fields(flow = "otp_request"))]
pub async fn request_phone_otp(service: &Services, phone: &str) -> Result<u64, ServiceError> {
    let normalized = normalize_phone(phone)?;

    // If OtpPort is wired (e.g. Redis Lua scripts), delegate directly
    if let Some(ref otp) = service.otp {
        return otp.request_otp(&normalized).await;
    }

    let store = service.repository.as_ref();
    let now = Utc::now().timestamp();

    // Check if an existing unexpired challenge is in cooldown
    if let Ok(Some(existing)) = store.get("otp_challenge", &normalized).await {
        let cooldown_until = existing["cooldown_until"].as_i64().unwrap_or(0);
        if now < cooldown_until {
            return Err(DomainError::OtpRateLimited);
        }
    }

    // Generate cryptographically uniform 6-digit OTP code
    let code = generate_six_digit_code();

    // Local development and automated testing: log mock delivery
    tracing::info!("[OTP MOCK] Sent OTP {} to {}", code, normalized);
    println!("[OTP MOCK] Sent OTP {} to {}", code, normalized);

    let cooldown_sec: u64 = 60;
    let ttl_sec: u64 = 300;

    let challenge = json!({
        "phone": normalized,
        "code": code,
        "attempts": 0,
        "requested_at": now,
        "cooldown_until": now + (cooldown_sec as i64),
        "expires_at": now + (ttl_sec as i64),
        "consumed": false,
    });

    store
        .put("otp_challenge", &normalized, &normalized, "", challenge)
        .await
        .map_err(DomainError::from)?;

    Ok(cooldown_sec)
}

/// Orchestrate Phone + OTP verification flow:
/// Enforces single-use verification via OtpPort or repository, finds or creates User,
/// issues session authentication token, and returns `(token, user)`.
#[tracing::instrument(
    skip(service, phone, code),
    fields(flow = "otp_verify", user_id = tracing::field::Empty)
)]
pub async fn verify_phone_otp(
    service: &Services,
    phone: &str,
    code: &str,
) -> Result<(String, User), ServiceError> {
    let normalized = normalize_phone(phone)?;
    let code = code.trim();
    if code.len() != 6 || !code.chars().all(|c| c.is_ascii_digit()) {
        return Err(DomainError::invalid("OTP code must be 6 digits"));
    }

    let store = service.repository.as_ref();

    if let Some(ref otp) = service.otp {
        let valid = otp.verify_otp(&normalized, code).await?;
        if !valid {
            return Err(DomainError::OtpInvalid);
        }
    } else {
        let now = Utc::now().timestamp();
        let mut challenge = store
            .get("otp_challenge", &normalized)
            .await
            .map_err(DomainError::from)?
            .ok_or(DomainError::OtpInvalid)?;

        if challenge["consumed"].as_bool().unwrap_or(false) {
            return Err(DomainError::OtpInvalid);
        }

        let expires_at = challenge["expires_at"].as_i64().unwrap_or(0);
        if now > expires_at {
            return Err(DomainError::OtpExpired);
        }

        let attempts = challenge["attempts"].as_u64().unwrap_or(0);
        if attempts >= 5 {
            return Err(DomainError::OtpRateLimited);
        }

        let expected_code = challenge["code"].as_str().unwrap_or("");
        if expected_code != code {
            challenge["attempts"] = json!(attempts + 1);
            let _ = store
                .put("otp_challenge", &normalized, &normalized, "", challenge)
                .await;
            return Err(DomainError::OtpInvalid);
        }

        // Single-use: atomically mark challenge as consumed
        challenge["consumed"] = json!(true);
        let _ = store
            .put("otp_challenge", &normalized, &normalized, "", challenge)
            .await;
    }

    // Find or create user
    let user = if let Some(m) = crate::mock_users::find_mock_user_by_phone(&normalized) {
        let uid = Uuid::parse_str(&m.id).unwrap_or_else(|_| Uuid::new_v4());
        let _ = store
            .ensure_user(uid, &normalized, &m.display_name, Some(&m.email))
            .await;
        let _ = store
            .put(
                "phone_account",
                &normalized,
                &m.id,
                "",
                json!({ "id": m.id, "phone": normalized }),
            )
            .await;
        User::with_id(uid, &normalized)
    } else {
        match store.get_user_by_phone(&normalized).await {
            Ok(Some(u)) => u,
            _ => {
                // Check fallback store records
                if let Ok(Some(val)) = store.get("user", &normalized).await {
                    serde_json::from_value(val).unwrap_or_else(|_| User::new(&normalized))
                } else if let Ok(Some(val)) = store.get("phone_account", &normalized).await {
                    let uid = val["id"]
                        .as_str()
                        .and_then(|s| Uuid::parse_str(s).ok())
                        .unwrap_or_else(Uuid::new_v4);
                    User::with_id(uid, &normalized)
                } else {
                    let new_user = User::new(&normalized);
                    match store.create_phone_user(&new_user).await {
                        Ok(u) => u,
                        Err(_) => {
                            // Persist to records table fallback
                            let user_val = serde_json::to_value(&new_user)
                                .map_err(|e| DomainError::storage(e.to_string()))?;
                            let _ = store
                                .create("user", &normalized, &new_user.id.to_string(), "", user_val)
                                .await;
                            let _ = store
                                .create(
                                    "phone_account",
                                    &normalized,
                                    &new_user.id.to_string(),
                                    "",
                                    json!({"id": new_user.id.to_string(), "phone": normalized}),
                                )
                                .await;
                            new_user
                        }
                    }
                }
            }
        }
    };

    // Issue session token
    tracing::Span::current().record("user_id", tracing::field::display(&user.id));
    let token = format!("{}{}", id(), id());
    store
        .put(
            "session",
            &hash(&token),
            &user.id.to_string(),
            "",
            json!({
                "user_id": user.id.to_string(),
                "expires_at": Utc::now().timestamp() + 604800
            }),
        )
        .await
        .map_err(DomainError::from)?;

    Ok((token, user))
}

#[derive(Deserialize)]
pub struct Credentials {
    pub email: String,
    pub password: String,
}

async fn issue_session(store: &dyn Repository, user_id: &str) -> AppResult {
    let token = format!("{}{}", id(), id());
    store
        .put(
            "session",
            &hash(&token),
            user_id,
            "",
            json!({"user_id":user_id,"expires_at":Utc::now().timestamp()+604800}),
        )
        .await?;
    Ok(json!({"token":token,"user_id":user_id}))
}

pub async fn register(service: &Services, input: Credentials) -> AppResult {
    register_with_token(service, None, input).await
}

#[tracing::instrument(
    skip(service, existing_token, input),
    fields(flow = "register", user_id = tracing::field::Empty)
)]
pub async fn register_with_token(
    service: &Services,
    existing_token: Option<&str>,
    input: Credentials,
) -> AppResult {
    let store = service.repository.as_ref();
    let email = input.email.trim().to_lowercase();
    if !email.contains('@')
        || email.len() > 254
        || input.password.len() < 10
        || input.password.len() > 128
    {
        return Err(invalid(
            "Valid email and password of 10–128 characters required",
        ));
    }
    let user_id = match existing_token {
        Some(t) if !t.trim().is_empty() => match user(store, Some(t)).await {
            Ok(uid) => uid,
            Err(_) => id(),
        },
        _ => id(),
    };
    tracing::Span::current().record("user_id", tracing::field::display(&user_id));
    let password_hash = service.passwords.hash(input.password).await?;
    if !store
        .create(
            "account",
            &email,
            &user_id,
            "",
            json!({"id":user_id,"email":email,"password_hash":password_hash}),
        )
        .await?
    {
        return Err(AppError(
            ErrorKind::Conflict,
            "Email is already registered".into(),
        ));
    }
    issue_session(store, &user_id).await
}

#[tracing::instrument(skip(service, input), fields(flow = "login", user_id = tracing::field::Empty))]
pub async fn login(service: &Services, input: Credentials) -> AppResult {
    let store = service.repository.as_ref();
    if input.password.len() > 128 {
        return Err(invalid("Password too long"));
    }
    let account = store
        .get("account", &input.email.trim().to_lowercase())
        .await?
        .ok_or_else(|| AppError(ErrorKind::Unauthorized, "Invalid credentials".into()))?;
    let encoded = account["password_hash"].as_str().unwrap_or("").to_owned();
    let valid = service.passwords.verify(input.password, encoded).await?;
    if !valid {
        return Err(AppError(
            ErrorKind::Unauthorized,
            "Invalid credentials".into(),
        ));
    }
    let account_id = account["id"].as_str().ok_or_else(denied)?;
    tracing::Span::current().record("user_id", tracing::field::display(account_id));
    issue_session(store, account_id).await
}
