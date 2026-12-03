use std::sync::Arc;

use application::identity::use_cases::GetAccountRole;
use application::media::use_cases::{DiscardDetachedMedia, GetMediaFiles, SelectOwnedMediaIds};
use application::profile::ports::ProfileRecord;
use application::profile::use_cases::{
    GetVisibleRole, ListLockedProfileIds, ListVisibleProfileIds, ResolveCaller, SameAccount,
    SummarizeProfiles,
};
use application::review::use_cases::{
    AddReviewEvent, AuthorizeGuest, CreateReview, DeleteReview, DeleteReviewEvent,
    FilterVisibleReviews, GetReview, ListMyReviews, ListRecentReviews, ListReviewsByAuthor,
    ListReviewsByTarget, PresentReviews, UpdateReviewEvent, UpdateReviewRating,
};
use application::social::use_cases::{
    ListBlockedProfileIds, ListLockPassableProfileIds, ListReachableProfileIds,
};
use chrono::{DateTime, TimeZone, Utc};
use domain::identity::values::{AccountId, Role};
use domain::media::entities::Media;
use domain::media::values::{MediaId, MediaKey, MediaKind};
use domain::profile::values::ProfileId;
use presentation::grpc::review::handlers::ReviewHandler;
use presentation::grpc::shared::Middleware;
use presentation::grpc::stub::review::v1 as pb;
use presentation::grpc::stub::review::v1::review_service_client::ReviewServiceClient;
use presentation::grpc::stub::review::v1::review_service_server::ReviewServiceServer;
use testing::identity::FakeAccountRepository;
use testing::media::{FakeMediaRepository, FakeMediaStorage, FakeMediaUsage};
use testing::profile::{FakeCallerProfiles, FakeProfileRepository};
use testing::review::FakeReviewRepository;
use testing::shared::FixedClock;
use testing::social::{FakeBlockRepository, FakeFollowRepository};
use tonic::Request;

use crate::support::with_headers;

pub type Service = Middleware<ReviewServiceServer<ReviewHandler>>;

#[derive(Debug, Clone, Copy)]
pub struct Actor {
    pub account: &'static str,
    pub profile: &'static str,
    pub username: &'static str,
    pub cast: bool,
    pub locked: bool,
}

pub const GUEST: Actor = Actor {
    account: "0190a000-0000-7000-8000-0000000000b1",
    profile: "0190a000-0000-7000-8000-000000000031",
    username: "guest_one",
    cast: false,
    locked: false,
};
pub const CAST: Actor = Actor {
    account: "0190a000-0000-7000-8000-0000000000b2",
    profile: "0190a000-0000-7000-8000-000000000032",
    username: "cast_one",
    cast: true,
    locked: false,
};
pub const OTHER_GUEST: Actor = Actor {
    account: "0190a000-0000-7000-8000-0000000000b3",
    profile: "0190a000-0000-7000-8000-000000000033",
    username: "guest_two",
    cast: false,
    locked: false,
};
pub const PRIVATE_CAST: Actor = Actor {
    account: "0190a000-0000-7000-8000-0000000000b4",
    profile: "0190a000-0000-7000-8000-000000000034",
    username: "private_cast",
    cast: true,
    locked: true,
};
pub const LOCKED_GUEST: Actor = Actor {
    account: "0190a000-0000-7000-8000-0000000000b5",
    profile: "0190a000-0000-7000-8000-000000000035",
    username: "locked_guest",
    cast: false,
    locked: true,
};

const ACTORS: [Actor; 5] = [GUEST, CAST, OTHER_GUEST, PRIVATE_CAST, LOCKED_GUEST];

impl Actor {
    pub fn account_id(&self) -> AccountId {
        AccountId::parse(self.account).unwrap()
    }

    pub fn profile_id(&self) -> ProfileId {
        ProfileId::parse(self.profile).unwrap()
    }

    fn record(&self) -> ProfileRecord {
        ProfileRecord {
            id: self.profile_id(),
            username: Some(self.username.to_string()),
            display_name: None,
            avatar_media_id: None,
            is_private: self.locked,
            role_code: if self.cast { 2 } else { 1 },
            industry: None,
        }
    }
}

pub fn clock_time() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 1, 9, 30, 15).unwrap()
}

pub struct ReviewHarness {
    pub callers: Arc<FakeCallerProfiles>,
    pub profiles: Arc<FakeProfileRepository>,
    pub accounts: Arc<FakeAccountRepository>,
    pub blocks: Arc<FakeBlockRepository>,
    pub follows: Arc<FakeFollowRepository>,
    pub media: Arc<FakeMediaRepository>,
    pub storage: Arc<FakeMediaStorage>,
    pub usage: Arc<FakeMediaUsage>,
    pub reviews: Arc<FakeReviewRepository>,
}

impl ReviewHarness {
    pub fn new() -> ReviewHarness {
        let harness = ReviewHarness {
            callers: Arc::new(FakeCallerProfiles::new()),
            profiles: Arc::new(FakeProfileRepository::new()),
            accounts: Arc::new(FakeAccountRepository::new()),
            blocks: Arc::new(FakeBlockRepository::new()),
            follows: Arc::new(FakeFollowRepository::new()),
            media: Arc::new(FakeMediaRepository::new()),
            storage: Arc::new(FakeMediaStorage::new()),
            usage: Arc::new(FakeMediaUsage::new()),
            reviews: Arc::new(FakeReviewRepository::new()),
        };
        for actor in ACTORS {
            harness.callers.add(actor.account_id(), actor.profile_id());
            harness.profiles.add(actor.account_id(), actor.record());
            let role = if actor.cast { Role::Cast } else { Role::Guest };
            harness.accounts.add(actor.account_id(), role);
        }
        harness
    }

    pub fn follow(&self, follower: Actor, followee: Actor) {
        self.follows
            .add_approved(follower.profile_id(), followee.profile_id());
    }

    pub fn upload_media(&self, uploader: Actor, id: &str) {
        let id = MediaId::parse(id).unwrap();
        self.media.insert(Media {
            id,
            kind: MediaKind::Image,
            filename: None,
            content_type: None,
            size_bytes: None,
            key: MediaKey::stored(format!("media/{}/{id}.jpg", uploader.profile)),
            thumbnail_key: None,
            created_at: DateTime::<Utc>::UNIX_EPOCH,
            uploader: Some(uploader.profile_id()),
            owner: None,
        });
    }

    pub fn service(&self) -> Service {
        Middleware::new(
            ReviewServiceServer::new(self.handler()),
            Arc::new(ResolveCaller::new(self.callers.clone())),
            Arc::new(|_: &_| {}),
        )
    }

    pub fn client(&self) -> ReviewServiceClient<Service> {
        ReviewServiceClient::new(self.service())
    }

    pub fn request<T>(&self, actor: Actor, message: T) -> Request<T> {
        with_headers(
            message,
            &[
                ("x-user-id", actor.account),
                ("x-profile-id", actor.profile),
            ],
        )
    }

    pub async fn create(&self, actor: Actor, target: Actor, rating: i32) -> pb::Review {
        let message = pb::CreateReviewRequest {
            target_profile_id: target.profile.to_string(),
            rating,
            event: Some(booked()),
        };
        self.client()
            .create_review(self.request(actor, message))
            .await
            .unwrap()
            .into_inner()
            .review
            .unwrap()
    }

    fn handler(&self) -> ReviewHandler {
        ReviewHandler::new(
            CreateReview::new(
                self.authorize_guest(),
                Arc::new(GetVisibleRole::new(self.profiles.clone())),
                Arc::new(SameAccount::new(self.profiles.clone())),
                self.select_owned_media_ids(),
                self.reviews.clone(),
                self.present_reviews(),
                self.clock(),
            ),
            GetReview::new(
                self.reviews.clone(),
                self.list_visible_profile_ids(),
                self.filter_visible_reviews(),
                self.present_reviews(),
            ),
            UpdateReviewRating::new(
                self.authorize_guest(),
                self.reviews.clone(),
                self.present_reviews(),
                self.clock(),
            ),
            DeleteReview::new(
                self.authorize_guest(),
                self.reviews.clone(),
                self.discard_detached_media(),
            ),
            AddReviewEvent::new(
                self.authorize_guest(),
                self.select_owned_media_ids(),
                self.reviews.clone(),
                self.present_reviews(),
                self.clock(),
            ),
            UpdateReviewEvent::new(
                self.authorize_guest(),
                self.select_owned_media_ids(),
                self.reviews.clone(),
                self.discard_detached_media(),
                self.present_reviews(),
                self.clock(),
            ),
            DeleteReviewEvent::new(
                self.authorize_guest(),
                self.reviews.clone(),
                self.discard_detached_media(),
                self.present_reviews(),
                self.clock(),
            ),
            ListReviewsByTarget::new(
                self.reviews.clone(),
                self.list_visible_profile_ids(),
                self.filter_visible_reviews(),
                self.present_reviews(),
            ),
            ListReviewsByAuthor::new(
                self.reviews.clone(),
                self.list_visible_profile_ids(),
                self.filter_visible_reviews(),
                self.present_reviews(),
            ),
            ListMyReviews::new(
                self.authorize_guest(),
                self.reviews.clone(),
                self.present_reviews(),
            ),
            ListRecentReviews::new(
                self.reviews.clone(),
                self.filter_visible_reviews(),
                self.present_reviews(),
            ),
        )
    }

    fn clock(&self) -> Arc<FixedClock> {
        Arc::new(FixedClock::new(clock_time()))
    }

    fn authorize_guest(&self) -> Arc<AuthorizeGuest> {
        Arc::new(AuthorizeGuest::new(Arc::new(GetAccountRole::new(
            self.accounts.clone(),
        ))))
    }

    fn list_visible_profile_ids(&self) -> Arc<ListVisibleProfileIds> {
        Arc::new(ListVisibleProfileIds::new(self.profiles.clone()))
    }

    fn select_owned_media_ids(&self) -> Arc<SelectOwnedMediaIds> {
        Arc::new(SelectOwnedMediaIds::new(self.media.clone()))
    }

    fn discard_detached_media(&self) -> Arc<DiscardDetachedMedia> {
        Arc::new(DiscardDetachedMedia::new(
            self.media.clone(),
            self.storage.clone(),
            self.usage.clone(),
        ))
    }

    fn list_lock_passable_profile_ids(&self) -> Arc<ListLockPassableProfileIds> {
        Arc::new(ListLockPassableProfileIds::new(
            Arc::new(ListLockedProfileIds::new(self.profiles.clone())),
            self.follows.clone(),
        ))
    }

    fn filter_visible_reviews(&self) -> Arc<FilterVisibleReviews> {
        let visible = self.list_visible_profile_ids();
        let blocked = Arc::new(ListBlockedProfileIds::new(self.blocks.clone()));
        Arc::new(FilterVisibleReviews::new(
            visible.clone(),
            Arc::new(ListReachableProfileIds::new(visible, blocked.clone())),
            self.list_lock_passable_profile_ids(),
            blocked,
        ))
    }

    fn present_reviews(&self) -> Arc<PresentReviews> {
        let media_files = Arc::new(GetMediaFiles::new(
            self.media.clone(),
            self.storage.clone(),
            self.clock(),
        ));
        Arc::new(PresentReviews::new(
            Arc::new(SummarizeProfiles::new(
                self.profiles.clone(),
                media_files.clone(),
            )),
            self.list_lock_passable_profile_ids(),
            media_files,
        ))
    }
}

pub fn booked() -> pb::ReviewEventInput {
    pb::ReviewEventInput {
        stage: pb::ReviewStage::Reservation as i32,
        outcome: "booked".to_string(),
        tags: vec!["quick_reply".to_string()],
        note: String::new(),
        occurred_on: "2026-10-01".to_string(),
        media: Vec::new(),
    }
}

pub fn satisfied() -> pb::ReviewEventInput {
    pb::ReviewEventInput {
        stage: pb::ReviewStage::Service as i32,
        outcome: "satisfied".to_string(),
        tags: Vec::new(),
        note: String::new(),
        occurred_on: "2026-10-02".to_string(),
        media: Vec::new(),
    }
}
