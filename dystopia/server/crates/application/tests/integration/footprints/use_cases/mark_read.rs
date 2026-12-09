use std::sync::atomic::Ordering;

use application::footprints::use_cases::MarkReadError;
use chrono::Duration;

use crate::footprints::support::{Fixture, SIBLING, VIEWER, now, profile};

#[tokio::test]
async fn mark_read_inserts_a_read_state_when_none_exists() {
    let fx = Fixture::populated();

    fx.mark_read().call(profile(VIEWER)).await.unwrap();

    assert_eq!(
        fx.footprints.stored_read_state(profile(VIEWER)),
        Some(now())
    );
}

#[tokio::test]
async fn mark_read_moves_the_read_time_forward_on_a_later_call() {
    let fx = Fixture::populated();
    let later = now() + Duration::minutes(5);

    fx.mark_read().call(profile(VIEWER)).await.unwrap();
    fx.mark_read_at(later).call(profile(VIEWER)).await.unwrap();

    assert_eq!(
        fx.footprints.stored_read_state(profile(VIEWER)),
        Some(later)
    );
}

#[tokio::test]
async fn mark_read_stores_the_read_time_for_the_profile_only() {
    let fx = Fixture::populated();

    fx.mark_read().call(profile(VIEWER)).await.unwrap();

    assert_eq!(fx.footprints.stored_read_state(profile(SIBLING)), None);
}

#[tokio::test]
async fn mark_read_fails_with_port_when_the_repository_fails() {
    let fx = Fixture::populated();
    fx.footprints.erroring.store(true, Ordering::SeqCst);

    let error = fx.mark_read().call(profile(VIEWER)).await.unwrap_err();

    assert!(matches!(error, MarkReadError::Port(_)));
    assert_eq!(error.to_string(), "the connection closed");
}
