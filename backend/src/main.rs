use hastag_api::{api::app, store::Store};

#[tokio::main]
async fn main() {
    // dotenvy searches the current directory and its parents, without overriding
    // values injected by the process/container. Never log credential values.
    dotenvy::dotenv().ok();
    let production = std::env::var("APP_ENV").as_deref() == Ok("production");
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();
    let demo = std::env::var("DEMO_MODE").as_deref() == Ok("true");
    let url = std::env::var("DATABASE_URL").unwrap_or_else(|_| {
        if !production {
            "sqlite://hastag.db?mode=rwc".into()
        } else {
            panic!("DATABASE_URL is required in production")
        }
    });
    if production && !url.starts_with("postgres") {
        panic!("APP_ENV=production requires PostgreSQL");
    }
    if production && demo {
        panic!("Production must not use deterministic AI demo mode");
    }
    let store = Store::connect(&url)
        .await
        .expect("database initialization failed");
    let addr = std::env::var("BIND_ADDR").unwrap_or_else(|_| "127.0.0.1:8080".into());
    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .expect("bind failed");
    tracing::info!(%addr, "hastag API ready");
    axum::serve(listener, app(store).await)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
        .expect("server failed");
}
