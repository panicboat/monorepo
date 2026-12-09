use application::footprints::ports::{FootprintsRepository, Visit};
use application::shared::{Cursor, Listed};
use chrono::Duration;
use domain::footprints::values::VisitId;
use domain::profile::values::ProfileId;
use infrastructure::postgres::footprints::PgFootprintsRepository;
use sqlx::PgPool;
use testing::shared::postgres::{Cleanup, pool};
use uuid::Uuid;

use super::support::{at, decode, encode, profile, visit};

// Each string is Ruby's `encode_cursor` output for id 0193a8b0-5f1e-7c2a-9d3b-4e5f60718293 at 2026-12-01T10:00:00.123456.
const RUBY_CURSOR_UTC: &str = "eyJjcmVhdGVkX2F0IjoiMjAyNi0xMi0wMVQxMDowMDowMC4xMjM0NTZaIiwiaWQiOiIwMTkzYThiMC01ZjFlLTdjMmEtOWQzYi00ZTVmNjA3MTgyOTMifQ";
const RUBY_CURSOR_ZERO_OFFSET: &str = "eyJjcmVhdGVkX2F0IjoiMjAyNi0xMi0wMVQxMDowMDowMC4xMjM0NTYrMDA6MDAiLCJpZCI6IjAxOTNhOGIwLTVmMWUtN2MyYS05ZDNiLTRlNWY2MDcxODI5MyJ9";
const RUBY_CURSOR_JST: &str = "eyJjcmVhdGVkX2F0IjoiMjAyNi0xMi0wMVQxOTowMDowMC4xMjM0NTYrMDk6MDAiLCJpZCI6IjAxOTNhOGIwLTVmMWUtN2MyYS05ZDNiLTRlNWY2MDcxODI5MyJ9";
const ABOVE_CURSOR_ID: &str = "0193a8b0-5f1e-7c2a-9d3b-4e5f60718294";
const BELOW_CURSOR_ID: &str = "0193a8b0-5f1e-7c2a-9d3b-4e5f60718292";

fn visit_with_id(mut row: Visit, id: &str) -> Visit {
    row.id = VisitId::parse(id).unwrap();
    row
}

fn visit_ids(rows: &[Listed<Visit>]) -> Vec<VisitId> {
    rows.iter().map(|row| row.item.id).collect()
}

fn visit_ids_of(rows: &[&Visit]) -> Vec<VisitId> {
    rows.iter().map(|row| row.id).collect()
}

async fn store_visits(cleanup: &Cleanup, pool: &PgPool, rows: &[&Visit]) {
    for row in rows {
        cleanup.insert_visit(pool, row).await;
    }
}

async fn read_state_count(pool: &PgPool, profile: ProfileId) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM footprints.read_states WHERE profile_id = $1")
        .bind(profile.as_uuid())
        .fetch_one(pool)
        .await
        .unwrap()
}

fn sorted(mut ids: Vec<ProfileId>) -> Vec<ProfileId> {
    ids.sort_by_key(|id| id.as_uuid());
    ids
}

#[tokio::test]
async fn upsert_visit_counts_revisits_on_one_row() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let repository = PgFootprintsRepository::new(pool.clone());
    let (visitor, visited, other_visitor) =
        (profile(&cleanup), profile(&cleanup), profile(&cleanup));
    let first_at = at("2026-12-01T10:00:00.123456789Z");
    let second_at = first_at + Duration::minutes(5);

    repository
        .upsert_visit(visitor, visited, first_at)
        .await
        .unwrap();
    let once = repository
        .list_for_visited(visited, None, 10, &[])
        .await
        .unwrap();

    assert_eq!(once.len(), 1);
    assert_eq!(once[0].item.visitor, visitor);
    assert_eq!(once[0].item.visited, visited);
    assert_eq!(once[0].item.visit_count, 1);
    assert_eq!(
        once[0].item.last_visited_at,
        at("2026-12-01T10:00:00.123456Z")
    );

    repository
        .upsert_visit(visitor, visited, second_at)
        .await
        .unwrap();
    let twice = repository
        .list_for_visited(visited, None, 10, &[])
        .await
        .unwrap();

    assert_eq!(twice.len(), 1);
    assert_eq!(twice[0].item.id, once[0].item.id);
    assert_eq!(twice[0].item.visit_count, 2);
    assert_eq!(
        twice[0].item.last_visited_at,
        at("2026-12-01T10:05:00.123456Z")
    );

    repository
        .upsert_visit(other_visitor, visited, first_at)
        .await
        .unwrap();
    repository
        .upsert_visit(visited, visitor, first_at)
        .await
        .unwrap();
    let rows: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM footprints.visits \
         WHERE visitor_profile_id = ANY($1) AND visited_profile_id = ANY($1)",
    )
    .bind(vec![
        visitor.as_uuid(),
        visited.as_uuid(),
        other_visitor.as_uuid(),
    ])
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(rows, 3);
}

#[tokio::test]
async fn list_for_visited_orders_by_last_visit_and_excludes_visitors() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let repository = PgFootprintsRepository::new(pool.clone());
    let visited = profile(&cleanup);
    let (newest_visitor, tied_visitor, tied_other_visitor, hidden_visitor, oldest_visitor) = (
        profile(&cleanup),
        profile(&cleanup),
        profile(&cleanup),
        profile(&cleanup),
        profile(&cleanup),
    );
    let instant = at("2026-12-01T10:00:00.123456Z");
    let second = Duration::seconds(1);
    let newest = visit(newest_visitor, visited, instant + second * 2, 3);
    let mut ties = [
        visit(tied_visitor, visited, instant, 1),
        visit(tied_other_visitor, visited, instant, 2),
    ];
    ties.sort_by_key(|row| std::cmp::Reverse(row.id.as_uuid()));
    let [tied_above, tied_below] = ties;
    let hidden = visit(hidden_visitor, visited, instant + second, 1);
    let oldest = visit(oldest_visitor, visited, instant - second, 5);
    let someone_elses = visit(newest_visitor, profile(&cleanup), instant + second * 3, 1);
    let own_outgoing = visit(visited, newest_visitor, instant + second * 4, 1);
    store_visits(
        &cleanup,
        &pool,
        &[
            &tied_below,
            &oldest,
            &someone_elses,
            &newest,
            &own_outgoing,
            &tied_above,
            &hidden,
        ],
    )
    .await;

    let all = repository
        .list_for_visited(visited, None, 10, &[])
        .await
        .unwrap();

    assert_eq!(
        visit_ids(&all),
        visit_ids_of(&[&newest, &hidden, &tied_above, &tied_below, &oldest])
    );
    assert_eq!(all[0].item, newest);
    assert_eq!(all[4].item, oldest);
    let without_hidden = repository
        .list_for_visited(
            visited,
            None,
            10,
            &[hidden_visitor, ProfileId::new(Uuid::now_v7())],
        )
        .await
        .unwrap();
    assert_eq!(
        visit_ids(&without_hidden),
        visit_ids_of(&[&newest, &tied_above, &tied_below, &oldest])
    );
    let first_two = repository
        .list_for_visited(visited, None, 2, &[])
        .await
        .unwrap();
    assert_eq!(visit_ids(&first_two), visit_ids_of(&[&newest, &hidden]));
}

#[tokio::test]
async fn list_for_visited_reads_ruby_cursors() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let repository = PgFootprintsRepository::new(pool.clone());
    let visited = profile(&cleanup);
    let instant = at("2026-12-01T10:00:00.123456Z");
    let second = Duration::seconds(1);
    let hidden_visitor = profile(&cleanup);
    let newest = visit(profile(&cleanup), visited, instant + second, 1);
    let same_time_above = visit_with_id(
        visit(profile(&cleanup), visited, instant, 1),
        ABOVE_CURSOR_ID,
    );
    let same_time_below = visit_with_id(
        visit(profile(&cleanup), visited, instant, 1),
        BELOW_CURSOR_ID,
    );
    let hidden = visit(hidden_visitor, visited, instant - second, 1);
    let oldest = visit(profile(&cleanup), visited, instant - second * 2, 1);
    store_visits(
        &cleanup,
        &pool,
        &[
            &oldest,
            &same_time_below,
            &newest,
            &hidden,
            &same_time_above,
        ],
    )
    .await;

    for ruby in [RUBY_CURSOR_UTC, RUBY_CURSOR_ZERO_OFFSET, RUBY_CURSOR_JST] {
        let cursor = Cursor::new(ruby.to_string());
        let rows = repository
            .list_for_visited(visited, Some(&cursor), 10, &[])
            .await
            .unwrap();
        assert_eq!(
            visit_ids(&rows),
            visit_ids_of(&[&same_time_below, &hidden, &oldest]),
            "{ruby}"
        );
        let visible = repository
            .list_for_visited(visited, Some(&cursor), 10, &[hidden_visitor])
            .await
            .unwrap();
        assert_eq!(
            visit_ids(&visible),
            visit_ids_of(&[&same_time_below, &oldest]),
            "{ruby}"
        );
    }
}

#[tokio::test]
async fn list_for_visited_encodes_the_cursor_the_way_ruby_does() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let repository = PgFootprintsRepository::new(pool.clone());
    let visited = profile(&cleanup);
    let instant = at("2026-12-01T10:00:00.123456Z");
    let second = Duration::seconds(1);
    let newest = visit(profile(&cleanup), visited, instant + second, 1);
    let middle = visit(profile(&cleanup), visited, instant, 1);
    let oldest = visit(profile(&cleanup), visited, instant - second, 1);
    store_visits(&cleanup, &pool, &[&oldest, &newest, &middle]).await;

    let first = repository
        .list_for_visited(visited, None, 1, &[])
        .await
        .unwrap();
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
    let rest = repository
        .list_for_visited(visited, Some(cursor), 10, &[])
        .await
        .unwrap();
    assert_eq!(visit_ids(&rest), visit_ids_of(&[&middle, &oldest]));
}

#[tokio::test]
async fn list_for_visited_reads_an_unreadable_cursor_as_the_first_page() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let repository = PgFootprintsRepository::new(pool.clone());
    let visited = profile(&cleanup);
    let instant = at("2026-12-01T10:00:00.123456Z");
    let rows = [
        visit(profile(&cleanup), visited, instant, 1),
        visit(
            profile(&cleanup),
            visited,
            instant - Duration::seconds(1),
            1,
        ),
    ];
    store_visits(&cleanup, &pool, &[&rows[0], &rows[1]]).await;
    let expected = visit_ids_of(&[&rows[0], &rows[1]]);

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
            .list_for_visited(visited, Some(&broken), 10, &[])
            .await
            .unwrap();
        assert_eq!(visit_ids(&listed), expected, "{broken:?}");
    }
}

#[tokio::test]
async fn unread_visitor_ids_uses_the_read_state() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let repository = PgFootprintsRepository::new(pool.clone());
    let viewer = profile(&cleanup);
    let (early, exact, late) = (profile(&cleanup), profile(&cleanup), profile(&cleanup));
    let instant = at("2026-12-01T10:00:00.123456Z");
    let second = Duration::seconds(1);
    let incoming = [
        visit(early, viewer, instant - second, 1),
        visit(exact, viewer, instant, 4),
        visit(late, viewer, instant + second, 1),
    ];
    let elsewhere = visit(early, profile(&cleanup), instant + second * 2, 1);
    let outgoing = visit(viewer, early, instant + second * 3, 1);
    store_visits(
        &cleanup,
        &pool,
        &[
            &incoming[0],
            &incoming[1],
            &incoming[2],
            &elsewhere,
            &outgoing,
        ],
    )
    .await;

    assert_eq!(
        sorted(repository.unread_visitor_ids(viewer).await.unwrap()),
        sorted(vec![early, exact, late])
    );

    cleanup
        .insert_footprint_read_state(&pool, viewer, instant)
        .await;

    assert_eq!(
        repository.unread_visitor_ids(viewer).await.unwrap(),
        vec![late]
    );

    repository
        .mark_read(viewer, instant + second * 10)
        .await
        .unwrap();

    assert!(
        repository
            .unread_visitor_ids(viewer)
            .await
            .unwrap()
            .is_empty()
    );
    assert!(
        repository
            .unread_visitor_ids(profile(&cleanup))
            .await
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn last_read_at_returns_the_stored_time_or_none() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let repository = PgFootprintsRepository::new(pool.clone());
    let (reader, newcomer) = (profile(&cleanup), profile(&cleanup));
    let instant = at("2026-12-01T10:00:00.123456Z");
    cleanup
        .insert_footprint_read_state(&pool, reader, instant)
        .await;

    assert_eq!(
        repository.last_read_at(reader).await.unwrap(),
        Some(instant)
    );
    assert_eq!(repository.last_read_at(newcomer).await.unwrap(), None);
}

#[tokio::test]
async fn mark_read_keeps_one_row_and_moves_the_read_time() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let repository = PgFootprintsRepository::new(pool.clone());
    let (reader, other) = (profile(&cleanup), profile(&cleanup));
    let now = at("2026-12-01T10:00:00.123456789Z");

    repository.mark_read(reader, now).await.unwrap();

    assert_eq!(
        repository.last_read_at(reader).await.unwrap(),
        Some(at("2026-12-01T10:00:00.123456Z"))
    );
    let later = now + Duration::minutes(5);
    repository.mark_read(reader, later).await.unwrap();
    assert_eq!(
        repository.last_read_at(reader).await.unwrap(),
        Some(at("2026-12-01T10:05:00.123456Z"))
    );
    assert_eq!(read_state_count(&pool, reader).await, 1);
    assert_eq!(read_state_count(&pool, other).await, 0);
}
