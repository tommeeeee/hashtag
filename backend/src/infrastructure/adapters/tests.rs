use super::*;
use crate::{
    application::ports::{MatchResult, Matcher, OtpPort, RealtimeFanoutPort},
    domain::{
        entities::{Candidate, Profile},
        error::DomainError,
    },
    infrastructure::store::Store,
};

fn match_result(profile_id: &str) -> MatchResult {
    MatchResult {
        profile: Candidate {
            id: profile_id.into(),
            display_name: "Member".into(),
            education: String::new(),
            gender: String::new(),
            occupation: String::new(),
            hobbies: vec![],
            country: String::new(),
            visual_archetypes: vec![],
            visual_summary: None,
        },
        score: 0.5,
        reason: String::new(),
    }
}

#[tokio::test]
async fn search_cache_invalidation_covers_viewer_and_candidate() {
    let adapter = RedisAdapter::in_memory();
    adapter
        .set_search_results(
            "search_matches:revoked:own",
            &[match_result("candidate")],
            900,
        )
        .await
        .unwrap();
    adapter
        .set_search_results(
            "search_matches:viewer:has-revoked-candidate",
            &[match_result("revoked")],
            900,
        )
        .await
        .unwrap();
    adapter
        .set_search_results(
            "search_matches:viewer:unrelated",
            &[match_result("other")],
            900,
        )
        .await
        .unwrap();

    adapter.invalidate_profile_results("revoked").await.unwrap();

    assert!(adapter
        .get_search_results("search_matches:revoked:own")
        .await
        .is_none());
    assert!(adapter
        .get_search_results("search_matches:viewer:has-revoked-candidate")
        .await
        .is_none());
    assert!(adapter
        .get_search_results("search_matches:viewer:unrelated")
        .await
        .is_some());
}

#[tokio::test]
async fn test_redis_adapter_otp_lifecycle_in_memory() {
    let adapter = RedisAdapter::in_memory();
    let phone = "+66891234567";

    // Request OTP
    let cd = adapter.request_otp(phone).await.unwrap();
    assert_eq!(cd, 60);

    // Immediate subsequent request must fail with rate limited (cooldown)
    let rate_limited = adapter.request_otp(phone).await;
    assert_eq!(rate_limited.unwrap_err(), DomainError::OtpRateLimited);

    // Retrieve mock code
    let code = adapter.last_mock_code(phone).await.unwrap();
    assert_eq!(code.len(), 6);

    // Incorrect code attempt
    let err = adapter.verify_otp(phone, "000000").await;
    assert_eq!(err.unwrap_err(), DomainError::OtpInvalid);

    // Successful verify
    let ok = adapter.verify_otp(phone, &code).await.unwrap();
    assert!(ok);

    // Single-use: verifying again immediately fails with expired (deleted on use)
    let reused = adapter.verify_otp(phone, &code).await;
    assert_eq!(reused.unwrap_err(), DomainError::OtpExpired);
}

#[tokio::test]
async fn test_redis_adapter_lockout_after_5_attempts() {
    let adapter = RedisAdapter::in_memory();
    let phone = "+66897654321";

    adapter.request_otp(phone).await.unwrap();
    let code = adapter.last_mock_code(phone).await.unwrap();

    // 4 failed attempts
    for _ in 0..4 {
        let err = adapter.verify_otp(phone, "999999").await;
        assert_eq!(err.unwrap_err(), DomainError::OtpInvalid);
    }

    // 5th failed attempt causes lockout
    let lockout = adapter.verify_otp(phone, "999999").await;
    assert_eq!(lockout.unwrap_err(), DomainError::OtpRateLimited);

    // Subsequent attempt with correct code fails because it was locked out & invalidated
    let locked = adapter.verify_otp(phone, &code).await;
    assert_eq!(locked.unwrap_err(), DomainError::OtpRateLimited);
}

#[tokio::test]
async fn test_redis_fanout_mock() {
    let adapter = RedisAdapter::in_memory();
    let result = adapter.fanout("user:123", "{\"event\":\"test\"}").await;
    assert!(result.is_ok());
}

#[tokio::test]
async fn test_redis_adapter_query_embedding_cache() {
    let adapter = RedisAdapter::in_memory();
    let raw_prompt = "  Coffee   Lover   Bangkok  ";
    let normalized = crate::application::services::support::normalize_query_prompt(raw_prompt);
    let dummy_vector = vec![0.123f32, -0.456, 0.789];

    // 1. Initially cache miss
    let miss = adapter.get_query_embedding(&normalized).await;
    assert!(miss.is_none());

    // 2. Set embedding with 1800s TTL (30 min)
    adapter
        .set_query_embedding(&normalized, &dummy_vector, 1800)
        .await
        .unwrap();

    // 3. Cache hit on exact normalized query
    let hit1 = adapter.get_query_embedding(&normalized).await;
    assert_eq!(hit1, Some(dummy_vector.clone()));

    // 4. Cache hit on differently formatted prompt that normalizes to the same string
    let alt_prompt = "coffee lover bangkok";
    let alt_norm = crate::application::services::support::normalize_query_prompt(alt_prompt);
    let hit2 = adapter.get_query_embedding(&alt_norm).await;
    assert_eq!(hit2, Some(dummy_vector));

    // 5. Cache miss on distinct query
    let miss_distinct = adapter
        .get_query_embedding(
            &crate::application::services::support::normalize_query_prompt("Tea lover"),
        )
        .await;
    assert!(miss_distinct.is_none());
}

#[tokio::test]
async fn test_redis_adapter_search_results_cache() {
    use crate::domain::entities::Candidate;

    let adapter = RedisAdapter::in_memory();
    let cache_key = "search_matches:user-1:abc123hash";
    let results = vec![MatchResult {
        profile: Candidate {
            id: "c-1".into(),
            display_name: "Match 1".into(),
            education: "BSc".into(),
            gender: "female".into(),
            occupation: "Engineer".into(),
            hobbies: vec!["coding".into()],
            country: "Thailand".into(),
            visual_archetypes: vec![],
            visual_summary: None,
        },
        score: 0.98,
        reason: "High compatibility".into(),
    }];

    // 1. Initial miss
    assert!(adapter.get_search_results(cache_key).await.is_none());

    // 2. Set search results (900s TTL = 15 min)
    adapter
        .set_search_results(cache_key, &results, 900)
        .await
        .unwrap();

    // 3. Cache hit
    let cached = adapter.get_search_results(cache_key).await.unwrap();
    assert_eq!(cached.len(), 1);
    assert_eq!(cached[0].profile.display_name, "Match 1");
    assert_eq!(cached[0].score, 0.98);

    // 4. Distinct key miss
    assert!(adapter
        .get_search_results("search_matches:user-2:other")
        .await
        .is_none());
}

#[tokio::test]
async fn provider_matcher_skips_embedding_when_source_matches() {
    let store = Store::connect("sqlite::memory:").await.unwrap();
    let matcher = ProviderMatcher {
        store: store.clone(),
    };

    let profile = Profile {
        id: "guard-user-1".into(),
        display_name: "Bob".into(),
        status: "single".into(),
        education: "University of Tech".into(),
        birth_date: "1992-04-12".into(),
        gender: "male".into(),
        occupation: "Architect".into(),
        hobbies: vec!["architecture".into(), "skating".into()],
        preferences: "long term".into(),
        country: "Thailand".into(),
        birth_chart: None,
        astrology_consent: false,
        visual_archetypes: vec![],
        visual_summary: None,
    };

    let current_source = profile.searchable_content();

    // A matching source must skip a call to the external embedding provider.
    let embedding_record = serde_json::json!({
        "profile_id": profile.id,
        "model": "text-embedding-3-small",
        "source": current_source,
        "vector": vec![0.0f32; 1536]
    });
    store
        .put("embedding", &profile.id, &profile.id, "", embedding_record)
        .await
        .unwrap();

    matcher
        .index_profile(&profile)
        .await
        .expect("matching source should skip external re-embedding");
}

#[test]
fn test_precompiled_redis_lua_scripts_have_deterministic_sha1_hashes() {
    let otp_req_hash = super::OTP_REQUEST_SCRIPT.get_hash();
    let otp_ver_hash = super::OTP_VERIFY_SCRIPT.get_hash();
    let rate_limit_hash = super::RATE_LIMIT_SCRIPT.get_hash();

    assert_eq!(otp_req_hash.len(), 40);
    assert_eq!(otp_ver_hash.len(), 40);
    assert_eq!(rate_limit_hash.len(), 40);
    assert_ne!(otp_req_hash, otp_ver_hash);
    assert_ne!(otp_req_hash, rate_limit_hash);
}
