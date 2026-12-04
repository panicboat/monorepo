use std::sync::Arc;

use application::identity::use_cases::GetAccountRole;
use application::media::use_cases::{DiscardDetachedMedia, GetMediaFiles, SelectOwnedMediaIds};
use application::profile::ports::ProfileRecord;
use application::profile::use_cases::{
    ActingProfile, GetVisibleRole, ListLockedProfileIds, ListVisibleProfileIds, SameAccount,
    SummarizeProfiles,
};
use application::review::use_cases::{
    AddReviewEvent, AuthorizeGuest, CreateReview, DeleteReview, DeleteReviewEvent,
    FilterVisibleReviews, GetReview, ListMyReviews, ListRecentReviews, ListReviewsByAuthor,
    ListReviewsByTarget, PresentReviews, ReviewView, UpdateReviewEvent, UpdateReviewRating, Viewer,
};
use application::shared::{Cursor, Listed};
use application::social::use_cases::{
    ListBlockedProfileIds, ListLockPassableProfileIds, ListReachableProfileIds,
};
use chrono::{DateTime, Duration, NaiveDate, TimeZone, Utc};
use domain::identity::values::{AccountId, Role};
use domain::media::entities::Media;
use domain::media::values::{MediaId, MediaKind};
use domain::profile::values::ProfileId;
use domain::review::entities::{Review, ReviewEvent};
use domain::review::values::{
    EventId, EventMedia, Rating, RawEventInput, RawEventMedia, ReviewId, Stage,
};
use testing::identity::FakeAccountRepository;
use testing::media::{FakeMediaRepository, FakeMediaStorage, FakeMediaUsage};
use testing::profile::FakeProfileRepository;
use testing::review::FakeReviewRepository;
use testing::shared::FixedClock;
use testing::social::{FakeBlockRepository, FakeFollowRepository};
use uuid::Uuid;

pub use crate::profile::support::{account, profile, record, stored_media};

#[derive(Debug, Clone, Copy)]
pub struct Actor {
    pub account: &'static str,
    pub profile: &'static str,
    pub cast: bool,
    pub locked: bool,
}

pub const LOCKED_CAST: Actor = Actor {
    account: "0190a000-0000-7000-8000-0000000000a1",
    profile: "0190a000-0000-7000-8000-000000000021",
    cast: true,
    locked: true,
};
pub const OPEN_CAST: Actor = Actor {
    account: "0190a000-0000-7000-8000-0000000000a2",
    profile: "0190a000-0000-7000-8000-000000000022",
    cast: true,
    locked: false,
};
pub const GUEST: Actor = Actor {
    account: "0190a000-0000-7000-8000-0000000000a3",
    profile: "0190a000-0000-7000-8000-000000000023",
    cast: false,
    locked: false,
};
pub const LOCKED_GUEST: Actor = Actor {
    account: "0190a000-0000-7000-8000-0000000000a4",
    profile: "0190a000-0000-7000-8000-000000000024",
    cast: false,
    locked: true,
};
pub const LOCKED_GUEST_ALT: Actor = Actor {
    account: LOCKED_GUEST.account,
    profile: "0190a000-0000-7000-8000-000000000025",
    cast: false,
    locked: false,
};
pub const VIEWER: Actor = Actor {
    account: "0190a000-0000-7000-8000-0000000000a5",
    profile: "0190a000-0000-7000-8000-000000000026",
    cast: false,
    locked: false,
};
pub const OTHER_GUEST: Actor = Actor {
    account: "0190a000-0000-7000-8000-0000000000a6",
    profile: "0190a000-0000-7000-8000-000000000027",
    cast: false,
    locked: false,
};
pub const UNKNOWN_ACCOUNT: &str = "0190a000-0000-7000-8000-0000000000a9";

const ACTORS: [Actor; 7] = [
    LOCKED_CAST,
    OPEN_CAST,
    GUEST,
    LOCKED_GUEST,
    LOCKED_GUEST_ALT,
    VIEWER,
    OTHER_GUEST,
];

impl Actor {
    pub fn account_id(&self) -> AccountId {
        account(self.account)
    }

    pub fn profile_id(&self) -> ProfileId {
        profile(self.profile)
    }

    pub fn acting(&self) -> ActingProfile {
        ActingProfile {
            account: self.account_id(),
            account_text: self.account.to_string(),
            profile: self.profile_id(),
        }
    }

    pub fn viewer(&self) -> Viewer {
        Viewer {
            account: self.account_id(),
            profile: Some(self.profile_id()),
        }
    }

    fn record(&self) -> ProfileRecord {
        ProfileRecord {
            is_private: self.locked,
            role_code: if self.cast { 2 } else { 1 },
            ..record(self.profile)
        }
    }
}

pub fn clock_time() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 1, 9, 30, 15).unwrap()
}

pub struct Fixture {
    pub profiles: Arc<FakeProfileRepository>,
    pub blocks: Arc<FakeBlockRepository>,
    pub follows: Arc<FakeFollowRepository>,
    pub media: Arc<FakeMediaRepository>,
    pub storage: Arc<FakeMediaStorage>,
    pub accounts: Arc<FakeAccountRepository>,
    pub reviews: Arc<FakeReviewRepository>,
    pub usage: Arc<FakeMediaUsage>,
    pub now: DateTime<Utc>,
}

impl Fixture {
    pub fn new() -> Fixture {
        let fx = Fixture {
            profiles: Arc::new(FakeProfileRepository::new()),
            blocks: Arc::new(FakeBlockRepository::new()),
            follows: Arc::new(FakeFollowRepository::new()),
            media: Arc::new(FakeMediaRepository::new()),
            storage: Arc::new(FakeMediaStorage::new()),
            accounts: Arc::new(FakeAccountRepository::new()),
            reviews: Arc::new(FakeReviewRepository::new()),
            usage: Arc::new(FakeMediaUsage::new()),
            now: clock_time(),
        };
        for actor in ACTORS {
            fx.add(actor);
        }
        fx
    }

    pub fn add(&self, actor: Actor) {
        self.profiles.add(actor.account_id(), actor.record());
        let role = if actor.cast { Role::Cast } else { Role::Guest };
        self.accounts.add(actor.account_id(), role);
    }

    pub fn write(
        &self,
        number: u128,
        author: Actor,
        target: Actor,
        rating: Option<i32>,
        seconds_ago: i64,
    ) -> ReviewId {
        let at = self.now - Duration::seconds(seconds_ago);
        self.reviews
            .insert(Review {
                rating: rating.map(|value| Rating::new(value).unwrap()),
                last_activity_at: at,
                created_at: at,
                updated_at: at,
                ..review(number, author, target)
            })
            .id
    }

    pub fn disable(&self, actor: Actor) {
        self.profiles.hide_profile(actor.profile_id());
    }

    pub fn follow(&self, follower: Actor, followee: Actor) {
        self.follows
            .add_approved(follower.profile_id(), followee.profile_id());
    }

    pub fn request_follow(&self, follower: Actor, followee: Actor) {
        self.follows
            .add_pending(follower.profile_id(), followee.profile_id());
    }

    pub fn block(&self, blocker: Actor, blocked: Actor) {
        self.blocks.add(blocker.profile_id(), blocked.profile_id());
    }

    pub fn store_media(&self, id: MediaId) {
        self.media.insert(stored_media(id));
    }

    pub fn upload_media(&self, uploader: Actor, id: MediaId) {
        self.media.insert(Media {
            uploader: Some(uploader.profile_id()),
            ..stored_media(id)
        });
    }

    pub fn media_exists(&self, id: MediaId) -> bool {
        self.media.stored(id).is_some()
    }

    pub fn create_review(&self) -> CreateReview {
        CreateReview::new(
            Arc::new(self.authorize_guest()),
            Arc::new(GetVisibleRole::new(self.profiles.clone())),
            Arc::new(SameAccount::new(self.profiles.clone())),
            Arc::new(self.select_owned_media_ids()),
            self.reviews.clone(),
            Arc::new(self.present_reviews()),
            self.clock(),
        )
    }

    pub fn update_review_rating(&self) -> UpdateReviewRating {
        UpdateReviewRating::new(
            Arc::new(self.authorize_guest()),
            self.reviews.clone(),
            Arc::new(self.present_reviews()),
            self.clock(),
        )
    }

    pub fn delete_review(&self) -> DeleteReview {
        DeleteReview::new(
            Arc::new(self.authorize_guest()),
            self.reviews.clone(),
            Arc::new(self.discard_detached_media()),
        )
    }

    pub fn add_review_event(&self) -> AddReviewEvent {
        AddReviewEvent::new(
            Arc::new(self.authorize_guest()),
            Arc::new(self.select_owned_media_ids()),
            self.reviews.clone(),
            Arc::new(self.present_reviews()),
            self.clock(),
        )
    }

    pub fn update_review_event(&self) -> UpdateReviewEvent {
        UpdateReviewEvent::new(
            Arc::new(self.authorize_guest()),
            Arc::new(self.select_owned_media_ids()),
            self.reviews.clone(),
            Arc::new(self.discard_detached_media()),
            Arc::new(self.present_reviews()),
            self.clock(),
        )
    }

    pub fn delete_review_event(&self) -> DeleteReviewEvent {
        DeleteReviewEvent::new(
            Arc::new(self.authorize_guest()),
            self.reviews.clone(),
            Arc::new(self.discard_detached_media()),
            Arc::new(self.present_reviews()),
            self.clock(),
        )
    }

    pub fn get_review(&self) -> GetReview {
        GetReview::new(
            self.reviews.clone(),
            Arc::new(self.list_visible_profile_ids()),
            Arc::new(self.filter_visible_reviews()),
            Arc::new(self.present_reviews()),
        )
    }

    pub fn list_reviews_by_target(&self) -> ListReviewsByTarget {
        ListReviewsByTarget::new(
            self.reviews.clone(),
            Arc::new(self.list_visible_profile_ids()),
            Arc::new(self.filter_visible_reviews()),
            Arc::new(self.present_reviews()),
        )
    }

    pub fn list_reviews_by_author(&self) -> ListReviewsByAuthor {
        ListReviewsByAuthor::new(
            self.reviews.clone(),
            Arc::new(self.list_visible_profile_ids()),
            Arc::new(self.filter_visible_reviews()),
            Arc::new(self.present_reviews()),
        )
    }

    pub fn list_my_reviews(&self) -> ListMyReviews {
        ListMyReviews::new(
            Arc::new(self.authorize_guest()),
            self.reviews.clone(),
            Arc::new(self.present_reviews()),
        )
    }

    pub fn list_recent_reviews(&self) -> ListRecentReviews {
        ListRecentReviews::new(
            self.reviews.clone(),
            Arc::new(self.filter_visible_reviews()),
            Arc::new(self.present_reviews()),
        )
    }

    fn list_visible_profile_ids(&self) -> ListVisibleProfileIds {
        ListVisibleProfileIds::new(self.profiles.clone())
    }

    fn clock(&self) -> Arc<FixedClock> {
        Arc::new(FixedClock::new(self.now))
    }

    fn select_owned_media_ids(&self) -> SelectOwnedMediaIds {
        SelectOwnedMediaIds::new(self.media.clone())
    }

    fn discard_detached_media(&self) -> DiscardDetachedMedia {
        DiscardDetachedMedia::new(self.media.clone(), self.storage.clone(), self.usage.clone())
    }

    pub fn authorize_guest(&self) -> AuthorizeGuest {
        AuthorizeGuest::new(Arc::new(GetAccountRole::new(self.accounts.clone())))
    }

    pub fn filter_visible_reviews(&self) -> FilterVisibleReviews {
        let visible = Arc::new(self.list_visible_profile_ids());
        let blocked = Arc::new(ListBlockedProfileIds::new(self.blocks.clone()));
        FilterVisibleReviews::new(
            visible.clone(),
            Arc::new(ListReachableProfileIds::new(visible, blocked.clone())),
            Arc::new(self.list_lock_passable_profile_ids()),
            blocked,
        )
    }

    pub fn present_reviews(&self) -> PresentReviews {
        let media_files = Arc::new(GetMediaFiles::new(
            self.media.clone(),
            self.storage.clone(),
            Arc::new(FixedClock::new(clock_time())),
        ));
        PresentReviews::new(
            Arc::new(SummarizeProfiles::new(
                self.profiles.clone(),
                media_files.clone(),
            )),
            Arc::new(self.list_lock_passable_profile_ids()),
            media_files,
        )
    }

    fn list_lock_passable_profile_ids(&self) -> ListLockPassableProfileIds {
        ListLockPassableProfileIds::new(
            Arc::new(ListLockedProfileIds::new(self.profiles.clone())),
            self.follows.clone(),
        )
    }
}

pub fn review_id(number: u128) -> ReviewId {
    ReviewId::new(Uuid::from_u128(
        0x0190a000_0000_7000_8000_000000001000 + number,
    ))
}

pub fn event_id(number: u128) -> EventId {
    EventId::new(Uuid::from_u128(
        0x0190a000_0000_7000_8000_000000002000 + number,
    ))
}

pub fn media_id(number: u128) -> MediaId {
    MediaId::new(Uuid::from_u128(
        0x0190a000_0000_7000_8000_000000003000 + number,
    ))
}

pub fn review(number: u128, author: Actor, target: Actor) -> Review {
    let at = DateTime::<Utc>::UNIX_EPOCH + Duration::days(20_000);
    let occurred_on = NaiveDate::from_ymd_opt(2026, 10, 1).unwrap();
    Review {
        id: review_id(number),
        author_account: author.account_id(),
        author_profile: author.profile_id(),
        target_profile: target.profile_id(),
        rating: None,
        last_occurred_on: occurred_on,
        last_activity_at: at,
        created_at: at,
        updated_at: at,
        events: vec![ReviewEvent {
            id: event_id(number),
            stage: Stage::Service,
            outcome: "satisfied".to_string(),
            tags: Vec::new(),
            note: None,
            occurred_on,
            media: Vec::new(),
            created_at: at,
            updated_at: at,
        }],
    }
}

pub fn with_media(mut review: Review, media: &[(MediaId, MediaKind)]) -> Review {
    review.events[0].media = media
        .iter()
        .map(|(id, kind)| EventMedia {
            id: *id,
            kind: *kind,
        })
        .collect();
    review
}

pub fn listed(review: Review) -> Listed<Review> {
    Listed {
        cursor: Cursor::new(format!("cursor-{}", review.id)),
        item: review,
    }
}

pub fn reservation_event() -> RawEventInput {
    RawEventInput {
        stage: Some(Stage::Reservation),
        outcome: "booked".to_string(),
        tags: vec!["quick_reply".to_string()],
        note: String::new(),
        occurred_on: "2026-10-01".to_string(),
        media: Vec::new(),
    }
}

pub fn service_event() -> RawEventInput {
    RawEventInput {
        stage: Some(Stage::Service),
        outcome: "satisfied".to_string(),
        tags: Vec::new(),
        note: String::new(),
        occurred_on: "2026-10-01".to_string(),
        media: Vec::new(),
    }
}

pub fn attaching(event: RawEventInput, media: &[(MediaId, &str)]) -> RawEventInput {
    RawEventInput {
        media: media
            .iter()
            .map(|(id, kind)| RawEventMedia {
                media_id: id.to_string(),
                media_type: kind.to_string(),
            })
            .collect(),
        ..event
    }
}

pub fn attached(view: &ReviewView, event: EventId) -> Vec<MediaId> {
    view.review
        .events
        .iter()
        .filter(|candidate| candidate.id == event)
        .flat_map(|candidate| candidate.media.iter().map(|item| item.id))
        .collect()
}

pub async fn create_by(fx: &Fixture, author: Actor, event: RawEventInput) -> ReviewView {
    fx.create_review()
        .call(author.acting(), OPEN_CAST.profile, None, event)
        .await
        .unwrap()
}
