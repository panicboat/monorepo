use async_trait::async_trait;
use domain::shared::uuid_format;
use tonic::metadata::{MetadataMap, MetadataValue};
use tonic::{Code, Request, Status};
use uuid::Uuid;

const REQUEST_ID_HEADER: &str = "x-request-id";
const USER_ID_HEADER: &str = "x-user-id";
const PROFILE_ID_HEADER: &str = "x-profile-id";
const ERROR_REASON_KEY: &str = "error-reason";
const PROFILE_REQUIRED_REASON: &str = "profile_required";
const PROFILE_NOT_PERMITTED_REASON: &str = "profile_not_permitted";

pub type LookupError = Box<dyn std::error::Error + Send + Sync>;

// A trait, not a direct table read, so grpc stays independent of the profile slice.
#[async_trait]
pub trait ProfileLookup: Send + Sync {
    async fn only_visible_id_of(&self, account_id: Uuid) -> Result<Option<Uuid>, LookupError>;
    async fn visible_owner_of(&self, profile_id: Uuid) -> Result<Option<Uuid>, LookupError>;
}

#[derive(Debug, Clone, PartialEq)]
pub struct Caller {
    pub request_id: String,
    pub account_id: Option<String>,
    pub profile_id: Option<Uuid>,
    pub profile_denied: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ActingProfile {
    pub account_id: String,
    pub profile_id: Uuid,
}

pub fn request_id(metadata: &MetadataMap) -> String {
    header(metadata, REQUEST_ID_HEADER).unwrap_or_else(|| Uuid::new_v4().to_string())
}

pub async fn resolve_caller(
    lookup: &dyn ProfileLookup,
    metadata: &MetadataMap,
) -> Result<Caller, LookupError> {
    let request_id = request_id(metadata);
    let Some(account_id) = header(metadata, USER_ID_HEADER) else {
        return Ok(Caller {
            request_id,
            account_id: None,
            profile_id: None,
            profile_denied: false,
        });
    };
    let requested = header(metadata, PROFILE_ID_HEADER).filter(|value| !value.is_empty());
    let (profile_id, profile_denied) = match requested {
        None => (only_visible_profile(lookup, &account_id).await?, false),
        Some(requested) => {
            let profile_id = requested_profile(lookup, &requested, &account_id).await?;
            (profile_id, profile_id.is_none())
        }
    };
    Ok(Caller {
        request_id,
        account_id: Some(account_id),
        profile_id,
        profile_denied,
    })
}

impl Caller {
    pub fn require_profile(&self) -> Result<ActingProfile, Status> {
        let Some(account_id) = &self.account_id else {
            return Err(Status::unauthenticated("Authentication required"));
        };
        if let Some(profile_id) = self.profile_id {
            return Ok(ActingProfile {
                account_id: account_id.clone(),
                profile_id,
            });
        }
        if self.profile_denied {
            return Err(status_with_reason(
                Code::PermissionDenied,
                "Profile is not available",
                PROFILE_NOT_PERMITTED_REASON,
            ));
        }
        Err(status_with_reason(
            Code::FailedPrecondition,
            "Active profile required",
            PROFILE_REQUIRED_REASON,
        ))
    }
}

pub fn acting_profile<T>(request: &Request<T>) -> Result<ActingProfile, Status> {
    // Refused, not treated as anonymous: without a resolved caller the service was served outside the middleware.
    let caller = request
        .extensions()
        .get::<Caller>()
        .ok_or_else(|| Status::internal("Internal error"))?;
    caller.require_profile()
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

async fn only_visible_profile(
    lookup: &dyn ProfileLookup,
    account_id: &str,
) -> Result<Option<Uuid>, LookupError> {
    let Some(account_id) = uuid_format::parse(account_id) else {
        return Ok(None);
    };
    lookup.only_visible_id_of(account_id).await
}

async fn requested_profile(
    lookup: &dyn ProfileLookup,
    requested: &str,
    account_id: &str,
) -> Result<Option<Uuid>, LookupError> {
    let Some(profile_id) = uuid_format::parse(requested) else {
        return Ok(None);
    };
    let owner = lookup.visible_owner_of(profile_id).await?;
    // Compared as text: Ruby compares the header string as is, so an uppercase x-user-id never owns a profile.
    Ok(owner
        .filter(|owner_id| owner_id.to_string() == account_id)
        .map(|_| profile_id))
}
