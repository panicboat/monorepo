use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::mpsc;

use application::media::ports::MediaStorage;
use aws_sdk_s3::Client;
use aws_sdk_s3::config::retry::RetryConfig;
use aws_sdk_s3::config::{BehaviorVersion, Credentials, Region};
use chrono::{DateTime, NaiveDateTime, Utc};
use domain::media::values::{MediaKey, UploadContentType};
use infrastructure::s3::media::S3MediaStorage;

fn at(rfc3339: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(rfc3339).unwrap().into()
}

fn key(raw: &str) -> MediaKey {
    MediaKey::stored(raw.to_string()).unwrap()
}

fn content_type(raw: &str) -> UploadContentType {
    UploadContentType::parse(raw).unwrap()
}

fn query_of(url: &str) -> HashMap<String, String> {
    url::Url::parse(url)
        .unwrap()
        .query_pairs()
        .into_owned()
        .collect()
}

fn client(endpoint: Option<&str>) -> Client {
    let mut config = aws_sdk_s3::Config::builder()
        .behavior_version(BehaviorVersion::latest())
        .region(Region::new("ap-northeast-1"))
        .credentials_provider(Credentials::new("AKID", "SECRET", None, None, "test"))
        .retry_config(RetryConfig::disabled());
    if let Some(endpoint) = endpoint {
        config = config.endpoint_url(endpoint).force_path_style(true);
    }
    Client::from_conf(config.build())
}

fn s3() -> S3MediaStorage {
    S3MediaStorage::with_client(client(None), "media-bucket".to_string())
}

fn fake_s3(status: &'static str, body: &'static str) -> (String, mpsc::Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let endpoint = format!("http://{}", listener.local_addr().unwrap());
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = Vec::new();
        let mut buffer = [0u8; 4096];
        loop {
            let read = stream.read(&mut buffer).unwrap();
            request.extend_from_slice(&buffer[..read]);
            let text = String::from_utf8_lossy(&request).to_string();
            if let Some((head, rest)) = text.split_once("\r\n\r\n") {
                let length = head
                    .lines()
                    .filter_map(|line| {
                        line.to_lowercase()
                            .strip_prefix("content-length:")
                            .map(str::to_owned)
                    })
                    .find_map(|value| value.trim().parse::<usize>().ok())
                    .unwrap_or(0);
                if rest.len() >= length {
                    break;
                }
            }
            if read == 0 {
                break;
            }
        }
        let response = format!(
            "HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
            body.len()
        );
        stream.write_all(response.as_bytes()).unwrap();
        sender
            .send(String::from_utf8_lossy(&request).to_string())
            .unwrap();
    });
    (endpoint, receiver)
}

fn closing_s3() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let endpoint = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || drop(listener.accept()));
    endpoint
}

#[tokio::test]
async fn s3_upload_url_signs_the_content_type() {
    let url = s3()
        .upload_url(&key("media/p/m.png"), &content_type("image/png"))
        .await
        .unwrap();
    assert!(
        url.starts_with("https://media-bucket.s3.ap-northeast-1.amazonaws.com/media/p/m.png?"),
        "{url}"
    );
    let query = query_of(&url);
    assert_eq!(query["X-Amz-Expires"], "300");
    assert!(
        query["X-Amz-SignedHeaders"]
            .split(';')
            .any(|header| header == "content-type"),
        "{url}"
    );
}

#[tokio::test]
async fn s3_download_url_is_signed_at_the_hour() {
    let storage = s3();
    let first = storage
        .download_url(&key("media/p/m.png"), at("2026-11-28T10:59:59Z"))
        .await
        .unwrap();
    let second = storage
        .download_url(&key("media/p/m.png"), at("2026-11-28T10:00:01Z"))
        .await
        .unwrap();
    let next_hour = storage
        .download_url(&key("media/p/m.png"), at("2026-11-28T11:00:00Z"))
        .await
        .unwrap();
    let query = query_of(&first);
    assert_eq!(query["X-Amz-Date"], "20261128T100000Z");
    assert_eq!(query["X-Amz-Expires"], "7200");
    assert_eq!(first, second);
    assert_ne!(first, next_hour);
}

async fn signed_at(now: &str) -> DateTime<Utc> {
    let url = s3()
        .download_url(&key("media/p/m.png"), at(now))
        .await
        .unwrap();
    NaiveDateTime::parse_from_str(&query_of(&url)["X-Amz-Date"], "%Y%m%dT%H%M%SZ")
        .unwrap()
        .and_utc()
}

#[tokio::test]
async fn signing_time_rounds_down_to_the_hour() {
    assert_eq!(
        signed_at("2026-11-28T10:59:59Z").await,
        at("2026-11-28T10:00:00Z")
    );
    assert_eq!(
        signed_at("2026-11-28T10:00:00Z").await,
        at("2026-11-28T10:00:00Z")
    );
    assert_eq!(
        signed_at("2026-11-28T11:00:00Z").await,
        at("2026-11-28T11:00:00Z")
    );
}

#[tokio::test]
async fn s3_delete_succeeds_on_a_successful_response() {
    let (endpoint, requests) = fake_s3("204 No Content", "");
    let storage = S3MediaStorage::with_client(client(Some(&endpoint)), "media-bucket".to_string());
    assert!(storage.delete(&key("media/p/m.png")).await.unwrap());
    let request = requests.recv().unwrap();
    assert!(
        request.starts_with("DELETE /media-bucket/media/p/m.png"),
        "{request}"
    );
}

#[tokio::test]
async fn s3_delete_returns_false_on_a_service_error() {
    let (endpoint, _requests) = fake_s3(
        "403 Forbidden",
        "<Error><Code>AccessDenied</Code><Message>no</Message></Error>",
    );
    let storage = S3MediaStorage::with_client(client(Some(&endpoint)), "media-bucket".to_string());
    assert!(!storage.delete(&key("media/p/m.png")).await.unwrap());
}

#[tokio::test]
async fn s3_delete_fails_when_the_connection_closes() {
    let endpoint = closing_s3();
    let storage = S3MediaStorage::with_client(client(Some(&endpoint)), "media-bucket".to_string());
    let error = storage.delete(&key("media/p/m.png")).await.unwrap_err();
    assert!(
        error
            .to_string()
            .starts_with("the storage request failed: "),
        "{error}"
    );
}

#[tokio::test]
async fn s3_tag_sends_the_tag_set() {
    let (endpoint, requests) = fake_s3("200 OK", "");
    let storage = S3MediaStorage::with_client(client(Some(&endpoint)), "media-bucket".to_string());
    assert!(
        storage
            .tag(&key("media/p/m.png"), &[("owner-account-id", "acc-1")])
            .await
            .unwrap()
    );
    let request = requests.recv().unwrap();
    assert!(
        request.starts_with("PUT /media-bucket/media/p/m.png?tagging"),
        "{request}"
    );
    assert!(request.contains("<Key>owner-account-id</Key>"), "{request}");
    assert!(request.contains("<Value>acc-1</Value>"), "{request}");
}

#[tokio::test]
async fn s3_tag_returns_false_when_the_object_is_missing() {
    let (endpoint, _requests) = fake_s3(
        "404 Not Found",
        "<Error><Code>NoSuchKey</Code><Message>gone</Message></Error>",
    );
    let storage = S3MediaStorage::with_client(client(Some(&endpoint)), "media-bucket".to_string());
    assert!(
        !storage
            .tag(&key("media/p/m.png"), &[("owner-account-id", "acc-1")])
            .await
            .unwrap()
    );
}

#[tokio::test]
async fn s3_tag_fails_when_the_connection_closes() {
    let endpoint = closing_s3();
    let storage = S3MediaStorage::with_client(client(Some(&endpoint)), "media-bucket".to_string());
    let error = storage
        .tag(&key("media/p/m.png"), &[("owner-account-id", "acc-1")])
        .await
        .unwrap_err();
    assert!(
        error
            .to_string()
            .starts_with("the storage request failed: "),
        "{error}"
    );
}
