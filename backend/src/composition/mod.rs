//! Composition root: the single place wiring concrete infrastructure adapters to application ports.
use crate::{
    application::{
        ports::{EventBusPort, OtpPort, QueryCachePort, RateLimiterPort, RealtimeFanoutPort},
        services::Services,
    },
    infrastructure::{
        adapters::{ArgonPasswords, ProviderMatcher, RedisAdapter},
        store::Store,
    },
    presentation,
};
use std::{sync::Arc, time::Duration};

mod match_history_worker;
mod messaging;
mod outbox;

pub use match_history_worker::*;
pub use messaging::*;
pub use outbox::*;

/// Constructs the full application router with all custom components and spawns Outbox Relay.
pub fn app_with_all_components(
    store: Store,
    otp: Option<Arc<dyn OtpPort>>,
    event_bus: Arc<dyn EventBusPort>,
    fanout: Arc<dyn RealtimeFanoutPort>,
) -> (axum::Router, OutboxRelayHandle) {
    app_with_integrations(store, otp, event_bus, fanout, None, None)
}

/// Full composition including shared cache and distributed rate limiting ports.
pub fn app_with_integrations(
    store: Store,
    otp: Option<Arc<dyn OtpPort>>,
    event_bus: Arc<dyn EventBusPort>,
    fanout: Arc<dyn RealtimeFanoutPort>,
    query_cache: Option<Arc<dyn QueryCachePort>>,
    rate_limiter: Option<Arc<dyn RateLimiterPort>>,
) -> (axum::Router, OutboxRelayHandle) {
    app_with_storage(
        store,
        otp,
        event_bus,
        fanout,
        query_cache,
        rate_limiter,
        Arc::new(crate::infrastructure::storage::SandboxStorage::with_base(
            crate::infrastructure::storage::sandbox_base_url(),
        )),
    )
}

fn app_with_storage(
    store: Store,
    otp: Option<Arc<dyn OtpPort>>,
    event_bus: Arc<dyn EventBusPort>,
    fanout: Arc<dyn RealtimeFanoutPort>,
    query_cache: Option<Arc<dyn QueryCachePort>>,
    rate_limiter: Option<Arc<dyn RateLimiterPort>>,
    storage: Arc<dyn crate::application::ports::StoragePort>,
) -> (axum::Router, OutboxRelayHandle) {
    let app_role = std::env::var("APP_ROLE")
        .unwrap_or_else(|_| "all".to_owned())
        .to_lowercase();
    let run_workers = matches!(app_role.as_str(), "all" | "worker");

    let relay_handle = if run_workers {
        spawn_expired_records_reaper(store.clone());
        spawn_outbox_relay(
            store.clone(),
            event_bus.clone(),
            fanout.clone(),
            Duration::from_millis(500),
        )
    } else {
        OutboxRelayHandle::noop()
    };

    let mut services = Services::new(
        Arc::new(store.clone()),
        Arc::new(ProviderMatcher {
            store: store.clone(),
        }),
        Arc::new(ArgonPasswords),
    )
    .with_birth_chart(Arc::new(
        crate::infrastructure::matching::ProviderBirthChart,
    ))
    .with_chart_stories(Arc::new(
        crate::infrastructure::matching::ProviderChartStories,
    ))
    .with_storage(storage)
    .with_media(Arc::new(store.clone()))
    .with_media_queue(Arc::new(
        crate::infrastructure::media_worker::DurableMediaQueue,
    ))
    .with_media_transform(Arc::new(
        crate::infrastructure::image_pipeline::ImageTransformAdapter,
    ))
    .with_media_limits(crate::infrastructure::config::media_limits_from_env())
    .with_event_bus(event_bus.clone())
    .with_realtime(fanout);

    if let Some(cache) = &query_cache {
        services = services.with_query_cache(cache.clone());
    }
    if let Some(limiter) = rate_limiter {
        services = services.with_rate_limiter(limiter);
    }

    use crate::application::services::persona::PersonaAI;
    use crate::infrastructure::persona::{local, ProviderPersonaAI};
    let adapter: Result<Arc<dyn PersonaAI>, _> = if local::local_mode() {
        Ok(Arc::new(local::LocalPersonaAI))
    } else {
        ProviderPersonaAI::from_env().map(|mut ai| {
            if let Some(cache) = &query_cache {
                ai = ai.with_query_cache(cache.clone());
            }
            Arc::new(ai) as Arc<dyn PersonaAI>
        })
    };
    match adapter {
        Ok(ai) => {
            services = services.with_persona(Arc::new(
                crate::application::services::persona::PersonaServices {
                    repository: Arc::new(store.clone()),
                    ai,
                    index: Arc::new(crate::infrastructure::persona::PersonaStore::new(
                        store.clone(),
                    )),
                    history: Arc::new(store.clone()),
                    event_bus: event_bus.clone(),
                    media: Some(Arc::new(store.clone())),
                },
            ));
        }
        Err(error) => tracing::warn!(error=%error, "Two-prompt provider is not configured"),
    }

    if let Some(o) = otp {
        services = services.with_otp(o);
    }

    let services = Arc::new(services);
    if run_workers {
        crate::infrastructure::media_worker::spawn(&services);
    }
    let match_history_worker =
        MatchHistoryWorkerHandle::spawn_if_configured(Arc::new(store), event_bus, run_workers);
    (
        presentation::http::router(services).layer(axum::Extension(Arc::new(match_history_worker))),
        relay_handle,
    )
}

/// Constructs the full application router with custom components and spawns Outbox Relay.
pub fn app_with_components(
    store: Store,
    event_bus: Arc<dyn EventBusPort>,
    fanout: Arc<dyn RealtimeFanoutPort>,
) -> (axum::Router, OutboxRelayHandle) {
    let otp = Arc::new(RedisAdapter::in_memory());
    app_with_all_components(store, Some(otp), event_bus, fanout)
}

/// Loads FairFace + the skin segmenter eagerly so the first upload does not pay the
/// model-parse cost, and logs whether real inference is available in this deployment.
fn warm_visual_model() {
    tokio::task::spawn_blocking(|| {
        if crate::domain::visual_profile::onnx_model_available() {
            tracing::info!("FairFace ONNX loaded; photo classification runs in-process");
        } else {
            tracing::warn!("FairFace ONNX missing; photo suggestions disabled");
        }
        if crate::domain::visual_profile::segment_model_available() {
            tracing::info!(
                "Skin segmenter ONNX loaded; skin tone measured from ML skin pixels (clothes excluded)"
            );
        } else {
            tracing::warn!("Skin segmenter ONNX missing; skin tone will not be pixel-measured");
        }
    });
}

/// Builds the application router with explicit configuration options.
/// Requires a live Redis connection to honor `redis_url`; use this from async contexts.
pub async fn build_app(
    store: Store,
    redis_url: Option<&str>,
    kafka_brokers: Option<&str>,
) -> (axum::Router, OutboxRelayHandle) {
    crate::infrastructure::adapters::sms::init_sms_delivery(
        crate::infrastructure::adapters::sms::sms_delivery_from_env(),
    );
    warm_visual_model();
    let kafka = Arc::new(KafkaEventBus::new(kafka_brokers));
    let redis_adapter = Arc::new(match redis_url {
        Some(url) if !url.trim().is_empty() => RedisAdapter::connect_or_in_memory(url).await,
        _ => RedisAdapter::in_memory(),
    });
    app_with_storage(
        store,
        Some(redis_adapter.clone()),
        kafka,
        redis_adapter.clone(),
        Some(redis_adapter.clone()),
        Some(redis_adapter),
        crate::infrastructure::storage::storage_from_env().await,
    )
}

/// Asynchronous builder for application router with live Redis connection when available.
pub async fn build_app_async(
    store: Store,
    redis_url: Option<&str>,
    kafka_brokers: Option<&str>,
) -> (axum::Router, OutboxRelayHandle) {
    build_app(store, redis_url, kafka_brokers).await
}

/// Standard composition root entry point for `hastag-api`.
/// Wires PostgreSQL/SQLite store, Redis (OTP, rate limits, caches, fanout), Kafka producer,
/// and spawns the Outbox Relay worker.
pub async fn app(store: Store) -> axum::Router {
    crate::infrastructure::adapters::sms::init_sms_delivery(
        crate::infrastructure::adapters::sms::sms_delivery_from_env(),
    );
    warm_visual_model();
    let kafka = Arc::new(KafkaEventBus::from_env());
    let redis_url = std::env::var("REDIS_URL").ok();
    let redis_adapter = Arc::new(match redis_url.as_deref() {
        Some(url) if !url.trim().is_empty() => RedisAdapter::connect_or_in_memory(url).await,
        _ => RedisAdapter::in_memory(),
    });
    let (router, relay) = app_with_storage(
        store,
        Some(redis_adapter.clone()),
        kafka,
        redis_adapter.clone(),
        Some(redis_adapter.clone()),
        Some(redis_adapter),
        crate::infrastructure::storage::storage_from_env().await,
    );
    // Keep the cancellation sender alive for the lifetime of the application router.
    router.layer(axum::Extension(Arc::new(relay)))
}

#[cfg(test)]
mod tests;
