use std::net::{SocketAddr, TcpListener};

use presentation::grpc::shared::GrpcServer;
use presentation::grpc::stub::media::v1 as pb;
use presentation::grpc::stub::media::v1::media_service_client::MediaServiceClient;
use presentation::grpc::stub::media::v1::media_service_server::MediaServiceServer;
use tonic::transport::Channel;
use tonic::{Code, Request};

use crate::support::{ACCOUNT, Harness, PROFILE, with_headers};

fn free_address() -> SocketAddr {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
}

async fn connect(address: SocketAddr) -> MediaServiceClient<Channel> {
    // The server task binds when the scheduler reaches it, so an early attempt can be refused.
    for _ in 0..100 {
        if let Ok(client) = MediaServiceClient::connect(format!("http://{address}")).await {
            return client;
        }
        tokio::task::yield_now().await;
    }
    panic!("the server did not accept a connection on {address}");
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
    let harness = Harness::new();
    let mut server = GrpcServer::new(harness.resolve_caller());
    server.add(MediaServiceServer::new(harness.handler()));
    let address = free_address();
    let serving = tokio::spawn(server.serve(address));
    let mut client = connect(address).await;

    let anonymous = client
        .get_upload_url(Request::new(upload_request()))
        .await
        .unwrap_err();
    let issued = client
        .get_upload_url(with_headers(
            upload_request(),
            &[("x-user-id", ACCOUNT), ("x-profile-id", PROFILE)],
        ))
        .await
        .unwrap()
        .into_inner();

    serving.abort();
    assert_eq!(anonymous.code(), Code::Unauthenticated, "{anonymous:?}");
    assert!(issued.media_key.starts_with(&format!("media/{PROFILE}/")));
}

#[tokio::test]
async fn reports_a_bind_failure() {
    let taken = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = taken.local_addr().unwrap();
    let server = GrpcServer::new(Harness::new().resolve_caller());

    let error = server.serve(address).await.unwrap_err();

    assert!(
        error.starts_with(&format!("failed to bind {address}: ")),
        "{error}"
    );
}
