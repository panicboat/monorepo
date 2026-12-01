use std::convert::Infallible;
use std::net::SocketAddr;
use std::sync::Arc;

use application::profile::use_cases::ResolveCaller;
use tokio::net::TcpListener;
use tonic::body::Body;
use tonic::codegen::{Service, http};
use tonic::server::NamedService;
use tonic::service::RoutesBuilder;
use tonic::transport::Server;
use tonic::transport::server::TcpIncoming;

use crate::grpc::shared::access_log::AccessLogEntry;
use crate::grpc::shared::middleware::{AccessLog, Middleware};

pub struct GrpcServer {
    resolve_caller: Arc<ResolveCaller>,
    access_log: Arc<AccessLog>,
    routes: RoutesBuilder,
}

impl GrpcServer {
    pub fn new(resolve_caller: Arc<ResolveCaller>) -> GrpcServer {
        GrpcServer {
            resolve_caller,
            access_log: Arc::new(AccessLogEntry::emit),
            routes: RoutesBuilder::default(),
        }
    }

    // Applies to the services added after it, so a caller sets it before the first add.
    pub fn with_access_log(self, access_log: Arc<AccessLog>) -> GrpcServer {
        GrpcServer { access_log, ..self }
    }

    // The only way to add a service, so none can be served without the middleware.
    pub fn add<S>(&mut self, service: S)
    where
        S: Service<http::Request<Body>, Response = http::Response<Body>, Error = Infallible>
            + NamedService
            + Clone
            + Send
            + Sync
            + 'static,
        S::Future: Send + 'static,
    {
        self.routes.add_service(Middleware::new(
            service,
            self.resolve_caller.clone(),
            self.access_log.clone(),
        ));
    }

    pub async fn serve(self, bind_address: SocketAddr) -> Result<(), String> {
        // Not Server::serve: it binds inside its future, so a taken port would be reported after "serving on".
        let listener = TcpListener::bind(bind_address)
            .await
            .map_err(|error| format!("failed to bind {bind_address}: {error}"))?;
        self.serve_on(listener).await
    }

    pub async fn serve_on(self, listener: TcpListener) -> Result<(), String> {
        let local_address = listener
            .local_addr()
            .map_err(|error| format!("failed to read the bound address: {error}"))?;
        eprintln!("serving on {local_address}");
        Server::builder()
            .add_routes(self.routes.routes())
            .serve_with_incoming(incoming(listener))
            .await
            .map_err(|error| format!("server failed: {error}"))
    }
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
