use std::convert::Infallible;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::{Context, Poll};

use application::media::use_cases::{DeleteMedia, GetUploadUrl, RegisterMedia};
use application::profile::use_cases::ResolveCaller;
use chrono::{TimeZone, Utc};
use domain::identity::values::AccountId;
use domain::profile::values::ProfileId;
use presentation::grpc::media::handlers::MediaHandler;
use presentation::grpc::shared::{AccessLog, Middleware};
use presentation::grpc::stub::media::v1::media_service_client::MediaServiceClient;
use presentation::grpc::stub::media::v1::media_service_server::MediaServiceServer;
use testing::{FakeCallerProfiles, FakeMediaRepository, FakeMediaStorage, FixedClock};
use tonic::body::Body;
use tonic::codegen::{Service as TowerService, http};
use tonic::{Request, Status};

pub const ACCOUNT: &str = "0190a000-0000-7000-8000-0000000000c1";
pub const PROFILE: &str = "0190a000-0000-7000-8000-000000000001";
pub const OTHER_PROFILE: &str = "0190a000-0000-7000-8000-000000000002";
pub const MEDIA: &str = "0190a000-0000-7000-8000-0000000000a1";

pub type Service = Middleware<MediaServiceServer<MediaHandler>>;
pub type CountedService = Middleware<Counting<MediaServiceServer<MediaHandler>>>;

#[derive(Clone)]
pub struct Counting<S> {
    inner: S,
    calls: Arc<AtomicUsize>,
}

impl<S> TowerService<http::Request<Body>> for Counting<S>
where
    S: TowerService<http::Request<Body>, Error = Infallible>,
{
    type Response = S::Response;
    type Error = Infallible;
    type Future = S::Future;

    fn poll_ready(&mut self, context: &mut Context<'_>) -> Poll<Result<(), Infallible>> {
        self.inner.poll_ready(context)
    }

    fn call(&mut self, request: http::Request<Body>) -> Self::Future {
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.inner.call(request)
    }
}

pub fn account() -> AccountId {
    AccountId::parse(ACCOUNT).unwrap()
}

pub fn profile(value: &str) -> ProfileId {
    ProfileId::parse(value).unwrap()
}

pub fn key_for(profile: &str, media: &str, extension: &str) -> String {
    format!("media/{profile}/{media}{extension}")
}

pub fn with_headers<T>(message: T, headers: &[(&'static str, &str)]) -> Request<T> {
    let mut request = Request::new(message);
    for (name, value) in headers {
        request.metadata_mut().insert(*name, value.parse().unwrap());
    }
    request
}

pub fn reason(status: &Status) -> Option<&str> {
    status
        .metadata()
        .get("error-reason")
        .map(|value| value.to_str().unwrap())
}

pub struct Harness {
    pub profiles: Arc<FakeCallerProfiles>,
    pub repository: Arc<FakeMediaRepository>,
    pub storage: Arc<FakeMediaStorage>,
}

impl Harness {
    pub fn new() -> Harness {
        let profiles = Arc::new(FakeCallerProfiles::new());
        profiles.add(account(), profile(PROFILE));
        Harness {
            profiles,
            repository: Arc::new(FakeMediaRepository::new()),
            storage: Arc::new(FakeMediaStorage::new()),
        }
    }

    pub fn resolve_caller(&self) -> Arc<ResolveCaller> {
        Arc::new(ResolveCaller::new(self.profiles.clone()))
    }

    pub fn handler(&self) -> MediaHandler {
        MediaHandler::new(
            GetUploadUrl::new(self.storage.clone()),
            RegisterMedia::new(
                self.repository.clone(),
                self.storage.clone(),
                Arc::new(FixedClock::new(
                    Utc.with_ymd_and_hms(2026, 12, 1, 9, 30, 15).unwrap(),
                )),
            ),
            DeleteMedia::new(self.repository.clone(), self.storage.clone()),
        )
    }

    pub fn service(&self, access_log: Arc<AccessLog>) -> Service {
        Middleware::new(
            MediaServiceServer::new(self.handler()),
            self.resolve_caller(),
            access_log,
        )
    }

    pub fn counted_service(
        &self,
        access_log: Arc<AccessLog>,
    ) -> (CountedService, Arc<AtomicUsize>) {
        let calls = Arc::new(AtomicUsize::new(0));
        let service = Middleware::new(
            Counting {
                inner: MediaServiceServer::new(self.handler()),
                calls: calls.clone(),
            },
            self.resolve_caller(),
            access_log,
        );
        (service, calls)
    }

    pub fn client(&self) -> MediaServiceClient<Service> {
        MediaServiceClient::new(self.service(Arc::new(|_: &_| {})))
    }

    pub fn request<T>(&self, message: T) -> Request<T> {
        with_headers(
            message,
            &[
                ("x-request-id", "req-1"),
                ("x-user-id", ACCOUNT),
                ("x-profile-id", PROFILE),
            ],
        )
    }
}
