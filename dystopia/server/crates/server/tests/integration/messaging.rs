use presentation::grpc::stub::messaging::v1 as pb;
use presentation::grpc::stub::messaging::v1::messaging_service_client::MessagingServiceClient;
use testing::shared::postgres::{Cleanup, database_url, pool, set_account_role};
use tonic::Code;
use tonic::transport::Channel;

use crate::support::{Serving, as_profile, serve, server};

const CAST_ROLE: i32 = 2;

async fn client(serving: &Serving) -> MessagingServiceClient<Channel> {
    MessagingServiceClient::connect(format!("http://{}", serving.address))
        .await
        .unwrap()
}

#[tokio::test]
async fn serves_the_messaging_rpcs_over_the_database() {
    let pool = pool().await;
    let cleanup = Cleanup::new();
    let (cast_account, cast) = cleanup.create_profile(&pool).await;
    let (guest_account, guest) = cleanup.create_profile(&pool).await;
    set_account_role(&pool, cast_account, CAST_ROLE).await;
    cleanup.track_messaging_profile(cast);
    cleanup.track_messaging_profile(guest);
    let serving = serve(
        server()
            .env("DATABASE_URL", database_url())
            .env("SERVER_BIND_ADDRESS", "127.0.0.1:0"),
    );
    let mut client = client(&serving).await;

    let sent = client
        .send_message(as_profile(
            pb::SendMessageRequest {
                thread_id: String::new(),
                recipient_profile_id: guest.to_string(),
                content: "hello".to_string(),
            },
            cast_account,
            cast,
        ))
        .await
        .unwrap()
        .into_inner();
    let cast_threads = client
        .list_threads(as_profile(
            pb::ListThreadsRequest::default(),
            cast_account,
            cast,
        ))
        .await
        .unwrap()
        .into_inner();
    let guest_threads = client
        .list_threads(as_profile(
            pb::ListThreadsRequest::default(),
            guest_account,
            guest,
        ))
        .await
        .unwrap()
        .into_inner();
    let messages = client
        .list_messages(as_profile(
            pb::ListMessagesRequest {
                thread_id: sent.thread_id.clone(),
                limit: 0,
                cursor: String::new(),
            },
            guest_account,
            guest,
        ))
        .await
        .unwrap()
        .into_inner();
    let detail = client
        .get_thread(as_profile(
            pb::GetThreadRequest {
                thread_id: sent.thread_id.clone(),
            },
            guest_account,
            guest,
        ))
        .await
        .unwrap()
        .into_inner();
    let refused = client
        .send_message(as_profile(
            pb::SendMessageRequest {
                thread_id: sent.thread_id.clone(),
                recipient_profile_id: String::new(),
                content: "without a follow".to_string(),
            },
            guest_account,
            guest,
        ))
        .await
        .unwrap_err();
    client
        .mark_read(as_profile(
            pb::MarkReadRequest {
                thread_id: sent.thread_id.clone(),
                message_id: messages.messages[0].id.clone(),
            },
            guest_account,
            guest,
        ))
        .await
        .unwrap();
    let unread = client
        .get_total_unread_count(as_profile(
            pb::GetTotalUnreadCountRequest {},
            guest_account,
            guest,
        ))
        .await
        .unwrap()
        .into_inner()
        .count;

    assert_eq!(sent.message.unwrap().sender_profile_id, cast.to_string());
    assert_eq!(
        cast_threads.threads[0]
            .counterpart
            .as_ref()
            .unwrap()
            .profile_id,
        guest.to_string()
    );
    assert_eq!(cast_threads.total_unread_count, 0);
    assert_eq!(guest_threads.threads[0].unread_count, 1);
    assert_eq!(guest_threads.total_unread_count, 1);
    assert_eq!(messages.messages.len(), 1);
    assert_eq!(messages.messages[0].content, "hello");
    assert_eq!(
        detail.send_restriction,
        pb::SendRestriction::FollowRequired as i32
    );
    assert_eq!(refused.code(), Code::FailedPrecondition);
    assert_eq!(
        refused.metadata().get("error-reason").unwrap(),
        "follow_required"
    );
    assert_eq!(unread, 0);
}
