//! Service layer: the dependency container plus reusable cross-cutting services.
//!
//! Services hold ports only (never concrete adapters). Business flows live one layer up
//! in `application::usecases`; primitives shared by several flows (session lookup,
//! cache keys, phone normalization, block checks) live in [`support`].

pub mod persona;
pub mod support;

use super::ports::{
    BirthChartInterpreter, ChartStoryInterpreter, EventBusPort, Matcher, MediaQueuePort,
    MediaStorePort, MediaTransform, OtpPort, Passwords, QueryCachePort, RateLimiterPort,
    RealtimeFanoutPort, Repository, StoragePort,
};
use crate::domain::error::{AppError, DomainError};
use crate::domain::media::MediaLimits;
use persona::PersonaServices;
use std::sync::Arc;

pub type ServiceError = DomainError;
pub type AppResult = Result<serde_json::Value, AppError>;

pub struct Services {
    pub birth_chart: Option<Arc<dyn BirthChartInterpreter>>,
    pub chart_stories: Option<Arc<dyn ChartStoryInterpreter>>,
    pub repository: Arc<dyn Repository>,
    pub persona: Option<Arc<PersonaServices>>,
    pub matcher: Arc<dyn Matcher>,
    pub passwords: Arc<dyn Passwords>,
    pub otp: Option<Arc<dyn OtpPort>>,
    pub event_bus: Option<Arc<dyn EventBusPort>>,
    pub realtime: Option<Arc<dyn RealtimeFanoutPort>>,
    pub query_cache: Option<Arc<dyn QueryCachePort>>,
    pub rate_limiter: Option<Arc<dyn RateLimiterPort>>,
    pub storage: Option<Arc<dyn StoragePort>>,
    pub media: Option<Arc<dyn MediaStorePort>>,
    pub media_queue: Option<Arc<dyn MediaQueuePort>>,
    pub media_transform: Option<Arc<dyn MediaTransform>>,
    pub media_limits: MediaLimits,
}

impl Services {
    pub fn new(
        repository: Arc<dyn Repository>,
        matcher: Arc<dyn Matcher>,
        passwords: Arc<dyn Passwords>,
    ) -> Self {
        Self {
            birth_chart: None,
            chart_stories: None,
            repository,
            persona: None,
            matcher,
            passwords,
            otp: None,
            event_bus: None,
            realtime: None,
            query_cache: None,
            rate_limiter: None,
            storage: None,
            media: None,
            media_queue: None,
            media_transform: None,
            media_limits: MediaLimits::default(),
        }
    }

    pub fn with_birth_chart(mut self, interpreter: Arc<dyn BirthChartInterpreter>) -> Self {
        self.birth_chart = Some(interpreter);
        self
    }

    pub fn with_chart_stories(mut self, interpreter: Arc<dyn ChartStoryInterpreter>) -> Self {
        self.chart_stories = Some(interpreter);
        self
    }

    pub fn with_persona(mut self, persona: Arc<PersonaServices>) -> Self {
        self.persona = Some(persona);
        self
    }

    pub fn with_otp(mut self, otp: Arc<dyn OtpPort>) -> Self {
        self.otp = Some(otp);
        self
    }

    pub fn with_event_bus(mut self, event_bus: Arc<dyn EventBusPort>) -> Self {
        self.event_bus = Some(event_bus);
        self
    }

    pub fn with_realtime(mut self, realtime: Arc<dyn RealtimeFanoutPort>) -> Self {
        self.realtime = Some(realtime);
        self
    }

    pub fn with_query_cache(mut self, query_cache: Arc<dyn QueryCachePort>) -> Self {
        self.query_cache = Some(query_cache);
        self
    }

    pub fn with_rate_limiter(mut self, rate_limiter: Arc<dyn RateLimiterPort>) -> Self {
        self.rate_limiter = Some(rate_limiter);
        self
    }

    pub fn with_storage(mut self, storage: Arc<dyn StoragePort>) -> Self {
        self.storage = Some(storage);
        self
    }

    pub fn with_media(mut self, media: Arc<dyn MediaStorePort>) -> Self {
        self.media = Some(media);
        self
    }

    pub fn with_media_queue(mut self, media_queue: Arc<dyn MediaQueuePort>) -> Self {
        self.media_queue = Some(media_queue);
        self
    }

    pub fn with_media_transform(mut self, media_transform: Arc<dyn MediaTransform>) -> Self {
        self.media_transform = Some(media_transform);
        self
    }

    pub fn with_media_limits(mut self, media_limits: MediaLimits) -> Self {
        self.media_limits = media_limits;
        self
    }
}
