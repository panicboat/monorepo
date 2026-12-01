use std::io::{BufRead, BufReader};
use std::net::TcpListener;
use std::process::{Child, Command, Stdio};

use dystopia_server::stub::media::v1 as pb;
use dystopia_server::stub::media::v1::media_service_client::MediaServiceClient;
use tonic::Code;

use crate::support;

fn server() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_dystopia-server"));
    command.env_remove("DATABASE_URL");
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
            .env("DATABASE_URL", support::database_url())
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
    let mut url = url::Url::parse(&support::database_url()).unwrap();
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
        .env("DATABASE_URL", support::database_url())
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
async fn serves_every_slice_behind_the_access_log() {
    let mut child = server()
        .env("DATABASE_URL", support::database_url())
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
