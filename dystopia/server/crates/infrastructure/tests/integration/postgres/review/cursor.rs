use application::review::ports::{ReviewRepository, ReviewScope};
use application::shared::{Cursor, Listed};
use chrono::Duration;
use domain::review::entities::Review;
use domain::review::values::ReviewId;
use infrastructure::postgres::review::PgReviewRepository;
use testing::shared::postgres::{Cleanup, pool};
use uuid::Uuid;

use super::support::{at, day, decode, profile, review, store};

// Each string is Ruby's `encode_cursor` output for id 0193a8b0-5f1e-7c2a-9d3b-4e5f60718293 at 2026-12-01T10:00:00.123456Z.
const RUBY_ACTIVITY_UTC: &str = "eyJsYXN0X2FjdGl2aXR5X2F0IjoiMjAyNi0xMi0wMVQxMDowMDowMC4xMjM0NTZaIiwiaWQiOiIwMTkzYThiMC01ZjFlLTdjMmEtOWQzYi00ZTVmNjA3MTgyOTMifQ";
const RUBY_ACTIVITY_JST: &str = "eyJsYXN0X2FjdGl2aXR5X2F0IjoiMjAyNi0xMi0wMVQxOTowMDowMC4xMjM0NTYrMDk6MDAiLCJpZCI6IjAxOTNhOGIwLTVmMWUtN2MyYS05ZDNiLTRlNWY2MDcxODI5MyJ9";
const RUBY_ACTIVITY_PADDED: &str = "eyJsYXN0X2FjdGl2aXR5X2F0IjoiMjAyNi0xMi0wMVQxMDowMDowMC4xMjM0NTZaIiwiaWQiOiIwMTkzYThiMC01ZjFlLTdjMmEtOWQzYi00ZTVmNjA3MTgyOTMifQ==";
const RUBY_OCCURRED_UTC: &str = "eyJsYXN0X29jY3VycmVkX29uIjoiMTkwMS0wMS0wMiIsImNyZWF0ZWRfYXQiOiIyMDI2LTEyLTAxVDEwOjAwOjAwLjEyMzQ1NloiLCJpZCI6IjAxOTNhOGIwLTVmMWUtN2MyYS05ZDNiLTRlNWY2MDcxODI5MyJ9";
const RUBY_OCCURRED_JST: &str = "eyJsYXN0X29jY3VycmVkX29uIjoiMTkwMS0wMS0wMiIsImNyZWF0ZWRfYXQiOiIyMDI2LTEyLTAxVDE5OjAwOjAwLjEyMzQ1NiswOTowMCIsImlkIjoiMDE5M2E4YjAtNWYxZS03YzJhLTlkM2ItNGU1ZjYwNzE4MjkzIn0";

fn below_cursor_id() -> ReviewId {
    ReviewId::new(Uuid::from_u128(Uuid::now_v7().as_u128() >> 16))
}

fn items(rows: Vec<Listed<Review>>) -> Vec<Review> {
    rows.into_iter().map(|row| row.item).collect()
}

fn ids(rows: &[Review]) -> Vec<ReviewId> {
    rows.iter().map(|row| row.id).collect()
}

fn assert_ruby_shape(cursor: &Cursor) {
    assert!(
        cursor
            .as_str()
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_'),
        "{cursor:?}"
    );
}

#[tokio::test]
async fn cursor_round_trips_with_ruby_format() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let repository = PgReviewRepository::new(pool.clone());
    let instant = at("2026-12-01T10:00:00.123456Z");
    let second = Duration::seconds(1);

    let target = profile();
    let mut activity = Vec::new();
    for (now, low_id) in [
        (instant + second, false),
        (instant, false),
        (instant, true),
        (instant - second, false),
    ] {
        let mut row = review(target, day("2026-11-30"), now);
        if low_id {
            row.id = below_cursor_id();
        }
        store(&cleanup, &repository, &row).await;
        activity.push(row);
    }
    let scope = ReviewScope::Target(target);
    for ruby in [RUBY_ACTIVITY_UTC, RUBY_ACTIVITY_JST, RUBY_ACTIVITY_PADDED] {
        let cursor = Cursor::new(ruby.to_string());
        let rows = items(repository.list(scope, Some(&cursor), 10).await.unwrap());
        assert_eq!(ids(&rows), ids(&activity[2..]), "{ruby}");
    }
    let newest = repository.list(scope, None, 1).await.unwrap();
    let cursor = &newest[0].cursor;
    assert_ruby_shape(cursor);
    assert_eq!(
        decode(cursor),
        format!(
            r#"{{"last_activity_at":"2026-12-01T10:00:01.123456Z","id":"{}"}}"#,
            activity[0].id
        )
    );

    let mut occurred = Vec::new();
    for (on, now, low_id) in [
        ("1901-01-03", instant, false),
        ("1901-01-02", instant + second, false),
        ("1901-01-02", instant, false),
        ("1901-01-02", instant, true),
        ("1901-01-02", instant - second, false),
        ("1901-01-01", instant, false),
    ] {
        let mut row = review(profile(), day(on), now);
        if low_id {
            row.id = below_cursor_id();
        }
        store(&cleanup, &repository, &row).await;
        occurred.push(row);
    }
    for ruby in [RUBY_OCCURRED_UTC, RUBY_OCCURRED_JST] {
        let cursor = Cursor::new(ruby.to_string());
        let rows = items(
            repository
                .list(ReviewScope::Recent, Some(&cursor), 3)
                .await
                .unwrap(),
        );
        assert_eq!(ids(&rows), ids(&occurred[3..]), "{ruby}");
    }
    let cursor = Cursor::new(RUBY_OCCURRED_UTC.to_string());
    let next = repository
        .list(ReviewScope::Recent, Some(&cursor), 1)
        .await
        .unwrap();
    let cursor = &next[0].cursor;
    assert_ruby_shape(cursor);
    assert_eq!(
        decode(cursor),
        format!(
            r#"{{"last_occurred_on":"1901-01-02","created_at":"2026-12-01T10:00:00.123456Z","id":"{}"}}"#,
            occurred[3].id
        )
    );
}
