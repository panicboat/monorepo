use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use application::media::ports::{MediaRepository, NewMedia};
use application::shared::PortError;
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use domain::media::entities::Media;
use domain::media::values::MediaId;

#[derive(Default)]
pub struct FakeMediaRepository {
    rows: Mutex<HashMap<MediaId, Media>>,
    created_row: Mutex<Option<Media>>,
    pub erroring: AtomicBool,
}

impl FakeMediaRepository {
    pub fn new() -> FakeMediaRepository {
        FakeMediaRepository::default()
    }

    pub fn insert(&self, media: Media) {
        self.rows.lock().unwrap().insert(media.id, media);
    }

    pub fn stored(&self, id: MediaId) -> Option<Media> {
        self.rows.lock().unwrap().get(&id).cloned()
    }

    pub fn returning_on_create(&self, media: Media) {
        *self.created_row.lock().unwrap() = Some(media);
    }

    fn check_connection(&self) -> Result<(), PortError> {
        if self.erroring.load(Ordering::SeqCst) {
            return Err(PortError::new("the connection closed"));
        }
        Ok(())
    }
}

#[async_trait]
impl MediaRepository for FakeMediaRepository {
    async fn find(&self, id: MediaId) -> Result<Option<Media>, PortError> {
        self.check_connection()?;
        Ok(self.stored(id))
    }

    async fn create(&self, new: NewMedia) -> Result<Media, PortError> {
        self.check_connection()?;
        let media = self.created_row.lock().unwrap().clone().unwrap_or(Media {
            id: new.id,
            kind: new.kind,
            filename: Some(new.filename),
            content_type: Some(new.content_type),
            size_bytes: Some(new.size_bytes),
            key: Some(new.key),
            thumbnail_key: new.thumbnail_key,
            created_at: DateTime::<Utc>::UNIX_EPOCH,
            uploader: Some(new.uploader),
            owner: Some(new.owner),
        });
        self.insert(media.clone());
        Ok(media)
    }

    async fn delete(&self, id: MediaId) -> Result<(), PortError> {
        self.check_connection()?;
        self.rows.lock().unwrap().remove(&id);
        Ok(())
    }
}
