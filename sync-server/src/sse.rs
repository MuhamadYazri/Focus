use serde::Serialize;
use tokio::sync::broadcast;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SseChangeEvent {
    pub origin_device_id: String,
    pub server_rev: u64,
    pub dataset_epoch: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SseReadyEvent {
    pub server_rev: u64,
    pub dataset_epoch: u64,
}

#[derive(Clone)]
pub struct SseHub {
    tx: broadcast::Sender<SseChangeEvent>,
}

impl Default for SseHub {
    fn default() -> Self {
        Self::new()
    }
}

impl SseHub {
    pub fn new() -> Self {
        let (tx, _) = broadcast::channel(128);
        Self { tx }
    }

    pub fn publish_change(&self, origin_device_id: String, server_rev: u64, dataset_epoch: u64) {
        let _ = self.tx.send(SseChangeEvent {
            origin_device_id,
            server_rev,
            dataset_epoch,
        });
    }

    pub fn subscribe(&self) -> broadcast::Receiver<SseChangeEvent> {
        self.tx.subscribe()
    }
}
