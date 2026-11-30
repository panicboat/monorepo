use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use dystopia_server::grpc::access_log::AccessLogEntry;
use dystopia_server::grpc::caller::{LookupError, ProfileLookup};
use dystopia_server::grpc::middleware::Middleware;
use dystopia_server::slices::media::handler::MediaHandler;
use dystopia_server::slices::media::repository::MediaRepository;
use dystopia_server::stub::media::v1 as pb;
use dystopia_server::stub::media::v1::media_service_client::MediaServiceClient;
use dystopia_server::stub::media::v1::media_service_server::{MediaService, MediaServiceServer};
use tonic::body::Body;
use tonic::codegen::{Service, http};
use tonic::{Code, Request, Status};
use uuid::Uuid;

use crate::support::{FakeStorage, pool};

struct Profiles {
    owner: Uuid,
    fails: bool,
}

#[async_trait]
impl ProfileLookup for Profiles {
    async fn only_visible_id_of(&self, _account_id: Uuid) -> Result<Option<Uuid>, LookupError> {
        Ok(None)
    }

    async fn visible_owner_of(&self, _profile_id: Uuid) -> Result<Option<Uuid>, LookupError> {
        if self.fails {
            return Err("the lookup failed: secret".into());
        }
        Ok(Some(self.owner))
    }
}

type Logged = (
    String,
    String,
    String,
    Option<String>,
    Option<String>,
    Option<(String, String)>,
);

struct Fixture {
    account: Uuid,
    profile: Uuid,
    log: Arc<Mutex<Vec<Logged>>>,
    service: Middleware<MediaServiceServer<MediaHandler>>,
}

impl Fixture {
    async fn new(fails: bool) -> Fixture {
        let (account, profile) = (Uuid::now_v7(), Uuid::now_v7());
        let log = Arc::new(Mutex::new(Vec::new()));
        let written = log.clone();
        let handler = MediaHandler::new(
            MediaRepository::new(pool().await),
            Arc::new(FakeStorage::new()),
        );
        let service = Middleware::new(
            MediaServiceServer::new(handler),
            Arc::new(Profiles {
                owner: account,
                fails,
            }),
            Arc::new(move |entry: &AccessLogEntry| {
                written.lock().unwrap().push((
                    entry.service.clone(),
                    entry.method.clone(),
                    entry.request_id.clone(),
                    entry.account_id.clone(),
                    entry.profile_id.clone(),
                    entry.error.clone(),
                ));
            }),
        );
        Fixture {
            account,
            profile,
            log,
            service,
        }
    }

    fn request<T>(&self, message: T) -> Request<T> {
        let mut request = Request::new(message);
        for (name, value) in [
            ("x-request-id", "req-1".to_string()),
            ("x-user-id", self.account.to_string()),
            ("x-profile-id", self.profile.to_string()),
        ] {
            request.metadata_mut().insert(name, value.parse().unwrap());
        }
        request
    }

    async fn upload_url(&self, filename: &str) -> Result<pb::GetUploadUrlResponse, Status> {
        let message = pb::GetUploadUrlRequest {
            filename: filename.to_string(),
            content_type: "image/png".to_string(),
            media_type: 1,
        };
        MediaServiceClient::new(self.service.clone())
            .get_upload_url(self.request(message))
            .await
            .map(|response| response.into_inner())
    }

    fn logged(&self, method: &str, error: Option<(&str, &str)>) -> Logged {
        (
            "media.v1.media_service".to_string(),
            method.to_string(),
            "req-1".to_string(),
            Some(self.account.to_string()),
            Some(self.profile.to_string()),
            error.map(|(message, class)| (message.to_string(), class.to_string())),
        )
    }
}

#[tokio::test]
async fn hands_the_caller_to_the_service_and_logs_the_rpc_once() {
    let fx = Fixture::new(false).await;

    let issued = fx.upload_url("a.png").await.unwrap();

    assert!(issued.media_key.contains(&fx.profile.to_string()));
    assert_eq!(*fx.log.lock().unwrap(), [fx.logged("get_upload_url", None)]);
}

#[tokio::test]
async fn logs_the_error_a_service_answers() {
    let fx = Fixture::new(false).await;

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
    let fx = Fixture::new(true).await;

    let status = fx.upload_url("a.png").await.unwrap_err();

    assert_eq!(status.code(), Code::Internal);
    assert_eq!(status.message(), "Internal error");
    let mut expected = fx.logged("get_upload_url", Some(("Internal error", "Internal")));
    (expected.3, expected.4) = (None, None);
    assert_eq!(*fx.log.lock().unwrap(), [expected]);
}

#[tokio::test]
async fn logs_an_rpc_the_service_does_not_have() {
    let fx = Fixture::new(false).await;
    let request = http::Request::builder()
        .uri("/media.v1.MediaService/NoSuchRpc")
        .header("x-request-id", "req-1")
        .header("x-user-id", fx.account.to_string())
        .header("x-profile-id", fx.profile.to_string())
        .body(Body::empty())
        .unwrap();

    let response = fx.service.clone().call(request).await.unwrap();

    let status = Status::from_header_map(response.headers()).unwrap();
    assert_eq!(status.code(), Code::Unimplemented);
    let error = Some(("", "Unimplemented"));
    assert_eq!(*fx.log.lock().unwrap(), [fx.logged("no_such_rpc", error)]);
}

#[tokio::test]
async fn a_service_refuses_a_request_that_bypasses_the_middleware() {
    let handler = MediaHandler::new(
        MediaRepository::new(pool().await),
        Arc::new(FakeStorage::new()),
    );
    let fx = Fixture::new(false).await;

    let status = handler
        .delete_media(fx.request(pb::DeleteMediaRequest::default()))
        .await
        .unwrap_err();

    assert_eq!(status.code(), Code::Internal);
}
