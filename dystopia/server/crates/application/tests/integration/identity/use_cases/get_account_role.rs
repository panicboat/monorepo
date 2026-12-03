use std::sync::Arc;
use std::sync::atomic::Ordering;

use application::identity::use_cases::GetAccountRole;
use domain::identity::values::{AccountId, Role};
use testing::identity::FakeAccountRepository;

const GUEST_ACCOUNT: &str = "0190a000-0000-7000-8000-0000000000c1";
const CAST_ACCOUNT: &str = "0190a000-0000-7000-8000-0000000000c2";
const UNKNOWN_ACCOUNT: &str = "0190a000-0000-7000-8000-0000000000c3";

fn account(value: &str) -> AccountId {
    AccountId::parse(value).unwrap()
}

fn fixture() -> (Arc<FakeAccountRepository>, GetAccountRole) {
    let repository = Arc::new(FakeAccountRepository::new());
    repository.add(account(GUEST_ACCOUNT), Role::Guest);
    repository.add(account(CAST_ACCOUNT), Role::Cast);
    let use_case = GetAccountRole::new(repository.clone());
    (repository, use_case)
}

#[tokio::test]
async fn get_account_role_returns_the_role_of_the_account() {
    let (_, use_case) = fixture();

    assert_eq!(
        use_case.call(account(GUEST_ACCOUNT)).await.unwrap(),
        Some(Role::Guest)
    );
    assert_eq!(
        use_case.call(account(CAST_ACCOUNT)).await.unwrap(),
        Some(Role::Cast)
    );
}

#[tokio::test]
async fn get_account_role_is_none_for_an_unknown_account() {
    let (_, use_case) = fixture();

    assert_eq!(use_case.call(account(UNKNOWN_ACCOUNT)).await.unwrap(), None);
}

#[tokio::test]
async fn get_account_role_fails_with_port_when_the_lookup_fails() {
    let (repository, use_case) = fixture();
    repository.erroring.store(true, Ordering::SeqCst);

    let error = use_case.call(account(GUEST_ACCOUNT)).await.unwrap_err();

    assert_eq!(error.to_string(), "the connection closed");
}
