use std::convert::Infallible;
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::Instant;

use application::profile::use_cases::ResolveCaller;
use chrono::Utc;
use tonic::body::Body;
use tonic::codegen::{BoxFuture, Service, http};
use tonic::metadata::MetadataMap;
use tonic::server::NamedService;
use tonic::{Code, Status};

use crate::grpc::shared::access_log::AccessLogEntry;
use crate::grpc::shared::caller::{request_id, resolve_caller};
use crate::grpc::shared::rpc_name::RpcName;
use crate::grpc::shared::status::unexpected;

pub type AccessLog = dyn Fn(&AccessLogEntry) + Send + Sync;

pub struct Middleware<S> {
    inner: S,
    resolve_caller: Arc<ResolveCaller>,
    access_log: Arc<AccessLog>,
}

impl<S> Middleware<S> {
    pub fn new(
        inner: S,
        resolve_caller: Arc<ResolveCaller>,
        access_log: Arc<AccessLog>,
    ) -> Middleware<S> {
        Middleware {
            inner,
            resolve_caller,
            access_log,
        }
    }
}

impl<S: Clone> Clone for Middleware<S> {
    fn clone(&self) -> Middleware<S> {
        Middleware {
            inner: self.inner.clone(),
            resolve_caller: self.resolve_caller.clone(),
            access_log: self.access_log.clone(),
        }
    }
}

// The router finds a service by its name, so wrapping must not change it.
impl<S: NamedService> NamedService for Middleware<S> {
    const NAME: &'static str = S::NAME;
}

impl<S> Service<http::Request<Body>> for Middleware<S>
where
    S: Service<http::Request<Body>, Response = http::Response<Body>, Error = Infallible>
        + Clone
        + Send
        + 'static,
    S::Future: Send,
{
    type Response = http::Response<Body>;
    type Error = Infallible;
    type Future = BoxFuture<Self::Response, Self::Error>;

    fn poll_ready(&mut self, context: &mut Context<'_>) -> Poll<Result<(), Infallible>> {
        self.inner.poll_ready(context)
    }

    fn call(&mut self, request: http::Request<Body>) -> Self::Future {
        // A clone is not known to be ready, so the polled service handles the request and the clone takes its place.
        let next = self.inner.clone();
        let inner = std::mem::replace(&mut self.inner, next);
        let resolve_caller = self.resolve_caller.clone();
        let access_log = self.access_log.clone();
        Box::pin(async move { Ok(handle(inner, resolve_caller, access_log, request).await) })
    }
}

async fn handle<S>(
    mut inner: S,
    resolve: Arc<ResolveCaller>,
    access_log: Arc<AccessLog>,
    mut request: http::Request<Body>,
) -> http::Response<Body>
where
    S: Service<http::Request<Body>, Response = http::Response<Body>, Error = Infallible>,
{
    let time = Utc::now();
    let timer = Instant::now();
    let name = RpcName::from_path(request.uri().path());
    let metadata = MetadataMap::from_headers(request.headers().clone());
    let request_id = request_id(&metadata);
    let (account_id, profile_id, response) = match resolve_caller(&resolve, &metadata).await {
        Ok(caller) => {
            let account_id = caller.account.clone();
            let profile_id = caller.profile.map(|id| id.to_string());
            request.extensions_mut().insert(caller);
            let response = match inner.call(request).await {
                Ok(response) => response,
                Err(never) => match never {},
            };
            (account_id, profile_id, response)
        }
        Err(error) => (None, None, unexpected(&name.service, error).into_http()),
    };
    access_log(&AccessLogEntry {
        time,
        request_id,
        method: name.method,
        service: name.service,
        account_id,
        profile_id,
        duration_ms: timer.elapsed().as_secs_f64() * 1000.0,
        error: error_of(&response),
    });
    response
}

// tonic answers a failed unary RPC with the status in the headers; a success carries it in the trailers.
fn error_of(response: &http::Response<Body>) -> Option<(String, String)> {
    Status::from_header_map(response.headers())
        .filter(|status| status.code() != Code::Ok)
        .map(|status| (status.message().to_string(), format!("{:?}", status.code())))
}
