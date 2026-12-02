use super::*;
use tonic::codegen::tokio_stream::StreamExt;

#[tokio::test]
async fn accepted_connections_have_tcp_nodelay() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let mut incoming = incoming(listener);
    let _client = std::net::TcpStream::connect(address).unwrap();

    let accepted = incoming.next().await.unwrap().unwrap();

    assert!(accepted.nodelay().unwrap());
}
