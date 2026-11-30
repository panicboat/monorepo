use std::net::SocketAddr;
use std::process::ExitCode;
use std::sync::Arc;

use dystopia_server::grpc::rpc::Rpc;
use dystopia_server::slices::media;
use dystopia_server::slices::profile::visibility::ProfileVisibility;
use dystopia_server::vars::{VarError, Vars};
use sqlx::postgres::PgPoolOptions;
use tokio::net::TcpListener;
use tonic::transport::Server;
use tonic::transport::server::TcpIncoming;

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<(), String> {
    let vars = Vars::new(|key| std::env::var(key).ok());
    let invalid = |error: VarError| format!("invalid configuration: {error}");
    let bind_address: SocketAddr = vars
        .parsed_or("SERVER_BIND_ADDRESS", "127.0.0.1:9002", "a socket address")
        .map_err(invalid)?;
    let database_url = vars.required("DATABASE_URL").map_err(invalid)?;

    let pool = PgPoolOptions::new()
        .max_connections(2)
        .connect(&database_url)
        .await
        .map_err(|error| format!("failed to connect to the database: {error}"))?;
    let rpc = Arc::new(Rpc::new(Arc::new(ProfileVisibility::new(pool.clone()))));
    let media = media::service(&vars, rpc, pool).await.map_err(invalid)?;

    // Not Server::serve: it binds inside its future, so a taken port would be reported after "serving on".
    let listener = TcpListener::bind(bind_address)
        .await
        .map_err(|error| format!("failed to bind {bind_address}: {error}"))?;
    eprintln!("serving on {bind_address}");
    Server::builder()
        .add_service(media)
        .serve_with_incoming(incoming(listener))
        .await
        .map_err(|error| format!("server failed: {error}"))
}

// From<TcpListener> leaves TCP_NODELAY unset, which Server::serve would set; keepalive stays off in both.
fn incoming(listener: TcpListener) -> TcpIncoming {
    TcpIncoming::from(listener).with_nodelay(Some(true))
}

#[cfg(test)]
mod tests {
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
}
