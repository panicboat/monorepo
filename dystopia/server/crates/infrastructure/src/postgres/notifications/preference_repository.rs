use application::notifications::ports::PreferenceRepository;
use application::shared::PortError;
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use domain::notifications::values::Preferences;
use domain::profile::values::ProfileId;
use sqlx::PgPool;

#[derive(sqlx::FromRow)]
struct PreferencesRow {
    comment: bool,
    like: bool,
    reply: bool,
    follow: bool,
    mention: bool,
    quote: bool,
    message: bool,
    footprint_unread_badge: bool,
    footprints_record_my_visits: bool,
}

// `like` is a reserved word, so it is quoted wherever the column is named.
const FIND: &str = "SELECT comment, \"like\", reply, follow, mention, quote, message, \
     footprint_unread_badge, footprints_record_my_visits \
     FROM notifications.preferences WHERE profile_id = $1";

const UPSERT: &str = "INSERT INTO notifications.preferences \
     (profile_id, comment, \"like\", reply, follow, mention, quote, message, \
      footprint_unread_badge, footprints_record_my_visits, created_at, updated_at) \
     VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $11) \
     ON CONFLICT (profile_id) DO UPDATE SET comment = EXCLUDED.comment, \
     \"like\" = EXCLUDED.\"like\", reply = EXCLUDED.reply, follow = EXCLUDED.follow, \
     mention = EXCLUDED.mention, quote = EXCLUDED.quote, message = EXCLUDED.message, \
     footprint_unread_badge = EXCLUDED.footprint_unread_badge, \
     footprints_record_my_visits = EXCLUDED.footprints_record_my_visits, \
     updated_at = EXCLUDED.updated_at \
     RETURNING comment, \"like\", reply, follow, mention, quote, message, \
     footprint_unread_badge, footprints_record_my_visits";

impl From<PreferencesRow> for Preferences {
    fn from(row: PreferencesRow) -> Preferences {
        Preferences {
            comment: row.comment,
            like: row.like,
            reply: row.reply,
            follow: row.follow,
            mention: row.mention,
            quote: row.quote,
            message: row.message,
            footprint_unread_badge: row.footprint_unread_badge,
            footprints_record_my_visits: row.footprints_record_my_visits,
        }
    }
}

pub struct PgPreferenceRepository {
    pool: PgPool,
}

impl PgPreferenceRepository {
    pub fn new(pool: PgPool) -> PgPreferenceRepository {
        PgPreferenceRepository { pool }
    }
}

#[async_trait]
impl PreferenceRepository for PgPreferenceRepository {
    async fn find(&self, profile: ProfileId) -> Result<Option<Preferences>, PortError> {
        let row: Option<PreferencesRow> = sqlx::query_as(FIND)
            .bind(profile.as_uuid())
            .fetch_optional(&self.pool)
            .await
            .map_err(PortError::new)?;
        Ok(row.map(Preferences::from))
    }

    async fn upsert(
        &self,
        profile: ProfileId,
        preferences: &Preferences,
        now: DateTime<Utc>,
    ) -> Result<Preferences, PortError> {
        let row: PreferencesRow = sqlx::query_as(UPSERT)
            .bind(profile.as_uuid())
            .bind(preferences.comment)
            .bind(preferences.like)
            .bind(preferences.reply)
            .bind(preferences.follow)
            .bind(preferences.mention)
            .bind(preferences.quote)
            .bind(preferences.message)
            .bind(preferences.footprint_unread_badge)
            .bind(preferences.footprints_record_my_visits)
            .bind(now)
            .fetch_one(&self.pool)
            .await
            .map_err(PortError::new)?;
        Ok(row.into())
    }
}
