//! Concrete adapters translate infrastructure failures at the application boundary.
use crate::{
    application::ports::{
        MatchResult, Matcher, OtpPort, Passwords, QueryCachePort, RateLimiterPort,
        RealtimeFanoutPort, Repository,
    },
    domain::{
        entities::{Profile, PromptCriteria},
        error::{AppError, DomainError, ErrorKind},
    },
    infrastructure::{matching, store::Store},
};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::{Mutex, RwLock};

use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use async_trait::async_trait;
use serde_json::Value;
fn persistence(e: sea_orm::DbErr) -> AppError {
    tracing::error!(error=%e,"persistence operation failed");
    AppError(ErrorKind::Internal, "Database operation failed".into())
}
#[async_trait]
impl Repository for Store {
    async fn get(&self, kind: &str, id: &str) -> Result<Option<Value>, AppError> {
        Store::get(self, kind, id).await.map_err(persistence)
    }
    async fn list(&self, kind: &str, owner: Option<&str>) -> Result<Vec<Value>, AppError> {
        Store::list(self, kind, owner).await.map_err(persistence)
    }
    async fn participant_records(
        &self,
        kind: &str,
        participant: &str,
    ) -> Result<Vec<Value>, AppError> {
        Store::participant_records(self, kind, participant)
            .await
            .map_err(persistence)
    }
    async fn put(
        &self,
        kind: &str,
        id: &str,
        owner: &str,
        peer: &str,
        data: Value,
    ) -> Result<(), AppError> {
        Store::put(self, kind, id, owner, peer, data)
            .await
            .map_err(persistence)
    }
    async fn create(
        &self,
        kind: &str,
        id: &str,
        owner: &str,
        peer: &str,
        data: Value,
    ) -> Result<bool, AppError> {
        Store::create(self, kind, id, owner, peer, data)
            .await
            .map_err(persistence)
    }
    async fn replace_if(
        &self,
        kind: &str,
        id: &str,
        expected: Value,
        next: Value,
    ) -> Result<bool, AppError> {
        Store::replace_if(self, kind, id, expected, next)
            .await
            .map_err(persistence)
    }
    async fn transition_with_notification(
        &self,
        id: &str,
        sender: &str,
        recipient: &str,
        expected: Option<Value>,
        next: Value,
        notification_owner: &str,
        actor: &str,
        notification: Value,
    ) -> Result<bool, AppError> {
        Store::transition_with_notification(
            self,
            id,
            sender,
            recipient,
            expected,
            next,
            notification_owner,
            actor,
            notification,
        )
        .await
        .map_err(persistence)
    }
    async fn get_user_by_phone(
        &self,
        phone: &str,
    ) -> Result<Option<crate::domain::entities::User>, AppError> {
        Store::find_user_by_phone(self, phone)
            .await
            .map_err(Into::into)
    }
    async fn create_phone_user(
        &self,
        user: &crate::domain::entities::User,
    ) -> Result<crate::domain::entities::User, AppError> {
        Store::create_user(self, user).await.map_err(Into::into)
    }
    async fn list_notifications(
        &self,
        user_id: uuid::Uuid,
        since: Option<&str>,
        limit: usize,
    ) -> Result<Vec<crate::domain::entities::NotificationItem>, AppError> {
        <Store as crate::application::ports::NotificationStorePort>::list_notifications(
            self, user_id, since, limit,
        )
        .await
        .map_err(Into::into)
    }
    async fn mark_notifications_read(
        &self,
        user_id: uuid::Uuid,
        ids: &[uuid::Uuid],
    ) -> Result<u64, AppError> {
        <Store as crate::application::ports::NotificationStorePort>::mark_notifications_read(
            self, user_id, ids,
        )
        .await
        .map_err(Into::into)
    }
    async fn save_outbox_event(
        &self,
        event: &crate::domain::entities::OutboxEvent,
    ) -> Result<(), AppError> {
        <Store as crate::application::ports::OutboxStorePort>::enqueue_outbox_event(self, event)
            .await
            .map_err(Into::into)
    }
    async fn fetch_pending_outbox_events(
        &self,
        limit: usize,
    ) -> Result<Vec<crate::domain::entities::OutboxEvent>, AppError> {
        <Store as crate::application::ports::OutboxStorePort>::fetch_pending_outbox_events(
            self, limit,
        )
        .await
        .map_err(Into::into)
    }
    async fn mark_outbox_event_processed(&self, id: uuid::Uuid) -> Result<(), AppError> {
        <Store as crate::application::ports::OutboxStorePort>::mark_outbox_event_processed(self, id)
            .await
            .map_err(Into::into)
    }
    async fn save_notification_with_outbox(
        &self,
        notification: &crate::domain::entities::NotificationItem,
        outbox: &crate::domain::entities::OutboxEvent,
    ) -> Result<(), AppError> {
        <Store as crate::application::ports::OutboxStorePort>::save_notification_with_outbox(
            self,
            notification,
            outbox,
        )
        .await
        .map_err(Into::into)
    }
}
pub struct ProviderMatcher {
    pub store: Store,
}
#[async_trait]
impl Matcher for ProviderMatcher {
    async fn index_profile(&self, profile: &Profile) -> Result<(), AppError> {
        let current_source = format!(
            "{} {} {} {} {} {}",
            profile.education.trim(),
            profile.gender.trim(),
            profile.occupation.trim(),
            profile.hobbies.join(" "),
            profile.preferences.trim(),
            profile.country.trim()
        );
        let mut hasher = Sha256::new();
        hasher.update(current_source.as_bytes());
        let current_fingerprint = format!("{:x}", hasher.finalize());

        // Cost Bomb #3 Fix: Check if existing stored embedding has matching source or fingerprint
        if let Ok(Some(emb_record)) = self.store.get("embedding", &profile.id).await {
            let old_source = emb_record.get("source").and_then(|s| s.as_str());
            let old_fp = emb_record
                .get("profile_fingerprint")
                .and_then(|s| s.as_str());
            if old_source == Some(&current_source) || old_fp == Some(&current_fingerprint) {
                tracing::info!(profile_id = %profile.id, "ProviderMatcher: profile fingerprint matches existing embedding; skipping re-embedding");
                return Ok(());
            }
        }

        matching::index_profile(&self.store, profile)
            .await
            .map_err(|e| {
                tracing::warn!(error=%e,"profile indexing failed");
                AppError(
                    ErrorKind::Unavailable,
                    "Profile indexing provider unavailable; profile was not saved".into(),
                )
            })
    }
    async fn search(&self, prompt: &str, user_id: &str) -> Result<Vec<MatchResult>, AppError> {
        let cache = RedisAdapter::get_shared();
        let normalized = crate::application::services::support::normalize_query_prompt(prompt);
        let cache_key = crate::application::services::support::compute_search_cache_key(
            user_id,
            &normalized,
            None,
        );

        if let Some(cached) = cache.get_search_results(&cache_key).await {
            tracing::info!(user_id, "ProviderMatcher: search cache hit");
            return Ok(cached);
        }

        let results = matching::search_store(prompt, user_id, &self.store)
            .await
            .map_err(|e| {
                tracing::warn!(error=%e,"matching failed");
                AppError(
                    ErrorKind::Unavailable,
                    "Matching provider unavailable".into(),
                )
            })?;

        let _ = cache.set_search_results(&cache_key, &results, 900).await;
        Ok(results)
    }
    async fn search_with_criteria(
        &self,
        prompt: &str,
        criteria: &PromptCriteria,
        user_id: &str,
    ) -> Result<Vec<MatchResult>, AppError> {
        let cache = RedisAdapter::get_shared();
        let normalized = crate::application::services::support::normalize_query_prompt(prompt);
        let cache_key = crate::application::services::support::compute_search_cache_key(
            user_id,
            &normalized,
            Some(criteria),
        );

        if let Some(cached) = cache.get_search_results(&cache_key).await {
            tracing::info!(user_id, "ProviderMatcher: search_with_criteria cache hit");
            return Ok(cached);
        }

        let results = self.search(prompt, user_id).await?;
        let _ = cache.set_search_results(&cache_key, &results, 900).await;
        Ok(results)
    }
}
pub struct ArgonPasswords;
#[async_trait]
impl Passwords for ArgonPasswords {
    async fn hash(&self, password: String) -> Result<String, AppError> {
        static CACHE: std::sync::OnceLock<std::sync::Mutex<HashMap<String, String>>> =
            std::sync::OnceLock::new();
        let demo = std::env::var("DEMO_MODE").as_deref() == Ok("true");
        if demo {
            if let Ok(guard) = CACHE
                .get_or_init(|| std::sync::Mutex::new(HashMap::new()))
                .lock()
            {
                if let Some(cached) = guard.get(&password) {
                    return Ok(cached.clone());
                }
            }
        }
        let pw_clone = password.clone();
        let hashed = tokio::task::spawn_blocking(move || {
            Argon2::default()
                .hash_password(pw_clone.as_bytes(), &SaltString::generate(&mut OsRng))
                .map(|h| h.to_string())
        })
        .await
        .map_err(|_| AppError(ErrorKind::Internal, "Password hashing failed".into()))?
        .map_err(|_| AppError(ErrorKind::Internal, "Password hashing failed".into()))?;
        if demo {
            if let Ok(mut guard) = CACHE
                .get_or_init(|| std::sync::Mutex::new(HashMap::new()))
                .lock()
            {
                guard.insert(password, hashed.clone());
            }
        }
        Ok(hashed)
    }
    async fn verify(&self, password: String, encoded: String) -> Result<bool, AppError> {
        static VERIFY_CACHE: std::sync::OnceLock<
            std::sync::Mutex<HashMap<(String, String), bool>>,
        > = std::sync::OnceLock::new();
        let demo = std::env::var("DEMO_MODE").as_deref() == Ok("true");
        if demo {
            if let Ok(guard) = VERIFY_CACHE
                .get_or_init(|| std::sync::Mutex::new(HashMap::new()))
                .lock()
            {
                if let Some(&res) = guard.get(&(password.clone(), encoded.clone())) {
                    return Ok(res);
                }
            }
        }
        let pw_clone = password.clone();
        let enc_clone = encoded.clone();
        let valid = tokio::task::spawn_blocking(move || {
            PasswordHash::new(&enc_clone)
                .map(|h| {
                    Argon2::default()
                        .verify_password(pw_clone.as_bytes(), &h)
                        .is_ok()
                })
                .unwrap_or(false)
        })
        .await
        .map_err(|_| AppError(ErrorKind::Internal, "Password verification failed".into()))?;
        if demo {
            if let Ok(mut guard) = VERIFY_CACHE
                .get_or_init(|| std::sync::Mutex::new(HashMap::new()))
                .lock()
            {
                guard.insert((password, encoded), valid);
            }
        }
        Ok(valid)
    }
}

/// Lua script enforcing atomic OTP generation, cooldown, and hourly rate limits.
pub const OTP_REQUEST_LUA: &str = r#"
local key_code = KEYS[1]
local key_cooldown = KEYS[2]
local key_hourly = KEYS[3]
local key_attempts = KEYS[4]

local code = ARGV[1]
local ttl = tonumber(ARGV[2])
local cooldown = tonumber(ARGV[3])
local max_hourly = tonumber(ARGV[4])

-- 1. Enforce cooldown between requests for the same phone number
local cooldown_ttl = redis.call('TTL', key_cooldown)
if cooldown_ttl > 0 then
    return { 'COOLDOWN', tostring(cooldown_ttl) }
end

-- 2. Increment & enforce hourly request counter to prevent abuse
local hourly = redis.call('GET', key_hourly)
if hourly and tonumber(hourly) >= max_hourly then
    return { 'RATE_LIMITED', tostring(hourly) }
end

-- 3. Set OTP with TTL
redis.call('SET', key_code, code, 'EX', ttl)

-- 4. Set cooldown
redis.call('SET', key_cooldown, '1', 'EX', cooldown)

-- 5. Increment hourly request counter and ensure 1h TTL
local count = redis.call('INCR', key_hourly)
if count == 1 then
    redis.call('EXPIRE', key_hourly, 3600)
end

-- 6. Reset attempt counter for new challenge
redis.call('DEL', key_attempts)

return { 'OK', tostring(cooldown) }
"#;

/// Lua script enforcing atomic single-use verification, attempt limiting, and immediate invalidation.
pub const OTP_VERIFY_LUA: &str = r#"
local key_code = KEYS[1]
local key_attempts = KEYS[2]

local code = ARGV[1]
local max_attempts = tonumber(ARGV[2])

-- 1. Check if attempts already exceeded max (lockout)
local attempts = redis.call('GET', key_attempts)
if attempts and tonumber(attempts) >= max_attempts then
    return { 'LOCKED_OUT', tostring(attempts) }
end

-- 2. Check if code exists and is not expired
local stored_code = redis.call('GET', key_code)
if not stored_code then
    return { 'EXPIRED', '0' }
end

-- 3. Verify code equality
if stored_code == code then
    -- Atomically delete key on success: single-use verification guaranteed
    redis.call('DEL', key_code)
    redis.call('DEL', key_attempts)
    return { 'OK', '0' }
else
    -- Mismatch: atomically increment attempt count
    local new_attempts = redis.call('INCR', key_attempts)
    local code_ttl = redis.call('TTL', key_code)
    if code_ttl > 0 then
        redis.call('EXPIRE', key_attempts, code_ttl)
    else
        redis.call('EXPIRE', key_attempts, 300)
    end
    if new_attempts >= max_attempts then
        -- Atomically delete code key to lock out and prevent further attempts
        redis.call('DEL', key_code)
        return { 'LOCKED_OUT', tostring(new_attempts) }
    end
    return { 'MISMATCH', tostring(new_attempts) }
end
"#;

/// Generates an equiprobable uniform 6-digit OTP code.
fn generate_otp_code() -> String {
    loop {
        let random = uuid::Uuid::new_v4().as_u128() as u32;
        if random < u32::MAX - (u32::MAX % 1_000_000) {
            return format!("{:06}", random % 1_000_000);
        }
    }
}

/// Thread-safe in-memory state simulating Redis OTP keys and cache when Redis is not running.
#[derive(Default)]
pub struct InMemoryOtpState {
    pub codes: HashMap<String, (String, Instant, Duration)>,
    pub cooldowns: HashMap<String, (Instant, Duration)>,
    pub hourly: HashMap<String, (u32, Instant)>,
    pub attempts: HashMap<String, u32>,
    pub query_embeddings: HashMap<String, (Vec<f32>, Instant, Duration)>,
    pub search_results: HashMap<String, (Vec<MatchResult>, Instant, Duration)>,
    pub rate_limits: HashMap<String, (u32, Instant)>,
}

static SHARED_REDIS: std::sync::RwLock<Option<Arc<RedisAdapter>>> = std::sync::RwLock::new(None);

/// Redis adapter satisfying `OtpPort`, `RealtimeFanoutPort`, and `QueryCachePort`.
#[derive(Clone)]
pub struct RedisAdapter {
    conn: Option<redis::aio::ConnectionManager>,
    pub in_memory: Arc<Mutex<InMemoryOtpState>>,
    pub last_codes: Arc<RwLock<HashMap<String, String>>>,
}

pub type RedisOtpAdapter = RedisAdapter;
pub type RedisFanoutAdapter = RedisAdapter;

impl RedisAdapter {
    pub fn get_shared() -> Arc<RedisAdapter> {
        if let Ok(guard) = SHARED_REDIS.read() {
            if let Some(ref adapter) = *guard {
                return adapter.clone();
            }
        }
        let fallback = Arc::new(RedisAdapter::in_memory());
        if let Ok(mut guard) = SHARED_REDIS.write() {
            if let Some(ref adapter) = *guard {
                return adapter.clone();
            }
            *guard = Some(fallback.clone());
        }
        fallback
    }

    pub fn set_shared(adapter: Arc<RedisAdapter>) {
        if let Ok(mut guard) = SHARED_REDIS.write() {
            *guard = Some(adapter);
        }
    }

    pub async fn connect(url: &str) -> Result<Self, AppError> {
        let client = redis::Client::open(url).map_err(|e| {
            AppError(
                ErrorKind::Unavailable,
                format!("Redis client open failed: {e}"),
            )
        })?;
        let conn = client.get_connection_manager().await.map_err(|e| {
            AppError(
                ErrorKind::Unavailable,
                format!("Redis connection failed: {e}"),
            )
        })?;
        // One subscriber per process relays cross-replica fanout into the local
        // WebSocket broadcast, instead of one Redis connection per socket.
        Self::spawn_shared_subscriber(client);
        let adapter = Self {
            conn: Some(conn),
            in_memory: Arc::new(Mutex::new(InMemoryOtpState::default())),
            last_codes: Arc::new(RwLock::new(HashMap::new())),
        };
        Self::set_shared(Arc::new(adapter.clone()));
        Ok(adapter)
    }

    fn spawn_shared_subscriber(client: redis::Client) {
        use futures_util::StreamExt;
        tokio::spawn(async move {
            loop {
                match client.get_async_pubsub().await {
                    Ok(mut pubsub) => {
                        if pubsub.psubscribe("user:*").await.is_err()
                            || pubsub.psubscribe("channel:*").await.is_err()
                            || pubsub.psubscribe("events*").await.is_err()
                        {
                            tracing::warn!("Redis shared subscriber could not subscribe; retrying");
                        } else {
                            tracing::info!("Redis shared realtime subscriber ready");
                            let mut messages = pubsub.on_message();
                            while let Some(message) = messages.next().await {
                                if let Ok(payload) = message.get_payload::<String>() {
                                    let _ = crate::presentation::http::get_realtime_sender()
                                        .send((message.get_channel_name().to_owned(), payload));
                                }
                            }
                        }
                    }
                    Err(error) => {
                        tracing::warn!(error = %error, "Redis shared subscriber connection failed");
                    }
                }
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
        });
    }

    pub async fn connect_or_in_memory(url: &str) -> Self {
        if !url.trim().is_empty() {
            if let Ok(adapter) = Self::connect(url).await {
                tracing::info!(url = %url, "Connected to Redis successfully");
                return adapter;
            }
            tracing::warn!(url = %url, "Redis connection failed, falling back to in-memory mode");
        }
        Self::in_memory()
    }

    pub fn in_memory() -> Self {
        let adapter = Self {
            conn: None,
            in_memory: Arc::new(Mutex::new(InMemoryOtpState::default())),
            last_codes: Arc::new(RwLock::new(HashMap::new())),
        };
        if let Ok(guard) = SHARED_REDIS.read() {
            if guard.is_none() {
                drop(guard);
                Self::set_shared(Arc::new(adapter.clone()));
            }
        }
        adapter
    }

    pub async fn last_mock_code(&self, phone: &str) -> Option<String> {
        self.last_codes.read().await.get(phone).cloned()
    }

    /// Retrieve cached query embedding vector by normalized query prompt.
    pub async fn get_query_embedding(&self, normalized_prompt: &str) -> Option<Vec<f32>> {
        let key =
            crate::application::services::support::compute_query_embed_cache_key(normalized_prompt);

        if let Some(conn) = &self.conn {
            let mut conn = conn.clone();
            let res: Result<Option<String>, _> =
                redis::cmd("GET").arg(&key).query_async(&mut conn).await;
            if let Ok(Some(val_str)) = res {
                if let Ok(vec) = serde_json::from_str::<Vec<f32>>(&val_str) {
                    tracing::debug!(prompt = %normalized_prompt, "Redis query embedding cache hit");
                    return Some(vec);
                }
            }
            None
        } else {
            let mut state = self.in_memory.lock().await;
            let now = Instant::now();
            if let Some((vec, created_at, ttl)) = state.query_embeddings.get(&key).cloned() {
                if now.duration_since(created_at) < ttl {
                    tracing::debug!(prompt = %normalized_prompt, "In-memory query embedding cache hit");
                    return Some(vec);
                } else {
                    state.query_embeddings.remove(&key);
                }
            }
            None
        }
    }

    /// Cache query embedding vector for normalized prompt with TTL (clamped between 10 and 30 minutes).
    pub async fn set_query_embedding(
        &self,
        normalized_prompt: &str,
        embedding: &[f32],
        ttl_secs: u64,
    ) -> Result<(), DomainError> {
        let ttl_clamped = ttl_secs.clamp(600, 1800);
        let key =
            crate::application::services::support::compute_query_embed_cache_key(normalized_prompt);

        let val_str = serde_json::to_string(embedding)
            .map_err(|e| DomainError::internal(format!("Embedding serialization failed: {e}")))?;

        if let Some(conn) = &self.conn {
            let mut conn = conn.clone();
            let _: Result<(), _> = redis::cmd("SET")
                .arg(&key)
                .arg(&val_str)
                .arg("EX")
                .arg(ttl_clamped)
                .query_async(&mut conn)
                .await;
        } else {
            let mut state = self.in_memory.lock().await;
            state.query_embeddings.insert(
                key,
                (
                    embedding.to_vec(),
                    Instant::now(),
                    Duration::from_secs(ttl_clamped),
                ),
            );
        }
        Ok(())
    }

    /// Retrieve cached search results by cache key.
    pub async fn get_search_results(&self, cache_key: &str) -> Option<Vec<MatchResult>> {
        let key = format!("cache:{cache_key}");

        if let Some(conn) = &self.conn {
            let mut conn = conn.clone();
            let res: Result<Option<String>, _> =
                redis::cmd("GET").arg(&key).query_async(&mut conn).await;
            if let Ok(Some(val_str)) = res {
                if let Ok(results) = serde_json::from_str::<Vec<MatchResult>>(&val_str) {
                    tracing::debug!(key = %cache_key, "Redis search results cache hit");
                    return Some(results);
                }
            }
            None
        } else {
            let mut state = self.in_memory.lock().await;
            let now = Instant::now();
            if let Some((results, created_at, ttl)) = state.search_results.get(&key).cloned() {
                if now.duration_since(created_at) < ttl {
                    tracing::debug!(key = %cache_key, "In-memory search results cache hit");
                    return Some(results);
                } else {
                    state.search_results.remove(&key);
                }
            }
            None
        }
    }

    /// Cache search results with TTL (clamped between 10 and 30 minutes).
    pub async fn set_search_results(
        &self,
        cache_key: &str,
        results: &[MatchResult],
        ttl_secs: u64,
    ) -> Result<(), DomainError> {
        let ttl_clamped = ttl_secs.clamp(600, 1800);
        let key = format!("cache:{cache_key}");

        let val_str = serde_json::to_string(results).map_err(|e| {
            DomainError::internal(format!("Match results serialization failed: {e}"))
        })?;

        if let Some(conn) = &self.conn {
            let mut conn = conn.clone();
            let _: Result<(), _> = redis::cmd("SET")
                .arg(&key)
                .arg(&val_str)
                .arg("EX")
                .arg(ttl_clamped)
                .query_async(&mut conn)
                .await;
        } else {
            let mut state = self.in_memory.lock().await;
            state.search_results.insert(
                key,
                (
                    results.to_vec(),
                    Instant::now(),
                    Duration::from_secs(ttl_clamped),
                ),
            );
        }
        Ok(())
    }
}

#[async_trait]
impl QueryCachePort for RedisAdapter {
    async fn get_query_embedding(&self, normalized_prompt: &str) -> Option<Vec<f32>> {
        self.get_query_embedding(normalized_prompt).await
    }
    async fn set_query_embedding(
        &self,
        normalized_prompt: &str,
        embedding: &[f32],
        ttl_secs: u64,
    ) -> Result<(), DomainError> {
        self.set_query_embedding(normalized_prompt, embedding, ttl_secs)
            .await
    }
    async fn get_search_results(&self, cache_key: &str) -> Option<Vec<MatchResult>> {
        self.get_search_results(cache_key).await
    }
    async fn set_search_results(
        &self,
        cache_key: &str,
        results: &[MatchResult],
        ttl_secs: u64,
    ) -> Result<(), DomainError> {
        self.set_search_results(cache_key, results, ttl_secs).await
    }
}

#[async_trait]
impl OtpPort for RedisAdapter {
    async fn last_mock_code(&self, phone: &str) -> Option<String> {
        self.last_codes.read().await.get(phone).cloned()
    }

    async fn request_otp(&self, phone: &str) -> Result<u64, DomainError> {
        let phone = phone.trim();
        if phone.is_empty() {
            return Err(DomainError::invalid("Phone number is required"));
        }
        let code = generate_otp_code();
        let ttl_sec: u64 = 300;
        let cooldown_sec: u64 = 60;
        let max_hourly: u32 = 5;

        if let Some(conn) = &self.conn {
            let mut conn = conn.clone();
            let key_code = format!("otp:code:{phone}");
            let key_cooldown = format!("otp:cooldown:{phone}");
            let key_hourly = format!("otp:hourly:{phone}");
            let key_attempts = format!("otp:attempts:{phone}");

            let script = redis::Script::new(OTP_REQUEST_LUA);
            let res: Vec<String> = script
                .key(key_code)
                .key(key_cooldown)
                .key(key_hourly)
                .key(key_attempts)
                .arg(&code)
                .arg(ttl_sec)
                .arg(cooldown_sec)
                .arg(max_hourly)
                .invoke_async(&mut conn)
                .await
                .map_err(|e| DomainError::storage(format!("Redis EVAL OTP request failed: {e}")))?;

            let status = res.first().map(|s| s.as_str()).unwrap_or("");
            match status {
                "OK" => {
                    println!("[OTP MOCK] Sent OTP {} to {}", code, phone);
                    eprintln!("[OTP MOCK] Sent OTP {} to {}", code, phone);
                    tracing::info!("[OTP MOCK] Sent OTP {} to {}", code, phone);
                    self.last_codes
                        .write()
                        .await
                        .insert(phone.to_string(), code);
                    let cd = res
                        .get(1)
                        .and_then(|s| s.parse::<u64>().ok())
                        .unwrap_or(cooldown_sec);
                    Ok(cd)
                }
                "COOLDOWN" | "RATE_LIMITED" => Err(DomainError::OtpRateLimited),
                other => Err(DomainError::internal(format!(
                    "Unexpected Redis response: {other}"
                ))),
            }
        } else {
            // Atomic in-memory execution matching Lua script semantics
            let mut state = self.in_memory.lock().await;
            let now = Instant::now();

            if let Some((created_at, dur)) = state.cooldowns.get(phone) {
                if now.duration_since(*created_at) < *dur {
                    return Err(DomainError::OtpRateLimited);
                }
            }

            if let Some((count, start)) = state.hourly.get_mut(phone) {
                if now.duration_since(*start) < Duration::from_secs(3600) {
                    if *count >= max_hourly {
                        return Err(DomainError::OtpRateLimited);
                    }
                    *count += 1;
                } else {
                    *count = 1;
                    *start = now;
                }
            } else {
                state.hourly.insert(phone.to_string(), (1, now));
            }

            state.codes.insert(
                phone.to_string(),
                (code.clone(), now, Duration::from_secs(ttl_sec)),
            );
            state
                .cooldowns
                .insert(phone.to_string(), (now, Duration::from_secs(cooldown_sec)));
            state.attempts.remove(phone);

            println!("[OTP MOCK] Sent OTP {} to {}", code, phone);
            eprintln!("[OTP MOCK] Sent OTP {} to {}", code, phone);
            tracing::info!("[OTP MOCK] Sent OTP {} to {}", code, phone);
            self.last_codes
                .write()
                .await
                .insert(phone.to_string(), code);
            Ok(cooldown_sec)
        }
    }

    async fn verify_otp(&self, phone: &str, code: &str) -> Result<bool, DomainError> {
        let phone = phone.trim();
        let code = code.trim();
        let max_attempts: u32 = 5;

        if let Some(conn) = &self.conn {
            let mut conn = conn.clone();
            let key_code = format!("otp:code:{phone}");
            let key_attempts = format!("otp:attempts:{phone}");

            let script = redis::Script::new(OTP_VERIFY_LUA);
            let res: Vec<String> = script
                .key(key_code)
                .key(key_attempts)
                .arg(code)
                .arg(max_attempts)
                .invoke_async(&mut conn)
                .await
                .map_err(|e| DomainError::storage(format!("Redis EVAL OTP verify failed: {e}")))?;

            let status = res.first().map(|s| s.as_str()).unwrap_or("");
            match status {
                "OK" => {
                    self.last_codes.write().await.remove(phone);
                    Ok(true)
                }
                "EXPIRED" => Err(DomainError::OtpExpired),
                "LOCKED_OUT" => Err(DomainError::OtpRateLimited),
                "MISMATCH" => Err(DomainError::OtpInvalid),
                other => Err(DomainError::internal(format!(
                    "Unexpected Redis response: {other}"
                ))),
            }
        } else {
            // Atomic in-memory execution matching Lua script semantics
            let mut state = self.in_memory.lock().await;
            let attempts = state.attempts.get(phone).copied().unwrap_or(0);
            if attempts >= max_attempts {
                return Err(DomainError::OtpRateLimited);
            }

            let now = Instant::now();
            let Some((stored_code, created_at, ttl)) = state.codes.get(phone).cloned() else {
                return Err(DomainError::OtpExpired);
            };

            if now.duration_since(created_at) >= ttl {
                state.codes.remove(phone);
                return Err(DomainError::OtpExpired);
            }

            if stored_code == code {
                state.codes.remove(phone);
                state.attempts.remove(phone);
                self.last_codes.write().await.remove(phone);
                Ok(true)
            } else {
                let new_attempts = attempts + 1;
                state.attempts.insert(phone.to_string(), new_attempts);
                if new_attempts >= max_attempts {
                    state.codes.remove(phone);
                    return Err(DomainError::OtpRateLimited);
                }
                Err(DomainError::OtpInvalid)
            }
        }
    }
}

#[async_trait]
impl RealtimeFanoutPort for RedisAdapter {
    async fn fanout(&self, channel: &str, message: &str) -> Result<(), DomainError> {
        if let Some(conn) = &self.conn {
            let mut conn = conn.clone();
            redis::cmd("PUBLISH")
                .arg(channel)
                .arg(message)
                .query_async::<()>(&mut conn)
                .await
                .map_err(|e| DomainError::storage(format!("Redis PUBLISH failed: {e}")))?;
            // The process-wide subscriber receives this publish and forwards it to
            // the local broadcast, so a direct local send here would duplicate it.
            tracing::debug!(channel = %channel, "Published fanout message to Redis channel");
        } else {
            let _ = crate::presentation::http::get_realtime_sender()
                .send((channel.to_string(), message.to_string()));
            tracing::info!(channel = %channel, message = %message, "[FANOUT MOCK] Broadcast message");
        }
        Ok(())
    }
}

const RATE_LIMIT_LUA: &str = r#"
    local current = redis.call('INCR', KEYS[1])
    if current == 1 then
        redis.call('EXPIRE', KEYS[1], tonumber(ARGV[1]))
    end
    local ttl = redis.call('TTL', KEYS[1])
    if ttl < 0 then
        ttl = tonumber(ARGV[1])
        redis.call('EXPIRE', KEYS[1], ttl)
    end
    if current > tonumber(ARGV[2]) then
        return {0, ttl}
    end
    return {1, ttl}
"#;

#[async_trait]
impl RateLimiterPort for RedisAdapter {
    async fn check(
        &self,
        key: &str,
        window_secs: u64,
        max_requests: i64,
    ) -> Result<(bool, u64), DomainError> {
        if let Some(conn) = &self.conn {
            let mut conn = conn.clone();
            let res: Result<(i64, i64), _> = redis::Script::new(RATE_LIMIT_LUA)
                .key(key)
                .arg(window_secs)
                .arg(max_requests)
                .invoke_async(&mut conn)
                .await;
            return match res {
                Ok((allowed, ttl)) => Ok((allowed == 1, ttl.max(1) as u64)),
                Err(e) => Err(DomainError::storage(format!(
                    "Redis rate limit failed: {e}"
                ))),
            };
        }
        let mut state = self.in_memory.lock().await;
        let now = Instant::now();
        let window = Duration::from_secs(window_secs.max(1));
        let entry = state
            .rate_limits
            .entry(key.to_owned())
            .or_insert((0, now + window));
        if now >= entry.1 {
            *entry = (0, now + window);
        }
        entry.0 = entry.0.saturating_add(1);
        let retry_after = entry.1.saturating_duration_since(now).as_secs().max(1);
        Ok(((entry.0 as i64) <= max_requests, retry_after))
    }
}

#[cfg(test)]
mod adapter_tests {
    use super::*;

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
    async fn test_provider_matcher_fingerprint_guard() {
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
        };

        let current_source = format!(
            "{} {} {} {} {} {}",
            profile.education.trim(),
            profile.gender.trim(),
            profile.occupation.trim(),
            profile.hobbies.join(" "),
            profile.preferences.trim(),
            profile.country.trim()
        );
        let mut hasher = Sha256::new();
        hasher.update(current_source.as_bytes());
        let current_fingerprint = format!("{:x}", hasher.finalize());

        // Pre-populate embedding with matching source and fingerprint
        let embedding_record = serde_json::json!({
            "profile_id": profile.id,
            "model": "text-embedding-3-small",
            "source": current_source,
            "profile_fingerprint": current_fingerprint,
            "vector": vec![0.0f32; 1536]
        });
        store
            .put("embedding", &profile.id, &profile.id, "", embedding_record)
            .await
            .unwrap();

        // Index profile must detect matching fingerprint and skip external embed_profile cleanly
        let res = matcher.index_profile(&profile).await;
        assert!(
            res.is_ok(),
            "Fingerprint match must succeed without calling external embedding API"
        );
    }
}
