use std::sync::Arc;

use application::footprints::ports::Visit;
use application::footprints::use_cases::{GetUnreadCount, ListFootprints, MarkRead, RecordVisit};
use application::notifications::use_cases::GetPreferences;
use application::profile::ports::ProfileRecord;
use application::social::use_cases::ListBlockedProfileIds;
use chrono::{DateTime, Duration, TimeZone, Utc};
use domain::footprints::values::VisitId;
use domain::notifications::values::Preferences;
use testing::footprints::FakeFootprintsRepository;
use testing::notifications::FakePreferenceRepository;
use testing::shared::FixedClock;
use testing::social::FakeBlockRepository;

use crate::profile::support::Fixture as ProfileFixture;
pub use crate::profile::support::{account, profile, record};

pub const VIEWER_ACCOUNT: &str = "0190a000-0000-7000-8000-0000000000b1";
pub const VISITOR_ACCOUNT: &str = "0190a000-0000-7000-8000-0000000000b2";
pub const VIEWER: &str = "0190a000-0000-7000-8000-000000000061";
pub const SIBLING: &str = "0190a000-0000-7000-8000-000000000062";
pub const VISITOR: &str = "0190a000-0000-7000-8000-000000000063";
pub const SECOND_VISITOR: &str = "0190a000-0000-7000-8000-000000000064";
pub const THIRD_VISITOR: &str = "0190a000-0000-7000-8000-000000000065";
pub const FOURTH_VISITOR: &str = "0190a000-0000-7000-8000-000000000066";
pub const FIFTH_VISITOR: &str = "0190a000-0000-7000-8000-000000000067";
pub const UNKNOWN: &str = "0190a000-0000-7000-8000-000000000068";

pub fn now() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 9, 9, 0, 0).unwrap()
}

pub type Breaker = (&'static str, fn(&Fixture));

pub struct Fixture {
    pub profile: ProfileFixture,
    pub footprints: Arc<FakeFootprintsRepository>,
    pub blocks: Arc<FakeBlockRepository>,
    pub preferences: Arc<FakePreferenceRepository>,
}

impl Fixture {
    pub fn new() -> Fixture {
        Fixture {
            profile: ProfileFixture::new(),
            footprints: Arc::new(FakeFootprintsRepository::new()),
            blocks: Arc::new(FakeBlockRepository::new()),
            preferences: Arc::new(FakePreferenceRepository::new()),
        }
    }

    pub fn populated() -> Fixture {
        let fx = Fixture::new();
        fx.add_profile(VIEWER_ACCOUNT, VIEWER, "viewer", "ビューア");
        fx.add_profile(VIEWER_ACCOUNT, SIBLING, "sibling", "シブリング");
        fx.add_profile(VISITOR_ACCOUNT, VISITOR, "mika", "みか");
        fx.add_profile(VISITOR_ACCOUNT, SECOND_VISITOR, "rin", "りん");
        fx.add_profile(VISITOR_ACCOUNT, THIRD_VISITOR, "sora", "そら");
        fx.add_profile(VISITOR_ACCOUNT, FOURTH_VISITOR, "kei", "けい");
        fx.add_profile(VISITOR_ACCOUNT, FIFTH_VISITOR, "mio", "みお");
        fx
    }

    pub fn add_profile(&self, owner: &str, id: &str, username: &str, display_name: &str) {
        self.profile.profiles.add(
            account(owner),
            ProfileRecord {
                username: Some(username.to_string()),
                display_name: Some(display_name.to_string()),
                ..record(id)
            },
        );
    }

    pub fn hide_profile(&self, id: &str) {
        self.profile.profiles.hide_profile(profile(id));
    }

    pub fn block(&self, blocker: &str, blocked: &str) {
        self.blocks.add(profile(blocker), profile(blocked));
    }

    pub fn stop_recording_visits(&self, id: &str) {
        self.preferences.insert(
            profile(id),
            Preferences {
                footprints_record_my_visits: false,
                ..Preferences::default()
            },
        );
    }

    pub fn seed_visit(&self, visitor: &str, visited: &str, minutes_ago: i64) -> Visit {
        self.seed_revisited(visitor, visited, minutes_ago, 1)
    }

    pub fn seed_revisited(
        &self,
        visitor: &str,
        visited: &str,
        minutes_ago: i64,
        visit_count: i32,
    ) -> Visit {
        self.footprints.seed_visit(Visit {
            id: VisitId::generate(),
            visitor: profile(visitor),
            visited: profile(visited),
            last_visited_at: now() - Duration::minutes(minutes_ago),
            visit_count,
        })
    }

    pub fn seed_read_at(&self, id: &str, minutes_ago: i64) {
        self.footprints
            .seed_read_state(profile(id), now() - Duration::minutes(minutes_ago));
    }

    pub fn seed_visitors(&self, count: u8) -> Vec<String> {
        (0..count)
            .map(|number| {
                let visitor = format!("0190a000-0000-7000-8000-0000000004{number:02x}");
                self.add_profile(VISITOR_ACCOUNT, &visitor, &format!("v{number}"), "訪問者");
                self.seed_visit(&visitor, VIEWER, i64::from(number) + 1);
                visitor
            })
            .collect()
    }

    pub fn record_visit(&self) -> RecordVisit {
        self.record_visit_at(now())
    }

    pub fn record_visit_at(&self, time: DateTime<Utc>) -> RecordVisit {
        RecordVisit::new(
            self.footprints.clone(),
            Arc::new(self.list_blocked_profile_ids()),
            Arc::new(GetPreferences::new(self.preferences.clone())),
            Arc::new(self.profile.get_visible_profile()),
            Arc::new(FixedClock::new(time)),
        )
    }

    pub fn list_footprints(&self) -> ListFootprints {
        ListFootprints::new(
            self.footprints.clone(),
            Arc::new(self.list_blocked_profile_ids()),
            Arc::new(self.profile.list_visible_profile_ids()),
            Arc::new(self.profile.summarize_profiles()),
        )
    }

    pub fn get_unread_count(&self) -> GetUnreadCount {
        GetUnreadCount::new(
            self.footprints.clone(),
            Arc::new(self.profile.list_visible_profile_ids()),
            Arc::new(self.list_blocked_profile_ids()),
        )
    }

    pub fn mark_read(&self) -> MarkRead {
        self.mark_read_at(now())
    }

    pub fn mark_read_at(&self, time: DateTime<Utc>) -> MarkRead {
        MarkRead::new(self.footprints.clone(), Arc::new(FixedClock::new(time)))
    }

    fn list_blocked_profile_ids(&self) -> ListBlockedProfileIds {
        ListBlockedProfileIds::new(self.blocks.clone())
    }
}
