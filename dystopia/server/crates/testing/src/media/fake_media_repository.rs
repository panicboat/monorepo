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
    pub erroring_finds: AtomicBool,
    pub erroring_creates: AtomicBool,
    pub erroring_deletes: AtomicBool,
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

    fn fail_if(erroring: &AtomicBool) -> Result<(), PortError> {
        if erroring.load(Ordering::SeqCst) {
            return Err(PortError::new("the connection closed"));
        }
        Ok(())
    }
}

#[async_trait]
impl MediaRepository for FakeMediaRepository {
    async fn find(&self, id: MediaId) -> Result<Option<Media>, PortError> {
        FakeMediaRepository::fail_if(&self.erroring_finds)?;
        Ok(self.stored(id))
    }

    async fn create(&self, new: NewMedia) -> Result<Media, PortError> {
        FakeMediaRepository::fail_if(&self.erroring_creates)?;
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
        FakeMediaRepository::fail_if(&self.erroring_deletes)?;
        self.rows.lock().unwrap().remove(&id);
        Ok(())
    }
}
