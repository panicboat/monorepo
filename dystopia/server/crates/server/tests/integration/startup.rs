use std::io::{BufRead, BufReader, Lines};
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::{Child, ChildStderr, Command, Stdio};

use presentation::grpc::stub::media::v1 as pb;
use presentation::grpc::stub::media::v1::media_service_client::MediaServiceClient;
use testing::shared::postgres::{Cleanup, database_url, pool};
use tonic::{Code, Request};
use uuid::Uuid;

fn server() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_dystopia-server"));
    // The binary reads all its settings from the environment, so none may come from the developer's shell.
    command.env_clear();
    command
}

#[test]
fn exits_with_the_config_error_when_the_database_url_is_missing() {
    let output = server().output().unwrap();

    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("DATABASE_URL is required"));
}

#[test]
fn refuses_to_serve_with_an_invalid_setting() {
    let cases = [
        (
            "SERVER_BIND_ADDRESS",
            "nope",
            "SERVER_BIND_ADDRESS must be a socket address, got `nope`",
        ),
        ("MEDIA_STORAGE", "s3", "MEDIA_BUCKET_NAME is required"),
    ];

    for (key, value, message) in cases {
        let output = server()
            .env_remove("MEDIA_BUCKET_NAME")
            .env("SERVER_BIND_ADDRESS", "127.0.0.1:0")
            .env("DATABASE_URL", database_url())
            .env(key, value)
            .output()
            .unwrap();

        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(!output.status.success(), "{stderr}");
        assert!(stderr.contains(message), "{stderr}");
        assert!(!stderr.contains("serving on"), "{stderr}");
    }
}

#[test]
fn does_not_print_the_password_when_the_database_refuses_the_connection() {
    let mut url = url::Url::parse(&database_url()).unwrap();
    url.set_password(Some("secret-token")).unwrap();
    url.set_path("missing_database");
    let output = server().env("DATABASE_URL", url.as_str()).output().unwrap();

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "{stderr}");
    assert!(stderr.contains("failed to connect"), "{stderr}");
    assert!(!stderr.contains("secret-token"), "{stderr}");
}

#[test]
fn reports_a_bind_failure_without_announcing_that_it_serves() {
    let taken = TcpListener::bind("127.0.0.1:0").unwrap();
    let output = server()
        .env("DATABASE_URL", database_url())
        .env(
            "SERVER_BIND_ADDRESS",
            taken.local_addr().unwrap().to_string(),
        )
        .output()
        .unwrap();

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "{stderr}");
    assert!(!stderr.contains("serving on"), "{stderr}");
    assert!(stderr.contains("failed to bind"), "{stderr}");
}

struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        // SILENT: a server that already exited has nothing left to kill.
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[tokio::test]
async fn serves_every_service_behind_the_access_log() {
    let mut child = server()
        .env("DATABASE_URL", database_url())
        .env("SERVER_BIND_ADDRESS", "127.0.0.1:0")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stderr = BufReader::new(child.stderr.take().unwrap()).lines();
    let mut stdout = BufReader::new(child.stdout.take().unwrap()).lines();
    let _running = Running(child);
    let serving = stderr.next().unwrap().unwrap();
    let address = serving.strip_prefix("serving on ").expect(&serving);

    let status = MediaServiceClient::connect(format!("http://{address}"))
        .await
        .unwrap()
        .get_upload_url(pb::GetUploadUrlRequest::default())
        .await
        .unwrap_err();

    assert_eq!(status.code(), Code::Unauthenticated);
    let line = stdout.next().unwrap().unwrap();
    assert!(line.contains(r#"\"method\":\"get_upload_url\""#), "{line}");
    assert!(
        line.contains(r#"\"service\":\"media.v1.media_service\""#),
        "{line}"
    );
}

struct Serving {
    address: String,
    _running: Running,
    // Kept open so the server's later writes to stderr do not hit a closed pipe.
    _stderr: Lines<BufReader<ChildStderr>>,
}

fn serve(command: &mut Command) -> Serving {
    let mut child = command
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stderr = BufReader::new(child.stderr.take().unwrap()).lines();
    let running = Running(child);
    let serving = stderr.next().unwrap().unwrap();
    let address = serving.strip_prefix("serving on ").expect(&serving);
    Serving {
        address: address.to_string(),
        _running: running,
        _stderr: stderr,
    }
}

struct Uploads(PathBuf);

impl Uploads {
    fn new() -> Uploads {
        Uploads(std::env::temp_dir().join(format!("dystopia-server-uploads-{}", Uuid::now_v7())))
    }
}

impl Drop for Uploads {
    fn drop(&mut self) {
        // SILENT: the directory is under the OS temp dir, so a leftover does no harm.
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn as_profile<T>(message: T, account: Uuid, profile: Uuid) -> Request<T> {
    let mut request = Request::new(message);
    let metadata = request.metadata_mut();
    metadata.insert("x-user-id", account.to_string().parse().unwrap());
    metadata.insert("x-profile-id", profile.to_string().parse().unwrap());
    request
}

#[tokio::test]
async fn serves_the_media_rpcs_over_the_database_and_local_storage() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let (account, profile) = cleanup.create_profile(&pool).await;
    let uploads = Uploads::new();
    let serving = serve(
        server()
            .env("DATABASE_URL", database_url())
            .env("SERVER_BIND_ADDRESS", "127.0.0.1:0")
            .env("MEDIA_STORAGE", "local")
            .env("APP_URL", "http://app.test")
            .env("LOCAL_UPLOADS_DIR", &uploads.0),
    );
    let mut client = MediaServiceClient::connect(format!("http://{}", serving.address))
        .await
        .unwrap();

    let issued = client
        .get_upload_url(as_profile(
            pb::GetUploadUrlRequest {
                filename: "a.png".to_string(),
                content_type: "image/png".to_string(),
                media_type: pb::MediaType::Image as i32,
            },
            account,
            profile,
        ))
        .await
        .unwrap()
        .into_inner();

    assert!(
        issued
            .upload_url
            .starts_with("http://app.test/storage/upload?key=media%2F"),
        "{}",
        issued.upload_url
    );
    assert!(issued.media_key.starts_with(&format!("media/{profile}/")));
    cleanup.track_media(Uuid::parse_str(&issued.media_id).unwrap());
    let file = uploads.0.join(&issued.media_key);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, b"png").unwrap();
    let registered = client
        .register_media(as_profile(
            pb::RegisterMediaRequest {
                media_id: issued.media_id.clone(),
                media_key: issued.media_key.clone(),
                media_type: pb::MediaType::Image as i32,
                filename: "a.png".to_string(),
                content_type: "image/png".to_string(),
                size_bytes: 3,
                thumbnail_key: String::new(),
            },
            account,
            profile,
        ))
        .await
        .unwrap()
        .into_inner()
        .media
        .unwrap();
    assert_eq!(registered.id, issued.media_id);
    assert_eq!(
        registered.url,
        format!("http://app.test/uploads/{}", issued.media_key)
    );

    let delete = |id: String| as_profile(pb::DeleteMediaRequest { id }, account, profile);
    let first = client.delete_media(delete(issued.media_id.clone())).await;
    let second = client.delete_media(delete(issued.media_id.clone())).await;

    assert!(first.unwrap().into_inner().success);
    assert!(!file.exists());
    assert!(!second.unwrap().into_inner().success);
}

#[tokio::test]
async fn presigns_upload_urls_for_the_configured_bucket_and_region() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let (account, profile) = cleanup.create_profile(&pool).await;
    let serving = serve(
        server()
            .env("DATABASE_URL", database_url())
            .env("SERVER_BIND_ADDRESS", "127.0.0.1:0")
            .env("MEDIA_STORAGE", "s3")
            .env("MEDIA_BUCKET_NAME", "dystopia-media-test")
            .env("MEDIA_BUCKET_REGION", "us-west-2")
            .env("AWS_ACCESS_KEY_ID", "AKIAFAKEFAKEFAKEFAKE")
            .env("AWS_SECRET_ACCESS_KEY", "fake-secret-access-key")
            .env("AWS_EC2_METADATA_DISABLED", "true"),
    );
    let mut client = MediaServiceClient::connect(format!("http://{}", serving.address))
        .await
        .unwrap();

    let issued = client
        .get_upload_url(as_profile(
            pb::GetUploadUrlRequest {
                filename: "a.png".to_string(),
                content_type: "image/png".to_string(),
                media_type: pb::MediaType::Image as i32,
            },
            account,
            profile,
        ))
        .await
        .unwrap()
        .into_inner();

    let url = url::Url::parse(&issued.upload_url).unwrap();
    assert_eq!(url.scheme(), "https");
    assert_eq!(
        url.host_str(),
        Some("dystopia-media-test.s3.us-west-2.amazonaws.com"),
        "{url}"
    );
    assert!(
        url.path().starts_with(&format!("/media/{profile}/")),
        "{url}"
    );
}
