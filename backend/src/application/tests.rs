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
use super::usecases::{profile::profile_put, profile_details};
use crate::domain::{
    entities::{Candidate, NotificationItem, OutboxEvent, Profile, PromptCriteria},
    error::{AppError, DomainError},
    profile_details::{ProfileDetails, ProfileDetailsInput},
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
    async fn delete_owner_records(&self, kind: &str, owner: &str) -> Result<u64, AppError> {
        let mut map = self.data.lock().unwrap();
        let keys: Vec<String> = map
            .iter()
            .filter(|(key, value)| {
                key.starts_with(&format!("{kind}:"))
                    && value.get("owner").and_then(Value::as_str) == Some(owner)
            })
            .map(|(key, _)| key.clone())
            .collect();
        for key in &keys {
            map.remove(key);
        }
        Ok(keys.len() as u64)
    }
    async fn delete(&self, kind: &str, id: &str) -> Result<bool, AppError> {
        Ok(self
            .data
            .lock()
            .unwrap()
            .remove(&format!("{kind}:{id}"))
            .is_some())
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
    let error = prompt_match(
        &services,
        uid,
        "Looking for #hiking buddy, no smoking",
        None,
    )
    .await
    .unwrap_err();
    assert!(error.to_string().contains("chart-first matching"));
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
    async fn invalidate_all_search_results(&self) -> Result<(), DomainError> {
        self.search_cache.lock().unwrap().clear();
        Ok(())
    }
}

#[tokio::test]
async fn revoking_chart_consent_invalidates_cached_primary_and_alternative_lists() {
    let repo = Arc::new(MemoryRepository::default());
    let user_id = "chart-cache-owner";
    let token = "chart-cache-token";
    repo.put(
        "session",
        &hash(token),
        user_id,
        "",
        json!({"user_id":user_id,"expires_at":Utc::now().timestamp() + 3600}),
    )
    .await
    .unwrap();
    let prior = ProfileDetails {
        astrology_consent: true,
        birth_chart_matching_consent: true,
        ..Default::default()
    };
    repo.put("profile_details", user_id, user_id, "", json!(prior))
        .await
        .unwrap();
    repo.put(
        "birth_chart_revision",
        "chart-revision-1",
        user_id,
        "",
        json!({"chart_id":"chart-revision-1","system":"western.natal","revision":1}),
    )
    .await
    .unwrap();

    let cache = Arc::new(MockQueryCache::default());
    let cached_match = MatchResult {
        profile: Candidate {
            id: "candidate-1".into(),
            display_name: "Candidate".into(),
            education: "University".into(),
            gender: "woman".into(),
            occupation: "Designer".into(),
            hobbies: vec![],
            country: "Thailand".into(),
            visual_archetypes: vec![],
            visual_summary: None,
        },
        score: 0.8,
        reason: "cached recommendation".into(),
    };
    cache
        .set_search_results(
            "search_matches:viewer-a:primary",
            &[cached_match.clone()],
            900,
        )
        .await
        .unwrap();
    cache
        .set_search_results("search_matches:viewer-b:also-like", &[cached_match], 900)
        .await
        .unwrap();
    let services = Services::new(repo.clone(), Arc::new(MockMatcher), Arc::new(MockPasswords))
        .with_query_cache(cache.clone());

    profile_details::put(
        &services,
        Some(token),
        ProfileDetailsInput {
            astrology_consent: false,
            ..Default::default()
        },
    )
    .await
    .unwrap();

    assert!(cache.search_cache.lock().unwrap().is_empty());
    assert!(repo
        .list("birth_chart_revision", Some(user_id))
        .await
        .unwrap()
        .is_empty());
    let saved: ProfileDetails =
        serde_json::from_value(repo.get("profile_details", user_id).await.unwrap().unwrap())
            .unwrap();
    assert!(!saved.astrology_consent);
    assert!(!saved.birth_chart_matching_consent);
}

#[tokio::test]
async fn matching_only_opt_out_preserves_owner_charts_but_invalidates_cached_lists() {
    let repo = Arc::new(MemoryRepository::default());
    let user_id = "chart-matching-opt-out-owner";
    let token = "chart-matching-opt-out-token";
    repo.put(
        "session",
        &hash(token),
        user_id,
        "",
        json!({"user_id":user_id,"expires_at":Utc::now().timestamp() + 3600}),
    )
    .await
    .unwrap();
    let prior = ProfileDetails {
        astrology_consent: true,
        birth_chart_matching_consent: true,
        ..Default::default()
    };
    repo.put("profile_details", user_id, user_id, "", json!(prior))
        .await
        .unwrap();
    repo.put(
        "birth_chart_revision",
        "owner-visible-chart",
        user_id,
        "",
        json!({"chart_id":"owner-visible-chart","system":"western.natal","revision":1}),
    )
    .await
    .unwrap();
    repo.put(
        "natal_chart",
        user_id,
        user_id,
        "",
        json!({"summary":"owner chart"}),
    )
    .await
    .unwrap();
    repo.put(
        "profile",
        user_id,
        user_id,
        "",
        json!({"birth_chart":{"summary":"owner chart"}}),
    )
    .await
    .unwrap();

    let cache = Arc::new(MockQueryCache::default());
    let cached_match = MatchResult {
        profile: Candidate {
            id: "candidate-2".into(),
            display_name: "Candidate".into(),
            education: "University".into(),
            gender: "woman".into(),
            occupation: "Designer".into(),
            hobbies: vec![],
            country: "Thailand".into(),
            visual_archetypes: vec![],
            visual_summary: None,
        },
        score: 0.75,
        reason: "cached recommendation".into(),
    };
    cache
        .set_search_results(
            "search_matches:viewer-a:primary",
            &[cached_match.clone()],
            900,
        )
        .await
        .unwrap();
    cache
        .set_search_results("search_matches:viewer-b:also-like", &[cached_match], 900)
        .await
        .unwrap();
    let services = Services::new(repo.clone(), Arc::new(MockMatcher), Arc::new(MockPasswords))
        .with_query_cache(cache.clone());

    let result = profile_details::put(
        &services,
        Some(token),
        ProfileDetailsInput {
            astrology_consent: true,
            birth_chart_matching_consent: false,
            ..Default::default()
        },
    )
    .await
    .unwrap();

    assert_eq!(result["charts_invalidated"], false);
    assert_eq!(result["chart_matching_consent_changed"], true);
    assert_eq!(result["search_results_invalidated"], true);
    assert!(cache.search_cache.lock().unwrap().is_empty());
    assert!(repo
        .get("birth_chart_revision", "owner-visible-chart")
        .await
        .unwrap()
        .is_some());
    assert!(repo.get("natal_chart", user_id).await.unwrap().is_some());
    assert_eq!(
        repo.get("profile", user_id).await.unwrap().unwrap()["birth_chart"]["summary"],
        "owner chart"
    );
}

#[tokio::test]
async fn changing_birth_date_invalidates_chart_revisions_and_cached_recommendations() {
    let repo = Arc::new(MemoryRepository::default());
    let user_id = "chart-date-change-owner";
    let token = "chart-date-change-token";
    repo.put(
        "session",
        &hash(token),
        user_id,
        "",
        json!({"user_id":user_id,"expires_at":Utc::now().timestamp() + 3600}),
    )
    .await
    .unwrap();
    let prior = ProfileDetails {
        birth_date: Some("1990-01-01".into()),
        birth_date_entered: Some("1990-01-01".into()),
        birth_date_precision: crate::domain::profile_details::DatePrecision::Exact,
        birth_calendar: crate::domain::profile_details::BirthCalendar::Gregorian,
        astrology_consent: true,
        birth_chart_matching_consent: true,
        ..Default::default()
    };
    repo.put("profile_details", user_id, user_id, "", json!(prior))
        .await
        .unwrap();
    repo.put(
        "birth_chart_revision",
        "date-bound-chart",
        user_id,
        "",
        json!({"chart_id":"date-bound-chart","system":"western.natal","revision":1}),
    )
    .await
    .unwrap();
    let cache = Arc::new(MockQueryCache::default());
    cache
        .set_search_results("search_matches:viewer:cached", &[], 900)
        .await
        .unwrap();
    let services = Services::new(repo.clone(), Arc::new(MockMatcher), Arc::new(MockPasswords))
        .with_query_cache(cache.clone());

    let result = profile_details::put(
        &services,
        Some(token),
        ProfileDetailsInput {
            birth_date: Some("1991-01-01".into()),
            birth_date_precision: crate::domain::profile_details::DatePrecision::Exact,
            astrology_consent: true,
            birth_chart_matching_consent: true,
            ..Default::default()
        },
    )
    .await
    .unwrap();

    assert_eq!(result["charts_invalidated"], true);
    assert_eq!(result["search_results_invalidated"], true);
    assert!(cache.search_cache.lock().unwrap().is_empty());
    assert!(repo
        .list("birth_chart_revision", Some(user_id))
        .await
        .unwrap()
        .is_empty());
}

#[tokio::test]
async fn legacy_profile_matching_does_not_return_or_cache_recommendations() {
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

    // The legacy generic matcher must not serve even previously cached recommendations.
    let error = prompt_match(&services, uid, prompt, None)
        .await
        .unwrap_err();
    assert!(error.to_string().contains("chart-first matching"));
    assert_eq!(
        mock_cache
            .get_search_calls
            .load(std::sync::atomic::Ordering::SeqCst),
        0
    );
    assert!(mock_cache.search_cache.lock().unwrap().is_empty());
}
