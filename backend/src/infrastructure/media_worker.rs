//! The processing status is a durable queue. Claims lease a job for two minutes;
//! interrupted jobs are recovered by the next poll, including after process restarts.
use crate::{
    application::{ports::MediaQueuePort, services::Services, usecases::media},
    domain::error::DomainError,
};
use async_trait::async_trait;
use std::{
    sync::{Arc, OnceLock},
    time::{Duration, Instant},
};
use tokio::sync::Notify;
use tracing::Instrument;

fn queue_notify() -> &'static Notify {
    static NOTIFY: OnceLock<Notify> = OnceLock::new();
    NOTIFY.get_or_init(Notify::new)
}

fn worker_concurrency() -> usize {
    std::env::var("MEDIA_WORKER_CONCURRENCY")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .filter(|&n| (1..=64).contains(&n))
        .unwrap_or(4)
}

pub struct DurableMediaQueue;
#[async_trait]
impl MediaQueuePort for DurableMediaQueue {
    async fn enqueue_processing(&self, _id: &str) -> Result<(), DomainError> {
        queue_notify().notify_waiters();
        Ok(())
    }
}

pub fn spawn(service: &Arc<Services>) {
    let concurrency = worker_concurrency();
    tracing::info!(concurrency, "Media workers started");
    for worker_idx in 0..concurrency {
        let weak = Arc::downgrade(service);
        tokio::spawn(async move {
            let mut last_expiry_sweep = Instant::now()
                .checked_sub(Duration::from_secs(60))
                .unwrap_or_else(Instant::now);
            loop {
                let notified = queue_notify().notified();
                let Some(service) = weak.upgrade() else { break };
                let mut did_work = false;
                if let Some(store) = &service.media {
                    // Drain all immediately claimable jobs before sleeping.
                    loop {
                        match store.claim_processing().await {
                            Ok(Some(id)) => {
                                did_work = true;
                                let job_span = tracing::info_span!("media_job", asset_id = %id, worker = worker_idx);
                                if let Err(error) = media::process_asset(&service, &id)
                                    .instrument(job_span)
                                    .await
                                {
                                    tracing::warn!(%error, asset_id = %id, "photo worker will retry after lease expires");
                                }
                            }
                            Ok(None) => break,
                            Err(error) => {
                                tracing::warn!(%error, "photo queue poll failed");
                                break;
                            }
                        }
                    }
                    if worker_idx == 0 && last_expiry_sweep.elapsed() >= Duration::from_secs(60) {
                        last_expiry_sweep = Instant::now();
                        if let Err(error) = media::expire_stale_uploads(&service).await {
                            tracing::warn!(%error, "photo expiry sweep failed");
                        }
                    }
                }
                drop(service);
                if !did_work {
                    tokio::select! {
                        _ = notified => {}
                        _ = tokio::time::sleep(Duration::from_secs(2)) => {}
                    }
                }
            }
        });
    }
}
