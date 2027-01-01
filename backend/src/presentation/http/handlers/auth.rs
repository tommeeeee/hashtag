//! Auth/OTP HTTP handlers.

use super::super::{token, ApiResult, AppState, HttpError};
use crate::application::usecases::auth::{
    login as login_usecase, register_with_token, Credentials,
};
use crate::domain::error::{AppError, DomainError, ErrorKind};
use axum::{extract::State, http::HeaderMap, Json};
use chrono::Utc;
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use uuid::Uuid;

pub(crate) async fn register(
    State(service): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<Credentials>,
) -> ApiResult {
    Ok(Json(
        register_with_token(&service, token(&headers), input).await?,
    ))
}

pub(crate) async fn login(
    State(service): State<AppState>,
    Json(input): Json<Credentials>,
) -> ApiResult {
    Ok(Json(login_usecase(&service, input).await?))
}

pub(crate) fn is_mock_otp_allowed(phone: &str) -> bool {
    let is_prod = std::env::var("APP_ENV").as_deref() == Ok("production");
    let demo = std::env::var("DEMO_MODE").as_deref() == Ok("true");

    // In production, mock OTP bypass is NEVER allowed unless DEMO_MODE=true is explicitly set
    if is_prod && !demo {
        return false;
    }

    // Must be in non-production or DEMO_MODE=true AND must match an existing catalog mock user
    (demo || !is_prod) && crate::mock_users::find_mock_user_by_phone(phone).is_some()
}

pub(crate) fn should_expose_demo_code(phone: &str) -> bool {
    let is_prod = std::env::var("APP_ENV").as_deref() == Ok("production");
    let demo = std::env::var("DEMO_MODE").as_deref() == Ok("true");

    if is_prod && !demo {
        return false;
    }

    demo || (!is_prod && crate::mock_users::find_mock_user_by_phone(phone).is_some())
}

pub(crate) fn is_admin_authorized(headers: &HeaderMap) -> bool {
    let is_prod = std::env::var("APP_ENV").as_deref() == Ok("production");
    let configured_key = std::env::var("ADMIN_API_KEY")
        .ok()
        .filter(|k| !k.trim().is_empty());

    if let Some(expected_key) = configured_key {
        let provided_key = headers
            .get("x-admin-key")
            .and_then(|v| v.to_str().ok())
            .or_else(|| {
                headers
                    .get("authorization")
                    .and_then(|v| v.to_str().ok())
                    .and_then(|h| h.strip_prefix("Bearer "))
            });
        provided_key == Some(expected_key.as_str())
    } else {
        // When ADMIN_API_KEY is not set:
        // In production, forbid all unauthenticated administrative operations.
        // In development/test, allow for local migrations.
        !is_prod
    }
}

#[derive(Deserialize)]
pub struct OtpRequestInput {
    pub phone: String,
}

#[tracing::instrument(skip_all, fields(flow = "otp_request"))]
pub(crate) async fn otp_request(
    State(service): State<AppState>,
    Json(input): Json<OtpRequestInput>,
) -> ApiResult {
    let phone = validate_and_normalize_phone(&input.phone)?;
    let cooldown_sec: u64 = 60;
    let ttl_sec: u64 = 300;
    let now = Utc::now().timestamp();
    let mock_allowed = is_mock_otp_allowed(&phone);
    let expose_demo = should_expose_demo_code(&phone);

    // Shared atomic OTP port (Redis Lua when configured, in-memory otherwise).
    if let Some(otp) = &service.otp {
        let cooldown = match otp.request_otp(&phone).await {
            Ok(c) => c,
            Err(DomainError::OtpRateLimited) if mock_allowed => 0,
            Err(DomainError::OtpRateLimited) => {
                return Err(HttpError::App(AppError(
                    ErrorKind::Conflict,
                    "Please wait before requesting another OTP code".into(),
                )))
            }
            Err(other) => return Err(HttpError::App(AppError::from(other))),
        };
        let body = if expose_demo {
            let mock = otp.last_mock_code(&phone).await;
            json!({
                "status": "sent",
                "cooldown_sec": cooldown,
                "demo_code": mock.unwrap_or_else(|| "123456".to_string())
            })
        } else {
            json!({
                "status": "sent",
                "cooldown_sec": cooldown
            })
        };
        return Ok(Json(body));
    }

    // Store-backed fallback when no OTP port is wired (offline tests).
    let issued_code = {
        let store = service.repository.as_ref();
        if !mock_allowed {
            if let Some(existing) = store.get("otp_cooldown", &phone).await? {
                let expires_at = existing["expires_at"].as_i64().unwrap_or(0);
                if expires_at > now {
                    return Err(AppError(
                        ErrorKind::Conflict,
                        "Please wait before requesting another OTP code".into(),
                    )
                    .into());
                }
            }
        }

        let mut hourly_requests = 1;
        if let Some(existing_hour) = store.get("otp_hourly", &phone).await? {
            let reset_at = existing_hour["reset_at"].as_i64().unwrap_or(0);
            if reset_at > now {
                hourly_requests = existing_hour["count"].as_i64().unwrap_or(0) + 1;
                if hourly_requests > 5 {
                    return Err(AppError(
                        ErrorKind::Forbidden,
                        "Too many OTP requests this hour. Please try again later.".into(),
                    )
                    .into());
                }
            }
        }
        store
            .put(
                "otp_hourly",
                &phone,
                &phone,
                "",
                json!({
                    "count": hourly_requests,
                    "reset_at": now + 3600
                }),
            )
            .await?;

        store
            .put(
                "otp_cooldown",
                &phone,
                &phone,
                "",
                json!({
                    "expires_at": now + (cooldown_sec as i64)
                }),
            )
            .await?;

        let code = generate_otp_code();
        let issued_code = code.clone();
        tracing::info!("[OTP MOCK] Sent OTP {} to {}", code, phone);
        eprintln!("[OTP MOCK] Sent OTP {} to {}", code, phone);

        store
            .put(
                "otp",
                &phone,
                &phone,
                "",
                json!({
                    "code": code,
                    "attempts": 0,
                    "expires_at": now + (ttl_sec as i64)
                }),
            )
            .await?;
        issued_code
    };

    if expose_demo {
        Ok(Json(json!({
            "status": "sent",
            "cooldown_sec": cooldown_sec,
            "demo_code": issued_code
        })))
    } else {
        Ok(Json(json!({
            "status": "sent",
            "cooldown_sec": cooldown_sec
        })))
    }
}

#[derive(Deserialize)]
pub struct OtpVerifyInput {
    pub phone: String,
    pub code: String,
}

#[tracing::instrument(skip_all, fields(flow = "otp_verify", user_id = tracing::field::Empty))]
pub(crate) async fn otp_verify(
    State(service): State<AppState>,
    Json(input): Json<OtpVerifyInput>,
) -> ApiResult {
    let phone = validate_and_normalize_phone(&input.phone)?;
    let code = input.code.trim();
    if code.len() != 6 || !code.chars().all(|c| c.is_ascii_digit()) {
        return Err(HttpError::App(AppError(
            ErrorKind::Invalid,
            "Enter the 6-digit OTP code".into(),
        )));
    }

    let mock_allowed = is_mock_otp_allowed(&phone);

    // Shared atomic OTP port (single-use, attempt-limited Lua when Redis is configured).
    let matched = if mock_allowed && code == "123456" {
        true
    } else if let Some(otp) = &service.otp {
        match otp.verify_otp(&phone, code).await {
            Ok(verified) => verified,
            Err(DomainError::OtpExpired) => {
                return Err(HttpError::App(AppError(
                    ErrorKind::Unauthorized,
                    "OTP has expired. Request a new code.".into(),
                )))
            }
            Err(DomainError::OtpInvalid) => false,
            Err(DomainError::OtpRateLimited) => return Err(HttpError::App(AppError(
                ErrorKind::Forbidden,
                "Too many failed OTP verification attempts. Lockout triggered. Request a new OTP."
                    .into(),
            ))),
            Err(other) => return Err(HttpError::App(AppError::from(other))),
        }
    } else {
        // Store-backed fallback when no OTP port is wired (offline tests).
        let store = service.repository.as_ref();
        let record = store.get("otp", &phone).await?.ok_or_else(|| {
            AppError(
                ErrorKind::Unauthorized,
                "OTP is incorrect, expired or already used. Request a new code if necessary."
                    .into(),
            )
        })?;
        let now = Utc::now().timestamp();
        let expires_at = record["expires_at"].as_i64().unwrap_or(0);
        if expires_at < now {
            store
                .put(
                    "otp",
                    &phone,
                    &phone,
                    "",
                    json!({"expired": true, "expires_at": 0}),
                )
                .await?;
            return Err(HttpError::App(AppError(
                ErrorKind::Unauthorized,
                "OTP has expired. Request a new code.".into(),
            )));
        }

        let attempts = record["attempts"].as_i64().unwrap_or(0);
        if attempts >= 5 {
            store
                .put(
                    "otp",
                    &phone,
                    &phone,
                    "",
                    json!({"locked": true, "expires_at": 0}),
                )
                .await?;
            return Err(HttpError::App(AppError(
                ErrorKind::Forbidden,
                "Too many failed OTP verification attempts. Lockout triggered. Request a new OTP."
                    .into(),
            )));
        }

        let stored_code = record["code"].as_str().unwrap_or("");
        if stored_code == code {
            store
                .put(
                    "otp",
                    &phone,
                    &phone,
                    "",
                    json!({"consumed": true, "expires_at": 0}),
                )
                .await?;
            true
        } else {
            let mut updated = record.clone();
            updated["attempts"] = json!(attempts + 1);
            store.put("otp", &phone, &phone, "", updated).await?;
            false
        }
    };

    if !matched {
        return Err(HttpError::App(AppError(
            ErrorKind::Unauthorized,
            "OTP is incorrect, expired or already used. Request a new code if necessary.".into(),
        )));
    }

    let store = service.repository.as_ref();
    let mock_user = if mock_allowed {
        crate::mock_users::find_mock_user_by_phone(&phone)
    } else {
        None
    };

    // Canonical identity resolution with concurrency-safe atomic mapping:
    // 1. If it's an authorized catalog mock user, strictly bind to their canonical seeded UUID.
    // 2. Otherwise, check relational `users` table without swallowing DB errors.
    // 3. Otherwise, check `phone_account` store.
    // 4. Otherwise, generate a fresh canonical UUID and insert atomically, fetching winner on race.
    let user_id = if let Some(ref m) = mock_user {
        let canonical_id = m.id.clone();
        store
            .put(
                "phone_account",
                &phone,
                &canonical_id,
                "",
                json!({ "id": canonical_id, "phone": phone }),
            )
            .await?;
        canonical_id
    } else if let Some(u) = store.get_user_by_phone(&phone).await? {
        let uid = u.id.to_string();
        store
            .put(
                "phone_account",
                &phone,
                &uid,
                "",
                json!({ "id": uid, "phone": phone }),
            )
            .await?;
        uid
    } else if let Some(acc) = store.get("phone_account", &phone).await? {
        let uid = acc["id"].as_str().unwrap_or("").to_string();
        if !uid.is_empty() {
            uid
        } else {
            let new_id = Uuid::new_v4().to_string();
            let created = store
                .create(
                    "phone_account",
                    &phone,
                    &new_id,
                    "",
                    json!({ "id": new_id, "phone": phone }),
                )
                .await?;
            if !created {
                store
                    .get("phone_account", &phone)
                    .await?
                    .and_then(|v| v["id"].as_str().map(str::to_owned))
                    .ok_or_else(|| {
                        AppError(
                            ErrorKind::Internal,
                            "Failed to resolve user account after concurrent creation".into(),
                        )
                    })?
            } else {
                new_id
            }
        }
    } else {
        let new_id = Uuid::new_v4().to_string();
        let created = store
            .create(
                "phone_account",
                &phone,
                &new_id,
                "",
                json!({ "id": new_id, "phone": phone }),
            )
            .await?;
        if !created {
            store
                .get("phone_account", &phone)
                .await?
                .and_then(|v| v["id"].as_str().map(str::to_owned))
                .ok_or_else(|| {
                    AppError(
                        ErrorKind::Internal,
                        "Failed to resolve user account after concurrent creation".into(),
                    )
                })?
        } else {
            new_id
        }
    };

    let uid_uuid = Uuid::parse_str(&user_id)
        .map_err(|_| AppError(ErrorKind::Internal, "Invalid user identifier format".into()))?;

    let display_name = mock_user
        .as_ref()
        .map(|m| m.display_name.as_str())
        .unwrap_or("");
    let email = mock_user.as_ref().map(|m| m.email.as_str());
    store
        .ensure_user(uid_uuid, &phone, display_name, email)
        .await?;

    // Ensure mock user profile exists in records table so /v1/profile returns complete data
    if let Some(ref m) = mock_user {
        if let Ok(None) = store.get("profile", &user_id).await {
            let profile_val = json!({
                "id": user_id,
                "display_name": m.display_name,
                "status": m.status,
                "education": m.education,
                "birth_date": m.birth_date,
                "gender": m.gender,
                "occupation": m.occupation,
                "hobbies": m.hobbies,
                "preferences": "",
                "country": m.country,
                "birth_chart": "",
                "photos": m.photos.iter().map(|p| json!({
                    "id": p.id,
                    "url": p.url,
                    "is_primary": p.is_primary
                })).collect::<Vec<_>>()
            });
            let _ = store
                .put("profile", &user_id, &user_id, "", profile_val)
                .await;
        }
    }
    tracing::Span::current().record("user_id", tracing::field::display(&user_id));

    let token = format!("{}{}", Uuid::new_v4(), Uuid::new_v4());
    let token_hash = format!("{:x}", Sha256::digest(token.as_bytes()));
    store
        .put(
            "session",
            &token_hash,
            &user_id,
            "",
            json!({
                "user_id": user_id,
                "expires_at": Utc::now().timestamp() + 604800
            }),
        )
        .await?;

    Ok(Json(json!({
        "token": token,
        "user": {
            "id": user_id,
            "phone": phone
        }
    })))
}

fn validate_and_normalize_phone(phone: &str) -> Result<String, AppError> {
    let clean: String = phone
        .trim()
        .chars()
        .filter(|c| !matches!(c, ' ' | '-' | '(' | ')' | '.'))
        .collect();
    if clean.is_empty() || clean.len() > 32 {
        return Err(AppError(
            ErrorKind::Invalid,
            "Phone number is required".into(),
        ));
    }
    let normalized =
        if clean.len() == 10 && clean.starts_with('0') && clean.chars().all(|c| c.is_ascii_digit())
        {
            format!("+66{}", &clean[1..])
        } else if !clean.starts_with('+') {
            format!("+{}", clean)
        } else {
            clean
        };
    let digits = normalized.strip_prefix('+').unwrap_or(&normalized);
    if digits.len() < 7 || digits.len() > 15 || !digits.chars().all(|c| c.is_ascii_digit()) {
        return Err(AppError(
            ErrorKind::Invalid,
            "Valid international phone number required".into(),
        ));
    }
    Ok(normalized)
}

fn generate_otp_code() -> String {
    let random = Uuid::new_v4().as_u128() as u32;
    format!("{:06}", random % 1_000_000)
}

#[derive(Deserialize)]
pub(crate) struct BindPhoneItem {
    pub phone: String,
    pub user_id: Option<String>,
    pub email: Option<String>,
    pub display_name: Option<String>,
}

#[derive(Deserialize)]
pub(crate) struct BindPhonesInput {
    pub items: Vec<BindPhoneItem>,
}

#[derive(Deserialize)]
pub(crate) struct SetInterestItem {
    pub user_id: Option<String>,
    pub email: Option<String>,
    pub interested_in: String,
}

#[derive(Deserialize)]
pub(crate) struct SetInterestInput {
    pub items: Vec<SetInterestItem>,
}

pub(crate) async fn bind_phones(
    State(service): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<BindPhonesInput>,
) -> ApiResult {
    if !is_admin_authorized(&headers) {
        return Err(HttpError::App(AppError(
            ErrorKind::Forbidden,
            "Admin authorization required to bind phone accounts".into(),
        )));
    }

    let store = service.repository.as_ref();
    let mut bound_count = 0;
    for item in input.items {
        let phone = match validate_and_normalize_phone(&item.phone) {
            Ok(p) => p,
            Err(_) => continue,
        };

        let resolved_id = if let Some(uid_str) = item.user_id {
            if Uuid::parse_str(&uid_str).is_err() {
                continue;
            }
            Some(uid_str)
        } else if let Some(mock) = crate::mock_users::find_mock_user_by_phone(&phone) {
            Some(mock.id)
        } else if let Some(ref email_str) = item.email {
            let email = email_str.trim().to_lowercase();
            if let Ok(Some(account)) = store.get("account", &email).await {
                account["id"].as_str().map(str::to_owned)
            } else {
                None
            }
        } else {
            None
        };

        if let Some(uid_str) = resolved_id {
            store
                .put(
                    "phone_account",
                    &phone,
                    &uid_str,
                    "",
                    json!({ "id": uid_str, "phone": phone }),
                )
                .await?;
            if let Ok(uid_uuid) = Uuid::parse_str(&uid_str) {
                let name = item.display_name.as_deref().unwrap_or("");
                // Admin bind is authoritative: release any stray claim on this
                // phone (e.g. an empty account from a prior OTP login) before
                // binding it to the canonical seeded user.
                store.release_phone_claim(&phone, uid_uuid).await?;
                store
                    .ensure_user(uid_uuid, &phone, name, item.email.as_deref())
                    .await?;
            }
            bound_count += 1;
        }
    }
    Ok(Json(json!({ "status": "ok", "bound": bound_count })))
}

pub(crate) async fn set_interest(
    State(service): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<SetInterestInput>,
) -> ApiResult {
    if !is_admin_authorized(&headers) {
        return Err(HttpError::App(AppError(
            ErrorKind::Forbidden,
            "Admin authorization required to set gender interest".into(),
        )));
    }

    let store = service.repository.as_ref();
    let mut updated = 0;
    let mut skipped = 0;
    for item in input.items {
        let interest = item.interested_in.trim().to_lowercase();
        if !matches!(interest.as_str(), "male" | "female" | "both") {
            skipped += 1;
            continue;
        }
        let resolved_id = if let Some(uid_str) = item.user_id {
            (Uuid::parse_str(&uid_str).is_ok()).then_some(uid_str)
        } else if let Some(ref email_str) = item.email {
            let email = email_str.trim().to_lowercase();
            match store.get("account", &email).await {
                Ok(Some(account)) => account["id"].as_str().map(str::to_owned),
                _ => None,
            }
        } else {
            None
        };
        if let Some(uid_str) = resolved_id {
            if let Ok(uid_uuid) = Uuid::parse_str(&uid_str) {
                store.set_user_interest(uid_uuid, &interest).await?;
                updated += 1;
                continue;
            }
        }
        skipped += 1;
    }
    Ok(Json(
        json!({ "status": "ok", "updated": updated, "skipped": skipped }),
    ))
}
