use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};

use presentation::grpc::stub::review::v1 as pb;
use presentation::grpc::stub::review::v1::review_service_client::ReviewServiceClient;
use serde_json::Value;
use sqlx::PgPool;
use testing::shared::postgres::{
    Cleanup, database_url, deactivate_account, disable_profile, make_profile_private, pool,
    set_account_role,
};
use tonic::transport::Channel;
use tonic::{Code, Status};
use uuid::Uuid;

use crate::support::{Running, Serving, as_profile, serve, server};

const OCCURRED_ON: &str = "2026-10-01";
const APP_URL: &str = "http://app.test";

#[derive(Clone, Copy)]
struct Actor {
    account: Uuid,
    profile: Uuid,
}

fn configured() -> Command {
    let mut command = server();
    // The uploads directory is never created, so discarding media deletes no file outside the test.
    let uploads = std::env::temp_dir().join(format!("dystopia-review-uploads-{}", Uuid::now_v7()));
    command
        .env("DATABASE_URL", database_url())
        .env("SERVER_BIND_ADDRESS", "127.0.0.1:0")
        .env("MEDIA_STORAGE", "local")
        .env("APP_URL", APP_URL)
        .env("LOCAL_UPLOADS_DIR", uploads);
    command
}

fn attachment(media_id: Uuid, media_type: &str) -> pb::ReviewEventMedia {
    pb::ReviewEventMedia {
        media_id: media_id.to_string(),
        media_type: media_type.to_string(),
        url: String::new(),
        thumbnail_url: String::new(),
    }
}

fn service_input(media: &[(Uuid, &str)]) -> pb::ReviewEventInput {
    pb::ReviewEventInput {
        stage: pb::ReviewStage::Service as i32,
        outcome: "satisfied".to_string(),
        tags: Vec::new(),
        note: String::new(),
        occurred_on: OCCURRED_ON.to_string(),
        media: media
            .iter()
            .map(|(id, kind)| attachment(*id, kind))
            .collect(),
    }
}

fn reservation_input() -> pb::ReviewEventInput {
    pb::ReviewEventInput {
        stage: pb::ReviewStage::Reservation as i32,
        outcome: "booked".to_string(),
        tags: Vec::new(),
        note: String::new(),
        occurred_on: OCCURRED_ON.to_string(),
        media: Vec::new(),
    }
}

fn media_ids(event: &pb::ReviewEvent) -> Vec<String> {
    event.media.iter().map(|m| m.media_id.clone()).collect()
}

fn assert_invalid(status: &Status, message: &str) {
    assert_eq!(status.code(), Code::InvalidArgument, "{status:?}");
    assert_eq!(status.message(), message, "{status:?}");
}

const FOREIGN_MEDIA: &str = "Only media the acting profile uploaded can be attached";
const NEW_MEDIA_BY_OTHER_PROFILE: &str = "Only the writing profile can attach new media";

struct Fixture {
    pool: PgPool,
    cleanup: Cleanup,
    client: ReviewServiceClient<Channel>,
    _serving: Serving,
}

impl Fixture {
    async fn new() -> Fixture {
        let serving = serve(&mut configured());
        let client = ReviewServiceClient::connect(format!("http://{}", serving.address))
            .await
            .unwrap();
        Fixture {
            pool: pool().await,
            cleanup: Cleanup::new(),
            client,
            _serving: serving,
        }
    }

    async fn guest(&self) -> Actor {
        let (account, profile) = self.cleanup.create_profile(&self.pool).await;
        Actor { account, profile }
    }

    async fn cast(&self) -> Actor {
        let actor = self.guest().await;
        set_account_role(&self.pool, actor.account, 2).await;
        actor
    }

    async fn sibling(&self, of: Actor) -> Actor {
        let profile = self.cleanup.add_profile(&self.pool, of.account).await;
        Actor {
            account: of.account,
            profile,
        }
    }

    async fn media(&self, uploader: Actor, media_type: &str) -> Uuid {
        self.cleanup
            .create_media(&self.pool, uploader.profile, media_type)
            .await
    }

    async fn try_create(
        &self,
        author: Actor,
        target: Actor,
        rating: i32,
        event: pb::ReviewEventInput,
    ) -> Result<pb::Review, Status> {
        let message = pb::CreateReviewRequest {
            target_profile_id: target.profile.to_string(),
            rating,
            event: Some(event),
        };
        let response = self
            .client
            .clone()
            .create_review(as_profile(message, author.account, author.profile))
            .await?;
        Ok(response.into_inner().review.unwrap())
    }

    async fn create(
        &self,
        author: Actor,
        target: Actor,
        event: pb::ReviewEventInput,
    ) -> pb::Review {
        self.try_create(author, target, 0, event).await.unwrap()
    }

    async fn get(&self, viewer: Actor, review: &pb::Review) -> pb::Review {
        let message = pb::GetReviewRequest {
            review_id: review.id.clone(),
        };
        self.client
            .clone()
            .get_review(as_profile(message, viewer.account, viewer.profile))
            .await
            .unwrap()
            .into_inner()
            .review
            .unwrap()
    }

    async fn try_add_event(
        &self,
        actor: Actor,
        review: &pb::Review,
        event: pb::ReviewEventInput,
    ) -> Result<pb::Review, Status> {
        let message = pb::AddReviewEventRequest {
            review_id: review.id.clone(),
            event: Some(event),
        };
        let response = self
            .client
            .clone()
            .add_review_event(as_profile(message, actor.account, actor.profile))
            .await?;
        Ok(response.into_inner().review.unwrap())
    }

    async fn try_update_event(
        &self,
        actor: Actor,
        event_id: &str,
        event: pb::ReviewEventInput,
    ) -> Result<pb::Review, Status> {
        let message = pb::UpdateReviewEventRequest {
            event_id: event_id.to_string(),
            event: Some(event),
        };
        let response = self
            .client
            .clone()
            .update_review_event(as_profile(message, actor.account, actor.profile))
            .await?;
        Ok(response.into_inner().review.unwrap())
    }

    async fn delete_event(&self, actor: Actor, event_id: &str) -> Option<pb::Review> {
        let message = pb::DeleteReviewEventRequest {
            event_id: event_id.to_string(),
        };
        self.client
            .clone()
            .delete_review_event(as_profile(message, actor.account, actor.profile))
            .await
            .unwrap()
            .into_inner()
            .review
    }

    async fn delete_review(&self, actor: Actor, review: &pb::Review) {
        let message = pb::DeleteReviewRequest {
            review_id: review.id.clone(),
        };
        self.client
            .clone()
            .delete_review(as_profile(message, actor.account, actor.profile))
            .await
            .unwrap();
    }

    async fn list_by_target(
        &self,
        viewer: Actor,
        target: Actor,
    ) -> pb::ListReviewsByTargetResponse {
        let message = pb::ListReviewsByTargetRequest {
            target_profile_id: target.profile.to_string(),
            limit: 20,
            cursor: String::new(),
        };
        self.client
            .clone()
            .list_reviews_by_target(as_profile(message, viewer.account, viewer.profile))
            .await
            .unwrap()
            .into_inner()
    }

    async fn list_by_author(
        &self,
        viewer: Actor,
        author: Actor,
    ) -> pb::ListReviewsByAuthorResponse {
        let message = pb::ListReviewsByAuthorRequest {
            author_profile_id: author.profile.to_string(),
            limit: 20,
            cursor: String::new(),
        };
        self.client
            .clone()
            .list_reviews_by_author(as_profile(message, viewer.account, viewer.profile))
            .await
            .unwrap()
            .into_inner()
    }

    async fn attached(&self, review: &pb::Review) -> Vec<Uuid> {
        sqlx::query_scalar(
            "SELECT media_id FROM review.event_media WHERE event_id IN \
             (SELECT id FROM review.events WHERE review_id = $1) ORDER BY position, id",
        )
        .bind(Uuid::parse_str(&review.id).unwrap())
        .fetch_all(&self.pool)
        .await
        .unwrap()
    }

    async fn events_of(&self, review: &pb::Review) -> i64 {
        sqlx::query_scalar("SELECT count(*) FROM review.events WHERE review_id = $1")
            .bind(Uuid::parse_str(&review.id).unwrap())
            .fetch_one(&self.pool)
            .await
            .unwrap()
    }

    async fn reviews_by(&self, author: Actor) -> i64 {
        sqlx::query_scalar("SELECT count(*) FROM review.reviews WHERE author_profile_id = $1")
            .bind(author.profile)
            .fetch_one(&self.pool)
            .await
            .unwrap()
    }

    async fn file_exists(&self, id: Uuid) -> bool {
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM media.files WHERE id = $1)")
            .bind(id)
            .fetch_one(&self.pool)
            .await
            .unwrap()
    }
}

#[tokio::test]
async fn create_then_list_by_target_over_grpc() {
    let fx = Fixture::new().await;
    let (author, cast, reader) = (fx.guest().await, fx.cast().await, fx.guest().await);

    let created = fx
        .try_create(author, cast, 4, service_input(&[]))
        .await
        .unwrap();
    let listed = fx.list_by_target(reader, cast).await;

    assert_eq!(listed.reviews.len(), 1);
    let review = &listed.reviews[0];
    assert_eq!(review.id, created.id);
    assert_eq!(review.target_profile_id, cast.profile.to_string());
    assert_eq!(review.rating, 4);
    assert!(!review.is_mine);
    assert_eq!(review.events.len(), 1);
    assert_eq!(review.events[0].outcome, "satisfied");
    assert_eq!(review.events[0].occurred_on, OCCURRED_ON);
    assert_eq!(
        review
            .target
            .as_ref()
            .map(|target| target.profile_id.clone()),
        Some(cast.profile.to_string())
    );
    assert!(!listed.has_more);
    assert_eq!(listed.next_cursor, "");
    assert_eq!(
        listed.summary,
        Some(pb::RatingSummary {
            average_rating: 4.0,
            rater_count: 1,
            review_count: 1,
        })
    );
    assert!(!listed.hidden_by_lock);
}

#[tokio::test]
async fn ruby_written_review_is_readable() {
    let fx = Fixture::new().await;
    let (author, cast) = (fx.guest().await, fx.cast().await);
    let media = fx.media(author, "image").await;
    let (review_id, event_id) = fx
        .cleanup
        .insert_review(
            &fx.pool,
            (author.account, author.profile),
            cast.profile,
            Some(5),
            &[(media, "image")],
        )
        .await;

    let message = pb::GetReviewRequest {
        review_id: review_id.to_string(),
    };
    let read = fx
        .client
        .clone()
        .get_review(as_profile(message, cast.account, cast.profile))
        .await
        .unwrap()
        .into_inner()
        .review
        .unwrap();
    let listed = fx.list_by_target(cast, cast).await;

    assert_eq!(read.id, review_id.to_string());
    assert_eq!(read.author_profile_id, author.profile.to_string());
    assert_eq!(read.rating, 5);
    assert!(read.created_at.is_some() && read.last_activity_at.is_some());
    let event = &read.events[0];
    assert_eq!(event.id, event_id.to_string());
    assert_eq!(event.stage, pb::ReviewStage::Service as i32);
    assert_eq!(event.outcome, "satisfied");
    assert_eq!(event.tags, ["punctual"]);
    assert_eq!(event.note, "Kind");
    assert_eq!(event.occurred_on, OCCURRED_ON);
    assert_eq!(
        event.media,
        [pb::ReviewEventMedia {
            media_id: media.to_string(),
            media_type: "image".to_string(),
            url: format!("{APP_URL}/uploads/media/{}/{media}.jpg", author.profile),
            thumbnail_url: String::new(),
        }]
    );
    assert_eq!(
        listed
            .reviews
            .iter()
            .map(|r| r.id.clone())
            .collect::<Vec<_>>(),
        [review_id.to_string()]
    );
}

#[tokio::test]
async fn access_log_names_review_service() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let (account, profile) = cleanup.create_profile(&pool).await;
    let mut child = configured()
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stderr = BufReader::new(child.stderr.take().unwrap()).lines();
    let mut stdout = BufReader::new(child.stdout.take().unwrap()).lines();
    let _running = Running(child);
    let serving = stderr.next().unwrap().unwrap();
    let address = serving.strip_prefix("serving on ").expect(&serving);

    ReviewServiceClient::connect(format!("http://{address}"))
        .await
        .unwrap()
        .list_my_reviews(as_profile(
            pb::ListMyReviewsRequest::default(),
            account,
            profile,
        ))
        .await
        .unwrap();

    let line = stdout.next().unwrap().unwrap();
    let envelope: Value = serde_json::from_str(&line).unwrap();
    let message: Value = serde_json::from_str(envelope["message"].as_str().unwrap()).unwrap();
    assert_eq!(message["service"], "review.v1.review_service", "{line}");
    assert_eq!(message["method"], "list_my_reviews", "{line}");
    assert_eq!(message["account_id"], account.to_string(), "{line}");
    assert_eq!(message["profile_id"], profile.to_string(), "{line}");
    assert_eq!(message["status"], "OK", "{line}");
}

#[tokio::test]
async fn deactivated_account_is_inactive_for_reviews() {
    let fx = Fixture::new().await;
    let (author, cast, reader) = (fx.guest().await, fx.cast().await, fx.guest().await);
    let (quiet_author, other_cast) = (fx.guest().await, fx.cast().await);
    let review = fx
        .try_create(author, cast, 4, service_input(&[]))
        .await
        .unwrap();
    let quiet = fx
        .try_create(quiet_author, other_cast, 3, service_input(&[]))
        .await
        .unwrap();

    deactivate_account(&fx.pool, cast.account).await;
    deactivate_account(&fx.pool, quiet_author.account).await;

    let by_author = fx.get(author, &review).await;
    assert_eq!(by_author.target, None);
    let by_target = fx.list_by_target(reader, cast).await;
    assert!(by_target.reviews.is_empty());
    assert_eq!(
        by_target.summary,
        Some(pb::RatingSummary {
            average_rating: 0.0,
            rater_count: 0,
            review_count: 0,
        })
    );
    let read_by_cast = fx.get(other_cast, &quiet).await;
    assert_eq!(read_by_cast.author, None);
    assert!(
        fx.list_by_author(reader, quiet_author)
            .await
            .reviews
            .is_empty()
    );
}

#[tokio::test]
async fn cleanup_removes_reviews_written_through_the_server() {
    let fx = Fixture::new().await;
    let (author, cast) = (fx.guest().await, fx.cast().await);
    fx.create(author, cast, service_input(&[])).await;
    let Fixture { pool, cleanup, .. } = fx;

    drop(cleanup);

    let left: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM review.reviews WHERE author_profile_id = $1 OR target_profile_id = $2",
    )
    .bind(author.profile)
    .bind(cast.profile)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(left, 0);
}

#[tokio::test]
async fn saves_the_attachments_of_the_first_event() {
    let fx = Fixture::new().await;
    let (author, cast) = (fx.guest().await, fx.cast().await);
    let mine = fx.media(author, "image").await;

    let review = fx
        .create(author, cast, service_input(&[(mine, "image")]))
        .await;

    assert_eq!(fx.attached(&review).await, [mine]);
}

#[tokio::test]
async fn replaces_the_attachments_when_the_event_is_edited() {
    let fx = Fixture::new().await;
    let (author, cast) = (fx.guest().await, fx.cast().await);
    let (mine, mine2) = (
        fx.media(author, "image").await,
        fx.media(author, "video").await,
    );
    let review = fx
        .create(author, cast, service_input(&[(mine, "image")]))
        .await;

    fx.try_update_event(
        author,
        &review.events[0].id,
        service_input(&[(mine2, "video")]),
    )
    .await
    .unwrap();

    assert_eq!(fx.attached(&review).await, [mine2]);
}

#[tokio::test]
async fn saves_the_attachments_of_an_added_event() {
    let fx = Fixture::new().await;
    let (author, cast) = (fx.guest().await, fx.cast().await);
    let mine = fx.media(author, "image").await;
    let review = fx.create(author, cast, reservation_input()).await;

    fx.try_add_event(author, &review, service_input(&[(mine, "image")]))
        .await
        .unwrap();

    assert_eq!(fx.attached(&review).await, [mine]);
}

#[tokio::test]
async fn refuses_media_another_profile_uploaded_even_of_the_same_account() {
    let fx = Fixture::new().await;
    let (author, cast) = (fx.guest().await, fx.cast().await);
    let sibling = fx.sibling(author).await;
    let mine = fx.media(author, "image").await;
    let review = fx.create(author, cast, reservation_input()).await;

    let status = fx
        .try_add_event(sibling, &review, service_input(&[(mine, "image")]))
        .await
        .unwrap_err();

    assert_invalid(&status, FOREIGN_MEDIA);
    assert_eq!(fx.events_of(&review).await, 1);
}

#[tokio::test]
async fn refuses_foreign_media_on_create_and_keeps_no_review() {
    let fx = Fixture::new().await;
    let (author, cast) = (fx.guest().await, fx.cast().await);
    let sibling = fx.sibling(author).await;
    let foreign = fx.media(sibling, "image").await;

    let status = fx
        .try_create(author, cast, 0, service_input(&[(foreign, "image")]))
        .await
        .unwrap_err();

    assert_invalid(&status, FOREIGN_MEDIA);
    assert_eq!(fx.reviews_by(author).await, 0);
}

#[tokio::test]
async fn refuses_foreign_media_on_edit_and_keeps_the_saved_attachments() {
    let fx = Fixture::new().await;
    let (author, cast) = (fx.guest().await, fx.cast().await);
    let sibling = fx.sibling(author).await;
    let mine = fx.media(author, "image").await;
    let review = fx
        .create(author, cast, service_input(&[(mine, "image")]))
        .await;
    let foreign = fx.media(sibling, "image").await;

    let status = fx
        .try_update_event(
            author,
            &review.events[0].id,
            service_input(&[(foreign, "image")]),
        )
        .await
        .unwrap_err();

    assert_invalid(&status, FOREIGN_MEDIA);
    assert_eq!(fx.attached(&review).await, [mine]);
}

#[tokio::test]
async fn lets_a_sibling_profile_edit_an_event_and_keep_the_attachment_of_another() {
    let fx = Fixture::new().await;
    let (author, cast) = (fx.guest().await, fx.cast().await);
    let sibling = fx.sibling(author).await;
    let mine = fx.media(author, "image").await;
    let review = fx
        .create(author, cast, service_input(&[(mine, "image")]))
        .await;
    let mut edit = service_input(&[(mine, "image")]);
    edit.note = "changed".to_string();

    let edited = fx
        .try_update_event(sibling, &review.events[0].id, edit)
        .await
        .unwrap();

    assert_eq!(edited.events[0].note, "changed");
    assert_eq!(fx.attached(&review).await, [mine]);
}

#[tokio::test]
async fn refuses_a_sibling_profile_adding_media_the_event_does_not_have() {
    let fx = Fixture::new().await;
    let (author, cast) = (fx.guest().await, fx.cast().await);
    let sibling = fx.sibling(author).await;
    let (mine, mine2) = (
        fx.media(author, "image").await,
        fx.media(author, "video").await,
    );
    let review = fx
        .create(author, cast, service_input(&[(mine, "image")]))
        .await;

    let status = fx
        .try_update_event(
            sibling,
            &review.events[0].id,
            service_input(&[(mine, "image"), (mine2, "video")]),
        )
        .await
        .unwrap_err();

    assert_invalid(&status, FOREIGN_MEDIA);
    assert_eq!(fx.attached(&review).await, [mine]);
}

#[tokio::test]
async fn refuses_a_sibling_profile_adding_an_event_with_its_own_media() {
    let fx = Fixture::new().await;
    let (author, cast) = (fx.guest().await, fx.cast().await);
    let sibling = fx.sibling(author).await;
    let sibling_media = fx.media(sibling, "image").await;
    let review = fx.create(author, cast, reservation_input()).await;

    let status = fx
        .try_add_event(sibling, &review, service_input(&[(sibling_media, "image")]))
        .await
        .unwrap_err();

    assert_invalid(&status, NEW_MEDIA_BY_OTHER_PROFILE);
    assert_eq!(fx.events_of(&review).await, 1);
}

#[tokio::test]
async fn refuses_a_sibling_profile_adding_its_own_media_on_edit() {
    let fx = Fixture::new().await;
    let (author, cast) = (fx.guest().await, fx.cast().await);
    let sibling = fx.sibling(author).await;
    let mine = fx.media(author, "image").await;
    let sibling_media = fx.media(sibling, "image").await;
    let review = fx
        .create(author, cast, service_input(&[(mine, "image")]))
        .await;

    let status = fx
        .try_update_event(
            sibling,
            &review.events[0].id,
            service_input(&[(mine, "image"), (sibling_media, "image")]),
        )
        .await
        .unwrap_err();

    assert_invalid(&status, NEW_MEDIA_BY_OTHER_PROFILE);
    assert_eq!(fx.attached(&review).await, [mine]);
}

#[tokio::test]
async fn lets_a_sibling_profile_add_an_event_without_media() {
    let fx = Fixture::new().await;
    let (author, cast) = (fx.guest().await, fx.cast().await);
    let sibling = fx.sibling(author).await;
    let review = fx.create(author, cast, reservation_input()).await;

    let added = fx
        .try_add_event(sibling, &review, service_input(&[]))
        .await
        .unwrap();

    assert_eq!(added.events.len(), 2);
}

#[tokio::test]
async fn shows_the_attachments_with_urls_to_a_viewer_who_can_read() {
    let fx = Fixture::new().await;
    let (author, cast) = (fx.guest().await, fx.cast().await);
    let mine = fx.media(author, "image").await;
    let review = fx
        .create(author, cast, service_input(&[(mine, "image")]))
        .await;

    let read = fx.get(cast, &review).await;

    let media = &read.events[0].media;
    assert_eq!(media_ids(&read.events[0]), [mine.to_string()]);
    assert_eq!(media[0].media_type, "image");
    assert_eq!(
        media[0].url,
        format!("{APP_URL}/uploads/media/{}/{mine}.jpg", author.profile)
    );
}

#[tokio::test]
async fn shows_the_attachments_on_a_disabled_cast_only_to_the_author_account() {
    let fx = Fixture::new().await;
    let (author, cast, other) = (fx.guest().await, fx.cast().await, fx.guest().await);
    let sibling = fx.sibling(author).await;
    let mine = fx.media(author, "image").await;
    let review = fx
        .create(author, cast, service_input(&[(mine, "image")]))
        .await;
    disable_profile(&fx.pool, cast.profile).await;

    let by_sibling = fx.get(sibling, &review).await;
    let by_other = fx.list_by_author(other, author).await;

    assert_eq!(by_sibling.events[0].media.len(), 1);
    let others: Vec<_> = by_other
        .reviews
        .iter()
        .map(|review| review.events[0].media.clone())
        .collect();
    assert_eq!(others, [Vec::new()]);
}

#[tokio::test]
async fn skips_an_attachment_whose_media_file_is_gone() {
    let fx = Fixture::new().await;
    let (author, cast) = (fx.guest().await, fx.cast().await);
    let mine = fx.media(author, "image").await;
    let review = fx
        .create(author, cast, service_input(&[(mine, "image")]))
        .await;
    sqlx::query("DELETE FROM media.files WHERE id = $1")
        .bind(mine)
        .execute(&fx.pool)
        .await
        .unwrap();

    let read = fx.get(cast, &review).await;

    assert!(read.events[0].media.is_empty());
}

#[tokio::test]
async fn discards_the_media_an_edit_detaches_and_keeps_the_one_it_keeps() {
    let fx = Fixture::new().await;
    let (author, cast) = (fx.guest().await, fx.cast().await);
    let (mine, mine2) = (
        fx.media(author, "image").await,
        fx.media(author, "video").await,
    );
    let review = fx
        .create(
            author,
            cast,
            service_input(&[(mine, "image"), (mine2, "video")]),
        )
        .await;

    fx.try_update_event(
        author,
        &review.events[0].id,
        service_input(&[(mine2, "video")]),
    )
    .await
    .unwrap();

    assert_eq!(
        [fx.file_exists(mine).await, fx.file_exists(mine2).await],
        [false, true]
    );
}

#[tokio::test]
async fn drops_the_attachments_when_a_service_event_moves_to_another_stage() {
    let fx = Fixture::new().await;
    let (author, cast) = (fx.guest().await, fx.cast().await);
    let mine = fx.media(author, "image").await;
    let review = fx
        .create(author, cast, service_input(&[(mine, "image")]))
        .await;
    let mut aftercare = service_input(&[]);
    aftercare.stage = pb::ReviewStage::Aftercare as i32;
    aftercare.outcome = "closed_without_issues".to_string();

    fx.try_update_event(author, &review.events[0].id, aftercare)
        .await
        .unwrap();

    assert!(fx.attached(&review).await.is_empty());
    assert!(!fx.file_exists(mine).await);
}

#[tokio::test]
async fn keeps_the_media_another_review_event_still_carries() {
    let fx = Fixture::new().await;
    let (author, cast) = (fx.guest().await, fx.cast().await);
    let mine = fx.media(author, "image").await;
    let review = fx
        .create(author, cast, service_input(&[(mine, "image")]))
        .await;
    fx.try_add_event(author, &review, service_input(&[(mine, "image")]))
        .await
        .unwrap();

    fx.try_update_event(author, &review.events[0].id, service_input(&[]))
        .await
        .unwrap();

    assert!(fx.file_exists(mine).await);
    assert_eq!(fx.attached(&review).await, [mine]);
}

#[tokio::test]
async fn discards_the_media_of_a_deleted_event_while_the_review_stays() {
    let fx = Fixture::new().await;
    let (author, cast) = (fx.guest().await, fx.cast().await);
    let mine = fx.media(author, "image").await;
    let review = fx.create(author, cast, reservation_input()).await;
    let added = fx
        .try_add_event(author, &review, service_input(&[(mine, "image")]))
        .await
        .unwrap();
    let with_media = added
        .events
        .iter()
        .find(|event| !event.media.is_empty())
        .unwrap();

    let remaining = fx.delete_event(author, &with_media.id).await.unwrap();

    assert_eq!(remaining.events.len(), 1);
    assert!(!fx.file_exists(mine).await);
}

#[tokio::test]
async fn discards_the_media_of_a_review_deleted_with_its_last_event_or_as_a_whole() {
    let fx = Fixture::new().await;
    let (author, cast) = (fx.guest().await, fx.cast().await);
    let (mine, mine2) = (
        fx.media(author, "image").await,
        fx.media(author, "video").await,
    );
    let last = fx
        .create(author, cast, service_input(&[(mine, "image")]))
        .await;
    let whole = fx
        .create(author, cast, service_input(&[(mine2, "video")]))
        .await;

    fx.delete_event(author, &last.events[0].id).await;
    fx.delete_review(author, &whole).await;

    assert_eq!(
        [fx.file_exists(mine).await, fx.file_exists(mine2).await],
        [false, false]
    );
    assert_eq!(fx.reviews_by(author).await, 0);
}

#[tokio::test]
async fn shows_the_attachments_of_a_disabled_author_to_the_target_cast() {
    let fx = Fixture::new().await;
    let (author, cast) = (fx.guest().await, fx.cast().await);
    let mine = fx.media(author, "image").await;
    let review = fx
        .create(author, cast, service_input(&[(mine, "image")]))
        .await;
    disable_profile(&fx.pool, author.profile).await;

    let read = fx.get(cast, &review).await;

    assert_eq!(read.author_profile_id, author.profile.to_string());
    assert_eq!(media_ids(&read.events[0]), [mine.to_string()]);
}

#[tokio::test]
async fn withholds_the_attachments_of_a_disabled_author_from_a_viewer_without_the_author_id() {
    let fx = Fixture::new().await;
    let (author, cast, other) = (fx.guest().await, fx.cast().await, fx.guest().await);
    let mine = fx.media(author, "image").await;
    fx.create(author, cast, service_input(&[(mine, "image")]))
        .await;
    disable_profile(&fx.pool, author.profile).await;

    let listed = fx.list_by_target(other, cast).await;

    let row = &listed.reviews[0];
    assert_eq!(row.author_profile_id, "");
    assert!(row.events[0].media.is_empty());
}

struct LockedReview {
    fx: Fixture,
    cast: Actor,
    other: Actor,
    locked_guest: Actor,
    locked_media: Uuid,
    review: pb::Review,
}

impl LockedReview {
    async fn new() -> LockedReview {
        let fx = Fixture::new().await;
        let (cast, other, locked_guest) = (fx.cast().await, fx.guest().await, fx.guest().await);
        make_profile_private(&fx.pool, locked_guest.profile).await;
        let locked_media = fx.media(locked_guest, "image").await;
        let review = fx
            .create(
                locked_guest,
                cast,
                service_input(&[(locked_media, "image")]),
            )
            .await;
        LockedReview {
            fx,
            cast,
            other,
            locked_guest,
            locked_media,
            review,
        }
    }
}

#[tokio::test]
async fn hides_the_attachments_of_a_locked_author_from_a_viewer_who_cannot_pass_the_lock() {
    let locked = LockedReview::new().await;

    let read = locked.fx.get(locked.other, &locked.review).await;

    assert!(read.author_hidden);
    assert!(read.events[0].media.is_empty());
}

#[tokio::test]
async fn shows_the_attachments_of_a_locked_author_to_the_target_cast() {
    let locked = LockedReview::new().await;

    let read = locked.fx.get(locked.cast, &locked.review).await;

    assert!(!read.author_hidden);
    assert_eq!(
        media_ids(&read.events[0]),
        [locked.locked_media.to_string()]
    );
}

#[tokio::test]
async fn shows_the_attachments_of_a_locked_author_to_a_viewer_who_passes_the_lock() {
    let locked = LockedReview::new().await;
    locked
        .fx
        .cleanup
        .insert_follow(
            &locked.fx.pool,
            locked.other.profile,
            locked.locked_guest.profile,
            "approved",
        )
        .await;

    let read = locked.fx.get(locked.other, &locked.review).await;

    assert!(!read.author_hidden);
    assert_eq!(
        media_ids(&read.events[0]),
        [locked.locked_media.to_string()]
    );
}
