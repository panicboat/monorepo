use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use presentation::grpc::shared::{AccessLog, AccessLogEntry};
use presentation::grpc::stub::media::v1 as pb;
use presentation::grpc::stub::media::v1::media_service_client::MediaServiceClient;
use presentation::grpc::stub::media::v1::media_service_server::MediaService;
use tonic::body::Body;
use tonic::codegen::{Service, http};
use tonic::{Code, Status};
use uuid::Uuid;

use crate::support::{
    ACCOUNT, CountedService, Harness, OTHER_PROFILE, PROFILE, account, profile, with_headers,
};

type Logged = (
    String,
    String,
    String,
    Option<String>,
    Option<String>,
    Option<(String, String)>,
);

struct Fixture {
    harness: Harness,
    log: Arc<Mutex<Vec<Logged>>>,
    service: CountedService,
    inner_calls: Arc<AtomicUsize>,
}

impl Fixture {
    fn new(fails: bool) -> Fixture {
        let harness = Harness::new();
        // A second profile, so the x-profile-id header decides which one acts.
        harness.profiles.add(account(), profile(OTHER_PROFILE));
        harness.profiles.erroring.store(fails, Ordering::SeqCst);
        let log = Arc::new(Mutex::new(Vec::new()));
        let written = log.clone();
        let access_log: Arc<AccessLog> = Arc::new(move |entry: &AccessLogEntry| {
            written.lock().unwrap().push((
                entry.service.clone(),
                entry.method.clone(),
                entry.request_id.clone(),
                entry.account_id.clone(),
                entry.profile_id.clone(),
                entry.error.clone(),
            ));
        });
        let (service, inner_calls) = harness.counted_service(access_log);
        Fixture {
            harness,
            log,
            service,
            inner_calls,
        }
    }

    async fn upload_url(&self, filename: &str) -> Result<pb::GetUploadUrlResponse, Status> {
        let message = upload_request(filename);
        MediaServiceClient::new(self.service.clone())
            .get_upload_url(self.harness.request(message))
            .await
            .map(|response| response.into_inner())
    }

    fn logged(&self, method: &str, error: Option<(&str, &str)>) -> Logged {
        (
            "media.v1.media_service".to_string(),
            method.to_string(),
            "req-1".to_string(),
            Some(ACCOUNT.to_string()),
            Some(PROFILE.to_string()),
            error.map(|(message, class)| (message.to_string(), class.to_string())),
        )
    }
}

fn upload_request(filename: &str) -> pb::GetUploadUrlRequest {
    pb::GetUploadUrlRequest {
        filename: filename.to_string(),
        content_type: "image/png".to_string(),
        media_type: 1,
    }
}

#[tokio::test]
async fn hands_the_caller_to_the_service_and_logs_the_rpc_once() {
    let fx = Fixture::new(false);

    let issued = fx.upload_url("a.png").await.unwrap();

    assert!(issued.media_key.contains(PROFILE));
    assert_eq!(*fx.log.lock().unwrap(), [fx.logged("get_upload_url", None)]);
    assert_eq!(fx.inner_calls.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn logs_the_error_a_service_answers() {
    let fx = Fixture::new(false);

    let status = fx.upload_url("").await.unwrap_err();

    assert_eq!(status.code(), Code::InvalidArgument);
    let error = Some(("Invalid input", "InvalidArgument"));
    assert_eq!(
        *fx.log.lock().unwrap(),
        [fx.logged("get_upload_url", error)]
    );
}

#[tokio::test]
async fn answers_internal_and_logs_when_the_caller_cannot_be_looked_up() {
    let fx = Fixture::new(true);

    let status = fx.upload_url("a.png").await.unwrap_err();

    assert_eq!(status.code(), Code::Internal);
    assert_eq!(status.message(), "Internal error");
    let mut expected = fx.logged("get_upload_url", Some(("Internal error", "Internal")));
    (expected.3, expected.4) = (None, None);
    assert_eq!(*fx.log.lock().unwrap(), [expected]);
    assert_eq!(fx.inner_calls.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn logs_an_rpc_the_service_does_not_have() {
    let fx = Fixture::new(false);
    let request = http::Request::builder()
        .uri("/media.v1.MediaService/NoSuchRpc")
        .header("x-request-id", "req-1")
        .header("x-user-id", ACCOUNT)
        .header("x-profile-id", PROFILE)
        .body(Body::empty())
        .unwrap();

    let response = fx.service.clone().call(request).await.unwrap();

    let status = Status::from_header_map(response.headers()).unwrap();
    assert_eq!(status.code(), Code::Unimplemented);
    let error = Some(("", "Unimplemented"));
    assert_eq!(*fx.log.lock().unwrap(), [fx.logged("no_such_rpc", error)]);
    assert_eq!(fx.inner_calls.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn a_service_refuses_a_request_that_bypasses_the_middleware() {
    let fx = Fixture::new(false);
    let handler = fx.harness.handler();

    let status = handler
        .delete_media(fx.harness.request(pb::DeleteMediaRequest::default()))
        .await
        .unwrap_err();

    assert_eq!(status.code(), Code::Internal);
}

#[tokio::test]
async fn hands_an_anonymous_caller_to_the_service_and_logs_no_account() {
    let fx = Fixture::new(false);
    let request = with_headers(upload_request("a.png"), &[("x-request-id", "req-1")]);

    let status = MediaServiceClient::new(fx.service.clone())
        .get_upload_url(request)
        .await
        .unwrap_err();

    assert_eq!(status.code(), Code::Unauthenticated);
    let mut expected = fx.logged(
        "get_upload_url",
        Some(("Authentication required", "Unauthenticated")),
    );
    (expected.3, expected.4) = (None, None);
    assert_eq!(*fx.log.lock().unwrap(), [expected]);
}

#[tokio::test]
async fn logs_the_account_as_received_and_the_profile_as_resolved() {
    let fx = Fixture::new(false);
    fx.harness.profiles.hide_profile(profile(OTHER_PROFILE));
    let uppercase = ACCOUNT.to_uppercase();
    let request = with_headers(
        upload_request("a.png"),
        &[("x-request-id", "req-1"), ("x-user-id", &uppercase)],
    );

    MediaServiceClient::new(fx.service.clone())
        .get_upload_url(request)
        .await
        .unwrap();

    let mut expected = fx.logged("get_upload_url", None);
    expected.3 = Some(uppercase);
    assert_eq!(*fx.log.lock().unwrap(), [expected]);
}

#[tokio::test]
async fn logs_a_new_request_id_for_a_request_without_one() {
    for fails in [false, true] {
        let fx = Fixture::new(fails);
        let message = upload_request("a.png");

        for _ in 0..2 {
            let request = with_headers(
                message.clone(),
                &[("x-user-id", ACCOUNT), ("x-profile-id", PROFILE)],
            );
            let _ = MediaServiceClient::new(fx.service.clone())
                .get_upload_url(request)
                .await;
        }

        let log = fx.log.lock().unwrap();
        let ids: Vec<&str> = log.iter().map(|entry| entry.2.as_str()).collect();
        assert_eq!(ids.len(), 2, "fails={fails}");
        for id in &ids {
            let parsed = Uuid::parse_str(id).expect("the request id is a UUID");
            assert_eq!(parsed.get_version_num(), 4, "fails={fails}");
        }
        assert_ne!(ids[0], ids[1], "fails={fails}");
    }
}
