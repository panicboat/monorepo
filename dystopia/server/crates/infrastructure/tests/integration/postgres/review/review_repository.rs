use std::sync::atomic::{AtomicUsize, Ordering};

use application::review::ports::{
    Decision, RatingSummary, ReviewCounts, ReviewKey, ReviewRepository, ReviewScope, UpdateError,
    Updated,
};
use application::shared::Cursor;
use domain::review::entities::Review;
use domain::review::values::{EventId, Rating, ReviewId, ReviewRejection};
use infrastructure::postgres::review::PgReviewRepository;
use sqlx::PgPool;
use testing::shared::postgres::{Cleanup, pool};
use uuid::Uuid;

use super::support::{
    account, activity_cursor, at, day, encode, event_id, input, media, occurred_cursor, profile,
    review, row_is_locked, store,
};

type RowVersions = Vec<(Uuid, String)>;

async fn event_versions(pool: &PgPool, review: ReviewId) -> RowVersions {
    sqlx::query_as("SELECT id, xmin::text FROM review.events WHERE review_id = $1 ORDER BY id")
        .bind(review.as_uuid())
        .fetch_all(pool)
        .await
        .unwrap()
}

async fn media_versions(pool: &PgPool, event: EventId) -> RowVersions {
    sqlx::query_as("SELECT id, xmin::text FROM review.event_media WHERE event_id = $1 ORDER BY id")
        .bind(event.as_uuid())
        .fetch_all(pool)
        .await
        .unwrap()
}

async fn media_rows(pool: &PgPool, event: EventId) -> Vec<(Uuid, Uuid, String, i32)> {
    sqlx::query_as(
        "SELECT id, media_id, media_type, position FROM review.event_media \
         WHERE event_id = $1 ORDER BY position",
    )
    .bind(event.as_uuid())
    .fetch_all(pool)
    .await
    .unwrap()
}

async fn count(pool: &PgPool, sql: &'static str, id: Uuid) -> i64 {
    sqlx::query_scalar(sql)
        .bind(id)
        .fetch_one(pool)
        .await
        .unwrap()
}

fn items(rows: Vec<application::shared::Listed<Review>>) -> Vec<Review> {
    rows.into_iter().map(|row| row.item).collect()
}

fn saved(updated: Updated) -> Review {
    match updated {
        Updated::Saved(review) => review,
        other => panic!("expected Saved, got {other:?}"),
    }
}

#[tokio::test]
async fn create_then_find_round_trips_events_and_media() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let repository = PgReviewRepository::new(pool.clone());
    let mut created = review(
        profile(),
        day("2026-11-20"),
        at("2026-11-21T01:02:03.456789Z"),
    );
    let mut plain = input(day("2026-11-25"), Vec::new());
    plain.note = None;
    plain.tags = Vec::new();
    created.add_event(event_id(), plain, at("2026-11-26T00:00:00.000001Z"));
    created.add_event(
        event_id(),
        input(day("2026-11-22"), media(4)),
        at("2026-11-27T00:00:00Z"),
    );
    created.set_rating(None, at("2026-11-28T00:00:00Z"));
    store(&cleanup, &repository, &created).await;

    let found = repository.find(created.id).await.unwrap();

    assert_eq!(found, Some(created));
    assert_eq!(
        repository
            .find(ReviewId::new(Uuid::now_v7()))
            .await
            .unwrap(),
        None
    );
}

#[tokio::test]
async fn create_returns_stored_microsecond_timestamps() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let repository = PgReviewRepository::new(pool.clone());
    let mut written = review(
        profile(),
        day("2026-11-20"),
        at("2026-11-21T01:02:03.123456789Z"),
    );
    written.add_event(
        event_id(),
        input(day("2026-11-21"), media(1)),
        at("2026-11-22T00:00:00.000000999Z"),
    );
    cleanup.track_review(written.id.as_uuid());

    let stored = repository.create(&written).await.unwrap();

    assert_eq!(stored.created_at, at("2026-11-21T01:02:03.123456Z"));
    assert_eq!(
        stored.events[0].created_at,
        at("2026-11-21T01:02:03.123456Z")
    );
    assert_eq!(stored.events[1].updated_at, at("2026-11-22T00:00:00Z"));
    assert_eq!(stored.updated_at, at("2026-11-22T00:00:00Z"));
    assert_eq!(repository.find(written.id).await.unwrap(), Some(stored));
}

#[tokio::test]
async fn saved_returns_stored_microsecond_timestamps() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let repository = PgReviewRepository::new(pool.clone());
    let created = review(profile(), day("2026-11-20"), at("2026-11-21T00:00:00Z"));
    store(&cleanup, &repository, &created).await;
    let added = event_id();

    let updated = repository
        .update(ReviewKey::Review(created.id), &mut |review: &mut Review| {
            review.add_event(
                added,
                input(day("2026-11-22"), media(1)),
                at("2026-11-23T04:05:06.654321987Z"),
            );
            Ok(Decision::Save)
        })
        .await
        .unwrap();

    let stored = saved(updated);
    assert_eq!(stored.last_activity_at, at("2026-11-23T04:05:06.654321Z"));
    assert_eq!(stored.updated_at, at("2026-11-23T04:05:06.654321Z"));
    let event = stored
        .events
        .iter()
        .find(|event| event.id == added)
        .unwrap();
    assert_eq!(event.created_at, at("2026-11-23T04:05:06.654321Z"));
    assert_eq!(repository.find(created.id).await.unwrap(), Some(stored));
}

#[tokio::test]
async fn update_by_event_key_locks_parent_and_applies_change() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let repository = PgReviewRepository::new(pool.clone());
    let mut created = review(profile(), day("2026-11-20"), at("2026-11-21T00:00:00Z"));
    let second = event_id();
    created.add_event(
        second,
        input(day("2026-11-22"), media(1)),
        at("2026-11-23T00:00:00Z"),
    );
    store(&cleanup, &repository, &created).await;
    let calls = AtomicUsize::new(0);
    let replaced = media(3);
    let replacement = input(day("2026-11-24"), replaced.clone());

    let updated = repository
        .update(ReviewKey::Event(second), &mut |review: &mut Review| {
            calls.fetch_add(1, Ordering::SeqCst);
            assert!(row_is_locked(review.id));
            assert!(review.events.iter().any(|event| event.id == second));
            review.update_event(second, replacement.clone(), at("2026-11-25T00:00:00Z"));
            Ok(Decision::Save)
        })
        .await
        .unwrap();

    let updated = saved(updated);
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert_eq!(updated.last_occurred_on, day("2026-11-24"));
    assert_eq!(updated.events.last().unwrap().media, replaced);
    assert_eq!(repository.find(created.id).await.unwrap(), Some(updated));
    assert!(!row_is_locked(created.id));
}

#[tokio::test]
async fn update_returns_not_found_for_missing_event() {
    let pool = pool().await;
    let repository = PgReviewRepository::new(pool);
    let calls = AtomicUsize::new(0);
    let mut change = |_: &mut Review| -> Result<Decision, ReviewRejection> {
        calls.fetch_add(1, Ordering::SeqCst);
        Ok(Decision::Save)
    };

    let by_event = repository
        .update(ReviewKey::Event(event_id()), &mut change)
        .await;
    let by_review = repository
        .update(
            ReviewKey::Review(ReviewId::new(Uuid::now_v7())),
            &mut change,
        )
        .await;

    assert!(
        matches!(by_event, Err(UpdateError::NotFound)),
        "{by_event:?}"
    );
    assert!(
        matches!(by_review, Err(UpdateError::NotFound)),
        "{by_review:?}"
    );
    assert_eq!(calls.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn rejected_change_rolls_back() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let repository = PgReviewRepository::new(pool.clone());
    let created = review(profile(), day("2026-11-20"), at("2026-11-21T00:00:00Z"));
    store(&cleanup, &repository, &created).await;
    let calls = AtomicUsize::new(0);

    let outcome = repository
        .update(ReviewKey::Review(created.id), &mut |review: &mut Review| {
            calls.fetch_add(1, Ordering::SeqCst);
            review.set_rating(None, at("2026-11-22T00:00:00Z"));
            review.add_event(
                event_id(),
                input(day("2026-11-22"), media(1)),
                at("2026-11-22T00:00:00Z"),
            );
            Err(ReviewRejection::NotAuthor)
        })
        .await;

    assert!(
        matches!(
            outcome,
            Err(UpdateError::Rejected(ReviewRejection::NotAuthor))
        ),
        "{outcome:?}"
    );
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert_eq!(
        repository.find(created.id).await.unwrap(),
        Some(created.clone())
    );
    assert!(!row_is_locked(created.id));
}

#[tokio::test]
async fn keep_decision_writes_nothing_and_returns_the_stored_review() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let repository = PgReviewRepository::new(pool.clone());
    let created = review(profile(), day("2026-11-20"), at("2026-11-21T00:00:00Z"));
    store(&cleanup, &repository, &created).await;

    let outcome = repository
        .update(ReviewKey::Review(created.id), &mut |review: &mut Review| {
            review.set_rating(None, at("2026-11-22T00:00:00Z"));
            Ok(Decision::Keep)
        })
        .await
        .unwrap();

    assert_eq!(outcome, Updated::Kept(created.clone()));
    assert_eq!(repository.find(created.id).await.unwrap(), Some(created));
}

#[tokio::test]
async fn rating_change_writes_no_event_rows() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let repository = PgReviewRepository::new(pool.clone());
    let created = review(profile(), day("2026-11-20"), at("2026-11-21T00:00:00Z"));
    let event = created.events[0].id;
    store(&cleanup, &repository, &created).await;
    let events_before = event_versions(&pool, created.id).await;
    let media_before = media_versions(&pool, event).await;

    let updated = repository
        .update(ReviewKey::Review(created.id), &mut |review: &mut Review| {
            review.set_rating(Some(Rating::new(2).unwrap()), at("2026-11-22T00:00:00Z"));
            Ok(Decision::Save)
        })
        .await
        .unwrap();

    let updated = saved(updated);
    assert_eq!(event_versions(&pool, created.id).await, events_before);
    assert_eq!(media_versions(&pool, event).await, media_before);
    let found = repository.find(created.id).await.unwrap().unwrap();
    assert_eq!(found.rating, Some(Rating::new(2).unwrap()));
    assert_eq!(found.updated_at, at("2026-11-22T00:00:00Z"));
    assert_eq!(found.events[0].updated_at, created.events[0].updated_at);
    assert_eq!(found, updated);
}

#[tokio::test]
async fn changed_event_replaces_only_its_media() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let repository = PgReviewRepository::new(pool.clone());
    let mut created = review(profile(), day("2026-11-20"), at("2026-11-21T00:00:00Z"));
    let kept = created.events[0].id;
    let changed = event_id();
    let old_media = media(2);
    created.add_event(
        changed,
        input(day("2026-11-22"), old_media.clone()),
        at("2026-11-23T00:00:00Z"),
    );
    store(&cleanup, &repository, &created).await;
    let kept_before = media_versions(&pool, kept).await;
    let changed_before = media_rows(&pool, changed).await;
    let new_media = vec![media(1)[0], old_media[1], media(1)[0]];

    repository
        .update(ReviewKey::Event(changed), &mut |review: &mut Review| {
            review.update_event(
                changed,
                input(day("2026-11-22"), new_media.clone()),
                at("2026-11-24T00:00:00Z"),
            );
            Ok(Decision::Save)
        })
        .await
        .unwrap();

    assert_eq!(media_versions(&pool, kept).await, kept_before);
    let changed_after = media_rows(&pool, changed).await;
    let expected: Vec<(Uuid, String, i32)> = new_media
        .iter()
        .zip(0..)
        .map(|(item, position)| (item.id.as_uuid(), item.kind.name().to_string(), position))
        .collect();
    assert_eq!(
        changed_after
            .iter()
            .map(|(_, media_id, kind, position)| (*media_id, kind.clone(), *position))
            .collect::<Vec<_>>(),
        expected
    );
    assert!(
        changed_after
            .iter()
            .all(|(id, ..)| changed_before.iter().all(|(old, ..)| old != id))
    );
}

#[tokio::test]
async fn delete_decision_cascades_events_and_media() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let repository = PgReviewRepository::new(pool.clone());
    let mut created = review(profile(), day("2026-11-20"), at("2026-11-21T00:00:00Z"));
    created.add_event(
        event_id(),
        input(day("2026-11-22"), media(2)),
        at("2026-11-23T00:00:00Z"),
    );
    store(&cleanup, &repository, &created).await;
    let event_ids: Vec<Uuid> = created.events.iter().map(|e| e.id.as_uuid()).collect();

    let outcome = repository
        .update(ReviewKey::Review(created.id), &mut |_: &mut Review| {
            Ok(Decision::Delete)
        })
        .await
        .unwrap();

    assert_eq!(outcome, Updated::Deleted(created.clone()));
    assert_eq!(repository.find(created.id).await.unwrap(), None);
    let id = created.id.as_uuid();
    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM review.events WHERE review_id = $1",
            id
        )
        .await,
        0
    );
    let media_left: i64 =
        sqlx::query_scalar("SELECT count(*) FROM review.event_media WHERE event_id = ANY($1)")
            .bind(&event_ids)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(media_left, 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn update_serializes_with_ruby_style_locked_write() {
    const ROUNDS: usize = 50;
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let repository = PgReviewRepository::new(pool.clone());
    let created = review(profile(), day("2000-01-01"), at("2026-11-21T00:00:00Z"));
    store(&cleanup, &repository, &created).await;
    let id = created.id;

    let rust_writes = tokio::spawn(async move {
        for round in 0..ROUNDS {
            let now = at("2026-11-22T00:00:00Z") + chrono::Duration::milliseconds(round as i64);
            let mut change = |review: &mut Review| -> Result<Decision, ReviewRejection> {
                review.add_event(event_id(), input(day("2000-01-01"), Vec::new()), now);
                Ok(Decision::Save)
            };
            saved(
                repository
                    .update(ReviewKey::Review(id), &mut change)
                    .await
                    .unwrap(),
            );
        }
    });
    let ruby_pool = pool.clone();
    // Under the lock, a last_occurred_on behind the events means a write from a stale read landed.
    let ruby_writes = tokio::spawn(async move {
        let mut stale_rounds = 0;
        for round in 0..ROUNDS {
            let mut transaction = ruby_pool.begin().await.unwrap();
            let consistent: bool = sqlx::query_scalar(
                "SELECT last_occurred_on = (SELECT max(occurred_on) FROM review.events \
                 WHERE review_id = $1) FROM review.reviews WHERE id = $1 FOR UPDATE",
            )
            .bind(id.as_uuid())
            .fetch_one(&mut *transaction)
            .await
            .unwrap();
            if !consistent {
                stale_rounds += 1;
            }
            sqlx::query(
                "INSERT INTO review.events (id, review_id, stage, outcome, occurred_on) \
                 VALUES ($1, $2, 'service', 'satisfied', DATE '2000-01-02' + $3::int)",
            )
            .bind(Uuid::now_v7())
            .bind(id.as_uuid())
            .bind(round as i32)
            .execute(&mut *transaction)
            .await
            .unwrap();
            sqlx::query(
                "UPDATE review.reviews SET last_activity_at = now(), updated_at = now(), \
                 last_occurred_on = (SELECT max(occurred_on) FROM review.events WHERE review_id = $1) \
                 WHERE id = $1",
            )
            .bind(id.as_uuid())
            .execute(&mut *transaction)
            .await
            .unwrap();
            transaction.commit().await.unwrap();
        }
        stale_rounds
    });
    rust_writes.await.unwrap();
    assert_eq!(ruby_writes.await.unwrap(), 0);

    let events = count(
        &pool,
        "SELECT count(*) FROM review.events WHERE review_id = $1",
        id.as_uuid(),
    )
    .await;
    assert_eq!(events, (1 + 2 * ROUNDS) as i64);
    let found = PgReviewRepository::new(pool.clone())
        .find(id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(found.events.len(), 1 + 2 * ROUNDS);
    assert_eq!(
        found.last_occurred_on,
        day("2000-01-02") + chrono::Duration::days(ROUNDS as i64 - 1)
    );
}

#[tokio::test]
async fn list_pages_by_activity_and_by_occurred_order() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let repository = PgReviewRepository::new(pool.clone());
    let (author_account, author_profile, target) = (account(), profile(), profile());
    let at_tie = at("2026-11-21T00:00:00Z");
    let mut activity = Vec::new();
    for (now, other) in [
        (at("2026-11-20T00:00:00Z"), false),
        (at_tie, false),
        (at_tie, false),
        (at("2026-11-22T00:00:00Z"), true),
    ] {
        let mut row = review(target, day("2026-11-19"), now);
        row.author_account = author_account;
        if !other {
            row.author_profile = author_profile;
        } else {
            row.target_profile = profile();
        }
        store(&cleanup, &repository, &row).await;
        activity.push(row);
    }
    let [oldest, tie_low, tie_high, other] = activity.try_into().unwrap();
    let by_target = vec![tie_high.clone(), tie_low.clone(), oldest.clone()];

    for scope in [
        ReviewScope::Target(target),
        ReviewScope::AuthorProfile(author_profile),
    ] {
        let rows = repository.list(scope, None, 10).await.unwrap();
        assert_eq!(items(rows), by_target, "{scope:?}");
    }
    let scope = ReviewScope::AuthorAccount(author_account);
    let first = repository.list(scope, None, 2).await.unwrap();
    let resume = first.last().unwrap().cursor.clone();
    assert_eq!(items(first), vec![other, tie_high]);
    let second = repository.list(scope, Some(&resume), 2).await.unwrap();
    assert_eq!(items(second), vec![tie_low, oldest]);

    let mut occurred = Vec::new();
    for (on, now) in [
        ("1900-02-03", "2026-11-20T00:00:00Z"),
        ("1900-02-02", "2026-11-21T00:00:00Z"),
        ("1900-02-02", "2026-11-20T00:00:00Z"),
        ("1900-02-01", "2026-11-22T00:00:00Z"),
    ] {
        let row = review(profile(), day(on), at(now));
        store(&cleanup, &repository, &row).await;
        occurred.push(row);
    }
    let start = occurred_cursor("1900-02-04", "2026-11-20T00:00:00.000000Z", Uuid::nil());
    let first = repository
        .list(ReviewScope::Recent, Some(&start), 3)
        .await
        .unwrap();
    let resume = first.last().unwrap().cursor.clone();
    assert_eq!(items(first), occurred[..3].to_vec());
    let second = repository
        .list(ReviewScope::Recent, Some(&resume), 1)
        .await
        .unwrap();
    assert_eq!(items(second), occurred[3..].to_vec());
}

#[tokio::test]
async fn list_reads_cursor_of_other_order_as_first_page() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let repository = PgReviewRepository::new(pool.clone());
    let target = profile();
    for now in ["2026-11-20T00:00:00Z", "2026-11-21T00:00:00Z"] {
        store(
            &cleanup,
            &repository,
            &review(target, day("2026-11-19"), at(now)),
        )
        .await;
    }
    let scope = ReviewScope::Target(target);
    let first_page = repository.list(scope, None, 10).await.unwrap();
    assert_eq!(first_page.len(), 2);

    for cursor in [
        occurred_cursor("2026-11-19", "2026-11-20T00:00:00.000000Z", Uuid::now_v7()),
        activity_cursor("2026-11-21T00:00:00.000000Z", Uuid::nil())
            .as_str()
            .get(..10)
            .map(|prefix| Cursor::new(prefix.to_string()))
            .unwrap(),
        Cursor::new("not base64 !".to_string()),
        Cursor::new(String::new()),
        encode("not json"),
        encode(r#"["2026-11-21T00:00:00.000000Z","00000000-0000-0000-0000-000000000000"]"#),
        encode(r#"{"last_activity_at":"2026-11-21T00:00:00.000000Z","id":"not-a-uuid"}"#),
        encode(r#"{"last_activity_at":"2026-11-21T00:00:00.000000Z","id":null}"#),
        encode(r#"{"last_activity_at":"yesterday","id":"00000000-0000-0000-0000-000000000000"}"#),
        encode(r#"{"id":"00000000-0000-0000-0000-000000000000"}"#),
    ] {
        let rows = repository.list(scope, Some(&cursor), 10).await.unwrap();
        assert_eq!(rows, first_page, "{cursor:?}");
    }

    let newest = review(profile(), day("9999-12-31"), at("2026-11-20T00:00:00Z"));
    store(&cleanup, &repository, &newest).await;
    let activity = activity_cursor("2026-11-21T00:00:00.000000Z", Uuid::nil());
    let recent = repository
        .list(ReviewScope::Recent, Some(&activity), 1)
        .await
        .unwrap();
    assert_eq!(items(recent), vec![newest]);
}

#[tokio::test]
async fn rating_summary_averages_per_author_profile() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let repository = PgReviewRepository::new(pool.clone());
    let target = profile();
    let (shared_account, first_profile, second_profile, third_profile) =
        (account(), profile(), profile(), profile());
    for (author_profile, rating) in [
        (first_profile, Some(5)),
        (first_profile, Some(3)),
        (second_profile, Some(2)),
        (third_profile, Some(5)),
        (third_profile, None),
    ] {
        let mut row = review(target, day("2026-11-19"), at("2026-11-20T00:00:00Z"));
        row.author_profile = author_profile;
        if author_profile != third_profile {
            row.author_account = shared_account;
        }
        row.rating = rating.map(|value| Rating::new(value).unwrap());
        store(&cleanup, &repository, &row).await;
    }
    let unrated_target = profile();
    let mut unrated = review(
        unrated_target,
        day("2026-11-19"),
        at("2026-11-20T00:00:00Z"),
    );
    unrated.rating = None;
    store(&cleanup, &repository, &unrated).await;

    assert_eq!(
        repository.rating_summary(target).await.unwrap(),
        RatingSummary {
            average_rating: (4.0 + 2.0 + 5.0) / 3.0,
            rater_count: 3,
            review_count: 4,
        }
    );
    let nothing = RatingSummary {
        average_rating: 0.0,
        rater_count: 0,
        review_count: 0,
    };
    assert_eq!(
        repository.rating_summary(unrated_target).await.unwrap(),
        nothing
    );
    assert_eq!(repository.rating_summary(profile()).await.unwrap(), nothing);
}

#[tokio::test]
async fn counts_by_account_counts_unrated() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let repository = PgReviewRepository::new(pool.clone());
    let author = account();
    for rating in [Some(4), None, Some(1)] {
        let mut row = review(profile(), day("2026-11-19"), at("2026-11-20T00:00:00Z"));
        row.author_account = author;
        row.rating = rating.map(|value| Rating::new(value).unwrap());
        store(&cleanup, &repository, &row).await;
    }

    assert_eq!(
        repository.counts_by_account(author).await.unwrap(),
        ReviewCounts {
            total: 3,
            unrated: 1
        }
    );
    assert_eq!(
        repository.counts_by_account(account()).await.unwrap(),
        ReviewCounts {
            total: 0,
            unrated: 0
        }
    );
}
