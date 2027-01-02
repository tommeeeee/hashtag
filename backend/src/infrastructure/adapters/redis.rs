//! Redis and in-memory fallback adapters for caching, OTP, pub/sub fanout, and rate limiting.
use crate::{
    application::ports::{
        MatchResult, OtpPort, QueryCachePort, RateLimiterPort, RealtimeFanoutPort,
    },
    domain::error::{AppError, DomainError, ErrorKind},
};
use async_trait::async_trait;
use std::collections::HashMap;
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};
use tokio::sync::{Mutex, RwLock};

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
pub(super) fn generate_otp_code() -> String {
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
        let config = redis::aio::ConnectionManagerConfig::new()
            .set_connection_timeout(Some(Duration::from_secs(3)))
            .set_response_timeout(Some(Duration::from_secs(3)));
        let conn = redis::aio::ConnectionManager::new_with_config(client.clone(), config)
            .await
            .map_err(|e| {
                AppError(
                    ErrorKind::Unavailable,
                    format!("Redis connection failed: {e}"),
                )
            })?;
        // Only realtime-capable processes consume Pub/Sub. REST and worker services still
        // publish through the shared adapter but do not amplify every socket event locally.
        let http_role = std::env::var("HTTP_ROLE")
            .unwrap_or_else(|_| "all".into())
            .to_lowercase();
        if matches!(http_role.as_str(), "all" | "chat") {
            Self::spawn_shared_subscriber(client);
        }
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
            let min_backoff = Duration::from_millis(500);
            let max_backoff = Duration::from_secs(15);
            let mut backoff = min_backoff;
            loop {
                match client.get_async_pubsub().await {
                    Ok(mut pubsub) => {
                        if pubsub.psubscribe("user:*").await.is_err() {
                            tracing::warn!(
                                backoff_ms = backoff.as_millis(),
                                "Redis shared subscriber could not subscribe; retrying with backoff"
                            );
                        } else {
                            backoff = min_backoff;
                            tracing::info!("Redis shared realtime subscriber ready");
                            let mut messages = pubsub.on_message();
                            while let Some(message) = messages.next().await {
                                if let Ok(payload) = message.get_payload::<String>() {
                                    crate::presentation::http::dispatch_realtime_event(
                                        message.get_channel_name(),
                                        &payload,
                                    );
                                }
                            }
                            tracing::warn!(
                                "Redis shared realtime subscriber stream ended; reconnecting"
                            );
                        }
                    }
                    Err(error) => {
                        tracing::warn!(
                            error = %error,
                            backoff_ms = backoff.as_millis(),
                            "Redis shared subscriber connection failed; applying backoff"
                        );
                    }
                }
                tokio::time::sleep(backoff).await;
                backoff = std::cmp::min(backoff * 2, max_backoff);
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

    pub async fn invalidate_search_results_for_user(
        &self,
        user_id: &str,
    ) -> Result<(), DomainError> {
        let prefix = format!("cache:search_matches:{user_id}:");
        if let Some(conn) = &self.conn {
            let mut conn = conn.clone();
            let mut cursor = 0u64;
            loop {
                let (next, keys): (u64, Vec<String>) = redis::cmd("SCAN")
                    .arg(cursor)
                    .arg("MATCH")
                    .arg(format!("{prefix}*"))
                    .arg("COUNT")
                    .arg(100)
                    .query_async(&mut conn)
                    .await
                    .map_err(|error| {
                        DomainError::internal(format!(
                            "Could not invalidate cached search results: {error}"
                        ))
                    })?;
                if !keys.is_empty() {
                    let _: () = redis::cmd("DEL")
                        .arg(keys)
                        .query_async(&mut conn)
                        .await
                        .map_err(|error| {
                            DomainError::internal(format!(
                                "Could not delete cached search results: {error}"
                            ))
                        })?;
                }
                cursor = next;
                if cursor == 0 {
                    break;
                }
            }
        } else {
            self.in_memory
                .lock()
                .await
                .search_results
                .retain(|key, _| !key.starts_with(&prefix));
        }
        Ok(())
    }

    pub async fn invalidate_all_search_results(&self) -> Result<(), DomainError> {
        let pattern = "cache:search_matches:*";
        if let Some(conn) = &self.conn {
            let mut conn = conn.clone();
            let mut cursor = 0u64;
            loop {
                let (next, keys): (u64, Vec<String>) = redis::cmd("SCAN")
                    .arg(cursor)
                    .arg("MATCH")
                    .arg(pattern)
                    .arg("COUNT")
                    .arg(100)
                    .query_async(&mut conn)
                    .await
                    .map_err(|error| {
                        DomainError::internal(format!(
                            "Could not invalidate cached search results: {error}"
                        ))
                    })?;
                if !keys.is_empty() {
                    let _: () = redis::cmd("DEL")
                        .arg(keys)
                        .query_async(&mut conn)
                        .await
                        .map_err(|error| {
                            DomainError::internal(format!(
                                "Could not delete cached search results: {error}"
                            ))
                        })?;
                }
                cursor = next;
                if cursor == 0 {
                    break;
                }
            }
        } else {
            self.in_memory.lock().await.search_results.clear();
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
    async fn invalidate_search_results_for_user(&self, user_id: &str) -> Result<(), DomainError> {
        self.invalidate_search_results_for_user(user_id).await
    }
    async fn invalidate_all_search_results(&self) -> Result<(), DomainError> {
        self.invalidate_all_search_results().await
    }
}

/// Pre-compiled Redis Lua scripts cached globally so their SHA-1 hashes (`EVALSHA`)
/// are computed only once for the lifetime of the process.
pub static OTP_REQUEST_SCRIPT: LazyLock<redis::Script> =
    LazyLock::new(|| redis::Script::new(OTP_REQUEST_LUA));
pub static OTP_VERIFY_SCRIPT: LazyLock<redis::Script> =
    LazyLock::new(|| redis::Script::new(OTP_VERIFY_LUA));
pub static RATE_LIMIT_SCRIPT: LazyLock<redis::Script> =
    LazyLock::new(|| redis::Script::new(RATE_LIMIT_LUA));

fn is_production_env() -> bool {
    std::env::var("APP_ENV").as_deref() == Ok("production")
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

            let res: Vec<String> = OTP_REQUEST_SCRIPT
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
                    super::sms::deliver_otp(phone, &code).await;
                    if !is_production_env() {
                        self.last_codes
                            .write()
                            .await
                            .insert(phone.to_string(), code);
                    }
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

            super::sms::deliver_otp(phone, &code).await;
            if !is_production_env() {
                self.last_codes
                    .write()
                    .await
                    .insert(phone.to_string(), code);
            }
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

            let res: Vec<String> = OTP_VERIFY_SCRIPT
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
            crate::presentation::http::dispatch_realtime_event(channel, message);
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
            let res: Result<(i64, i64), _> = RATE_LIMIT_SCRIPT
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
