use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use application::media::ports::MediaStorage;
use application::shared::PortError;
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use domain::media::values::{MediaKey, UploadContentType};

const APP_URL: &str = "http://localhost:3000";

#[derive(Default)]
pub struct FakeMediaStorage {
    pub tagged: Mutex<HashMap<String, Vec<(String, String)>>>,
    pub missing_keys: Mutex<Vec<String>>,
    pub refused_keys: Mutex<Vec<String>>,
    pub deleted: Mutex<Vec<String>>,
    pub download_requests: Mutex<Vec<(String, DateTime<Utc>)>>,
    pub failing_deletes: AtomicBool,
    pub erroring_uploads: AtomicBool,
    pub erroring_downloads: AtomicBool,
    pub erroring_deletes: AtomicBool,
    pub erroring_tags: AtomicBool,
}

impl FakeMediaStorage {
    pub fn new() -> FakeMediaStorage {
        FakeMediaStorage::default()
    }

    fn fail_if(erroring: &AtomicBool) -> Result<(), PortError> {
        if erroring.load(Ordering::SeqCst) {
            return Err(PortError::new("the connection closed"));
        }
        Ok(())
    }
}

// byte_serialize keeps `*` and escapes `~`, CGI.escape does the opposite.
fn cgi_escape(value: &str) -> String {
    url::form_urlencoded::byte_serialize(value.as_bytes())
        .collect::<String>()
        .replace('*', "%2A")
        .replace("%7E", "~")
}

#[async_trait]
impl MediaStorage for FakeMediaStorage {
    async fn upload_url(
        &self,
        key: &MediaKey,
        content_type: &UploadContentType,
    ) -> Result<String, PortError> {
        FakeMediaStorage::fail_if(&self.erroring_uploads)?;
        Ok(format!(
            "{APP_URL}/storage/upload?key={}&content_type={}",
            cgi_escape(key.as_str()),
            cgi_escape(content_type.as_str())
        ))
    }

    async fn download_url(&self, key: &MediaKey, now: DateTime<Utc>) -> Result<String, PortError> {
        FakeMediaStorage::fail_if(&self.erroring_downloads)?;
        self.download_requests
            .lock()
            .unwrap()
            .push((key.as_str().to_string(), now));
        Ok(format!("{APP_URL}/uploads/{}", key.as_str()))
    }

    async fn delete(&self, key: &MediaKey) -> Result<bool, PortError> {
        if self.erroring_deletes.load(Ordering::SeqCst) {
            return Err(PortError::new("the connection closed"));
        }
        self.deleted.lock().unwrap().push(key.as_str().to_string());
        let refused = self
            .refused_keys
            .lock()
            .unwrap()
            .iter()
            .any(|refused| refused == key.as_str());
        Ok(!refused && !self.failing_deletes.load(Ordering::SeqCst))
    }

    async fn tag(&self, key: &MediaKey, tags: &[(&str, &str)]) -> Result<bool, PortError> {
        if self.erroring_tags.load(Ordering::SeqCst) {
            return Err(PortError::new("the connection closed"));
        }
        if self
            .missing_keys
            .lock()
            .unwrap()
            .iter()
            .any(|missing| missing == key.as_str())
        {
            return Ok(false);
        }
        self.tagged.lock().unwrap().insert(
            key.as_str().to_string(),
            tags.iter()
                .map(|(name, value)| (name.to_string(), value.to_string()))
                .collect(),
        );
        Ok(true)
    }
}
