use application::review::ports::ReviewRepository;
use application::shared::Cursor;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use chrono::{DateTime, NaiveDate, Utc};
use domain::identity::values::AccountId;
use domain::media::values::{MediaId, MediaKind};
use domain::profile::values::ProfileId;
use domain::review::entities::{NewReview, Review};
use domain::review::values::{EventId, EventInput, EventMedia, Rating, ReviewId, Stage};
use infrastructure::postgres::review::PgReviewRepository;
use sqlx::{Connection, PgConnection};
use testing::shared::postgres::{Cleanup, database_url};
use uuid::Uuid;

pub fn at(value: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(value)
        .unwrap()
        .with_timezone(&Utc)
}

pub fn day(value: &str) -> NaiveDate {
    NaiveDate::parse_from_str(value, "%Y-%m-%d").unwrap()
}

pub fn profile() -> ProfileId {
    ProfileId::new(Uuid::now_v7())
}

pub fn account() -> AccountId {
    AccountId::new(Uuid::now_v7())
}

pub fn event_id() -> EventId {
    EventId::new(Uuid::now_v7())
}

pub fn media(count: usize) -> Vec<EventMedia> {
    (0..count)
        .map(|index| EventMedia {
            id: MediaId::generate(),
            kind: if index % 2 == 0 {
                MediaKind::Image
            } else {
                MediaKind::Video
            },
        })
        .collect()
}

pub fn input(occurred_on: NaiveDate, media: Vec<EventMedia>) -> EventInput {
    EventInput {
        stage: Stage::Service,
        outcome: "satisfied".to_string(),
        tags: vec!["punctual".to_string(), "attentive".to_string()],
        note: Some("Kind".to_string()),
        occurred_on,
        media,
    }
}

pub fn review(target: ProfileId, occurred_on: NaiveDate, now: DateTime<Utc>) -> Review {
    Review::create(
        NewReview {
            id: ReviewId::new(Uuid::now_v7()),
            event_id: event_id(),
            author_account: account(),
            author_profile: profile(),
            target_profile: target,
            rating: Some(Rating::new(4).unwrap()),
            event: input(occurred_on, media(2)),
        },
        now,
    )
}

pub async fn store(cleanup: &Cleanup, repository: &PgReviewRepository, review: &Review) {
    cleanup.track_review(review.id.as_uuid());
    repository.create(review).await.unwrap();
}

pub fn activity_cursor(last_activity_at: &str, id: Uuid) -> Cursor {
    encode(&format!(
        r#"{{"last_activity_at":"{last_activity_at}","id":"{id}"}}"#
    ))
}

pub fn occurred_cursor(last_occurred_on: &str, created_at: &str, id: Uuid) -> Cursor {
    encode(&format!(
        r#"{{"last_occurred_on":"{last_occurred_on}","created_at":"{created_at}","id":"{id}"}}"#
    ))
}

pub fn encode(json: &str) -> Cursor {
    Cursor::new(URL_SAFE_NO_PAD.encode(json))
}

pub fn decode(cursor: &Cursor) -> String {
    String::from_utf8(URL_SAFE_NO_PAD.decode(cursor.as_str()).unwrap()).unwrap()
}

// A closure passed to update runs synchronously, so the probe needs its own thread, runtime and connection.
pub fn row_is_locked(review: ReviewId) -> bool {
    std::thread::spawn(move || {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(async move {
                let mut connection = PgConnection::connect(&database_url()).await.unwrap();
                let probe =
                    sqlx::query("SELECT id FROM review.reviews WHERE id = $1 FOR UPDATE NOWAIT")
                        .bind(review.as_uuid())
                        .execute(&mut connection)
                        .await;
                match probe {
                    Ok(_) => false,
                    Err(sqlx::Error::Database(error)) => error.code().as_deref() == Some("55P03"),
                    Err(error) => panic!("{error}"),
                }
            })
    })
    .join()
    .unwrap()
}
