use std::sync::Arc;

use application::identity::use_cases::GetAccountRole;
use application::media::use_cases::GetMediaFiles;
use application::profile::ports::ProfileRecord;
use application::profile::use_cases::{
    ListLockedProfileIds, ListVisibleProfileIds, SummarizeProfiles,
};
use application::review::use_cases::{
    AuthorizeGuest, FilterVisibleReviews, PresentReviews, Viewer,
};
use application::shared::{Cursor, Listed};
use application::social::use_cases::{
    ListBlockedProfileIds, ListLockPassableProfileIds, ListReachableProfileIds,
};
use chrono::{DateTime, Duration, NaiveDate, TimeZone, Utc};
use domain::identity::values::{AccountId, Role};
use domain::media::values::{MediaId, MediaKind};
use domain::profile::values::ProfileId;
use domain::review::entities::{Review, ReviewEvent};
use domain::review::values::{EventId, EventMedia, ReviewId, Stage};
use testing::identity::FakeAccountRepository;
use testing::media::{FakeMediaRepository, FakeMediaStorage};
use testing::profile::FakeProfileRepository;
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
pub const UNKNOWN_ACCOUNT: &str = "0190a000-0000-7000-8000-0000000000a9";

const ACTORS: [Actor; 6] = [
    LOCKED_CAST,
    OPEN_CAST,
    GUEST,
    LOCKED_GUEST,
    LOCKED_GUEST_ALT,
    VIEWER,
];

impl Actor {
    pub fn account_id(&self) -> AccountId {
        account(self.account)
    }

    pub fn profile_id(&self) -> ProfileId {
        profile(self.profile)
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

fn clock_time() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 1, 9, 30, 15).unwrap()
}

pub struct Fixture {
    pub profiles: Arc<FakeProfileRepository>,
    pub blocks: Arc<FakeBlockRepository>,
    pub follows: Arc<FakeFollowRepository>,
    pub media: Arc<FakeMediaRepository>,
    pub storage: Arc<FakeMediaStorage>,
    pub accounts: Arc<FakeAccountRepository>,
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
        };
        for actor in ACTORS {
            fx.profiles.add(actor.account_id(), actor.record());
            let role = if actor.cast { Role::Cast } else { Role::Guest };
            fx.accounts.add(actor.account_id(), role);
        }
        fx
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

    pub fn authorize_guest(&self) -> AuthorizeGuest {
        AuthorizeGuest::new(Arc::new(GetAccountRole::new(self.accounts.clone())))
    }

    pub fn filter_visible_reviews(&self) -> FilterVisibleReviews {
        let visible = Arc::new(ListVisibleProfileIds::new(self.profiles.clone()));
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
