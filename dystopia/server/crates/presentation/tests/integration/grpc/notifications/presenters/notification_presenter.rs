use application::notifications::ports::Notification;
use application::notifications::use_cases::{NotificationPage, NotificationView};
use application::profile::use_cases::ProfileSummary;
use application::shared::Cursor;
use chrono::{TimeZone, Utc};
use domain::notifications::values::{NotificationId, NotificationType, Preferences};
use domain::profile::values::ProfileId;
use presentation::grpc::notifications::presenters::NotificationPresenter;
use presentation::grpc::stub::notifications::v1 as pb;
use presentation::grpc::stub::profile::v1 as profile_pb;

const ID: &str = "0190a000-0000-7000-8000-0000000000a9";
const RECIPIENT: &str = "0190a000-0000-7000-8000-000000000061";
const ACTOR: &str = "0190a000-0000-7000-8000-000000000062";
const TARGET: &str = "0190a000-0000-7000-8000-0000000000b9";
const POST: &str = "0190a000-0000-7000-8000-0000000000c9";

fn notification(kind: NotificationType) -> Notification {
    Notification {
        id: NotificationId::parse(ID).unwrap(),
        recipient: ProfileId::parse(RECIPIENT).unwrap(),
        kind,
        target_resource_id: TARGET.to_string(),
        actor_count: 3,
        latest_actor: ProfileId::parse(ACTOR).unwrap(),
        latest_event_at: Utc.timestamp_opt(1_764_925_200, 123_456_000).unwrap(),
        read_at: None,
        target_post_id: None,
    }
}

fn actor() -> ProfileSummary {
    ProfileSummary {
        profile_id: ProfileId::parse(ACTOR).unwrap(),
        username: "actor".to_string(),
        display_name: "Actor".to_string(),
        avatar_url: "https://cdn.test/a.jpg".to_string(),
        is_private: true,
        role: 2,
        industry: "bar".to_string(),
    }
}

fn view(notification: Notification, actor: Option<ProfileSummary>) -> NotificationView {
    NotificationView {
        notification,
        actor,
    }
}

#[test]
fn presents_an_unread_notification_without_a_post() {
    let presented = NotificationPresenter::notification(&view(
        notification(NotificationType::Like),
        Some(actor()),
    ));

    assert_eq!(
        presented,
        pb::Notification {
            id: ID.to_string(),
            r#type: pb::NotificationType::Like as i32,
            target_resource_id: TARGET.to_string(),
            actor_count: 3,
            latest_actor: Some(profile_pb::ProfileSummary {
                profile_id: ACTOR.to_string(),
                username: "actor".to_string(),
                display_name: "Actor".to_string(),
                avatar_url: "https://cdn.test/a.jpg".to_string(),
                is_private: true,
                role: 2,
                industry: "bar".to_string(),
            }),
            latest_event_at: Some(prost_types::Timestamp {
                seconds: 1_764_925_200,
                nanos: 123_456_000,
            }),
            read_at: None,
            target_post_id: String::new(),
        }
    );
}

#[test]
fn presents_the_read_time_and_the_post_of_a_read_notification() {
    let read = Notification {
        read_at: Some(Utc.timestamp_opt(1_764_928_800, 0).unwrap()),
        target_post_id: Some(POST.to_string()),
        ..notification(NotificationType::Comment)
    };

    let presented = NotificationPresenter::notification(&view(read, None));

    assert_eq!(
        presented.read_at,
        Some(prost_types::Timestamp {
            seconds: 1_764_928_800,
            nanos: 0,
        })
    );
    assert_eq!(presented.target_post_id, POST);
    assert_eq!(presented.latest_actor, None);
}

#[test]
fn maps_each_type_like_ruby_and_a_message_to_unspecified() {
    let cases = [
        (NotificationType::Like, pb::NotificationType::Like),
        (NotificationType::Comment, pb::NotificationType::Comment),
        (NotificationType::Reply, pb::NotificationType::Reply),
        (
            NotificationType::FollowRequest,
            pb::NotificationType::FollowRequest,
        ),
        (NotificationType::Follow, pb::NotificationType::Follow),
        (NotificationType::Mention, pb::NotificationType::Mention),
        (NotificationType::Quote, pb::NotificationType::Quote),
        (NotificationType::Message, pb::NotificationType::Unspecified),
    ];

    for (kind, expected) in cases {
        let presented = NotificationPresenter::notification(&view(notification(kind), None));

        assert_eq!(presented.r#type, expected as i32, "{kind:?}");
    }
}

#[test]
fn presents_a_page_with_or_without_a_next_cursor() {
    let page = |next_cursor: Option<Cursor>| NotificationPage {
        items: vec![view(notification(NotificationType::Like), None)],
        next_cursor,
        has_more: true,
        unread_count: 7,
    };

    let last = NotificationPresenter::list(&page(None));
    let more = NotificationPresenter::list(&page(Some(Cursor::new("next".to_string()))));

    assert_eq!(last.notifications.len(), 1);
    assert_eq!(last.next_cursor, "");
    assert!(last.has_more);
    assert_eq!(last.unread_count, 7);
    assert_eq!(more.next_cursor, "next");
}

#[test]
fn presents_every_preference() {
    let preferences = Preferences {
        comment: false,
        like: true,
        reply: false,
        follow: true,
        mention: false,
        quote: true,
        message: false,
        footprint_unread_badge: true,
        footprints_record_my_visits: false,
    };

    assert_eq!(
        NotificationPresenter::preferences(&preferences),
        pb::NotificationPreferences {
            comment: false,
            like: true,
            reply: false,
            follow: true,
            mention: false,
            message: false,
            footprint_unread_badge: true,
            footprints_record_my_visits: false,
            quote: true,
        }
    );
}
