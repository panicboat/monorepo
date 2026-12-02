use application::profile::use_cases::{ActingProfile, Caller, CallerError, ResolveCaller};
use application::shared::PortError;
use tonic::metadata::{MetadataMap, MetadataValue};
use tonic::{Code, Request, Status};
use uuid::Uuid;

const REQUEST_ID_HEADER: &str = "x-request-id";
const USER_ID_HEADER: &str = "x-user-id";
const PROFILE_ID_HEADER: &str = "x-profile-id";
const ERROR_REASON_KEY: &str = "error-reason";
const PROFILE_REQUIRED_REASON: &str = "profile_required";
const PROFILE_NOT_PERMITTED_REASON: &str = "profile_not_permitted";

pub fn request_id(metadata: &MetadataMap) -> String {
    header(metadata, REQUEST_ID_HEADER).unwrap_or_else(|| Uuid::new_v4().to_string())
}

pub async fn resolve_caller(
    resolve: &ResolveCaller,
    metadata: &MetadataMap,
) -> Result<Caller, PortError> {
    resolve
        .call(
            header(metadata, USER_ID_HEADER),
            header(metadata, PROFILE_ID_HEADER),
        )
        .await
}

pub fn acting_profile<T>(request: &Request<T>) -> Result<ActingProfile, Status> {
    // Refused, not treated as anonymous: without a resolved caller the service was served outside the middleware.
    let caller = request
        .extensions()
        .get::<Caller>()
        .ok_or_else(|| Status::internal("Internal error"))?;
    caller.acting_profile().map_err(status_of)
}

fn status_of(error: CallerError) -> Status {
    match error {
        CallerError::Unauthenticated => Status::unauthenticated("Authentication required"),
        CallerError::ProfileNotPermitted => status_with_reason(
            Code::PermissionDenied,
            "Profile is not available",
            PROFILE_NOT_PERMITTED_REASON,
        ),
        CallerError::ProfileRequired => status_with_reason(
            Code::FailedPrecondition,
            "Active profile required",
            PROFILE_REQUIRED_REASON,
        ),
    }
}

fn status_with_reason(code: Code, message: &str, reason: &'static str) -> Status {
    let mut metadata = MetadataMap::new();
    metadata.insert(ERROR_REASON_KEY, MetadataValue::from_static(reason));
    Status::with_metadata(code, message, metadata)
}

// Lossy so an unreadable value still counts as present and cannot fall back to the account's only profile.
fn header(metadata: &MetadataMap, name: &str) -> Option<String> {
    metadata
        .get(name)
        .map(|value| String::from_utf8_lossy(value.as_bytes()).into_owned())
}

#[cfg(test)]
mod tests;
