use std::path::PathBuf;

use application::media::ports::MediaStorage;
use application::shared::PortError;
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use domain::media::values::{MediaKey, UploadContentType};

pub struct LocalMediaStorage {
    app_url: String,
    uploads_dir: PathBuf,
}

impl LocalMediaStorage {
    pub fn new(app_url: String, uploads_dir: PathBuf) -> LocalMediaStorage {
        LocalMediaStorage {
            app_url,
            uploads_dir,
        }
    }

    // Path::join replaces the base for an absolute key, File.join does not.
    fn path_of(&self, key: &MediaKey) -> PathBuf {
        self.uploads_dir.join(key.as_str().trim_start_matches('/'))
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
impl MediaStorage for LocalMediaStorage {
    async fn upload_url(
        &self,
        key: &MediaKey,
        content_type: &UploadContentType,
    ) -> Result<String, PortError> {
        Ok(format!(
            "{}/storage/upload?key={}&content_type={}",
            self.app_url,
            cgi_escape(key.as_str()),
            cgi_escape(content_type.as_str())
        ))
    }

    async fn download_url(&self, key: &MediaKey, _now: DateTime<Utc>) -> Result<String, PortError> {
        Ok(format!("{}/uploads/{}", self.app_url, key.as_str()))
    }

    async fn delete(&self, key: &MediaKey) -> Result<bool, PortError> {
        let path = self.path_of(key);
        if !path.exists() {
            return Ok(true);
        }
        match std::fs::remove_file(&path) {
            Ok(()) => Ok(true),
            Err(error) => {
                eprintln!(
                    "[Storage::LocalStorage] Failed to delete {}: {error}",
                    key.as_str()
                );
                // FALLBACK: Return false when deletion fails.
                Ok(false)
            }
        }
    }

    // Local files carry no tags, so the owner is kept in the database row alone.
    async fn tag(&self, key: &MediaKey, _tags: &[(&str, &str)]) -> Result<bool, PortError> {
        Ok(self.path_of(key).exists())
    }
}
