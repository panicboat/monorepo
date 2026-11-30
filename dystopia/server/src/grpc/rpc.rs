use std::fmt::Display;
use std::future::Future;
use std::sync::Arc;
use std::time::Instant;

use chrono::Utc;
use tonic::{Request, Response, Status};

use crate::grpc::access_log::AccessLogEntry;
use crate::grpc::caller::{Caller, ProfileLookup, request_id, resolve_caller};

pub struct Rpc {
    profiles: Arc<dyn ProfileLookup>,
}

impl Rpc {
    pub fn new(profiles: Arc<dyn ProfileLookup>) -> Rpc {
        Rpc { profiles }
    }

    pub async fn serve<M, R, Fut>(
        &self,
        service: &'static str,
        method: &'static str,
        request: Request<M>,
        handle: impl FnOnce(Caller, M) -> Fut,
    ) -> Result<Response<R>, Status>
    where
        Fut: Future<Output = Result<R, Status>>,
    {
        let time = Utc::now();
        let timer = Instant::now();
        let (metadata, _, message) = request.into_parts();
        let (request_id, account_id, profile_id, result) =
            match resolve_caller(self.profiles.as_ref(), &metadata).await {
                Ok(caller) => {
                    let request_id = caller.request_id.clone();
                    let account_id = caller.account_id.clone();
                    let profile_id = caller.profile_id.map(|id| id.to_string());
                    let result = handle(caller, message).await;
                    (request_id, account_id, profile_id, result)
                }
                Err(error) => (
                    request_id(&metadata),
                    None,
                    None,
                    Err(unexpected(service, error)),
                ),
            };
        let error = result
            .as_ref()
            .err()
            .map(|status| (status.message().to_string(), format!("{:?}", status.code())));
        AccessLogEntry {
            time,
            request_id,
            method,
            service,
            account_id,
            profile_id,
            duration_ms: timer.elapsed().as_secs_f64() * 1000.0,
            error,
        }
        .emit();
        result.map(Response::new)
    }
}

pub fn unexpected(service: &str, error: impl Display) -> Status {
    eprintln!("{}", unexpected_line(service, &error));
    Status::internal("Internal error")
}

fn unexpected_line(service: &str, error: &impl Display) -> String {
    format!("[{service}] Unexpected error: {error}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_unexpected_error_line_names_the_service() {
        assert_eq!(
            unexpected_line("media.v1.media_service", &"boom"),
            "[media.v1.media_service] Unexpected error: boom"
        );
    }
}
