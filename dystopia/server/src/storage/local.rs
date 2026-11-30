use std::path::PathBuf;
use std::time::SystemTime;

use async_trait::async_trait;

use super::{Storage, StorageError};

pub struct LocalStorage {
    pub app_url: String,
    pub uploads_dir: PathBuf,
}

impl LocalStorage {
    // Path::join replaces the base for an absolute key, File.join does not.
    fn path_of(&self, key: &str) -> PathBuf {
        self.uploads_dir.join(key.trim_start_matches('/'))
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
impl Storage for LocalStorage {
    async fn upload_url(&self, key: &str, content_type: &str) -> Result<String, StorageError> {
        Ok(format!(
            "{}/storage/upload?key={}&content_type={}",
            self.app_url,
            cgi_escape(key),
            cgi_escape(content_type)
        ))
    }

    async fn download_url(&self, key: &str, _now: SystemTime) -> Result<String, StorageError> {
        if key.is_empty() {
            return Ok(String::new());
        }
        Ok(format!("{}/uploads/{key}", self.app_url))
    }

    async fn delete(&self, key: &str) -> Result<bool, StorageError> {
        if key.is_empty() {
            return Ok(false);
        }
        let path = self.path_of(key);
        if !path.exists() {
            return Ok(true);
        }
        match std::fs::remove_file(&path) {
            Ok(()) => Ok(true),
            Err(error) => {
                eprintln!("[Storage::LocalStorage] Failed to delete {key}: {error}");
                // FALLBACK: Return false when deletion fails.
                Ok(false)
            }
        }
    }

    // Local files carry no tags, so the owner is kept in the database row alone.
    async fn tag(&self, key: &str, _tags: &[(&str, &str)]) -> Result<bool, StorageError> {
        Ok(self.path_of(key).exists())
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    fn uploads_dir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dystopia-storage-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn local(dir: &Path) -> LocalStorage {
        LocalStorage {
            app_url: "http://localhost:3000".to_string(),
            uploads_dir: dir.to_path_buf(),
        }
    }

    #[tokio::test]
    async fn local_urls_escape_the_key_like_cgi() {
        let storage = local(&uploads_dir());
        let url = storage
            .upload_url("media/a b/c.png", "image/png")
            .await
            .unwrap();
        assert!(
            url.starts_with("http://localhost:3000/storage/upload?"),
            "{url}"
        );
        assert!(
            url.contains("key=media%2Fa+b%2Fc.png&content_type=image%2Fpng"),
            "{url}"
        );
    }

    #[tokio::test]
    async fn local_urls_keep_the_tilde_and_escape_the_asterisk_like_cgi() {
        let storage = local(&uploads_dir());
        let url = storage.upload_url("a~b*c", "image/png").await.unwrap();
        assert!(url.contains("key=a~b%2Ac&"), "{url}");
    }

    #[tokio::test]
    async fn local_download_url_points_under_uploads() {
        let storage = local(&uploads_dir());
        let url = storage
            .download_url("media/p/m.png", SystemTime::now())
            .await
            .unwrap();
        assert_eq!(url, "http://localhost:3000/uploads/media/p/m.png");
    }

    #[tokio::test]
    async fn local_delete_removes_the_file_and_treats_a_missing_file_as_deleted() {
        let dir = uploads_dir();
        std::fs::create_dir_all(dir.join("media/p")).unwrap();
        std::fs::write(dir.join("media/p/m.png"), b"x").unwrap();
        let storage = local(&dir);
        assert!(storage.delete("media/p/m.png").await.unwrap());
        assert!(!dir.join("media/p/m.png").exists());
        assert!(storage.delete("media/p/m.png").await.unwrap());
    }

    #[tokio::test]
    async fn local_delete_refuses_an_empty_key_and_reports_a_failed_removal() {
        let dir = uploads_dir();
        std::fs::create_dir_all(dir.join("media")).unwrap();
        let storage = local(&dir);
        assert!(!storage.delete("").await.unwrap());
        assert!(
            !storage.delete("media").await.unwrap(),
            "a directory cannot be removed as a file"
        );
        assert!(dir.join("media").exists());
    }

    #[tokio::test]
    async fn local_delete_keeps_an_absolute_key_under_the_uploads_dir() {
        let dir = uploads_dir();
        let outside = uploads_dir().join("outside.png");
        std::fs::write(&outside, b"x").unwrap();
        let storage = local(&dir);
        assert!(storage.delete(outside.to_str().unwrap()).await.unwrap());
        assert!(outside.exists());
    }

    #[tokio::test]
    async fn local_tag_follows_whether_the_file_exists() {
        let dir = uploads_dir();
        std::fs::write(dir.join("m.png"), b"x").unwrap();
        let storage = local(&dir);
        assert!(
            storage
                .tag("m.png", &[("owner-account-id", "a")])
                .await
                .unwrap()
        );
        assert!(
            !storage
                .tag("missing.png", &[("owner-account-id", "a")])
                .await
                .unwrap()
        );
    }
}
