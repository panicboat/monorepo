use application::footprints::ports::{FootprintsRepository, Visit};
use application::shared::{Cursor, Listed, PortError};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use domain::footprints::values::VisitId;
use domain::profile::values::ProfileId;
use serde::Serialize;
use sqlx::PgPool;
use uuid::Uuid;

use crate::postgres::cursor::{decode, encode, text, time, timestamp};

#[derive(sqlx::FromRow)]
struct VisitRow {
    id: Uuid,
    visitor_profile_id: Uuid,
    visited_profile_id: Uuid,
    last_visited_at: DateTime<Utc>,
    visit_count: i32,
}

struct VisitPosition {
    last_visited_at: DateTime<Utc>,
    id: Uuid,
}

// The last visit time is keyed `created_at` because Ruby's cursor parser only reads that key.
#[derive(Serialize)]
struct VisitCursorKeys {
    created_at: String,
    id: String,
}

const UPSERT_VISIT: &str = "INSERT INTO footprints.visits \
     (id, visitor_profile_id, visited_profile_id, last_visited_at, visit_count, created_at, updated_at) \
     VALUES ($1, $2, $3, $4, 1, $4, $4) \
     ON CONFLICT (visitor_profile_id, visited_profile_id) DO UPDATE SET \
     last_visited_at = EXCLUDED.last_visited_at, updated_at = EXCLUDED.updated_at, \
     visit_count = footprints.visits.visit_count + 1";

const LIST_FOR_VISITED: &str = "SELECT id, visitor_profile_id, visited_profile_id, last_visited_at, visit_count \
     FROM footprints.visits WHERE visited_profile_id = $1 \
     AND NOT (visitor_profile_id = ANY($2)) \
     AND ($3::timestamptz IS NULL OR (last_visited_at, id) < ($3, $4::uuid)) \
     ORDER BY last_visited_at DESC, id DESC LIMIT $5";

const UNREAD_VISITOR_IDS: &str = "SELECT v.visitor_profile_id FROM footprints.visits v \
     LEFT JOIN footprints.read_states rs ON rs.profile_id = v.visited_profile_id \
     WHERE v.visited_profile_id = $1 \
     AND (rs.last_read_visit_at IS NULL OR v.last_visited_at > rs.last_read_visit_at)";

const LAST_READ_AT: &str =
    "SELECT last_read_visit_at FROM footprints.read_states WHERE profile_id = $1";

const MARK_READ: &str = "INSERT INTO footprints.read_states \
     (profile_id, last_read_visit_at, created_at, updated_at) VALUES ($1, $2, $2, $2) \
     ON CONFLICT (profile_id) DO UPDATE SET \
     last_read_visit_at = EXCLUDED.last_read_visit_at, updated_at = EXCLUDED.updated_at";

impl From<VisitRow> for Visit {
    fn from(row: VisitRow) -> Visit {
        Visit {
            id: VisitId::new(row.id),
            visitor: ProfileId::new(row.visitor_profile_id),
            visited: ProfileId::new(row.visited_profile_id),
            last_visited_at: row.last_visited_at,
            visit_count: row.visit_count,
        }
    }
}

fn cursor_of(visit: &Visit) -> Cursor {
    encode(&VisitCursorKeys {
        created_at: timestamp(visit.last_visited_at),
        id: visit.id.to_string(),
    })
}

// FALLBACK: A broken cursor reads as the first page, as Ruby's does.
fn position(cursor: Option<&Cursor>) -> Option<VisitPosition> {
    let keys = decode(cursor?)?;
    Some(VisitPosition {
        last_visited_at: time(text(&keys, "created_at")?)?,
        id: VisitId::parse(text(&keys, "id")?)?.as_uuid(),
    })
}

pub struct PgFootprintsRepository {
    pool: PgPool,
}

impl PgFootprintsRepository {
    pub fn new(pool: PgPool) -> PgFootprintsRepository {
        PgFootprintsRepository { pool }
    }
}

#[async_trait]
impl FootprintsRepository for PgFootprintsRepository {
    async fn upsert_visit(
        &self,
        visitor: ProfileId,
        visited: ProfileId,
        now: DateTime<Utc>,
    ) -> Result<(), PortError> {
        sqlx::query(UPSERT_VISIT)
            .bind(VisitId::generate().as_uuid())
            .bind(visitor.as_uuid())
            .bind(visited.as_uuid())
            .bind(now)
            .execute(&self.pool)
            .await
            .map_err(PortError::new)?;
        Ok(())
    }

    async fn list_for_visited(
        &self,
        visited: ProfileId,
        after: Option<&Cursor>,
        limit: u32,
        excluded_visitors: &[ProfileId],
    ) -> Result<Vec<Listed<Visit>>, PortError> {
        let excluded: Vec<Uuid> = excluded_visitors.iter().map(ProfileId::as_uuid).collect();
        let position = position(after);
        let rows: Vec<VisitRow> = sqlx::query_as(LIST_FOR_VISITED)
            .bind(visited.as_uuid())
            .bind(excluded)
            .bind(position.as_ref().map(|at| at.last_visited_at))
            .bind(position.as_ref().map(|at| at.id))
            .bind(i64::from(limit))
            .fetch_all(&self.pool)
            .await
            .map_err(PortError::new)?;
        Ok(rows
            .into_iter()
            .map(|row| {
                let visit = Visit::from(row);
                Listed {
                    cursor: cursor_of(&visit),
                    item: visit,
                }
            })
            .collect())
    }

    async fn unread_visitor_ids(&self, profile: ProfileId) -> Result<Vec<ProfileId>, PortError> {
        let visitors: Vec<Uuid> = sqlx::query_scalar(UNREAD_VISITOR_IDS)
            .bind(profile.as_uuid())
            .fetch_all(&self.pool)
            .await
            .map_err(PortError::new)?;
        Ok(visitors.into_iter().map(ProfileId::new).collect())
    }

    async fn last_read_at(&self, profile: ProfileId) -> Result<Option<DateTime<Utc>>, PortError> {
        sqlx::query_scalar(LAST_READ_AT)
            .bind(profile.as_uuid())
            .fetch_optional(&self.pool)
            .await
            .map_err(PortError::new)
    }

    async fn mark_read(&self, profile: ProfileId, now: DateTime<Utc>) -> Result<(), PortError> {
        sqlx::query(MARK_READ)
            .bind(profile.as_uuid())
            .bind(now)
            .execute(&self.pool)
            .await
            .map_err(PortError::new)?;
        Ok(())
    }
}
