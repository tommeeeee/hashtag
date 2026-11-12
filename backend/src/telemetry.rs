//! Cross-cutting observability: request correlation and subscriber bootstrap.
//!
//! Every HTTP request carries an `x-request-id` (accepted from the caller or generated).
//! The id lives in a task-local so any layer — including the transactional outbox write —
//! can stamp it onto domain events without threading it through every function signature.

tokio::task_local! {
    static REQUEST_ID: String;
}

/// The correlation id of the request currently being handled, if any.
/// Background workers (outbox relay, media workers) run outside a request scope and get `None`.
pub fn current_request_id() -> Option<String> {
    REQUEST_ID.try_with(|id| id.clone()).ok()
}

/// Runs a future inside the request-id scope so downstream writes can correlate events.
pub async fn scope_request_id<F: std::future::Future>(request_id: String, future: F) -> F::Output {
    REQUEST_ID.scope(request_id, future).await
}

/// Human-readable logs in development, structured JSON in production.
/// `RUST_LOG` overrides the default `info` level in both modes.
pub fn init_subscriber(production: bool) {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    let fmt = tracing_subscriber::fmt().with_env_filter(filter);
    if production {
        fmt.json()
            .flatten_event(true)
            .with_current_span(true)
            .with_span_list(true)
            .init();
    } else {
        fmt.init();
    }
}
