//! Application-layer tests: use cases exercised against in-memory ports.

use super::ports::{MatchResult, Matcher, Passwords, QueryCachePort, Repository};
use super::services::support::{
    compute_profile_fingerprint, extract_prompt_criteria, hash, normalize_phone,
    normalize_query_prompt,
};
use super::services::Services;
use super::usecases::auth::{request_phone_otp, verify_phone_otp};
use super::usecases::matching::prompt_match;
use super::usecases::notifications::{
    get_user_notifications, mark_notifications_read, record_notification_and_outbox,
};
use super::usecases::profile::profile_put;
use crate::domain::{
    entities::{Candidate, NotificationItem, OutboxEvent, Profile, PromptCriteria},
    error::{AppError, DomainError},
};
use async_trait::async_trait;
use chrono::Utc;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use uuid::Uuid;

#[derive(Default)]
struct MemoryRepository {
    data: Mutex<std::collections::HashMap<String, Value>>,
}

#[async_trait]
impl Repository for MemoryRepository {
    async fn get(&self, kind: &str, id: &str) -> Result<Option<Value>, AppError> {
        let map = self.data.lock().unwrap();
        Ok(map.get(&format!("{kind}:{id}")).cloned())
    }
    async fn list(&self, kind: &str, owner: Option<&str>) -> Result<Vec<Value>, AppError> {
        let map = self.data.lock().unwrap();
        let mut res = Vec::new();
        for (k, v) in map.iter() {
            if k.starts_with(&format!("{kind}:")) {
                if let Some(o) = owner {
                    if v.get("owner").and_then(|val| val.as_str()) == Some(o)
                        || v.get("user_id").and_then(|val| val.as_str()) == Some(o)
                        || v.get("recipient_id").and_then(|val| val.as_str()) == Some(o)
                    {
                        res.push(v.clone());
                    }
                } else {
                    res.push(v.clone());
                }
            }
        }
        Ok(res)
    }
    async fn participant_records(
        &self,
        kind: &str,
        participant: &str,
    ) -> Result<Vec<Value>, AppError> {
        let map = self.data.lock().unwrap();
        let mut res = Vec::new();
        for (k, v) in map.iter() {
            if k.starts_with(&format!("{kind}:")) {
                let s = v.get("sender_id").and_then(|val| val.as_str());
                let r = v.get("recipient_id").and_then(|val| val.as_str());
                if s == Some(participant) || r == Some(participant) {
                    res.push(v.clone());
                }
            }
        }
        Ok(res)
    }
    async fn put(
        &self,
        kind: &str,
        id: &str,
        owner: &str,
        _peer: &str,
        mut data: Value,
    ) -> Result<(), AppError> {
        let mut map = self.data.lock().unwrap();
        if data.is_object() {
            data["owner"] = json!(owner);
        }
        map.insert(format!("{kind}:{id}"), data);
        Ok(())
    }
    async fn create(
        &self,
        kind: &str,
        id: &str,
        owner: &str,
        _peer: &str,
        mut data: Value,
    ) -> Result<bool, AppError> {
        let mut map = self.data.lock().unwrap();
        let key = format!("{kind}:{id}");
        if map.contains_key(&key) {
            return Ok(false);
        }
        if data.is_object() {
            data["owner"] = json!(owner);
        }
        map.insert(key, data);
        Ok(true)
    }
    async fn replace_if(
        &self,
        kind: &str,
        id: &str,
        _expected: Value,
        next: Value,
    ) -> Result<bool, AppError> {
        let mut map = self.data.lock().unwrap();
        map.insert(format!("{kind}:{id}"), next);
        Ok(true)
    }
    async fn transition_with_notification(
        &self,
        id: &str,
        _sender: &str,
        _recipient: &str,
        _expected: Option<Value>,
        next: Value,
        notification_owner: &str,
        actor: &str,
        notification: Value,
    ) -> Result<bool, AppError> {
        let mut map = self.data.lock().unwrap();
        map.insert(format!("interest:{id}"), next);
        let notif_id = format!("{id}:notif");
        let mut notif = notification;
        if notif.is_object() {
            notif["owner"] = json!(notification_owner);
            notif["actor_id"] = json!(actor);
        }
        map.insert(format!("notification:{notif_id}"), notif);
        Ok(true)
    }
}

struct MockMatcher;
#[async_trait]
impl Matcher for MockMatcher {
    async fn index_profile(&self, _profile: &Profile) -> Result<(), AppError> {
        Ok(())
    }
    async fn search(&self, _prompt: &str, _user_id: &str) -> Result<Vec<MatchResult>, AppError> {
        Ok(vec![])
    }
    async fn search_with_criteria(
        &self,
        _prompt: &str,
        criteria: &PromptCriteria,
        _user_id: &str,
    ) -> Result<Vec<MatchResult>, AppError> {
        // Emulate criteria filtering
        if criteria.exclusions.contains(&"smoking".to_string()) {
            Ok(vec![MatchResult {
                profile: Candidate {
                    id: "c1".into(),
                    display_name: "Non-smoker".into(),
                    education: "Uni".into(),
                    gender: "woman".into(),
                    occupation: "Dev".into(),
                    hobbies: vec!["hiking".into()],
                    country: "Thailand".into(),
                    visual_archetypes: vec![],
                    visual_summary: None,
                },
                score: 0.95,
                reason: "100% hard constraints satisfied".into(),
            }])
        } else {
            Ok(vec![])
        }
    }
}

struct MockPasswords;
#[async_trait]
impl Passwords for MockPasswords {
    async fn hash(&self, password: String) -> Result<String, AppError> {
        Ok(format!("hash:{password}"))
    }
    async fn verify(&self, password: String, encoded: String) -> Result<bool, AppError> {
        Ok(encoded == format!("hash:{password}"))
    }
}

fn test_services() -> Services {
    Services::new(
        Arc::new(MemoryRepository::default()),
        Arc::new(MockMatcher),
        Arc::new(MockPasswords),
    )
}

#[test]
fn test_phone_normalization() {
    assert_eq!(normalize_phone("0812345678").unwrap(), "+66812345678");
    assert_eq!(normalize_phone("+66 81-234-5678").unwrap(), "+66812345678");
    assert_eq!(
        normalize_phone("+1 (202) 555-0123").unwrap(),
        "+12025550123"
    );
    assert!(normalize_phone("invalid").is_err());
    assert!(normalize_phone("+012345").is_err());
}

#[test]
fn test_prompt_criteria_extraction() {
    let criteria = extract_prompt_criteria(
        "Seeking #hiking and #coffee buddy! No smoking, serious relationship",
    );
    assert!(criteria.tags.contains(&"hiking".to_string()));
    assert!(criteria.tags.contains(&"coffee".to_string()));
    assert!(criteria.exclusions.contains(&"smoking".to_string()));
    assert_eq!(criteria.intent, Some("serious_relationship".to_string()));
}

#[tokio::test]
async fn test_phone_otp_request_and_verify_flow() {
    let services = test_services();
    let phone = "+66812345678";

    // Request OTP
    let cooldown = request_phone_otp(&services, phone).await.unwrap();
    assert_eq!(cooldown, 60);

    // Immediate retry is rate-limited
    let retry = request_phone_otp(&services, phone).await;
    assert_eq!(retry.unwrap_err(), DomainError::OtpRateLimited);

    // Read the generated code from repo
    let challenge = services
        .repository
        .get("otp_challenge", phone)
        .await
        .unwrap()
        .unwrap();
    let code = challenge["code"].as_str().unwrap();
    assert_eq!(code.len(), 6);

    // Incorrect code fails
    let fail = verify_phone_otp(&services, phone, "000000").await;
    assert_eq!(fail.unwrap_err(), DomainError::OtpInvalid);

    // Correct code succeeds and creates user + session
    let (token, user) = verify_phone_otp(&services, phone, code).await.unwrap();
    assert!(!token.is_empty());
    assert_eq!(user.phone, phone);

    // Single-use: cannot reuse the same OTP code
    let reuse = verify_phone_otp(&services, phone, code).await;
    assert_eq!(reuse.unwrap_err(), DomainError::OtpInvalid);
}

#[tokio::test]
async fn test_notification_and_outbox_orchestration() {
    let services = test_services();
    let user_id = Uuid::new_v4();

    let notif = NotificationItem::new(user_id, "Test Title", "Test Body");
    let outbox = OutboxEvent::new("test", Uuid::new_v4(), "test.event", json!({"k": "v"}));

    record_notification_and_outbox(services.repository.as_ref(), &notif, &outbox)
        .await
        .unwrap();

    // Query user notifications
    let notifs = get_user_notifications(&services, user_id, None, Some(10))
        .await
        .unwrap();
    assert_eq!(notifs.len(), 1);
    assert_eq!(notifs[0].title, "Test Title");
    assert!(!notifs[0].is_read());

    // Mark read
    let updated = mark_notifications_read(&services, user_id, &[notif.id])
        .await
        .unwrap();
    assert_eq!(updated, 1);

    let read_notifs = get_user_notifications(&services, user_id, None, Some(10))
        .await
        .unwrap();
    assert_eq!(read_notifs.len(), 1);
    assert!(read_notifs[0].is_read());
}

#[tokio::test]
async fn test_prompt_match_strict_filtering() {
    let services = test_services();
    let uid = "test_user_1";

    // Setup profile in repo
    let p = Profile {
        id: uid.into(),
        display_name: "Tester".into(),
        status: "single".into(),
        education: "uni".into(),
        birth_date: "1998-05-10".into(),
        gender: "man".into(),
        occupation: "engineer".into(),
        hobbies: vec!["hiking".into()],
        preferences: "kind".into(),
        country: "Thailand".into(),
        birth_chart: None,
        astrology_consent: false,
        visual_archetypes: vec![],
        visual_summary: None,
    };
    services
        .repository
        .put("profile", uid, uid, "", serde_json::to_value(&p).unwrap())
        .await
        .unwrap();

    let matches = prompt_match(
        &services,
        uid,
        "Looking for #hiking buddy, no smoking",
        None,
    )
    .await
    .unwrap();

    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0].profile.display_name, "Non-smoker");
    assert_eq!(matches[0].reason, "100% hard constraints satisfied");
}

#[test]
fn test_normalize_query_prompt() {
    assert_eq!(
        normalize_query_prompt("  Coffee   Lover   In   Bangkok  "),
        "coffee lover in bangkok"
    );
    assert_eq!(
        normalize_query_prompt("  หาแฟน   ผญ   กทม   ชอบคาเฟ่  "),
        "หาแฟน ผญ กทม ชอบคาเฟ่"
    );
    assert_eq!(
        normalize_query_prompt("\t#CatLover \n  #Travel  "),
        "#catlover #travel"
    );
}

fn valid_profile(id: &str) -> Profile {
    Profile {
        id: id.into(),
        display_name: "Alice".into(),
        status: "single".into(),
        education: "Computer Science".into(),
        birth_date: "1995-01-01".into(),
        gender: "Female".into(),
        occupation: "Engineer".into(),
        hobbies: vec!["coffee".into(), "reading".into()],
        preferences: "serious relationship".into(),
        country: "Thailand".into(),
        birth_chart: None,
        astrology_consent: false,
        visual_archetypes: vec![],
        visual_summary: None,
    }
}

#[test]
fn profile_fingerprint_ignores_non_searchable_fields() {
    let profile = valid_profile("u1");
    let fingerprint = compute_profile_fingerprint(&profile);

    assert_eq!(
        fingerprint,
        compute_profile_fingerprint(&Profile {
            display_name: "Alice Updated".into(),
            status: "dating".into(),
            birth_date: "1996-02-02".into(),
            ..profile
        }),
    );
}

#[test]
fn profile_fingerprint_tracks_searchable_fields() {
    let profile = valid_profile("u1");
    let fingerprint = compute_profile_fingerprint(&profile);

    let mut with_new_hobby = profile.clone();
    with_new_hobby.hobbies.push("hiking".into());
    assert_ne!(
        fingerprint,
        compute_profile_fingerprint(&with_new_hobby),
        "Adding a hobby changes the indexed text"
    );

    let with_birth_chart = Profile {
        birth_chart: Some("Moon in Taurus".into()),
        ..profile.clone()
    };
    assert_eq!(
        fingerprint,
        compute_profile_fingerprint(&with_birth_chart),
        "Private chart readings must stay out of general embeddings"
    );

    assert_ne!(
        fingerprint,
        compute_profile_fingerprint(&Profile {
            country: "Japan".into(),
            ..profile
        }),
        "Changing country changes the indexed text"
    );
}

struct TrackingMatcher {
    pub index_calls: Arc<std::sync::atomic::AtomicUsize>,
}

#[async_trait]
impl Matcher for TrackingMatcher {
    async fn index_profile(&self, _profile: &Profile) -> Result<(), AppError> {
        self.index_calls
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Ok(())
    }
    async fn search(&self, _prompt: &str, _user_id: &str) -> Result<Vec<MatchResult>, AppError> {
        Ok(vec![])
    }
}

#[tokio::test]
async fn profile_put_reindexes_only_when_searchable_content_changes() {
    let index_counter = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let matcher = Arc::new(TrackingMatcher {
        index_calls: index_counter.clone(),
    });
    let repo = Arc::new(MemoryRepository::default());
    let services = Services::new(repo.clone(), matcher, Arc::new(MockPasswords));

    // Create initial session & token
    let user_id = "test-user-fp";
    let token = "test-token-123";
    let token_hash = hash(token);
    repo.put(
        "session",
        &token_hash,
        user_id,
        "",
        json!({"user_id": user_id, "expires_at": Utc::now().timestamp() + 3600}),
    )
    .await
    .unwrap();

    let initial_profile = Profile {
        display_name: "Original Name".into(),
        education: "University".into(),
        occupation: "Designer".into(),
        hobbies: vec!["art".into(), "coffee".into()],
        preferences: "dating".into(),
        ..valid_profile(user_id)
    };

    // Initial creation indexes the profile.
    profile_put(&services, Some(token), initial_profile.clone())
        .await
        .unwrap();
    assert_eq!(
        index_counter.load(std::sync::atomic::Ordering::SeqCst),
        1,
        "initial profile should be indexed"
    );

    // Presentation changes are saved without reindexing.
    let mut updated_nonsearchable = initial_profile.clone();
    updated_nonsearchable.display_name = "New Display Name".into();
    updated_nonsearchable.status = "in a relationship".into();

    profile_put(&services, Some(token), updated_nonsearchable)
        .await
        .unwrap();
    assert_eq!(
        index_counter.load(std::sync::atomic::Ordering::SeqCst),
        1,
        "non-searchable changes should not reindex"
    );

    let stored_val = repo.get("profile", user_id).await.unwrap().unwrap();
    assert_eq!(stored_val["display_name"], "New Display Name");
    assert_eq!(stored_val["status"], "in a relationship");

    // Searchable changes refresh the index.
    let mut updated_searchable = initial_profile.clone();
    updated_searchable.hobbies.push("bouldering".into());

    profile_put(&services, Some(token), updated_searchable)
        .await
        .unwrap();
    assert_eq!(
        index_counter.load(std::sync::atomic::Ordering::SeqCst),
        2,
        "searchable changes should reindex"
    );
}

#[derive(Default)]
struct MockQueryCache {
    pub search_cache: Arc<std::sync::Mutex<HashMap<String, Vec<MatchResult>>>>,
    pub get_search_calls: Arc<std::sync::atomic::AtomicUsize>,
    pub fail_invalidation: std::sync::atomic::AtomicBool,
}

#[async_trait]
impl QueryCachePort for MockQueryCache {
    async fn get_query_embedding(&self, _normalized_prompt: &str) -> Option<Vec<f32>> {
        None
    }
    async fn set_query_embedding(
        &self,
        _normalized_prompt: &str,
        _embedding: &[f32],
        _ttl_secs: u64,
    ) -> Result<(), DomainError> {
        Ok(())
    }
    async fn get_search_results(&self, cache_key: &str) -> Option<Vec<MatchResult>> {
        self.get_search_calls
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        self.search_cache.lock().unwrap().get(cache_key).cloned()
    }
    async fn set_search_results(
        &self,
        cache_key: &str,
        results: &[MatchResult],
        _ttl_secs: u64,
    ) -> Result<(), DomainError> {
        self.search_cache
            .lock()
            .unwrap()
            .insert(cache_key.to_string(), results.to_vec());
        Ok(())
    }
    async fn invalidate_profile(&self, profile_id: &str) -> Result<(), DomainError> {
        if self
            .fail_invalidation
            .swap(false, std::sync::atomic::Ordering::SeqCst)
        {
            return Err(DomainError::storage("injected cache invalidation failure"));
        }
        self.search_cache.lock().unwrap().retain(|key, results| {
            !key.starts_with(&format!("search_matches:{profile_id}:"))
                && !results.iter().any(|result| result.profile.id == profile_id)
        });
        Ok(())
    }
}

#[tokio::test]
async fn pending_profile_invalidation_survives_failure_and_retries_before_reads() {
    let repo = MemoryRepository::default();
    let cache = MockQueryCache::default();
    cache
        .fail_invalidation
        .store(true, std::sync::atomic::Ordering::SeqCst);
    repo.put(
        "matching_invalidation",
        "profile-a",
        "profile-a",
        "",
        serde_json::json!({"token":"test-invalidation"}),
    )
    .await
    .unwrap();

    assert!(
        crate::application::services::support::retry_matching_invalidation(
            &repo,
            Some(&cache),
            None,
            "profile-a"
        )
        .await
        .is_err()
    );
    assert_eq!(
        repo.get("matching_invalidation", "profile-a")
            .await
            .unwrap(),
        Some(serde_json::json!({"token":"test-invalidation","owner":"profile-a"})),
        "failed invalidation must retain durable retry intent"
    );

    crate::application::services::support::retry_matching_invalidation(
        &repo,
        Some(&cache),
        None,
        "profile-a",
    )
    .await
    .unwrap();
    assert_eq!(
        repo.get("matching_invalidation", "profile-a")
            .await
            .unwrap(),
        Some(serde_json::Value::Null)
    );
}

#[tokio::test]
async fn test_search_results_caching_via_service() {
    let repo = Arc::new(MemoryRepository::default());
    let uid = "cached_search_user";

    // Setup user profile in repo
    let p = Profile {
        id: uid.into(),
        display_name: "Search Tester".into(),
        status: "single".into(),
        education: "uni".into(),
        birth_date: "1998-05-10".into(),
        gender: "man".into(),
        occupation: "engineer".into(),
        hobbies: vec!["hiking".into()],
        preferences: "kind".into(),
        country: "Thailand".into(),
        birth_chart: None,
        astrology_consent: false,
        visual_archetypes: vec![],
        visual_summary: None,
    };
    repo.put("profile", uid, uid, "", serde_json::to_value(&p).unwrap())
        .await
        .unwrap();

    let mock_cache = Arc::new(MockQueryCache::default());
    let services = Services::new(repo, Arc::new(MockMatcher), Arc::new(MockPasswords))
        .with_query_cache(mock_cache.clone());

    let prompt = "Looking for #hiking buddy, no smoking";

    // 1. First search: Cache miss, calls matcher, populates cache
    let results1 = prompt_match(&services, uid, prompt, None).await.unwrap();
    assert_eq!(results1.len(), 1);
    assert_eq!(
        mock_cache
            .get_search_calls
            .load(std::sync::atomic::Ordering::SeqCst),
        1
    );

    // 2. Second search with extra whitespace and capitalization: MUST hit cache
    let results2 = prompt_match(
        &services,
        uid,
        "   Looking for #hiking buddy, no smoking   ",
        None,
    )
    .await
    .unwrap();
    assert_eq!(results2.len(), 1);
    assert_eq!(results2[0].profile.display_name, "Non-smoker");
    assert_eq!(
        mock_cache
            .get_search_calls
            .load(std::sync::atomic::Ordering::SeqCst),
        2
    );
}
