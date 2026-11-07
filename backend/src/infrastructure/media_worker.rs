//! The processing status is a durable queue. Claims lease a job for two minutes;
//! interrupted jobs are recovered by the next poll, including after process restarts.
use crate::{
    application::{ports::MediaQueuePort, services::Services, usecases::media},
    domain::error::DomainError,
};
use async_trait::async_trait;
use std::sync::Arc;

pub struct DurableMediaQueue;
#[async_trait]
impl MediaQueuePort for DurableMediaQueue {
    async fn enqueue_processing(&self, _id: &str) -> Result<(), DomainError> {
        Ok(())
    }
}

pub fn spawn(service: &Arc<Services>) {
    let weak = Arc::downgrade(service);
    tokio::spawn(async move {
        loop {
            let Some(service) = weak.upgrade() else { break };
            if let Some(store) = &service.media {
                match store.claim_processing().await {
                    Ok(Some(id)) => {
                        if let Err(error) = media::process_asset(&service, &id).await {
                            tracing::warn!(%error, asset_id = %id, "photo worker will retry after lease expires");
                        }
                    }
                    Ok(None) => {}
                    Err(error) => tracing::warn!(%error, "photo queue poll failed"),
                }
                if let Err(error) = media::expire_stale_uploads(&service).await {
                    tracing::warn!(%error, "photo expiry sweep failed");
                }
            }
            drop(service);
            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        }
    });
}
