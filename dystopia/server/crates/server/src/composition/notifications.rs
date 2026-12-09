use std::sync::Arc;

use application::notifications::ports::PushSender;
use application::notifications::use_cases::{
    ClaimPushEndpoint, GetPreferences, GetPushConfig, GetPushSubscriptionStatus, GetUnreadCount,
    ListNotifications, MarkAllRead, MarkRead, RegisterPushSubscription, SendPush,
    UnregisterPushSubscription, UpdatePreferences,
};
use infrastructure::postgres::notifications::{
    PgNotificationRepository, PgPreferenceRepository, PgPushSubscriptionRepository,
};
use infrastructure::system::SystemClock;
use infrastructure::web_push::WebPushSender;
use presentation::grpc::notifications::handlers::NotificationHandler;
use presentation::grpc::stub::notifications::v1::notification_service_server::NotificationServiceServer;
use sqlx::PgPool;

use super::profile::ProfileUseCases;
use crate::vars::{VarError, Vars};

pub struct NotificationsUseCases {
    pub list_notifications: ListNotifications,
    pub get_unread_count: Arc<GetUnreadCount>,
    pub mark_read: MarkRead,
    pub mark_all_read: MarkAllRead,
    pub get_preferences: Arc<GetPreferences>,
    pub update_preferences: UpdatePreferences,
    pub get_push_config: GetPushConfig,
    pub register_push_subscription: RegisterPushSubscription,
    pub unregister_push_subscription: UnregisterPushSubscription,
    pub get_push_subscription_status: GetPushSubscriptionStatus,
    pub claim_push_endpoint: ClaimPushEndpoint,
    pub send_push: Arc<SendPush>,
}

pub fn use_cases(
    vars: &Vars,
    pool: &PgPool,
    profile: &ProfileUseCases,
) -> Result<NotificationsUseCases, VarError> {
    let sender = push_sender(vars)?;
    let notifications = Arc::new(PgNotificationRepository::new(pool.clone()));
    let preferences = Arc::new(PgPreferenceRepository::new(pool.clone()));
    let subscriptions = Arc::new(PgPushSubscriptionRepository::new(pool.clone()));
    let clock = Arc::new(SystemClock);
    let get_preferences = Arc::new(GetPreferences::new(preferences.clone()));
    let unread = Arc::new(GetUnreadCount::new(
        notifications.clone(),
        profile.list_visible_profile_ids.clone(),
    ));
    let send_push = Arc::new(SendPush::new(
        sender.clone(),
        get_preferences.clone(),
        profile.get_visible_profile.clone(),
        profile.list_account_visible_profile_ids.clone(),
        subscriptions.clone(),
    ));
    Ok(NotificationsUseCases {
        list_notifications: ListNotifications::new(
            notifications.clone(),
            profile.list_visible_profile_ids.clone(),
            profile.summarize_profiles.clone(),
            unread.clone(),
        ),
        get_unread_count: unread,
        mark_read: MarkRead::new(notifications.clone(), clock.clone()),
        mark_all_read: MarkAllRead::new(notifications, clock.clone()),
        get_preferences,
        update_preferences: UpdatePreferences::new(preferences, clock.clone()),
        get_push_config: GetPushConfig::new(sender),
        register_push_subscription: RegisterPushSubscription::new(subscriptions.clone(), clock),
        unregister_push_subscription: UnregisterPushSubscription::new(subscriptions.clone()),
        get_push_subscription_status: GetPushSubscriptionStatus::new(subscriptions.clone()),
        claim_push_endpoint: ClaimPushEndpoint::new(subscriptions),
        send_push,
    })
}

fn push_sender(vars: &Vars) -> Result<Option<Arc<dyn PushSender>>, VarError> {
    // Blank counts as unset, like Ruby's `strip.empty?`, so whitespace does not fail startup.
    let set = |key| vars.optional(key).filter(|value| !value.trim().is_empty());
    // FALLBACK: Without both VAPID settings nothing is sent and the public key is empty, as in Ruby.
    let (Some(private_key), Some(subject)) = (set("VAPID_PRIVATE_KEY"), set("VAPID_SUBJECT"))
    else {
        return Ok(None);
    };
    let sender =
        WebPushSender::new(&private_key, subject).map_err(|_| VarError::InvalidSecret {
            key: "VAPID_PRIVATE_KEY",
            expected: "a P-256 private key PEM",
        })?;
    Ok(Some(Arc::new(sender)))
}

pub fn service(
    notifications: NotificationsUseCases,
) -> NotificationServiceServer<NotificationHandler> {
    NotificationServiceServer::new(NotificationHandler::new(
        notifications.list_notifications,
        notifications.get_unread_count,
        notifications.mark_read,
        notifications.mark_all_read,
        notifications.get_preferences,
        notifications.update_preferences,
        notifications.get_push_config,
        notifications.register_push_subscription,
        notifications.unregister_push_subscription,
        notifications.get_push_subscription_status,
        notifications.claim_push_endpoint,
    ))
}
