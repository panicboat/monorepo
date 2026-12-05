use std::sync::Arc;
use std::sync::atomic::Ordering;

use domain::identity::values::AccountId;
use domain::profile::values::ProfileId;
use testing::profile::FakeCallerProfiles;
use tonic::codegen::http::{HeaderMap, HeaderValue};

use super::*;

const ACCOUNT: &str = "0190a000-0000-7000-8000-0000000000c1";
const PROFILE: &str = "0190a000-0000-7000-8000-000000000001";
const OTHER_PROFILE: &str = "0190a000-0000-7000-8000-000000000002";

fn account() -> AccountId {
    AccountId::parse(ACCOUNT).unwrap()
}

fn profile(value: &str) -> ProfileId {
    ProfileId::parse(value).unwrap()
}

fn reason(status: &Status) -> Option<&str> {
    status
        .metadata()
        .get("error-reason")
        .map(|value| value.to_str().unwrap())
}

struct Harness {
    profiles: Arc<FakeCallerProfiles>,
}

impl Harness {
    fn new() -> Harness {
        let profiles = Arc::new(FakeCallerProfiles::new());
        profiles.add(account(), profile(PROFILE));
        Harness { profiles }
    }

    fn resolve_caller(&self) -> Arc<ResolveCaller> {
        Arc::new(ResolveCaller::new(self.profiles.clone()))
    }
}

fn metadata(entries: &[(&'static str, &[u8])]) -> MetadataMap {
    let mut headers = HeaderMap::new();
    for (name, value) in entries {
        headers.insert(*name, HeaderValue::from_bytes(value).unwrap());
    }
    MetadataMap::from_headers(headers)
}

async fn resolve(harness: &Harness, entries: &[(&'static str, &[u8])]) -> Caller {
    resolve_caller(&harness.resolve_caller(), &metadata(entries))
        .await
        .expect("the caller is resolved")
}

fn caller_failing_with(error: CallerError) -> Caller {
    match error {
        CallerError::Unauthenticated => Caller {
            account: None,
            profile: None,
            profile_denied: false,
        },
        CallerError::ProfileNotPermitted => Caller {
            account: Some(ACCOUNT.to_string()),
            profile: None,
            profile_denied: true,
        },
        CallerError::ProfileRequired => Caller {
            account: Some(ACCOUNT.to_string()),
            profile: None,
            profile_denied: false,
        },
    }
}

fn expected_status_of(error: CallerError) -> (Code, &'static str, Option<&'static str>) {
    match error {
        CallerError::Unauthenticated => (Code::Unauthenticated, "Authentication required", None),
        CallerError::ProfileNotPermitted => (
            Code::PermissionDenied,
            "Profile is not available",
            Some("profile_not_permitted"),
        ),
        CallerError::ProfileRequired => (
            Code::FailedPrecondition,
            "Active profile required",
            Some("profile_required"),
        ),
    }
}

fn request_with<T>(message: T, caller: Caller) -> Request<T> {
    let mut request = Request::new(message);
    request.extensions_mut().insert(caller);
    request
}

#[test]
fn keeps_the_request_id_as_received() {
    for received in ["request-1", "", "Req 1"] {
        let metadata = metadata(&[("x-request-id", received.as_bytes())]);

        assert_eq!(request_id(&metadata), received);
    }
}

#[test]
fn reads_an_unreadable_request_id_lossily() {
    let metadata = metadata(&[("x-request-id", b"req-\xff")]);

    assert_eq!(request_id(&metadata), "req-\u{fffd}");
}

#[test]
fn makes_a_version_4_request_id_when_the_header_is_absent() {
    let first = request_id(&metadata(&[]));
    let second = request_id(&metadata(&[]));

    let parsed = Uuid::parse_str(&first).expect("the request id is a UUID");
    assert_eq!(parsed.get_version_num(), 4);
    assert_eq!(first, parsed.to_string());
    assert_ne!(first, second);
}

#[tokio::test]
async fn has_no_account_without_a_user_id_header() {
    let harness = Harness::new();

    let caller = resolve(&harness, &[("x-profile-id", PROFILE.as_bytes())]).await;

    assert_eq!(
        caller,
        Caller {
            account: None,
            profile: None,
            profile_denied: false
        }
    );
}

#[tokio::test]
async fn counts_an_empty_user_id_as_present() {
    let harness = Harness::new();

    let caller = resolve(&harness, &[("x-user-id", b"")]).await;

    assert_eq!(caller.account.as_deref(), Some(""));
    assert_eq!(caller.profile, None);
    assert!(!caller.profile_denied);
    assert_eq!(
        caller.acting_profile().unwrap_err(),
        CallerError::ProfileRequired
    );
}

#[tokio::test]
async fn reads_an_unreadable_user_id_lossily() {
    let harness = Harness::new();

    let caller = resolve(&harness, &[("x-user-id", b"account-\xff")]).await;

    assert_eq!(caller.account.as_deref(), Some("account-\u{fffd}"));
    assert_eq!(caller.profile, None);
    assert!(!caller.profile_denied);
}

#[tokio::test]
async fn counts_an_empty_profile_id_as_absent() {
    let harness = Harness::new();

    let caller = resolve(
        &harness,
        &[("x-user-id", ACCOUNT.as_bytes()), ("x-profile-id", b"")],
    )
    .await;

    assert_eq!(caller.profile, Some(profile(PROFILE)));
    assert!(!caller.profile_denied);
}

#[tokio::test]
async fn counts_an_unreadable_profile_id_as_present() {
    let harness = Harness::new();

    let caller = resolve(
        &harness,
        &[("x-user-id", ACCOUNT.as_bytes()), ("x-profile-id", b"\xff")],
    )
    .await;

    assert_eq!(caller.profile, None);
    assert!(caller.profile_denied);
}

#[tokio::test]
async fn resolves_the_requested_profile_among_several() {
    let harness = Harness::new();
    harness.profiles.add(account(), profile(OTHER_PROFILE));

    let without_header = resolve(&harness, &[("x-user-id", ACCOUNT.as_bytes())]).await;
    let requested = resolve(
        &harness,
        &[
            ("x-user-id", ACCOUNT.as_bytes()),
            ("x-profile-id", OTHER_PROFILE.as_bytes()),
        ],
    )
    .await;

    assert_eq!(without_header.profile, None);
    assert!(!without_header.profile_denied);
    assert_eq!(requested.profile, Some(profile(OTHER_PROFILE)));
    assert!(!requested.profile_denied);
}

#[tokio::test]
async fn fails_when_the_profiles_cannot_be_read() {
    let profiles = Arc::new(FakeCallerProfiles::new());
    profiles.erroring.store(true, Ordering::SeqCst);
    let resolve = ResolveCaller::new(profiles);

    let error = resolve_caller(&resolve, &metadata(&[("x-user-id", ACCOUNT.as_bytes())]))
        .await
        .unwrap_err();

    assert_eq!(error.to_string(), "the connection closed");
}

#[test]
fn hands_the_acting_profile_of_the_resolved_caller_to_the_handler() {
    let caller = Caller {
        account: Some(ACCOUNT.to_uppercase()),
        profile: Some(profile(PROFILE)),
        profile_denied: false,
    };

    let acting = acting_profile(&request_with((), caller)).unwrap();

    assert_eq!(
        acting,
        ActingProfile {
            account: account(),
            account_text: ACCOUNT.to_uppercase(),
            profile: profile(PROFILE),
        }
    );
}

#[test]
fn maps_every_caller_error_to_its_status_and_reason() {
    for error in [
        CallerError::Unauthenticated,
        CallerError::ProfileNotPermitted,
        CallerError::ProfileRequired,
    ] {
        let caller = caller_failing_with(error);
        assert_eq!(caller.acting_profile().unwrap_err(), error);
        let (code, message, expected_reason) = expected_status_of(error);

        let status = acting_profile(&request_with((), caller)).unwrap_err();

        assert_eq!(status.code(), code, "{error:?}");
        assert_eq!(status.message(), message, "{error:?}");
        assert_eq!(reason(&status), expected_reason, "{error:?}");
        assert_eq!(
            status.metadata().len(),
            usize::from(expected_reason.is_some()),
            "{error:?}"
        );
    }
}

#[test]
fn refuses_a_request_without_a_caller() {
    let status = acting_profile(&Request::new(())).unwrap_err();

    assert_eq!(status.code(), Code::Internal);
    assert_eq!(status.message(), "Internal error");
    assert_eq!(reason(&status), None);
}

#[test]
fn hands_the_account_of_a_caller_without_a_profile_to_the_handler() {
    let caller = Caller {
        account: Some(ACCOUNT.to_string()),
        profile: None,
        profile_denied: true,
    };

    assert_eq!(
        acting_account(&request_with((), caller)).unwrap(),
        account()
    );
}

#[test]
fn refuses_an_acting_account_without_an_account() {
    let caller = caller_failing_with(CallerError::Unauthenticated);

    let status = acting_account(&request_with((), caller)).unwrap_err();

    assert_eq!(status.code(), Code::Unauthenticated);
    assert_eq!(status.message(), "Authentication required");
    assert!(status.metadata().is_empty());
}

#[test]
fn refuses_an_acting_account_without_a_caller() {
    let status = acting_account(&Request::new(())).unwrap_err();

    assert_eq!(status.code(), Code::Internal);
    assert_eq!(status.message(), "Internal error");
}
