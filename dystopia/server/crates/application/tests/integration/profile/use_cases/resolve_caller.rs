use std::sync::Arc;
use std::sync::atomic::Ordering;

use application::profile::use_cases::{Caller, CallerError, ResolveCaller};
use domain::identity::values::AccountId;
use domain::profile::values::ProfileId;
use testing::profile::FakeCallerProfiles;

const ACCOUNT: &str = "0190a000-0000-7000-8000-0000000000c1";
const OTHER_ACCOUNT: &str = "0190a000-0000-7000-8000-0000000000c2";
const PROFILE: &str = "0190a000-0000-7000-8000-000000000001";
const SECOND_PROFILE: &str = "0190a000-0000-7000-8000-000000000002";
const OTHER_PROFILE: &str = "0190a000-0000-7000-8000-000000000003";

fn account(value: &str) -> AccountId {
    AccountId::parse(value).unwrap()
}

fn profile(value: &str) -> ProfileId {
    ProfileId::parse(value).unwrap()
}

struct Fixture {
    profiles: Arc<FakeCallerProfiles>,
}

impl Fixture {
    fn new() -> Fixture {
        Fixture {
            profiles: Arc::new(FakeCallerProfiles::new()),
        }
    }

    async fn resolve(&self, account: Option<&str>, requested_profile: Option<&str>) -> Caller {
        self.try_resolve(account, requested_profile)
            .await
            .expect("the caller is resolved")
    }

    async fn try_resolve(
        &self,
        account: Option<&str>,
        requested_profile: Option<&str>,
    ) -> Result<Caller, application::shared::PortError> {
        ResolveCaller::new(self.profiles.clone())
            .call(
                account.map(str::to_string),
                requested_profile.map(str::to_string),
            )
            .await
    }
}

#[tokio::test]
async fn uses_the_only_visible_profile_without_a_header() {
    let fx = Fixture::new();
    fx.profiles.add(account(ACCOUNT), profile(PROFILE));

    let caller = fx.resolve(Some(ACCOUNT), None).await;
    assert_eq!(caller.account.as_deref(), Some(ACCOUNT));
    assert_eq!(caller.profile, Some(profile(PROFILE)));
    assert!(!caller.profile_denied);
    assert_eq!(caller.acting_profile().unwrap().profile, profile(PROFILE));

    let caller = fx.resolve(Some(ACCOUNT), Some("")).await;
    assert_eq!(caller.profile, Some(profile(PROFILE)));
    assert!(!caller.profile_denied);
}

#[tokio::test]
async fn requires_a_choice_when_the_account_has_two_profiles() {
    let fx = Fixture::new();
    fx.profiles.add(account(ACCOUNT), profile(PROFILE));
    fx.profiles.add(account(ACCOUNT), profile(SECOND_PROFILE));

    let caller = fx.resolve(Some(ACCOUNT), None).await;
    assert_eq!(caller.profile, None);
    assert!(!caller.profile_denied);
    assert_eq!(
        caller.acting_profile().unwrap_err(),
        CallerError::ProfileRequired
    );
}

#[tokio::test]
async fn uses_the_requested_profile_of_the_account() {
    let fx = Fixture::new();
    fx.profiles.add(account(ACCOUNT), profile(PROFILE));
    fx.profiles.add(account(ACCOUNT), profile(SECOND_PROFILE));

    let caller = fx.resolve(Some(ACCOUNT), Some(PROFILE)).await;
    assert_eq!(caller.acting_profile().unwrap().profile, profile(PROFILE));

    let caller = fx
        .resolve(Some(ACCOUNT), Some(&SECOND_PROFILE.to_uppercase()))
        .await;
    assert_eq!(caller.profile, Some(profile(SECOND_PROFILE)));
    assert!(!caller.profile_denied);
}

#[tokio::test]
async fn denies_another_accounts_profile() {
    let fx = Fixture::new();
    fx.profiles.add(account(ACCOUNT), profile(PROFILE));
    fx.profiles
        .add(account(OTHER_ACCOUNT), profile(OTHER_PROFILE));

    let caller = fx.resolve(Some(ACCOUNT), Some(OTHER_PROFILE)).await;
    assert_eq!(caller.profile, None);
    assert!(caller.profile_denied);
    assert_eq!(
        caller.acting_profile().unwrap_err(),
        CallerError::ProfileNotPermitted
    );

    let caller = fx
        .resolve(Some(&ACCOUNT.to_uppercase()), Some(PROFILE))
        .await;
    assert!(caller.profile_denied);
}

#[tokio::test]
async fn denies_a_disabled_profile_or_a_deactivated_account() {
    let fx = Fixture::new();
    fx.profiles.add(account(ACCOUNT), profile(PROFILE));
    fx.profiles.add(account(ACCOUNT), profile(SECOND_PROFILE));
    fx.profiles.hide_profile(profile(SECOND_PROFILE));

    let caller = fx.resolve(Some(ACCOUNT), Some(SECOND_PROFILE)).await;
    assert_eq!(caller.profile, None);
    assert!(caller.profile_denied);
    assert_eq!(
        caller.acting_profile().unwrap_err(),
        CallerError::ProfileNotPermitted
    );

    let caller = fx.resolve(Some(ACCOUNT), None).await;
    assert_eq!(caller.profile, Some(profile(PROFILE)));

    fx.profiles.hide_account(account(ACCOUNT));
    let caller = fx.resolve(Some(ACCOUNT), Some(PROFILE)).await;
    assert_eq!(caller.profile, None);
    assert!(caller.profile_denied);

    let caller = fx.resolve(Some(ACCOUNT), None).await;
    assert_eq!(caller.profile, None);
    assert!(!caller.profile_denied);
    assert_eq!(
        caller.acting_profile().unwrap_err(),
        CallerError::ProfileRequired
    );
}

#[tokio::test]
async fn denies_a_profile_id_that_is_not_a_uuid() {
    let fx = Fixture::new();
    fx.profiles.add(account(ACCOUNT), profile(PROFILE));
    let uuid = profile(PROFILE).as_uuid();

    let forms = [
        "not-a-uuid".to_string(),
        uuid.simple().to_string(),
        uuid.braced().to_string(),
        uuid.urn().to_string(),
        format!("{PROFILE} "),
    ];
    for form in &forms {
        let caller = fx.resolve(Some(ACCOUNT), Some(form)).await;
        assert_eq!(caller.profile, None, "{form}");
        assert!(caller.profile_denied, "{form}");
        assert_eq!(
            caller.acting_profile().unwrap_err(),
            CallerError::ProfileNotPermitted,
            "{form}"
        );
    }
}

#[tokio::test]
async fn keeps_an_account_id_that_is_not_a_uuid_without_a_profile() {
    let fx = Fixture::new();
    fx.profiles.add(account(ACCOUNT), profile(PROFILE));

    for account in ["not-a-uuid", ""] {
        let caller = fx.resolve(Some(account), None).await;
        assert_eq!(caller.account.as_deref(), Some(account));
        assert_eq!(caller.profile, None);
        assert!(!caller.profile_denied);
        assert_eq!(
            caller.acting_profile().unwrap_err(),
            CallerError::ProfileRequired
        );
    }

    let caller = fx.resolve(Some("not-a-uuid"), Some(PROFILE)).await;
    assert!(caller.profile_denied);
}

#[tokio::test]
async fn refuses_a_request_without_an_account() {
    let fx = Fixture::new();
    fx.profiles.add(account(ACCOUNT), profile(PROFILE));

    let caller = fx.resolve(None, Some(PROFILE)).await;
    assert_eq!(caller.account, None);
    assert_eq!(caller.profile, None);
    assert!(!caller.profile_denied);
    assert_eq!(
        caller.acting_profile().unwrap_err(),
        CallerError::Unauthenticated
    );
}

#[tokio::test]
async fn resolves_an_uppercase_account_and_keeps_its_text_as_received() {
    let fx = Fixture::new();
    fx.profiles.add(account(ACCOUNT), profile(PROFILE));
    let uppercase = ACCOUNT.to_uppercase();

    let caller = fx.resolve(Some(&uppercase), None).await;
    assert_eq!(caller.account.as_deref(), Some(uppercase.as_str()));
    assert_eq!(caller.profile, Some(profile(PROFILE)));
    assert!(!caller.profile_denied);

    let acting = caller.acting_profile().unwrap();
    assert_eq!(acting.account, account(ACCOUNT));
    assert_eq!(acting.account_text, uppercase);
    assert_eq!(acting.profile, profile(PROFILE));
}

#[test]
fn has_no_acting_profile_for_a_profile_without_a_parseable_account() {
    let caller = Caller {
        account: Some("not-a-uuid".to_string()),
        profile: Some(profile(PROFILE)),
        profile_denied: false,
    };

    assert_eq!(
        caller.acting_profile().unwrap_err(),
        CallerError::ProfileRequired
    );
}

#[tokio::test]
async fn hands_the_account_of_a_caller_without_a_profile() {
    let fx = Fixture::new();
    let uppercase = ACCOUNT.to_uppercase();

    let caller = fx.resolve(Some(&uppercase), None).await;

    assert_eq!(caller.profile, None);
    assert_eq!(caller.acting_account(), Ok(account(ACCOUNT)));
}

#[test]
fn has_no_acting_account_without_a_parseable_account() {
    for account in [None, Some(String::new()), Some("not-a-uuid".to_string())] {
        let caller = Caller {
            account: account.clone(),
            profile: None,
            profile_denied: false,
        };

        assert_eq!(
            caller.acting_account(),
            Err(CallerError::Unauthenticated),
            "{account:?}"
        );
    }
}

#[tokio::test]
async fn fails_with_the_port_error_when_the_lookup_fails() {
    let fx = Fixture::new();
    fx.profiles.add(account(ACCOUNT), profile(PROFILE));
    fx.profiles.erroring.store(true, Ordering::SeqCst);

    for requested in [None, Some(PROFILE)] {
        let error = fx.try_resolve(Some(ACCOUNT), requested).await.unwrap_err();

        assert_eq!(error.to_string(), "the connection closed", "{requested:?}");
    }

    let caller = fx.resolve(None, None).await;
    assert_eq!(caller.account, None);
}
