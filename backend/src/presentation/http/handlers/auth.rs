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
    let demo = std::env::var("DEMO_MODE").as_deref() == Ok("true");
    let is_mock_phone = phone.starts_with("+66810000");

    // Shared atomic OTP port (Redis Lua when configured, in-memory otherwise).
    if let Some(otp) = &service.otp {
        let cooldown = match otp.request_otp(&phone).await {
            Ok(c) => c,
            Err(DomainError::OtpRateLimited) if is_mock_phone => 0,
            Err(DomainError::OtpRateLimited) => {
                return Err(HttpError::App(AppError(
                    ErrorKind::Conflict,
                    "Please wait before requesting another OTP code".into(),
                )))
            }
            Err(other) => return Err(HttpError::App(AppError::from(other))),
        };
        let body = if demo || is_mock_phone {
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
        if !demo && !is_mock_phone {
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

    if demo {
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

    let demo = std::env::var("DEMO_MODE").as_deref() == Ok("true");
    let is_mock_phone = phone.starts_with("+66810000");

    // Shared atomic OTP port (single-use, attempt-limited Lua when Redis is configured).
    let matched = if (demo || is_mock_phone) && code == "123456" {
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
    let mock_user = crate::mock_users::find_mock_user_by_phone(&phone);

    // Canonical identity resolution:
    // 1. If it's a known mock user from the catalog, strictly bind to their canonical seeded UUID
    //    and self-heal any prior ghost/diverged phone_account records.
    // 2. Otherwise, check the relational `users` table for an existing user registered with this phone.
    // 3. Otherwise, check `phone_account` record.
    // 4. Otherwise, generate a fresh canonical UUID.
    let user_id = if let Some(ref m) = mock_user {
        let canonical_id = m.id.clone();
        let _ = store
            .put(
                "phone_account",
                &phone,
                &canonical_id,
                "",
                json!({ "id": canonical_id, "phone": phone }),
            )
            .await;
        canonical_id
    } else if let Ok(Some(u)) = store.get_user_by_phone(&phone).await {
        let uid = u.id.to_string();
        let _ = store
            .put(
                "phone_account",
                &phone,
                &uid,
                "",
                json!({ "id": uid, "phone": phone }),
            )
            .await;
        uid
    } else if let Ok(Some(acc)) = store.get("phone_account", &phone).await {
        let uid = acc["id"].as_str().unwrap_or("").to_string();
        if uid.is_empty() {
            let new_id = Uuid::new_v4().to_string();
            let _ = store
                .create(
                    "phone_account",
                    &phone,
                    &new_id,
                    "",
                    json!({ "id": new_id, "phone": phone }),
                )
                .await;
            new_id
        } else {
            uid
        }
    } else {
        let new_id = Uuid::new_v4().to_string();
        let _ = store
            .create(
                "phone_account",
                &phone,
                &new_id,
                "",
                json!({ "id": new_id, "phone": phone }),
            )
            .await;
        new_id
    };

    if let Ok(uid_uuid) = Uuid::parse_str(&user_id) {
        let display_name = mock_user.as_ref().map(|m| m.display_name.as_str()).unwrap_or("");
        let email = mock_user.as_ref().map(|m| m.email.as_str());
        let _ = store.ensure_user(uid_uuid, &phone, display_name, email).await;
    }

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
            let _ = store.put("profile", &user_id, &user_id, "", profile_val).await;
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

pub(crate) async fn bind_phones(
    State(service): State<AppState>,
    Json(input): Json<BindPhonesInput>,
) -> ApiResult {
    let store = service.repository.as_ref();
    let mut bound_count = 0;
    for item in input.items {
        let phone = match validate_and_normalize_phone(&item.phone) {
            Ok(p) => p,
            Err(_) => continue,
        };

        let resolved_id = if let Some(uid_str) = item.user_id {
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
            let _ = store
                .put(
                    "phone_account",
                    &phone,
                    &uid_str,
                    "",
                    json!({ "id": uid_str, "phone": phone }),
                )
                .await;
            if let Ok(uid_uuid) = Uuid::parse_str(&uid_str) {
                let name = item.display_name.as_deref().unwrap_or("");
                let _ = store
                    .ensure_user(uid_uuid, &phone, name, item.email.as_deref())
                    .await;
            }
            bound_count += 1;
        }
    }
    Ok(Json(json!({ "status": "ok", "bound": bound_count })))
}
