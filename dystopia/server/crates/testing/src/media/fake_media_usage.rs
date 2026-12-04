use std::collections::HashSet;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use application::media::ports::MediaUsage;
use application::shared::PortError;
use async_trait::async_trait;
use domain::media::values::MediaId;

#[derive(Default)]
pub struct FakeMediaUsage {
    in_use: Mutex<HashSet<MediaId>>,
    pub requests: Mutex<Vec<Vec<MediaId>>>,
    pub erroring: AtomicBool,
}

impl FakeMediaUsage {
    pub fn new() -> FakeMediaUsage {
        FakeMediaUsage::default()
    }

    pub fn mark_in_use(&self, id: MediaId) {
        self.in_use.lock().unwrap().insert(id);
    }
}

#[async_trait]
impl MediaUsage for FakeMediaUsage {
    async fn in_use(&self, ids: &[MediaId]) -> Result<Vec<MediaId>, PortError> {
        if self.erroring.load(Ordering::SeqCst) {
            return Err(PortError::new("the connection closed"));
        }
        self.requests.lock().unwrap().push(ids.to_vec());
        let in_use = self.in_use.lock().unwrap();
        Ok(ids
            .iter()
            .filter(|id| in_use.contains(id))
            .copied()
            .collect())
    }
}
