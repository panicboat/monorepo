use application::notifications::use_cases::{NotificationPage, NotificationView};
use domain::notifications::values::{NotificationType, Preferences};

use crate::grpc::profile::presenters::ProfileSummaryPresenter;
use crate::grpc::shared::timestamp::protobuf_timestamp;
use crate::grpc::stub::notifications::v1 as pb;

pub struct NotificationPresenter;

impl NotificationPresenter {
    pub fn notification(view: &NotificationView) -> pb::Notification {
        let notification = &view.notification;
        pb::Notification {
            id: notification.id.to_string(),
            r#type: NotificationPresenter::kind(notification.kind) as i32,
            target_resource_id: notification.target_resource_id.clone(),
            actor_count: notification.actor_count,
            latest_actor: view.actor.as_ref().map(ProfileSummaryPresenter::summary),
            latest_event_at: Some(protobuf_timestamp(notification.latest_event_at)),
            read_at: notification.read_at.map(protobuf_timestamp),
            // FALLBACK: A notification without a post carries an empty target_post_id, as in Ruby.
            target_post_id: notification.target_post_id.clone().unwrap_or_default(),
        }
    }

    pub fn list(page: &NotificationPage) -> pb::ListNotificationsResponse {
        pb::ListNotificationsResponse {
            notifications: page
                .items
                .iter()
                .map(NotificationPresenter::notification)
                .collect(),
            next_cursor: page
                .next_cursor
                .as_ref()
                .map_or_else(String::new, |cursor| cursor.as_str().to_string()),
            has_more: page.has_more,
            unread_count: page.unread_count,
        }
    }

    pub fn preferences(preferences: &Preferences) -> pb::NotificationPreferences {
        pb::NotificationPreferences {
            comment: preferences.comment,
            like: preferences.like,
            reply: preferences.reply,
            follow: preferences.follow,
            mention: preferences.mention,
            message: preferences.message,
            footprint_unread_badge: preferences.footprint_unread_badge,
            footprints_record_my_visits: preferences.footprints_record_my_visits,
            quote: preferences.quote,
        }
    }

    fn kind(kind: NotificationType) -> pb::NotificationType {
        match kind {
            NotificationType::Like => pb::NotificationType::Like,
            NotificationType::Comment => pb::NotificationType::Comment,
            NotificationType::Reply => pb::NotificationType::Reply,
            NotificationType::FollowRequest => pb::NotificationType::FollowRequest,
            NotificationType::Follow => pb::NotificationType::Follow,
            NotificationType::Mention => pb::NotificationType::Mention,
            NotificationType::Quote => pb::NotificationType::Quote,
            // The proto has no message type, so Ruby's type_to_enum sends it as unspecified.
            NotificationType::Message => pb::NotificationType::Unspecified,
        }
    }
}
