use std::net::{SocketAddr, TcpListener};
use std::sync::{Arc, Mutex};

use presentation::grpc::shared::{AccessLog, AccessLogEntry, GrpcServer};
use presentation::grpc::stub::media::v1 as pb;
use presentation::grpc::stub::media::v1::media_service_client::MediaServiceClient;
use presentation::grpc::stub::media::v1::media_service_server::MediaServiceServer;
use tokio::task::JoinHandle;
use tonic::transport::Channel;
use tonic::{Code, Request};

use crate::support::{ACCOUNT, Harness, PROFILE, with_headers};

type Logged = (String, Option<String>, Option<String>, Option<String>);

struct Serving {
    client: MediaServiceClient<Channel>,
    log: Arc<Mutex<Vec<Logged>>>,
    task: JoinHandle<Result<(), String>>,
}

impl Serving {
    async fn start() -> Serving {
        let harness = Harness::new();
        let log = Arc::new(Mutex::new(Vec::new()));
        let written = log.clone();
        let access_log: Arc<AccessLog> = Arc::new(move |entry: &AccessLogEntry| {
            written.lock().unwrap().push((
                entry.method.clone(),
                entry.account_id.clone(),
                entry.profile_id.clone(),
                entry.error.as_ref().map(|(_, class)| class.clone()),
            ));
        });
        let mut server = GrpcServer::new(harness.resolve_caller()).with_access_log(access_log);
        server.add(MediaServiceServer::new(harness.handler()));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let task = tokio::spawn(server.serve_on(listener));
        let client = MediaServiceClient::connect(format!("http://{address}"))
            .await
            .expect("the server accepts a connection");
        Serving { client, log, task }
    }

    fn logged(&self) -> Vec<Logged> {
        self.log.lock().unwrap().clone()
    }
}

impl Drop for Serving {
    fn drop(&mut self) {
        self.task.abort();
    }
}

fn upload_request() -> pb::GetUploadUrlRequest {
    pb::GetUploadUrlRequest {
        filename: "a.png".to_string(),
        content_type: "image/png".to_string(),
        media_type: 1,
    }
}

#[tokio::test]
async fn serves_an_added_service_behind_the_middleware() {
    let mut serving = Serving::start().await;

    let anonymous = serving
        .client
        .get_upload_url(Request::new(upload_request()))
        .await
        .unwrap_err();
    let issued = serving
        .client
        .get_upload_url(with_headers(
            upload_request(),
            &[("x-user-id", ACCOUNT), ("x-profile-id", PROFILE)],
        ))
        .await
        .unwrap()
        .into_inner();

    assert_eq!(anonymous.code(), Code::Unauthenticated, "{anonymous:?}");
    assert!(issued.media_key.starts_with(&format!("media/{PROFILE}/")));
}

#[tokio::test]
async fn logs_each_rpc_of_an_added_service_once() {
    let mut serving = Serving::start().await;

    let _ = serving
        .client
        .get_upload_url(Request::new(upload_request()))
        .await;
    let _ = serving
        .client
        .get_upload_url(with_headers(
            upload_request(),
            &[("x-user-id", ACCOUNT), ("x-profile-id", PROFILE)],
        ))
        .await;
    let _ = serving
        .client
        .delete_media(with_headers(
            pb::DeleteMediaRequest::default(),
            &[("x-user-id", ACCOUNT)],
        ))
        .await;

    assert_eq!(
        serving.logged(),
        [
            (
                "get_upload_url".to_string(),
                None,
                None,
                Some("Unauthenticated".to_string())
            ),
            (
                "get_upload_url".to_string(),
                Some(ACCOUNT.to_string()),
                Some(PROFILE.to_string()),
                None
            ),
            (
                "delete_media".to_string(),
                Some(ACCOUNT.to_string()),
                Some(PROFILE.to_string()),
                None
            ),
        ]
    );
}

#[tokio::test]
async fn reports_a_bind_failure() {
    let taken = TcpListener::bind("127.0.0.1:0").unwrap();
    let address: SocketAddr = taken.local_addr().unwrap();
    let server = GrpcServer::new(Harness::new().resolve_caller());

    let error = server.serve(address).await.unwrap_err();

    assert!(
        error.starts_with(&format!("failed to bind {address}: ")),
        "{error}"
    );
}
