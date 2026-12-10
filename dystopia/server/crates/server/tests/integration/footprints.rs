use presentation::grpc::stub::footprints::v1 as pb;
use presentation::grpc::stub::footprints::v1::footprints_service_client::FootprintsServiceClient;
use testing::shared::postgres::{Cleanup, database_url, pool, set_account_role};
use tonic::transport::Channel;

use crate::support::{Serving, as_profile, serve, server};

const CAST_ROLE: i32 = 2;

async fn client(serving: &Serving) -> FootprintsServiceClient<Channel> {
    FootprintsServiceClient::connect(format!("http://{}", serving.address))
        .await
        .unwrap()
}

#[tokio::test]
async fn serves_the_footprints_rpcs_over_the_database() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let (cast_account, cast) = cleanup.create_profile(&pool).await;
    let (guest_account, guest) = cleanup.create_profile(&pool).await;
    set_account_role(&pool, cast_account, CAST_ROLE).await;
    cleanup.track_footprints_profile(cast);
    cleanup.track_footprints_profile(guest);
    let serving = serve(
        server()
            .env("DATABASE_URL", database_url())
            .env("SERVER_BIND_ADDRESS", "127.0.0.1:0"),
    );
    let mut client = client(&serving).await;

    for visited in [
        cast.to_string(),
        cast.to_string(),
        "not-a-profile".to_string(),
    ] {
        client
            .record_visit(as_profile(
                pb::RecordVisitRequest {
                    visited_profile_id: visited,
                },
                guest_account,
                guest,
            ))
            .await
            .unwrap();
    }
    let listed = client
        .list_footprints(as_profile(
            pb::ListFootprintsRequest::default(),
            cast_account,
            cast,
        ))
        .await
        .unwrap()
        .into_inner();
    let unread_before = client
        .get_unread_count(as_profile(pb::GetUnreadCountRequest {}, cast_account, cast))
        .await
        .unwrap()
        .into_inner()
        .count;
    client
        .mark_read(as_profile(pb::MarkReadRequest {}, cast_account, cast))
        .await
        .unwrap();
    let unread_after = client
        .get_unread_count(as_profile(pb::GetUnreadCountRequest {}, cast_account, cast))
        .await
        .unwrap()
        .into_inner()
        .count;
    let read = client
        .list_footprints(as_profile(
            pb::ListFootprintsRequest::default(),
            cast_account,
            cast,
        ))
        .await
        .unwrap()
        .into_inner();

    assert_eq!(listed.footprints.len(), 1);
    assert_eq!(
        listed.footprints[0].visitor.as_ref().unwrap().profile_id,
        guest.to_string()
    );
    assert_eq!(listed.footprints[0].visit_count, 2);
    assert!(listed.footprints[0].is_unread);
    assert!(listed.footprints[0].last_visited_at.is_some());
    assert!(!listed.has_more);
    assert_eq!(unread_before, 1);
    assert_eq!(unread_after, 0);
    assert!(!read.footprints[0].is_unread);
}
