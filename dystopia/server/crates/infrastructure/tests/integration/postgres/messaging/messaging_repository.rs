use application::messaging::ports::{Message, MessagingRepository, Thread};
use application::shared::{Cursor, Listed};
use chrono::{DateTime, Duration, Utc};
use domain::messaging::values::{MessageContent, MessageId, ThreadId, ThreadPair};
use domain::profile::values::ProfileId;
use infrastructure::postgres::messaging::PgMessagingRepository;
use sqlx::PgPool;
use testing::shared::postgres::{Cleanup, pool};
use uuid::Uuid;

use super::support::{at, decode, encode, message, orphaned_thread, profile, thread};

// Each string is Ruby's `encode_cursor` output for id 0193a8b0-5f1e-7c2a-9d3b-4e5f60718293 at 2026-12-01T10:00:00.123456.
const RUBY_THREAD_CURSOR_UTC: &str = "eyJsYXN0X21lc3NhZ2VfYXQiOiIyMDI2LTEyLTAxVDEwOjAwOjAwLjEyMzQ1NloiLCJpZCI6IjAxOTNhOGIwLTVmMWUtN2MyYS05ZDNiLTRlNWY2MDcxODI5MyJ9";
const RUBY_THREAD_CURSOR_ZERO_OFFSET: &str = "eyJsYXN0X21lc3NhZ2VfYXQiOiIyMDI2LTEyLTAxVDEwOjAwOjAwLjEyMzQ1NiswMDowMCIsImlkIjoiMDE5M2E4YjAtNWYxZS03YzJhLTlkM2ItNGU1ZjYwNzE4MjkzIn0";
const RUBY_THREAD_CURSOR_JST: &str = "eyJsYXN0X21lc3NhZ2VfYXQiOiIyMDI2LTEyLTAxVDE5OjAwOjAwLjEyMzQ1NiswOTowMCIsImlkIjoiMDE5M2E4YjAtNWYxZS03YzJhLTlkM2ItNGU1ZjYwNzE4MjkzIn0";
// The same encoder for a thread without a message and id 0193a8b0-5f1e-7c2a-9d3b-4e5f60718300.
const RUBY_THREAD_CURSOR_UNDATED: &str =
    "eyJsYXN0X21lc3NhZ2VfYXQiOm51bGwsImlkIjoiMDE5M2E4YjAtNWYxZS03YzJhLTlkM2ItNGU1ZjYwNzE4MzAwIn0";
const RUBY_MESSAGE_CURSOR_UTC: &str = "eyJjcmVhdGVkX2F0IjoiMjAyNi0xMi0wMVQxMDowMDowMC4xMjM0NTZaIiwiaWQiOiIwMTkzYThiMC01ZjFlLTdjMmEtOWQzYi00ZTVmNjA3MTgyOTMifQ";
const RUBY_MESSAGE_CURSOR_JST: &str = "eyJjcmVhdGVkX2F0IjoiMjAyNi0xMi0wMVQxOTowMDowMC4xMjM0NTYrMDk6MDAiLCJpZCI6IjAxOTNhOGIwLTVmMWUtN2MyYS05ZDNiLTRlNWY2MDcxODI5MyJ9";
const ABOVE_CURSOR_ID: &str = "0193a8b0-5f1e-7c2a-9d3b-4e5f60718294";
const BELOW_CURSOR_ID: &str = "0193a8b0-5f1e-7c2a-9d3b-4e5f60718292";
const UNDATED_ABOVE_CURSOR_ID: &str = "0193a8b0-5f1e-7c2a-9d3b-4e5f60718301";
const UNDATED_BELOW_CURSOR_ID: &str = "0193a8b0-5f1e-7c2a-9d3b-4e5f60718299";

fn thread_with_id(mut row: Thread, id: &str) -> Thread {
    row.id = ThreadId::parse(id).unwrap();
    row
}

fn message_with_id(mut row: Message, id: &str) -> Message {
    row.id = MessageId::parse(id).unwrap();
    row
}

fn thread_ids(rows: &[Listed<Thread>]) -> Vec<ThreadId> {
    rows.iter().map(|row| row.item.id).collect()
}

fn thread_ids_of(rows: &[&Thread]) -> Vec<ThreadId> {
    rows.iter().map(|row| row.id).collect()
}

fn message_ids(rows: &[Listed<Message>]) -> Vec<MessageId> {
    rows.iter().map(|row| row.item.id).collect()
}

fn message_ids_of(rows: &[&Message]) -> Vec<MessageId> {
    rows.iter().map(|row| row.id).collect()
}

fn content(value: &str) -> MessageContent {
    MessageContent::parse(value).unwrap()
}

async fn store_threads(cleanup: &Cleanup, pool: &PgPool, rows: &[&Thread]) {
    for row in rows {
        cleanup.insert_thread(pool, row).await;
    }
}

async fn store_messages(cleanup: &Cleanup, pool: &PgPool, rows: &[&Message]) {
    for row in rows {
        cleanup.insert_message(pool, row).await;
    }
}

async fn read_state(
    pool: &PgPool,
    thread: ThreadId,
    profile: ProfileId,
) -> Vec<(Option<Uuid>, DateTime<Utc>)> {
    sqlx::query_as(
        "SELECT last_read_message_id, updated_at FROM messaging.read_states \
         WHERE thread_id = $1 AND profile_id = $2",
    )
    .bind(thread.as_uuid())
    .bind(profile.as_uuid())
    .fetch_all(pool)
    .await
    .unwrap()
}

#[tokio::test]
async fn upsert_thread_creates_one_thread_per_pair_and_returns_the_stored_row() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let repository = PgMessagingRepository::new(pool.clone());
    let (first, second, third) = (profile(&cleanup), profile(&cleanup), profile(&cleanup));
    let pair = ThreadPair::new(first, second);
    let now = at("2026-12-01T10:00:00.123456789Z");

    let created = repository.upsert_thread(pair, now).await.unwrap();

    assert_eq!(created.profile_a, Some(pair.profile_a()));
    assert_eq!(created.profile_b, Some(pair.profile_b()));
    assert_eq!(created.last_message_at, None);
    assert_eq!(created.created_at, at("2026-12-01T10:00:00.123456Z"));
    let again = repository
        .upsert_thread(ThreadPair::new(second, first), now + Duration::hours(1))
        .await
        .unwrap();
    assert_eq!(again, created);
    let other = repository
        .upsert_thread(ThreadPair::new(first, third), now)
        .await
        .unwrap();
    assert_ne!(other.id, created.id);
    let stored: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM messaging.threads WHERE profile_a = ANY($1) OR profile_b = ANY($1)",
    )
    .bind(vec![first.as_uuid(), second.as_uuid(), third.as_uuid()])
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(stored, 2);
}

#[tokio::test]
async fn upsert_thread_returns_the_last_message_time_of_an_existing_thread() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let repository = PgMessagingRepository::new(pool.clone());
    let (first, second) = (profile(&cleanup), profile(&cleanup));
    let pair = ThreadPair::new(first, second);
    let now = at("2026-12-01T10:00:00Z");
    let created = repository.upsert_thread(pair, now).await.unwrap();
    repository
        .insert_message(
            created.id,
            first,
            &content("hello"),
            now + Duration::minutes(1),
        )
        .await
        .unwrap();

    let again = repository.upsert_thread(pair, now).await.unwrap();

    assert_eq!(again.id, created.id);
    assert_eq!(again.last_message_at, Some(now + Duration::minutes(1)));
}

#[tokio::test]
async fn find_thread_returns_the_stored_row_with_its_missing_participants() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let repository = PgMessagingRepository::new(pool.clone());
    let (first, second) = (profile(&cleanup), profile(&cleanup));
    let instant = at("2026-12-01T10:00:00.123456Z");
    let full = thread(first, second, Some(instant), instant - Duration::days(1));
    let purged = orphaned_thread(first, true, None, instant);
    store_threads(&cleanup, &pool, &[&full, &purged]).await;

    assert_eq!(repository.find_thread(full.id).await.unwrap(), Some(full));
    assert_eq!(
        repository.find_thread(purged.id).await.unwrap(),
        Some(purged)
    );
    assert_eq!(
        repository.find_thread(ThreadId::generate()).await.unwrap(),
        None
    );
}

#[tokio::test]
async fn insert_message_stores_the_message_and_moves_the_thread_last_message_time() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let repository = PgMessagingRepository::new(pool.clone());
    let (sender, recipient) = (profile(&cleanup), profile(&cleanup));
    let instant = at("2026-12-01T10:00:00Z");
    let existing = thread(sender, recipient, Some(instant), instant);
    store_threads(&cleanup, &pool, &[&existing]).await;
    let now = at("2026-12-01T10:05:00.123456789Z");

    let stored = repository
        .insert_message(existing.id, sender, &content("  hello \n"), now)
        .await
        .unwrap();

    assert_eq!(stored.thread_id, existing.id);
    assert_eq!(stored.sender, Some(sender));
    assert_eq!(stored.content, "  hello \n");
    assert_eq!(stored.created_at, at("2026-12-01T10:05:00.123456Z"));
    assert_eq!(
        repository.last_message(existing.id).await.unwrap(),
        Some(stored.clone())
    );
    let moved = repository.find_thread(existing.id).await.unwrap().unwrap();
    assert_eq!(moved.last_message_at, Some(stored.created_at));
}

#[tokio::test]
async fn last_message_returns_the_newest_with_the_larger_id_winning_a_tie() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let repository = PgMessagingRepository::new(pool.clone());
    let (first, second) = (profile(&cleanup), profile(&cleanup));
    let instant = at("2026-12-01T10:00:00.123456Z");
    let conversation = thread(first, second, Some(instant), instant);
    let oldest = message(conversation.id, Some(first), instant - Duration::seconds(1));
    let ties = [
        message(conversation.id, Some(second), instant),
        message(conversation.id, Some(first), instant),
    ];
    let larger_id = ties
        .iter()
        .max_by_key(|row| row.id.as_uuid())
        .unwrap()
        .clone();
    let elsewhere = message(
        ThreadId::generate(),
        Some(first),
        instant + Duration::hours(1),
    );
    store_threads(&cleanup, &pool, &[&conversation]).await;
    store_messages(&cleanup, &pool, &[&oldest, &ties[0], &elsewhere, &ties[1]]).await;

    assert_eq!(
        repository.last_message(conversation.id).await.unwrap(),
        Some(larger_id)
    );
    assert_eq!(
        repository.last_message(ThreadId::generate()).await.unwrap(),
        None
    );
}

#[tokio::test]
async fn unread_count_counts_the_other_sides_messages_after_the_last_read_message() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let repository = PgMessagingRepository::new(pool.clone());
    let (viewer, other) = (profile(&cleanup), profile(&cleanup));
    let instant = at("2026-12-01T10:00:00Z");
    let second = Duration::seconds(1);
    let conversation = thread(viewer, other, Some(instant), instant);
    let read = message(conversation.id, Some(other), instant);
    let same_time_as_read = message(conversation.id, Some(other), instant);
    let before = message(conversation.id, Some(other), instant - second);
    let after = message(conversation.id, Some(other), instant + second);
    let own = message(conversation.id, Some(viewer), instant + second * 2);
    let purged_sender = message(conversation.id, None, instant + second * 3);
    store_threads(&cleanup, &pool, &[&conversation]).await;
    store_messages(
        &cleanup,
        &pool,
        &[
            &read,
            &same_time_as_read,
            &before,
            &after,
            &own,
            &purged_sender,
        ],
    )
    .await;

    assert_eq!(
        repository
            .unread_count(conversation.id, viewer)
            .await
            .unwrap(),
        4
    );
    assert_eq!(
        repository
            .unread_count(conversation.id, other)
            .await
            .unwrap(),
        1
    );

    cleanup
        .insert_read_state(&pool, conversation.id, viewer, Some(read.id), instant)
        .await;

    assert_eq!(
        repository
            .unread_count(conversation.id, viewer)
            .await
            .unwrap(),
        1
    );
}

#[tokio::test]
async fn unread_count_counts_everything_when_the_last_read_is_empty_or_unknown() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let repository = PgMessagingRepository::new(pool.clone());
    let (viewer, other, third) = (profile(&cleanup), profile(&cleanup), profile(&cleanup));
    let instant = at("2026-12-01T10:00:00Z");
    let conversation = thread(viewer, other, Some(instant), instant);
    let incoming = [
        message(conversation.id, Some(other), instant),
        message(conversation.id, Some(other), instant + Duration::seconds(1)),
    ];
    store_threads(&cleanup, &pool, &[&conversation]).await;
    store_messages(&cleanup, &pool, &[&incoming[0], &incoming[1]]).await;
    cleanup
        .insert_read_state(&pool, conversation.id, viewer, None, instant)
        .await;
    cleanup
        .insert_read_state(&pool, conversation.id, third, Some(incoming[1].id), instant)
        .await;

    assert_eq!(
        repository
            .unread_count(conversation.id, viewer)
            .await
            .unwrap(),
        2
    );

    sqlx::query(
        "UPDATE messaging.read_states SET last_read_message_id = $3 \
         WHERE thread_id = $1 AND profile_id = $2",
    )
    .bind(conversation.id.as_uuid())
    .bind(viewer.as_uuid())
    .bind(Uuid::now_v7())
    .execute(&pool)
    .await
    .unwrap();

    assert_eq!(
        repository
            .unread_count(conversation.id, viewer)
            .await
            .unwrap(),
        2
    );
    assert_eq!(
        repository
            .unread_count(ThreadId::generate(), viewer)
            .await
            .unwrap(),
        0
    );
}

#[tokio::test]
async fn list_threads_orders_by_last_message_and_ends_with_threads_without_one() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let repository = PgMessagingRepository::new(pool.clone());
    let viewer = profile(&cleanup);
    let created = at("2026-11-01T00:00:00Z");
    let instant = at("2026-12-01T10:00:00.123456Z");
    let second = Duration::seconds(1);
    let oldest = thread(viewer, profile(&cleanup), Some(instant - second), created);
    let newest = thread(profile(&cleanup), viewer, Some(instant + second), created);
    let mut undated = [
        thread(viewer, profile(&cleanup), None, created),
        thread(viewer, profile(&cleanup), None, created),
    ];
    undated.sort_by_key(|row| std::cmp::Reverse(row.id.as_uuid()));
    let [undated_above, undated_below] = undated;
    let someone_elses = thread(
        profile(&cleanup),
        profile(&cleanup),
        Some(instant + second * 2),
        created,
    );
    store_threads(
        &cleanup,
        &pool,
        &[
            &undated_below,
            &oldest,
            &someone_elses,
            &newest,
            &undated_above,
        ],
    )
    .await;

    let all = repository.list_threads(viewer, None, 10).await.unwrap();

    assert_eq!(
        thread_ids(&all),
        thread_ids_of(&[&newest, &oldest, &undated_above, &undated_below])
    );
    assert_eq!(all[0].item, newest);
    assert_eq!(
        repository
            .list_threads(viewer, None, 2)
            .await
            .unwrap()
            .len(),
        2
    );
}

#[tokio::test]
async fn list_threads_includes_threads_whose_other_participant_is_gone() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let repository = PgMessagingRepository::new(pool.clone());
    let viewer = profile(&cleanup);
    let instant = at("2026-12-01T10:00:00Z");
    let gone_a = orphaned_thread(viewer, false, Some(instant), instant);
    let gone_b = orphaned_thread(viewer, true, Some(instant - Duration::seconds(1)), instant);
    store_threads(&cleanup, &pool, &[&gone_a, &gone_b]).await;

    let listed = repository.list_threads(viewer, None, 10).await.unwrap();

    assert_eq!(listed.len(), 2);
    assert_eq!(listed[0].item, gone_a);
    assert_eq!(listed[1].item, gone_b);
}

#[tokio::test]
async fn list_threads_reads_ruby_cursors() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let repository = PgMessagingRepository::new(pool.clone());
    let viewer = profile(&cleanup);
    let created = at("2026-11-01T00:00:00Z");
    let instant = at("2026-12-01T10:00:00.123456Z");
    let second = Duration::seconds(1);
    let newest = thread(viewer, profile(&cleanup), Some(instant + second), created);
    let same_time_above = thread_with_id(
        thread(viewer, profile(&cleanup), Some(instant), created),
        ABOVE_CURSOR_ID,
    );
    let same_time_below = thread_with_id(
        thread(viewer, profile(&cleanup), Some(instant), created),
        BELOW_CURSOR_ID,
    );
    let oldest = thread(viewer, profile(&cleanup), Some(instant - second), created);
    let undated_above = thread_with_id(
        thread(viewer, profile(&cleanup), None, created),
        UNDATED_ABOVE_CURSOR_ID,
    );
    let undated_below = thread_with_id(
        thread(viewer, profile(&cleanup), None, created),
        UNDATED_BELOW_CURSOR_ID,
    );
    store_threads(
        &cleanup,
        &pool,
        &[
            &oldest,
            &undated_below,
            &same_time_below,
            &newest,
            &undated_above,
            &same_time_above,
        ],
    )
    .await;

    for ruby in [
        RUBY_THREAD_CURSOR_UTC,
        RUBY_THREAD_CURSOR_ZERO_OFFSET,
        RUBY_THREAD_CURSOR_JST,
    ] {
        let cursor = Cursor::new(ruby.to_string());
        let rows = repository
            .list_threads(viewer, Some(&cursor), 10)
            .await
            .unwrap();
        assert_eq!(
            thread_ids(&rows),
            thread_ids_of(&[&same_time_below, &oldest, &undated_above, &undated_below]),
            "{ruby}"
        );
    }
    let undated = Cursor::new(RUBY_THREAD_CURSOR_UNDATED.to_string());
    let rows = repository
        .list_threads(viewer, Some(&undated), 10)
        .await
        .unwrap();
    assert_eq!(thread_ids(&rows), thread_ids_of(&[&undated_below]));
    // Ruby reads a cursor without the time key as one among the threads without a message.
    let without_time = encode(r#"{"id":"0193a8b0-5f1e-7c2a-9d3b-4e5f60718300"}"#);
    let rows = repository
        .list_threads(viewer, Some(&without_time), 10)
        .await
        .unwrap();
    assert_eq!(thread_ids(&rows), thread_ids_of(&[&undated_below]));
}

#[tokio::test]
async fn list_threads_encodes_the_cursor_the_way_ruby_does() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let repository = PgMessagingRepository::new(pool.clone());
    let viewer = profile(&cleanup);
    let created = at("2026-11-01T00:00:00Z");
    let instant = at("2026-12-01T10:00:00.123456Z");
    let newest = thread(viewer, profile(&cleanup), Some(instant), created);
    let oldest = thread(
        viewer,
        profile(&cleanup),
        Some(instant - Duration::seconds(1)),
        created,
    );
    let undated = thread(viewer, profile(&cleanup), None, created);
    store_threads(&cleanup, &pool, &[&oldest, &undated, &newest]).await;

    let first = repository.list_threads(viewer, None, 1).await.unwrap();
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
            r#"{{"last_message_at":"2026-12-01T10:00:00.123456Z","id":"{}"}}"#,
            newest.id
        )
    );
    let rest = repository
        .list_threads(viewer, Some(cursor), 10)
        .await
        .unwrap();
    assert_eq!(thread_ids(&rest), thread_ids_of(&[&oldest, &undated]));

    let through_dated = repository.list_threads(viewer, None, 2).await.unwrap();
    let undated_page = repository
        .list_threads(viewer, Some(&through_dated[1].cursor), 10)
        .await
        .unwrap();
    assert_eq!(thread_ids(&undated_page), thread_ids_of(&[&undated]));
    assert_eq!(
        decode(&undated_page[0].cursor),
        format!(r#"{{"last_message_at":null,"id":"{}"}}"#, undated.id)
    );
    let past_undated = repository
        .list_threads(viewer, Some(&undated_page[0].cursor), 10)
        .await
        .unwrap();
    assert!(past_undated.is_empty());
}

#[tokio::test]
async fn list_threads_reads_an_unreadable_cursor_as_the_first_page() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let repository = PgMessagingRepository::new(pool.clone());
    let viewer = profile(&cleanup);
    let created = at("2026-11-01T00:00:00Z");
    let instant = at("2026-12-01T10:00:00.123456Z");
    let rows = [
        thread(viewer, profile(&cleanup), Some(instant), created),
        thread(
            viewer,
            profile(&cleanup),
            Some(instant - Duration::seconds(1)),
            created,
        ),
        thread(viewer, profile(&cleanup), None, created),
    ];
    store_threads(&cleanup, &pool, &[&rows[0], &rows[1], &rows[2]]).await;
    let expected = thread_ids_of(&[&rows[0], &rows[1], &rows[2]]);

    for broken in [
        Cursor::new("!!!".to_string()),
        Cursor::new(String::new()),
        encode("not json"),
        encode("[]"),
        encode(r#"{"last_message_at":"2026-12-01T10:00:00.123456Z"}"#),
        encode(r#"{"last_message_at":"yesterday","id":"0193a8b0-5f1e-7c2a-9d3b-4e5f60718293"}"#),
        encode(r#"{"last_message_at":1,"id":"0193a8b0-5f1e-7c2a-9d3b-4e5f60718293"}"#),
        encode(r#"{"last_message_at":"2026-12-01T10:00:00.123456Z","id":"not-a-uuid"}"#),
        encode(
            r#"{"last_message_at":"2026-12-01T10:00:00.123456Z","id":"0193a8b05f1e7c2a9d3b4e5f60718293"}"#,
        ),
        encode(r#"{"last_message_at":null,"id":2}"#),
    ] {
        let listed = repository
            .list_threads(viewer, Some(&broken), 10)
            .await
            .unwrap();
        assert_eq!(thread_ids(&listed), expected, "{broken:?}");
    }
}

#[tokio::test]
async fn list_messages_orders_newest_first_and_reads_ruby_cursors() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let repository = PgMessagingRepository::new(pool.clone());
    let (first, second) = (profile(&cleanup), profile(&cleanup));
    let instant = at("2026-12-01T10:00:00.123456Z");
    let step = Duration::seconds(1);
    let conversation = thread(first, second, Some(instant + step), instant);
    let newest = message(conversation.id, Some(first), instant + step);
    let same_time_above = message_with_id(
        message(conversation.id, Some(second), instant),
        ABOVE_CURSOR_ID,
    );
    let same_time_below = message_with_id(message(conversation.id, None, instant), BELOW_CURSOR_ID);
    let oldest = message(conversation.id, Some(first), instant - step);
    let elsewhere = message(ThreadId::generate(), Some(first), instant + step * 2);
    store_threads(&cleanup, &pool, &[&conversation]).await;
    store_messages(
        &cleanup,
        &pool,
        &[
            &oldest,
            &elsewhere,
            &same_time_below,
            &newest,
            &same_time_above,
        ],
    )
    .await;

    let all = repository
        .list_messages(conversation.id, None, 10)
        .await
        .unwrap();
    assert_eq!(
        message_ids(&all),
        message_ids_of(&[&newest, &same_time_above, &same_time_below, &oldest])
    );
    assert_eq!(all[2].item, same_time_below);
    for ruby in [RUBY_MESSAGE_CURSOR_UTC, RUBY_MESSAGE_CURSOR_JST] {
        let cursor = Cursor::new(ruby.to_string());
        let rows = repository
            .list_messages(conversation.id, Some(&cursor), 10)
            .await
            .unwrap();
        assert_eq!(
            message_ids(&rows),
            message_ids_of(&[&same_time_below, &oldest]),
            "{ruby}"
        );
    }

    let first_page = repository
        .list_messages(conversation.id, None, 1)
        .await
        .unwrap();
    let cursor = &first_page[0].cursor;
    assert_eq!(
        decode(cursor),
        format!(
            r#"{{"created_at":"2026-12-01T10:00:01.123456Z","id":"{}"}}"#,
            newest.id
        )
    );
    let rest = repository
        .list_messages(conversation.id, Some(cursor), 10)
        .await
        .unwrap();
    assert_eq!(
        message_ids(&rest),
        message_ids_of(&[&same_time_above, &same_time_below, &oldest])
    );
    assert_eq!(
        repository
            .list_messages(conversation.id, None, 2)
            .await
            .unwrap()
            .len(),
        2
    );
}

#[tokio::test]
async fn list_messages_reads_an_unreadable_cursor_as_the_first_page() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let repository = PgMessagingRepository::new(pool.clone());
    let (first, second) = (profile(&cleanup), profile(&cleanup));
    let instant = at("2026-12-01T10:00:00.123456Z");
    let conversation = thread(first, second, Some(instant), instant);
    let rows = [
        message(conversation.id, Some(first), instant),
        message(
            conversation.id,
            Some(second),
            instant - Duration::seconds(1),
        ),
    ];
    store_threads(&cleanup, &pool, &[&conversation]).await;
    store_messages(&cleanup, &pool, &[&rows[0], &rows[1]]).await;
    let expected = message_ids_of(&[&rows[0], &rows[1]]);

    for broken in [
        Cursor::new("!!!".to_string()),
        Cursor::new(String::new()),
        encode("not json"),
        encode("[]"),
        encode(r#"{"id":"0193a8b0-5f1e-7c2a-9d3b-4e5f60718293"}"#),
        encode(r#"{"created_at":"2026-12-01T10:00:00.123456Z"}"#),
        encode(r#"{"created_at":"yesterday","id":"0193a8b0-5f1e-7c2a-9d3b-4e5f60718293"}"#),
        encode(r#"{"created_at":"2026-12-01T10:00:00.123456Z","id":"not-a-uuid"}"#),
        encode(r#"{"created_at":1,"id":2}"#),
    ] {
        let listed = repository
            .list_messages(conversation.id, Some(&broken), 10)
            .await
            .unwrap();
        assert_eq!(message_ids(&listed), expected, "{broken:?}");
    }
}

#[tokio::test]
async fn message_in_thread_is_true_only_for_a_message_of_that_thread() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let repository = PgMessagingRepository::new(pool.clone());
    let (first, second, third) = (profile(&cleanup), profile(&cleanup), profile(&cleanup));
    let instant = at("2026-12-01T10:00:00Z");
    let conversation = thread(first, second, Some(instant), instant);
    let elsewhere = thread(first, third, Some(instant), instant);
    let inside = message(conversation.id, Some(first), instant);
    let outside = message(elsewhere.id, Some(first), instant);
    store_threads(&cleanup, &pool, &[&conversation, &elsewhere]).await;
    store_messages(&cleanup, &pool, &[&inside, &outside]).await;

    assert!(
        repository
            .message_in_thread(conversation.id, inside.id)
            .await
            .unwrap()
    );
    assert!(
        !repository
            .message_in_thread(conversation.id, outside.id)
            .await
            .unwrap()
    );
    assert!(
        !repository
            .message_in_thread(conversation.id, MessageId::generate())
            .await
            .unwrap()
    );
}

#[tokio::test]
async fn upsert_read_state_keeps_one_row_and_overwrites_the_last_read_message() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let repository = PgMessagingRepository::new(pool.clone());
    let (viewer, other) = (profile(&cleanup), profile(&cleanup));
    let instant = at("2026-12-01T10:00:00Z");
    let conversation = thread(viewer, other, Some(instant), instant);
    let read = message(conversation.id, Some(other), instant);
    store_threads(&cleanup, &pool, &[&conversation]).await;
    store_messages(&cleanup, &pool, &[&read]).await;

    repository
        .upsert_read_state(conversation.id, viewer, Some(read.id), instant)
        .await
        .unwrap();
    assert_eq!(
        read_state(&pool, conversation.id, viewer).await,
        vec![(Some(read.id.as_uuid()), instant)]
    );

    let later = instant + Duration::minutes(5);
    repository
        .upsert_read_state(conversation.id, viewer, None, later)
        .await
        .unwrap();
    assert_eq!(
        read_state(&pool, conversation.id, viewer).await,
        vec![(None, later)]
    );
    assert!(read_state(&pool, conversation.id, other).await.is_empty());
}

#[tokio::test]
async fn counterpart_ids_lists_the_other_participant_of_each_thread_and_skips_missing_ones() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let repository = PgMessagingRepository::new(pool.clone());
    let viewer = profile(&cleanup);
    let (first, second) = (profile(&cleanup), profile(&cleanup));
    let instant = at("2026-12-01T10:00:00Z");
    let gone_b = orphaned_thread(viewer, true, None, instant);
    let gone_a = orphaned_thread(viewer, false, None, instant);
    store_threads(
        &cleanup,
        &pool,
        &[
            &thread(viewer, first, None, instant),
            &thread(second, viewer, None, instant),
            &thread(first, second, None, instant),
            &gone_b,
            &gone_a,
        ],
    )
    .await;

    let mut counterparts = repository.counterpart_ids(viewer).await.unwrap();
    counterparts.sort_by_key(ProfileId::as_uuid);

    let mut expected = vec![first, second];
    expected.sort_by_key(ProfileId::as_uuid);
    assert_eq!(counterparts, expected);
    assert!(
        repository
            .counterpart_ids(profile(&cleanup))
            .await
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn total_unread_count_sums_the_listed_senders_across_threads() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let repository = PgMessagingRepository::new(pool.clone());
    let viewer = profile(&cleanup);
    let (first, second, unlisted) = (profile(&cleanup), profile(&cleanup), profile(&cleanup));
    let instant = at("2026-12-01T10:00:00Z");
    let step = Duration::seconds(1);
    let with_first = thread(viewer, first, Some(instant), instant);
    let with_second = thread(second, viewer, Some(instant), instant);
    let with_unlisted = thread(viewer, unlisted, Some(instant), instant);
    let someone_elses = thread(first, second, Some(instant), instant);
    let first_read = message(with_first.id, Some(first), instant);
    let first_unread = message(with_first.id, Some(first), instant + step);
    let second_unread = message(with_second.id, Some(second), instant);
    let viewers_own = message(with_second.id, Some(viewer), instant + step);
    let from_unlisted = message(with_unlisted.id, Some(unlisted), instant);
    let purged_sender = message(with_first.id, None, instant + step * 2);
    let in_someone_elses = message(someone_elses.id, Some(first), instant);
    store_threads(
        &cleanup,
        &pool,
        &[&with_first, &with_second, &with_unlisted, &someone_elses],
    )
    .await;
    store_messages(
        &cleanup,
        &pool,
        &[
            &first_read,
            &first_unread,
            &second_unread,
            &viewers_own,
            &from_unlisted,
            &purged_sender,
            &in_someone_elses,
        ],
    )
    .await;

    let count = |senders: Vec<ProfileId>| {
        let repository = &repository;
        async move {
            repository
                .total_unread_count(viewer, &senders)
                .await
                .unwrap()
        }
    };

    assert_eq!(count(vec![first, second]).await, 3);
    assert_eq!(count(vec![first]).await, 2);
    assert_eq!(count(vec![first, second, viewer]).await, 3);
    assert_eq!(count(vec![]).await, 0);

    cleanup
        .insert_read_state(&pool, with_first.id, viewer, Some(first_read.id), instant)
        .await;

    assert_eq!(count(vec![first, second]).await, 2);
}
