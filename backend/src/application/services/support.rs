//! Cross-cutting service primitives shared by use cases.
//!
//! These are pure helpers plus the session/block guards that every flow reuses.
//! They depend on ports only, never on concrete adapters.

use super::super::ports::{MatchHistoryPort, QueryCachePort, Repository};
use crate::domain::{
    entities::{Profile, PromptCriteria},
    error::{AppError, DomainError, ErrorKind},
};
use chrono::Utc;
use sha2::{Digest, Sha256};
use uuid::Uuid;

const MATCHING_INVALIDATION: &str = "matching_invalidation";

pub async fn mark_matching_invalidation(
    repository: &dyn Repository,
    profile_id: &str,
) -> Result<(), AppError> {
    repository
        .put(
            MATCHING_INVALIDATION,
            profile_id,
            profile_id,
            "",
            serde_json::json!({"token": Uuid::new_v4().to_string()}),
        )
        .await
}

pub async fn retry_matching_invalidation(
    repository: &dyn Repository,
    cache: Option<&dyn QueryCachePort>,
    history: Option<&dyn MatchHistoryPort>,
    profile_id: &str,
) -> Result<(), AppError> {
    for _ in 0..4 {
        let Some(pending) = repository.get(MATCHING_INVALIDATION, profile_id).await? else {
            return Ok(());
        };
        if pending.is_null() {
            return Ok(());
        }
        if pending
            .get("token")
            .and_then(serde_json::Value::as_str)
            .is_none()
        {
            return Err(AppError(
                ErrorKind::Internal,
                "Invalid pending matching invalidation marker".into(),
            ));
        }
        if let Some(cache) = cache {
            cache
                .invalidate_profile(profile_id)
                .await
                .map_err(AppError::from)?;
        }
        if let Some(history) = history {
            history.invalidate_profile(profile_id).await?;
        }
        if repository
            .replace_if(
                MATCHING_INVALIDATION,
                profile_id,
                pending,
                serde_json::Value::Null,
            )
            .await?
        {
            return Ok(());
        }
    }
    Err(AppError(
        ErrorKind::Unavailable,
        "Matching data invalidation is still pending; retry the request".into(),
    ))
}

/// Normalizes query prompt by trimming, collapsing whitespace, and lowercasing.
pub fn normalize_query_prompt(prompt: &str) -> String {
    prompt
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// Computes SHA-256 fingerprint for profile searchable content.
pub fn compute_profile_fingerprint(p: &Profile) -> String {
    let mut hasher = Sha256::new();
    hasher.update(p.searchable_content().as_bytes());
    format!("{:x}", hasher.finalize())
}

/// Generates deterministic Redis cache key for search results.
pub fn compute_search_cache_key(
    user_id: &str,
    normalized_prompt: &str,
    criteria: Option<&PromptCriteria>,
) -> String {
    let mut hasher = Sha256::new();
    hasher.update(user_id.as_bytes());
    hasher.update(b":");
    hasher.update(normalized_prompt.as_bytes());
    if let Some(c) = criteria {
        if let Ok(json_str) = serde_json::to_string(c) {
            hasher.update(b":");
            hasher.update(json_str.as_bytes());
        }
    }
    format!("search_matches:{user_id}:{:x}", hasher.finalize())
}

/// Generates deterministic Redis cache key for normalized query embeddings.
pub fn compute_query_embed_cache_key(normalized_prompt: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(normalized_prompt.as_bytes());
    format!("query_embed:{:x}", hasher.finalize())
}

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

pub(crate) fn generate_six_digit_code() -> String {
    loop {
        let random = Uuid::new_v4().as_u128() as u32;
        if random < u32::MAX - (u32::MAX % 1_000_000) {
            return format!("{:06}", random % 1_000_000);
        }
    }
}

pub(crate) fn str_to_uuid(s: &str) -> Uuid {
    if let Ok(u) = Uuid::parse_str(s) {
        return u;
    }
    let digest = Sha256::digest(s.as_bytes());
    let mut bytes = [0u8; 16];
    bytes.copy_from_slice(&digest[0..16]);
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    Uuid::from_bytes(bytes)
}

pub fn extract_prompt_criteria(prompt: &str) -> PromptCriteria {
    let lower = prompt.to_lowercase();
    let words: Vec<&str> = lower.split_whitespace().collect();

    let mut tags = Vec::new();
    let mut exclusions = Vec::new();
    let mut intent = None;
    let mut mutual_constraints = Vec::new();

    // Extract hashtag tags or keywords
    for word in &words {
        let trimmed = word.trim_matches(|c: char| !c.is_alphanumeric() && c != '#' && c != '!');
        if let Some(tag) = trimmed.strip_prefix('#') {
            if !tag.is_empty() && !tags.contains(&tag.to_string()) {
                tags.push(tag.to_string());
            }
        } else if let Some(excl) = trimmed.strip_prefix('!') {
            if !excl.is_empty() && !exclusions.contains(&excl.to_string()) {
                exclusions.push(excl.to_string());
            }
        }
    }

    // Common hobby / tag extraction if explicitly mentioned
    for hobby in [
        "hiking",
        "coffee",
        "art",
        "music",
        "reading",
        "travel",
        "cooking",
        "yoga",
        "fitness",
        "running",
        "tech",
        "gaming",
        "photography",
        "design",
        "หนุ่มตี๋",
        "ตี๋",
        "สาวหมวย",
        "หมวย",
        "สาวแซ่บ",
        "แซ่บ",
        "ผิวเข้ม",
        "สาวฝรั่ง",
        "หน้าอินเตอร์",
        "หนุ่มแว่น",
        "แว่น",
        "asian",
        "south east asian",
        "southeast asian",
        "european",
    ] {
        if lower.contains(hobby) && !tags.iter().any(|t| t == hobby) {
            tags.push(hobby.to_string());
        }
    }

    // Exclusion patterns: "no smoking", "without smoking", "never smoker", "no drinks"
    for excl in [
        "smoking", "smoke", "drugs", "alcohol", "drinking", "pets", "meat",
    ] {
        if lower.contains(&format!("no {excl}"))
            || lower.contains(&format!("without {excl}"))
            || lower.contains(&format!("non-{excl}"))
            || lower.contains(&format!("never {excl}"))
        {
            if !exclusions.iter().any(|e| e == excl) {
                exclusions.push(excl.to_string());
            }
        }
    }

    // Intent detection
    if lower.contains("serious") || lower.contains("marriage") || lower.contains("long-term") {
        intent = Some("serious_relationship".to_string());
    } else if lower.contains("dating") || lower.contains("date") {
        intent = Some("dating".to_string());
    } else if lower.contains("friend") || lower.contains("friendship") {
        intent = Some("friendship".to_string());
    } else if lower.contains("casual") {
        intent = Some("casual".to_string());
    }

    // Mutual constraints
    if lower.contains("mutual") || lower.contains("both") || lower.contains("reciprocal") {
        mutual_constraints.push("mutual_consent".to_string());
    }

    PromptCriteria {
        tags,
        intent,
        exclusions,
        mutual_constraints,
    }
}

pub(crate) fn invalid(message: &str) -> AppError {
    AppError(ErrorKind::Invalid, message.into())
}

pub(crate) fn denied() -> AppError {
    AppError(ErrorKind::Forbidden, "Access denied".into())
}

pub(crate) fn missing() -> AppError {
    AppError(ErrorKind::NotFound, "Not found".into())
}

pub(crate) fn hash(s: &str) -> String {
    format!("{:x}", Sha256::digest(s.as_bytes()))
}

pub(crate) fn id() -> String {
    Uuid::new_v4().to_string()
}

/// Resolves an opaque bearer token to its user id via the session record.
pub async fn user(store: &dyn Repository, token: Option<&str>) -> Result<String, AppError> {
    let unauthorized = || AppError(ErrorKind::Unauthorized, "Authentication required".into());
    let token = token.ok_or_else(unauthorized)?;
    let session = store
        .get("session", &hash(token))
        .await?
        .ok_or_else(unauthorized)?;
    if session["expires_at"].as_i64().unwrap_or(0) < Utc::now().timestamp() {
        return Err(unauthorized());
    }
    session["user_id"]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(unauthorized)
}

/// Returns true when either side has blocked the other.
pub(crate) async fn blocked(store: &dyn Repository, a: &str, b: &str) -> Result<bool, AppError> {
    Ok(store.get("block", &format!("{a}:{b}")).await?.is_some()
        || store.get("block", &format!("{b}:{a}")).await?.is_some())
}
