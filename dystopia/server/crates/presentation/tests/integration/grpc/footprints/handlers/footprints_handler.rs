use std::collections::HashMap;
use std::sync::atomic::Ordering;

use application::footprints::ports::Visit;
use chrono::{Duration, TimeZone, Utc};
use domain::footprints::values::VisitId;
use domain::notifications::values::Preferences;
use presentation::grpc::stub::footprints::v1 as pb;
use presentation::grpc::stub::profile::v1 as profile_pb;
use tonic::{Code, Status};

use crate::grpc::footprints::support::{
    Actor, CAST, FootprintsHarness, GUEST, OTHER_CAST, PRIVATE_GUEST, now,
};
use crate::support::with_headers;

const ROLE_GUEST: i32 = 1;
const ROLE_CAST: i32 = 2;

impl FootprintsHarness {
    async fn visit(&self, actor: Actor, visited: &str) -> Result<(), Status> {
        let message = pb::RecordVisitRequest {
            visited_profile_id: visited.to_string(),
        };
        self.client()
            .record_visit(self.as_profile(actor, message))
            .await?;
        Ok(())
    }

    async fn footprints(&self, actor: Actor) -> Result<pb::ListFootprintsResponse, Status> {
        self.footprints_page(actor, 0, "").await
    }

    async fn footprints_page(
        &self,
        actor: Actor,
        limit: i32,
        cursor: &str,
    ) -> Result<pb::ListFootprintsResponse, Status> {
        let message = pb::ListFootprintsRequest {
            limit,
            cursor: cursor.to_string(),
        };
        let response = self
            .client()
            .list_footprints(self.as_profile(actor, message))
            .await?;
        Ok(response.into_inner())
    }

    async fn unread(&self, actor: Actor) -> Result<i32, Status> {
        let response = self
            .client()
            .get_unread_count(self.as_profile(actor, pb::GetUnreadCountRequest {}))
            .await?;
        Ok(response.into_inner().count)
    }

    async fn mark_read(&self, actor: Actor) -> Result<(), Status> {
        self.client()
            .mark_read(self.as_profile(actor, pb::MarkReadRequest {}))
            .await?;
        Ok(())
    }

    fn stop_recording_visits(&self, actor: Actor) {
        self.preferences.insert(
            actor.profile_id(),
            Preferences {
                footprints_record_my_visits: false,
                ..Preferences::default()
            },
        );
    }
}

fn visitors(response: &pb::ListFootprintsResponse) -> Vec<(String, i32, bool, i32)> {
    let mut visitors: Vec<_> = response
        .footprints
        .iter()
        .map(|footprint| {
            let visitor = footprint.visitor.as_ref().unwrap();
            (
                visitor.profile_id.clone(),
                visitor.role,
                footprint.is_unread,
                footprint.visit_count,
            )
        })
        .collect();
    visitors.sort();
    visitors
}

#[tokio::test]
async fn records_a_visit_from_the_acting_profile_to_the_visited_profile() {
    let harness = FootprintsHarness::new();

    harness.visit(GUEST, CAST.profile).await.unwrap();
    harness.visit(GUEST, CAST.profile).await.unwrap();

    assert_eq!(harness.footprints.stored_visit_count(), 1);
    let stored = harness
        .footprints
        .stored_visit(GUEST.profile_id(), CAST.profile_id())
        .unwrap();
    assert_eq!(stored.visit_count, 2);
}

#[tokio::test]
async fn lists_the_visitors_with_their_role_and_clears_the_unread_state() {
    let harness = FootprintsHarness::new();
    harness.visit(GUEST, CAST.profile).await.unwrap();
    harness.visit(OTHER_CAST, CAST.profile).await.unwrap();
    let mut expected = vec![
        (OTHER_CAST.profile.to_string(), ROLE_CAST, true, 1),
        (GUEST.profile.to_string(), ROLE_GUEST, true, 1),
    ];
    expected.sort();

    let listed = harness.footprints(CAST).await.unwrap();
    assert_eq!(visitors(&listed), expected);
    assert_eq!(harness.unread(CAST).await.unwrap(), 2);

    harness.mark_read(CAST).await.unwrap();

    assert!(
        harness
            .footprints
            .stored_read_state(CAST.profile_id())
            .is_some()
    );
    assert_eq!(harness.unread(CAST).await.unwrap(), 0);
    let read = harness.footprints(CAST).await.unwrap();
    assert!(read.footprints.iter().all(|footprint| !footprint.is_unread));
    assert_eq!(read.footprints.len(), 2);
    assert!(
        harness
            .footprints(GUEST)
            .await
            .unwrap()
            .footprints
            .is_empty()
    );
    assert_eq!(harness.unread(GUEST).await.unwrap(), 0);
}

#[tokio::test]
async fn lists_the_most_recent_visitor_first() {
    let harness = FootprintsHarness::new();
    for (visitor, minutes_ago) in [(GUEST, 10), (OTHER_CAST, 1), (PRIVATE_GUEST, 5)] {
        harness.footprints.seed_visit(Visit {
            id: VisitId::generate(),
            visitor: visitor.profile_id(),
            visited: CAST.profile_id(),
            last_visited_at: now() - Duration::minutes(minutes_ago),
            visit_count: 1,
        });
    }

    let listed = harness.footprints(CAST).await.unwrap();

    let order: Vec<_> = listed
        .footprints
        .iter()
        .map(|footprint| footprint.visitor.as_ref().unwrap().profile_id.as_str())
        .collect();
    assert_eq!(
        order,
        vec![OTHER_CAST.profile, PRIVATE_GUEST.profile, GUEST.profile]
    );
}

#[tokio::test]
async fn returns_the_visitor_as_a_summary_that_tells_whether_the_visitor_is_private() {
    let harness = FootprintsHarness::new();
    harness.visit(PRIVATE_GUEST, CAST.profile).await.unwrap();
    harness.visit(GUEST, CAST.profile).await.unwrap();

    let listed = harness.footprints(CAST).await.unwrap();

    let summaries: HashMap<String, profile_pb::ProfileSummary> = listed
        .footprints
        .into_iter()
        .map(|footprint| {
            let visitor = footprint.visitor.unwrap();
            (visitor.profile_id.clone(), visitor)
        })
        .collect();
    assert!(summaries[PRIVATE_GUEST.profile].is_private);
    assert!(!summaries[GUEST.profile].is_private);
}

#[tokio::test]
async fn keeps_one_profiles_read_state_from_clearing_anothers_unread_footprints() {
    let harness = FootprintsHarness::new();
    harness.visit(GUEST, CAST.profile).await.unwrap();
    harness.mark_read(OTHER_CAST).await.unwrap();

    assert_eq!(harness.unread(CAST).await.unwrap(), 1);
    let before = harness.footprints(CAST).await.unwrap();
    assert_eq!(
        before
            .footprints
            .iter()
            .map(|footprint| footprint.is_unread)
            .collect::<Vec<_>>(),
        vec![true]
    );

    harness.mark_read(CAST).await.unwrap();

    assert!(
        harness
            .footprints
            .stored_read_state(CAST.profile_id())
            .is_some()
    );
    assert!(
        harness
            .footprints
            .stored_read_state(OTHER_CAST.profile_id())
            .is_some()
    );
    assert_eq!(harness.unread(CAST).await.unwrap(), 0);
}

#[tokio::test]
async fn decides_whether_to_record_a_visit_from_the_visitors_setting_not_the_visited_profiles() {
    let harness = FootprintsHarness::new();
    harness.stop_recording_visits(GUEST);
    harness.stop_recording_visits(CAST);

    harness.visit(GUEST, CAST.profile).await.unwrap();
    harness.visit(OTHER_CAST, CAST.profile).await.unwrap();

    assert_eq!(harness.footprints.stored_visit_count(), 1);
    assert!(
        harness
            .footprints
            .stored_visit(OTHER_CAST.profile_id(), CAST.profile_id())
            .is_some()
    );
}

#[tokio::test]
async fn list_footprints_sends_last_visited_at_with_nanos() {
    let harness = FootprintsHarness::new();
    harness.footprints.seed_visit(Visit {
        id: VisitId::generate(),
        visitor: GUEST.profile_id(),
        visited: CAST.profile_id(),
        last_visited_at: Utc.timestamp_opt(1_764_925_200, 123_456_000).unwrap(),
        visit_count: 3,
    });

    let listed = harness.footprints(CAST).await.unwrap();

    assert_eq!(
        listed.footprints[0].last_visited_at,
        Some(prost_types::Timestamp {
            seconds: 1_764_925_200,
            nanos: 123_456_000,
        })
    );
    assert_eq!(listed.footprints[0].visit_count, 3);
}

#[tokio::test]
async fn pages_the_footprints_with_the_cursor() {
    let harness = FootprintsHarness::new();
    for (visitor, minutes_ago) in [(GUEST, 3), (OTHER_CAST, 2), (PRIVATE_GUEST, 1)] {
        harness.footprints.seed_visit(Visit {
            id: VisitId::generate(),
            visitor: visitor.profile_id(),
            visited: CAST.profile_id(),
            last_visited_at: now() - Duration::minutes(minutes_ago),
            visit_count: 1,
        });
    }

    let first = harness.footprints_page(CAST, 2, "").await.unwrap();
    let second = harness
        .footprints_page(CAST, 2, &first.next_cursor)
        .await
        .unwrap();

    assert_eq!(first.footprints.len(), 2);
    assert!(first.has_more);
    assert!(!first.next_cursor.is_empty());
    assert_eq!(second.footprints.len(), 1);
    assert!(!second.has_more);
    assert_eq!(second.next_cursor, "");
    assert_eq!(
        second.footprints[0].visitor.as_ref().unwrap().profile_id,
        GUEST.profile
    );
}

#[tokio::test]
async fn refuses_every_rpc_without_a_caller() {
    let harness = FootprintsHarness::new();
    let mut client = harness.client();

    let statuses = [
        (
            client
                .record_visit(with_headers(pb::RecordVisitRequest::default(), &[]))
                .await
                .unwrap_err(),
            "record_visit",
        ),
        (
            client
                .list_footprints(with_headers(pb::ListFootprintsRequest::default(), &[]))
                .await
                .unwrap_err(),
            "list_footprints",
        ),
        (
            client
                .get_unread_count(with_headers(pb::GetUnreadCountRequest::default(), &[]))
                .await
                .unwrap_err(),
            "get_unread_count",
        ),
        (
            client
                .mark_read(with_headers(pb::MarkReadRequest::default(), &[]))
                .await
                .unwrap_err(),
            "mark_read",
        ),
    ];

    for (status, rpc) in statuses {
        assert_eq!(status.code(), Code::Unauthenticated, "{rpc}");
        assert_eq!(status.message(), "Authentication required", "{rpc}");
    }
}

struct Expected {
    scenario: &'static str,
    status: Status,
    code: Code,
    message: &'static str,
}

fn expected(
    scenario: &'static str,
    outcome: Result<impl Sized, Status>,
    code: Code,
    message: &'static str,
) -> Expected {
    Expected {
        scenario,
        status: outcome.err().expect(scenario),
        code,
        message,
    }
}

#[tokio::test]
async fn every_use_case_error_maps_to_ruby_status() {
    let broken = FootprintsHarness::new();
    broken.footprints.erroring.store(true, Ordering::SeqCst);
    let unreachable_preferences = FootprintsHarness::new();
    unreachable_preferences
        .preferences
        .erroring
        .store(true, Ordering::SeqCst);
    let internal = "Internal error";

    let cases = vec![
        expected(
            "record_visit: footprints port",
            broken.visit(GUEST, CAST.profile).await,
            Code::Internal,
            internal,
        ),
        expected(
            "record_visit: preferences port",
            unreachable_preferences.visit(GUEST, CAST.profile).await,
            Code::Internal,
            internal,
        ),
        expected(
            "list_footprints: port",
            broken.footprints(CAST).await,
            Code::Internal,
            internal,
        ),
        expected(
            "get_unread_count: port",
            broken.unread(CAST).await,
            Code::Internal,
            internal,
        ),
        expected(
            "mark_read: port",
            broken.mark_read(CAST).await,
            Code::Internal,
            internal,
        ),
    ];

    for case in cases {
        assert_eq!(case.status.code(), case.code, "{}", case.scenario);
        assert_eq!(case.status.message(), case.message, "{}", case.scenario);
    }
}
