use application::notifications::ports::{Notification, NotificationRepository};
use application::shared::{Cursor, Listed};
use chrono::{DateTime, Duration, Utc};
use domain::notifications::values::{NotificationId, NotificationType};
use domain::profile::values::ProfileId;
use infrastructure::postgres::notifications::PgNotificationRepository;
use sqlx::PgPool;
use testing::shared::postgres::{Cleanup, pool};
use uuid::Uuid;

use super::support::{at, decode, encode, notification, profile};

// Each string is Ruby's `encode_cursor` output for id 0193a8b0-5f1e-7c2a-9d3b-4e5f60718293 at 2026-12-01T10:00:00.123456.
const RUBY_CURSOR_UTC: &str = "eyJjcmVhdGVkX2F0IjoiMjAyNi0xMi0wMVQxMDowMDowMC4xMjM0NTZaIiwiaWQiOiIwMTkzYThiMC01ZjFlLTdjMmEtOWQzYi00ZTVmNjA3MTgyOTMifQ";
const RUBY_CURSOR_ZERO_OFFSET: &str = "eyJjcmVhdGVkX2F0IjoiMjAyNi0xMi0wMVQxMDowMDowMC4xMjM0NTYrMDA6MDAiLCJpZCI6IjAxOTNhOGIwLTVmMWUtN2MyYS05ZDNiLTRlNWY2MDcxODI5MyJ9";
const RUBY_CURSOR_JST: &str = "eyJjcmVhdGVkX2F0IjoiMjAyNi0xMi0wMVQxOTowMDowMC4xMjM0NTYrMDk6MDAiLCJpZCI6IjAxOTNhOGIwLTVmMWUtN2MyYS05ZDNiLTRlNWY2MDcxODI5MyJ9";
const RUBY_CURSOR_PADDED: &str = "eyJjcmVhdGVkX2F0IjoiMjAyNi0xMi0wMVQxMDowMDowMC4xMjM0NTZaIiwiaWQiOiIwMTkzYThiMC01ZjFlLTdjMmEtOWQzYi00ZTVmNjA3MTgyOTMifQ==";
const ABOVE_CURSOR_ID: &str = "0193a8b0-5f1e-7c2a-9d3b-4e5f60718294";
const BELOW_CURSOR_ID: &str = "0193a8b0-5f1e-7c2a-9d3b-4e5f60718292";

fn with_id(mut row: Notification, id: &str) -> Notification {
    row.id = NotificationId::parse(id).unwrap();
    row
}

fn ids(rows: &[Listed<Notification>]) -> Vec<NotificationId> {
    rows.iter().map(|row| row.item.id).collect()
}

fn ids_of(rows: &[&Notification]) -> Vec<NotificationId> {
    rows.iter().map(|row| row.id).collect()
}

async fn read_at(pool: &PgPool, id: NotificationId) -> Option<DateTime<Utc>> {
    sqlx::query_scalar("SELECT read_at FROM notifications.notifications WHERE id = $1")
        .bind(id.as_uuid())
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn store(cleanup: &Cleanup, pool: &PgPool, rows: &[&Notification]) {
    for row in rows {
        cleanup.insert_notification(pool, row).await;
    }
}

#[tokio::test]
async fn list_pages_by_latest_event_and_reads_ruby_cursors() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let repository = PgNotificationRepository::new(pool.clone());
    let recipient = profile(&cleanup);
    let actor = profile(&cleanup);
    let instant = at("2026-12-01T10:00:00.123456Z");
    let second = Duration::seconds(1);

    let newest = notification(recipient, actor, instant + second);
    let same_time_above = with_id(notification(recipient, actor, instant), ABOVE_CURSOR_ID);
    let same_time_below = with_id(notification(recipient, actor, instant), BELOW_CURSOR_ID);
    let oldest = notification(recipient, actor, instant - second);
    let someone_elses = notification(profile(&cleanup), actor, instant + second * 2);
    store(
        &cleanup,
        &pool,
        &[
            &oldest,
            &someone_elses,
            &same_time_below,
            &newest,
            &same_time_above,
        ],
    )
    .await;

    let all = repository.list(recipient, None, 10).await.unwrap();
    assert_eq!(
        ids(&all),
        ids_of(&[&newest, &same_time_above, &same_time_below, &oldest])
    );
    for ruby in [
        RUBY_CURSOR_UTC,
        RUBY_CURSOR_ZERO_OFFSET,
        RUBY_CURSOR_JST,
        RUBY_CURSOR_PADDED,
    ] {
        let cursor = Cursor::new(ruby.to_string());
        let rows = repository.list(recipient, Some(&cursor), 10).await.unwrap();
        assert_eq!(ids(&rows), ids_of(&[&same_time_below, &oldest]), "{ruby}");
    }

    let first = repository.list(recipient, None, 1).await.unwrap();
    let cursor = &first[0].cursor;
    assert!(
        cursor
            .as_str()
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_'),
        "{cursor:?}"
    );
    assert_eq!(
        decode(cursor),
        format!(
            r#"{{"created_at":"2026-12-01T10:00:01.123456Z","id":"{}"}}"#,
            newest.id
        )
    );
    let rest = repository.list(recipient, Some(cursor), 10).await.unwrap();
    assert_eq!(
        ids(&rest),
        ids_of(&[&same_time_above, &same_time_below, &oldest])
    );
    assert_eq!(repository.list(recipient, None, 2).await.unwrap().len(), 2);
}

#[tokio::test]
async fn list_reads_an_unreadable_cursor_as_the_first_page() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let repository = PgNotificationRepository::new(pool.clone());
    let recipient = profile(&cleanup);
    let actor = profile(&cleanup);
    let instant = at("2026-12-01T10:00:00.123456Z");
    let rows = [
        notification(recipient, actor, instant),
        notification(recipient, actor, instant - Duration::seconds(1)),
    ];
    store(&cleanup, &pool, &[&rows[0], &rows[1]]).await;
    let expected = ids_of(&[&rows[0], &rows[1]]);

    for broken in [
        Cursor::new("!!!".to_string()),
        Cursor::new(String::new()),
        encode("not json"),
        encode("[]"),
        encode(r#"{"id":"0193a8b0-5f1e-7c2a-9d3b-4e5f60718293"}"#),
        encode(r#"{"created_at":"2026-12-01T10:00:00.123456Z"}"#),
        encode(r#"{"created_at":"yesterday","id":"0193a8b0-5f1e-7c2a-9d3b-4e5f60718293"}"#),
        encode(r#"{"created_at":"2026-12-01T10:00:00.123456Z","id":"not-a-uuid"}"#),
        encode(
            r#"{"created_at":"2026-12-01T10:00:00.123456Z","id":"0193a8b05f1e7c2a9d3b4e5f60718293"}"#,
        ),
        encode(r#"{"created_at":1,"id":2}"#),
    ] {
        let listed = repository.list(recipient, Some(&broken), 10).await.unwrap();
        assert_eq!(ids(&listed), expected, "{broken:?}");
    }
}

#[tokio::test]
async fn list_maps_every_column() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let repository = PgNotificationRepository::new(pool.clone());
    let recipient = profile(&cleanup);
    let actor = profile(&cleanup);
    let grouped = Notification {
        id: NotificationId::new(Uuid::now_v7()),
        recipient,
        kind: NotificationType::FollowRequest,
        target_resource_id: Uuid::now_v7().to_string(),
        actor_count: 3,
        latest_actor: actor,
        latest_event_at: at("2026-12-01T10:00:00.123456Z"),
        read_at: Some(at("2026-12-01T11:00:00.654321Z")),
        target_post_id: Some(Uuid::now_v7().to_string()),
    };
    store(&cleanup, &pool, &[&grouped]).await;

    let listed = repository.list(recipient, None, 10).await.unwrap();

    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].item, grouped);
}

#[tokio::test]
async fn unread_actor_ids_lists_each_actor_of_unread_rows_once() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let repository = PgNotificationRepository::new(pool.clone());
    let recipient = profile(&cleanup);
    let (first, second, only_read) = (profile(&cleanup), profile(&cleanup), profile(&cleanup));
    let instant = at("2026-12-01T10:00:00Z");
    let mut read = notification(recipient, only_read, instant);
    read.read_at = Some(instant);
    store(
        &cleanup,
        &pool,
        &[
            &notification(recipient, first, instant),
            &notification(recipient, first, instant),
            &notification(recipient, second, instant),
            &read,
            &notification(profile(&cleanup), only_read, instant),
        ],
    )
    .await;

    let mut actors = repository.unread_actor_ids(recipient).await.unwrap();
    actors.sort_by_key(ProfileId::as_uuid);

    let mut expected = vec![first, second];
    expected.sort_by_key(ProfileId::as_uuid);
    assert_eq!(actors, expected);
    assert!(
        repository
            .unread_actor_ids(profile(&cleanup))
            .await
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn count_unread_counts_only_listed_actors() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let repository = PgNotificationRepository::new(pool.clone());
    let recipient = profile(&cleanup);
    let (first, second, unlisted) = (profile(&cleanup), profile(&cleanup), profile(&cleanup));
    let instant = at("2026-12-01T10:00:00Z");
    let mut read = notification(recipient, first, instant);
    read.read_at = Some(instant);
    store(
        &cleanup,
        &pool,
        &[
            &notification(recipient, first, instant),
            &notification(recipient, second, instant),
            &notification(recipient, unlisted, instant),
            &read,
            &notification(profile(&cleanup), first, instant),
        ],
    )
    .await;

    assert_eq!(
        repository
            .count_unread(recipient, &[first, second])
            .await
            .unwrap(),
        2
    );
    assert_eq!(
        repository.count_unread(recipient, &[first]).await.unwrap(),
        1
    );
    assert_eq!(
        repository
            .count_unread(recipient, &[profile(&cleanup)])
            .await
            .unwrap(),
        0
    );
    assert_eq!(repository.count_unread(recipient, &[]).await.unwrap(), 0);
}

#[tokio::test]
async fn mark_read_reports_whether_a_row_changed() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let repository = PgNotificationRepository::new(pool.clone());
    let recipient = profile(&cleanup);
    let actor = profile(&cleanup);
    let instant = at("2026-12-01T10:00:00Z");
    let row = notification(recipient, actor, instant);
    store(&cleanup, &pool, &[&row]).await;

    let other = profile(&cleanup);
    assert!(!repository.mark_read(row.id, other, instant).await.unwrap());
    assert_eq!(read_at(&pool, row.id).await, None);
    let unknown = NotificationId::new(Uuid::now_v7());
    assert!(
        !repository
            .mark_read(unknown, recipient, instant)
            .await
            .unwrap()
    );

    let first_read = at("2026-12-01T11:00:00.123456Z");
    assert!(
        repository
            .mark_read(row.id, recipient, first_read)
            .await
            .unwrap()
    );
    assert_eq!(read_at(&pool, row.id).await, Some(first_read));

    let second_read = first_read + Duration::hours(1);
    assert!(
        repository
            .mark_read(row.id, recipient, second_read)
            .await
            .unwrap()
    );
    assert_eq!(read_at(&pool, row.id).await, Some(second_read));
}

#[tokio::test]
async fn mark_all_read_marks_only_the_unread_rows_of_the_recipient() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let repository = PgNotificationRepository::new(pool.clone());
    let recipient = profile(&cleanup);
    let actor = profile(&cleanup);
    let instant = at("2026-12-01T10:00:00Z");
    let earlier_read = at("2026-12-01T10:30:00Z");
    let (first, second) = (
        notification(recipient, actor, instant),
        notification(recipient, actor, instant),
    );
    let mut already_read = notification(recipient, actor, instant);
    already_read.read_at = Some(earlier_read);
    let someone_elses = notification(profile(&cleanup), actor, instant);
    store(
        &cleanup,
        &pool,
        &[&first, &second, &already_read, &someone_elses],
    )
    .await;

    let now = at("2026-12-01T12:00:00.123456Z");
    assert_eq!(repository.mark_all_read(recipient, now).await.unwrap(), 2);

    assert_eq!(read_at(&pool, first.id).await, Some(now));
    assert_eq!(read_at(&pool, second.id).await, Some(now));
    assert_eq!(read_at(&pool, already_read.id).await, Some(earlier_read));
    assert_eq!(read_at(&pool, someone_elses.id).await, None);
    assert_eq!(repository.mark_all_read(recipient, now).await.unwrap(), 0);
}
