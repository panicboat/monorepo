use std::ops::Deref;
use std::sync::Arc;

use application::media::use_cases::{DeleteMedia, GetUploadUrl, RegisterMedia};
use application::profile::use_cases::{Caller, ResolveCaller};
use domain::profile::values::ProfileId;
use infrastructure::postgres::profile::PgCallerProfiles;
use infrastructure::system::SystemClock;
use presentation::grpc::media::handlers::MediaHandler;
use presentation::grpc::shared::Middleware;
use presentation::grpc::stub::media::v1 as pb;
use presentation::grpc::stub::media::v1::media_service_client::MediaServiceClient;
use presentation::grpc::stub::media::v1::media_service_server::MediaServiceServer;
use sqlx::PgPool;
use testing::media::{FakeMediaRepository, FakeMediaStorage};
use testing::shared::postgres::{Cleanup, deactivate_account, disable_profile, pool};
use tonic::{Code, Request, Status};
use uuid::Uuid;

type Entries<'a> = &'a [(&'static str, &'a str)];

fn header(entries: Entries, name: &str) -> Option<String> {
    entries
        .iter()
        .find(|(entry, _)| *entry == name)
        .map(|(_, value)| value.to_string())
}

fn resolve_caller(pool: &PgPool) -> Arc<ResolveCaller> {
    let profiles = Arc::new(PgCallerProfiles::new(pool.clone()));
    Arc::new(ResolveCaller::new(profiles))
}

// The acting profile is only reachable through a service behind the middleware, so GetUploadUrl stands in for any RPC.
async fn acting_profile(pool: &PgPool, entries: Entries<'_>) -> Result<ProfileId, Status> {
    let storage = Arc::new(FakeMediaStorage::new());
    let repository = Arc::new(FakeMediaRepository::new());
    let handler = MediaHandler::new(
        GetUploadUrl::new(storage.clone()),
        RegisterMedia::new(repository.clone(), storage.clone(), Arc::new(SystemClock)),
        DeleteMedia::new(repository, storage),
    );
    let mut client = MediaServiceClient::new(Middleware::new(
        MediaServiceServer::new(handler),
        resolve_caller(pool),
        Arc::new(|_: &_| {}),
    ));
    let mut request = Request::new(pb::GetUploadUrlRequest {
        filename: "a.png".to_string(),
        content_type: "image/png".to_string(),
        media_type: pb::MediaType::Image as i32,
    });
    for (name, value) in entries {
        request.metadata_mut().insert(*name, value.parse().unwrap());
    }
    let issued = client.get_upload_url(request).await?.into_inner();
    let profile = issued.media_key.split('/').nth(1);
    Ok(
        ProfileId::parse(profile.expect("the key names the profile"))
            .expect("the profile is a UUID"),
    )
}

struct Resolved {
    caller: Caller,
    acting: Result<ProfileId, Status>,
}

impl Deref for Resolved {
    type Target = Caller;

    fn deref(&self) -> &Caller {
        &self.caller
    }
}

impl Resolved {
    fn require_profile(&self) -> Result<ProfileId, Status> {
        self.acting.clone()
    }
}

async fn resolve(pool: &PgPool, entries: Entries<'_>) -> Resolved {
    let caller = resolve_caller(pool)
        .call(
            header(entries, "x-user-id"),
            header(entries, "x-profile-id"),
        )
        .await
        .expect("the caller is resolved");
    Resolved {
        caller,
        acting: acting_profile(pool, entries).await,
    }
}

fn reason(status: &Status) -> &str {
    status
        .metadata()
        .get("error-reason")
        .expect("error-reason is set")
        .to_str()
        .unwrap()
}

#[tokio::test]
async fn uses_the_only_visible_profile_without_a_header() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let (account_id, profile_id) = cleanup.create_profile(&pool).await;
    let account = account_id.to_string();

    let caller = resolve(&pool, &[("x-user-id", &account)]).await;
    assert_eq!(caller.account.as_deref(), Some(account.as_str()));
    assert_eq!(caller.profile, Some(ProfileId::new(profile_id)));
    assert!(!caller.profile_denied);
    assert_eq!(
        caller.require_profile().unwrap(),
        ProfileId::new(profile_id)
    );

    let caller = resolve(&pool, &[("x-user-id", &account), ("x-profile-id", "")]).await;
    assert_eq!(caller.profile, Some(ProfileId::new(profile_id)));
    assert!(!caller.profile_denied);
}

#[tokio::test]
async fn requires_a_choice_when_the_account_has_two_profiles() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let (account_id, _) = cleanup.create_profile(&pool).await;
    cleanup.add_profile(&pool, account_id).await;
    let account = account_id.to_string();

    let caller = resolve(&pool, &[("x-user-id", &account)]).await;
    assert_eq!(caller.profile, None);
    assert!(!caller.profile_denied);
    let status = caller.require_profile().unwrap_err();
    assert_eq!(status.code(), Code::FailedPrecondition);
    assert_eq!(status.message(), "Active profile required");
    assert_eq!(reason(&status), "profile_required");
}

#[tokio::test]
async fn uses_the_requested_profile_of_the_account() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let (account_id, first_id) = cleanup.create_profile(&pool).await;
    let second_id = cleanup.add_profile(&pool, account_id).await;
    let account = account_id.to_string();

    let first = first_id.to_string();
    let caller = resolve(&pool, &[("x-user-id", &account), ("x-profile-id", &first)]).await;
    assert_eq!(caller.require_profile().unwrap(), ProfileId::new(first_id));

    let second = second_id.to_string().to_uppercase();
    let caller = resolve(&pool, &[("x-user-id", &account), ("x-profile-id", &second)]).await;
    assert_eq!(caller.profile, Some(ProfileId::new(second_id)));
    assert!(!caller.profile_denied);
}

#[tokio::test]
async fn denies_another_accounts_profile() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let (account_id, own_id) = cleanup.create_profile(&pool).await;
    let (_, other_id) = cleanup.create_profile(&pool).await;
    let account = account_id.to_string();
    let other = other_id.to_string();

    let caller = resolve(&pool, &[("x-user-id", &account), ("x-profile-id", &other)]).await;
    assert_eq!(caller.profile, None);
    assert!(caller.profile_denied);
    let status = caller.require_profile().unwrap_err();
    assert_eq!(status.code(), Code::PermissionDenied);
    assert_eq!(status.message(), "Profile is not available");
    assert_eq!(reason(&status), "profile_not_permitted");

    let own = own_id.to_string();
    let uppercase_account = account.to_uppercase();
    let caller = resolve(
        &pool,
        &[("x-user-id", &uppercase_account), ("x-profile-id", &own)],
    )
    .await;
    assert!(caller.profile_denied);
}

#[tokio::test]
async fn denies_a_disabled_profile_or_a_deactivated_account() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let (account_id, kept_id) = cleanup.create_profile(&pool).await;
    let disabled_id = cleanup.add_profile(&pool, account_id).await;
    disable_profile(&pool, disabled_id).await;
    let account = account_id.to_string();

    let disabled = disabled_id.to_string();
    let caller = resolve(
        &pool,
        &[("x-user-id", &account), ("x-profile-id", &disabled)],
    )
    .await;
    assert_eq!(caller.profile, None);
    assert!(caller.profile_denied);
    assert_eq!(
        caller.require_profile().unwrap_err().code(),
        Code::PermissionDenied
    );

    let caller = resolve(&pool, &[("x-user-id", &account)]).await;
    assert_eq!(caller.profile, Some(ProfileId::new(kept_id)));

    deactivate_account(&pool, account_id).await;
    let kept = kept_id.to_string();
    let caller = resolve(&pool, &[("x-user-id", &account), ("x-profile-id", &kept)]).await;
    assert_eq!(caller.profile, None);
    assert!(caller.profile_denied);

    let caller = resolve(&pool, &[("x-user-id", &account)]).await;
    assert_eq!(caller.profile, None);
    assert!(!caller.profile_denied);
    let status = caller.require_profile().unwrap_err();
    assert_eq!(status.code(), Code::FailedPrecondition);
    assert_eq!(reason(&status), "profile_required");
}

#[tokio::test]
async fn denies_a_profile_id_that_is_not_a_uuid() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let (account_id, profile_id) = cleanup.create_profile(&pool).await;
    let account = account_id.to_string();

    let forms = [
        "not-a-uuid".to_string(),
        profile_id.simple().to_string(),
        profile_id.braced().to_string(),
        profile_id.urn().to_string(),
        format!("{profile_id} "),
    ];
    for form in &forms {
        let caller = resolve(&pool, &[("x-user-id", &account), ("x-profile-id", form)]).await;
        assert_eq!(caller.profile, None, "{form}");
        assert!(caller.profile_denied, "{form}");
        assert_eq!(
            caller.require_profile().unwrap_err().code(),
            Code::PermissionDenied,
            "{form}"
        );
    }
}

#[tokio::test]
async fn keeps_an_account_id_that_is_not_a_uuid_without_a_profile() {
    let pool = pool().await;

    for account in ["not-a-uuid", ""] {
        let caller = resolve(&pool, &[("x-user-id", account)]).await;
        assert_eq!(caller.account.as_deref(), Some(account));
        assert_eq!(caller.profile, None);
        assert!(!caller.profile_denied);
        assert_eq!(
            caller.require_profile().unwrap_err().code(),
            Code::FailedPrecondition
        );
    }

    let profile = Uuid::now_v7().to_string();
    let caller = resolve(
        &pool,
        &[("x-user-id", "not-a-uuid"), ("x-profile-id", &profile)],
    )
    .await;
    assert!(caller.profile_denied);
}

#[tokio::test]
async fn refuses_a_request_without_an_account() {
    let pool = pool().await;

    let caller = resolve(&pool, &[("x-profile-id", &Uuid::now_v7().to_string())]).await;
    assert_eq!(caller.account, None);
    assert_eq!(caller.profile, None);
    assert!(!caller.profile_denied);
    let status = caller.require_profile().unwrap_err();
    assert_eq!(status.code(), Code::Unauthenticated);
    assert_eq!(status.message(), "Authentication required");
}
