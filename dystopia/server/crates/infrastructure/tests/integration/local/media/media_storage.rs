use std::path::{Path, PathBuf};

use application::media::ports::MediaStorage;
use chrono::Utc;
use domain::media::values::{MediaKey, UploadContentType};
use infrastructure::local::media::LocalMediaStorage;

fn uploads_dir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("dystopia-storage-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn local(dir: &Path) -> LocalMediaStorage {
    LocalMediaStorage::new("http://localhost:3000".to_string(), dir.to_path_buf())
}

fn key(raw: &str) -> MediaKey {
    MediaKey::stored(raw.to_string()).unwrap()
}

fn content_type(raw: &str) -> UploadContentType {
    UploadContentType::parse(raw).unwrap()
}

#[tokio::test]
async fn local_urls_escape_the_key_like_cgi() {
    let storage = local(&uploads_dir());
    let url = storage
        .upload_url(&key("media/a b/c.png"), &content_type("image/png"))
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
    let url = storage
        .upload_url(&key("a~b*c"), &content_type("image/png"))
        .await
        .unwrap();
    assert!(url.contains("key=a~b%2Ac&"), "{url}");
}

#[tokio::test]
async fn local_download_url_points_under_uploads() {
    let storage = local(&uploads_dir());
    let url = storage
        .download_url(&key("media/p/m.png"), Utc::now())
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
    assert!(storage.delete(&key("media/p/m.png")).await.unwrap());
    assert!(!dir.join("media/p/m.png").exists());
    assert!(storage.delete(&key("media/p/m.png")).await.unwrap());
}

#[tokio::test]
async fn local_delete_reports_a_failed_removal() {
    let dir = uploads_dir();
    std::fs::create_dir_all(dir.join("media")).unwrap();
    let storage = local(&dir);
    assert!(
        !storage.delete(&key("media")).await.unwrap(),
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
    assert!(
        storage
            .delete(&key(outside.to_str().unwrap()))
            .await
            .unwrap()
    );
    assert!(outside.exists());
}

#[tokio::test]
async fn local_tag_follows_whether_the_file_exists() {
    let dir = uploads_dir();
    std::fs::write(dir.join("m.png"), b"x").unwrap();
    let storage = local(&dir);
    assert!(
        storage
            .tag(&key("m.png"), &[("owner-account-id", "a")])
            .await
            .unwrap()
    );
    assert!(
        !storage
            .tag(&key("missing.png"), &[("owner-account-id", "a")])
            .await
            .unwrap()
    );
}
