use std::collections::HashMap;

use application::notifications::ports::{PushSubscription, PushSubscriptionRepository};
use chrono::{DateTime, Duration, Utc};
use domain::identity::values::AccountId;
use domain::profile::values::ProfileId;
use infrastructure::postgres::notifications::PgPushSubscriptionRepository;
use testing::shared::postgres::{Cleanup, pool};

use super::support::{at, endpoint, new_account, profile};

struct Fixture {
    repository: PgPushSubscriptionRepository,
    cleanup: Cleanup,
    account: AccountId,
    profile_a: ProfileId,
    profile_b: ProfileId,
    endpoint: String,
}

impl Fixture {
    async fn new() -> Fixture {
        let cleanup = Cleanup::new();
        let (profile_a, profile_b) = (profile(&cleanup), profile(&cleanup));
        Fixture {
            repository: PgPushSubscriptionRepository::new(pool().await),
            cleanup,
            account: new_account(),
            profile_a,
            profile_b,
            endpoint: endpoint(),
        }
    }

    async fn upsert(&self, account: AccountId, profile: ProfileId, endpoint: &str) {
        self.upsert_keys(account, profile, endpoint, "BKey", "auth", now())
            .await;
    }

    async fn upsert_keys(
        &self,
        account: AccountId,
        profile: ProfileId,
        endpoint: &str,
        p256dh: &str,
        auth: &str,
        now: DateTime<Utc>,
    ) {
        self.repository
            .upsert(account, profile, endpoint, p256dh, auth, now)
            .await
            .unwrap();
    }

    async fn endpoints(&self, profile: ProfileId) -> Vec<String> {
        self.repository
            .list_by_profile(profile)
            .await
            .unwrap()
            .into_iter()
            .map(|subscription| subscription.endpoint)
            .collect()
    }
}

fn now() -> DateTime<Utc> {
    at("2026-12-01T10:00:00.123456Z")
}

#[tokio::test]
async fn upsert_keeps_one_row_per_profile_on_the_same_endpoint() {
    let fixture = Fixture::new().await;
    let Fixture {
        account,
        profile_a,
        profile_b,
        ref endpoint,
        ..
    } = fixture;

    fixture.upsert(account, profile_a, endpoint).await;
    fixture.upsert(account, profile_b, endpoint).await;
    fixture.upsert(account, profile_b, endpoint).await;

    assert_eq!(fixture.endpoints(profile_a).await.len(), 1);
    assert_eq!(fixture.endpoints(profile_b).await.len(), 1);
}

#[tokio::test]
async fn upsert_removes_other_accounts_on_the_same_endpoint() {
    let fixture = Fixture::new().await;
    let Fixture {
        account,
        profile_a,
        ref endpoint,
        ..
    } = fixture;
    let other_account = new_account();
    let other_profile = profile(&fixture.cleanup);
    fixture.upsert(account, profile_a, endpoint).await;

    fixture.upsert(other_account, other_profile, endpoint).await;

    assert!(fixture.endpoints(profile_a).await.is_empty());
    assert_eq!(
        fixture
            .repository
            .list_by_profile(other_profile)
            .await
            .unwrap(),
        vec![PushSubscription {
            endpoint: endpoint.clone(),
            p256dh: "BKey".to_string(),
            auth: "auth".to_string(),
            account: other_account,
            profile: other_profile,
        }]
    );
}

#[tokio::test]
async fn upsert_updates_the_keys_of_every_row_on_the_endpoint() {
    let fixture = Fixture::new().await;
    let Fixture {
        account,
        profile_a,
        profile_b,
        ref endpoint,
        ..
    } = fixture;
    fixture.upsert(account, profile_a, endpoint).await;
    fixture.upsert(account, profile_b, endpoint).await;

    fixture
        .upsert_keys(account, profile_a, endpoint, "NewKey", "new-auth", now())
        .await;

    let rows = [
        fixture.repository.list_by_profile(profile_a).await.unwrap(),
        fixture.repository.list_by_profile(profile_b).await.unwrap(),
    ]
    .concat();
    assert_eq!(rows.len(), 2);
    for row in rows {
        assert_eq!(
            (row.p256dh.as_str(), row.auth.as_str()),
            ("NewKey", "new-auth")
        );
    }
}

#[tokio::test]
async fn list_by_profile_orders_oldest_first() {
    let fixture = Fixture::new().await;
    let Fixture {
        account, profile_a, ..
    } = fixture;
    let (earlier, later) = (
        format!("{}/b", fixture.endpoint),
        format!("{}/a", fixture.endpoint),
    );

    fixture
        .upsert_keys(
            account,
            profile_a,
            &later,
            "BKey",
            "auth",
            now() + Duration::seconds(1),
        )
        .await;
    fixture
        .upsert_keys(account, profile_a, &earlier, "BKey", "auth", now())
        .await;

    assert_eq!(fixture.endpoints(profile_a).await, vec![earlier, later]);
}

#[tokio::test]
async fn profile_counts_by_endpoint_counts_the_given_profiles() {
    let fixture = Fixture::new().await;
    let Fixture {
        account,
        profile_a,
        profile_b,
        ..
    } = fixture;
    let other_account = new_account();
    let other_profile = profile(&fixture.cleanup);
    let base = fixture.endpoint.clone();
    let (e1, e2, e3) = (
        format!("{base}/1"),
        format!("{base}/2"),
        format!("{base}/3"),
    );
    fixture.upsert(account, profile_a, &e1).await;
    fixture.upsert(account, profile_b, &e1).await;
    fixture.upsert(account, profile_a, &e2).await;
    fixture.upsert(other_account, other_profile, &e3).await;
    let endpoints = [e1.clone(), e2.clone(), e3.clone()];

    let counts = fixture
        .repository
        .profile_counts_by_endpoint(&[profile_a, profile_b], &endpoints)
        .await
        .unwrap();
    let narrowed = fixture
        .repository
        .profile_counts_by_endpoint(&[profile_a], &endpoints[..2])
        .await
        .unwrap();

    assert_eq!(counts, HashMap::from([(e1.clone(), 2), (e2.clone(), 1)]));
    assert_eq!(narrowed, HashMap::from([(e1, 1), (e2, 1)]));
}

#[tokio::test]
async fn profile_counts_by_endpoint_is_empty_without_profiles_or_endpoints() {
    let fixture = Fixture::new().await;
    let Fixture {
        account,
        profile_a,
        ref endpoint,
        ..
    } = fixture;
    fixture.upsert(account, profile_a, endpoint).await;

    let without_endpoints = fixture
        .repository
        .profile_counts_by_endpoint(&[profile_a], &[])
        .await
        .unwrap();
    let without_profiles = fixture
        .repository
        .profile_counts_by_endpoint(&[], std::slice::from_ref(endpoint))
        .await
        .unwrap();

    assert!(without_endpoints.is_empty());
    assert!(without_profiles.is_empty());
}

#[tokio::test]
async fn release_endpoint_removes_other_accounts_and_keeps_the_rest() {
    let fixture = Fixture::new().await;
    let Fixture {
        account, profile_a, ..
    } = fixture;
    let other_account = new_account();
    let other_profile = profile(&fixture.cleanup);
    let base = fixture.endpoint.clone();
    let (e1, e2, e3) = (
        format!("{base}/1"),
        format!("{base}/2"),
        format!("{base}/3"),
    );
    fixture.upsert(account, profile_a, &e1).await;
    fixture.upsert(account, profile_a, &e3).await;
    fixture.upsert(other_account, other_profile, &e2).await;

    fixture
        .repository
        .release_endpoint(other_account, &e1)
        .await
        .unwrap();

    assert_eq!(fixture.endpoints(profile_a).await, vec![e3]);
    assert_eq!(fixture.endpoints(other_profile).await, vec![e2]);
}

#[tokio::test]
async fn delete_for_profile_removes_only_that_profile() {
    let fixture = Fixture::new().await;
    let Fixture {
        account,
        profile_a,
        profile_b,
        ref endpoint,
        ..
    } = fixture;
    fixture.upsert(account, profile_a, endpoint).await;
    fixture.upsert(account, profile_b, endpoint).await;

    fixture
        .repository
        .delete_for_profile(profile_a, endpoint)
        .await
        .unwrap();

    assert!(fixture.endpoints(profile_a).await.is_empty());
    assert_eq!(fixture.endpoints(profile_b).await.len(), 1);
}

#[tokio::test]
async fn delete_by_endpoint_removes_every_row_on_the_endpoint() {
    let fixture = Fixture::new().await;
    let Fixture {
        account,
        profile_a,
        profile_b,
        ref endpoint,
        ..
    } = fixture;
    let kept = format!("{endpoint}/kept");
    fixture.upsert(account, profile_a, endpoint).await;
    fixture.upsert(account, profile_b, endpoint).await;
    fixture.upsert(account, profile_a, &kept).await;

    fixture
        .repository
        .delete_by_endpoint(endpoint)
        .await
        .unwrap();

    assert_eq!(fixture.endpoints(profile_a).await, vec![kept]);
    assert!(fixture.endpoints(profile_b).await.is_empty());
}

#[tokio::test]
async fn subscribed_reports_the_profile_on_the_endpoint() {
    let fixture = Fixture::new().await;
    let Fixture {
        account,
        profile_a,
        profile_b,
        ref endpoint,
        ..
    } = fixture;
    fixture.upsert(account, profile_a, endpoint).await;

    assert!(
        fixture
            .repository
            .subscribed(profile_a, endpoint)
            .await
            .unwrap()
    );
    assert!(
        !fixture
            .repository
            .subscribed(profile_b, endpoint)
            .await
            .unwrap()
    );
    assert!(
        !fixture
            .repository
            .subscribed(profile_a, "other")
            .await
            .unwrap()
    );
}
