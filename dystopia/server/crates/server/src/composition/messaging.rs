use std::sync::Arc;

use application::messaging::use_cases::{
    CheckSendRestriction, GetOrCreateThread, GetThread, GetTotalUnreadCount, ListMessages,
    ListThreads, MarkRead, PresentThreads, SendMessage,
};
use infrastructure::postgres::messaging::PgMessagingRepository;
use infrastructure::system::SystemClock;
use presentation::grpc::messaging::handlers::MessagingHandler;
use presentation::grpc::stub::messaging::v1::messaging_service_server::MessagingServiceServer;
use sqlx::PgPool;

use super::notifications::NotificationsUseCases;
use super::profile::ProfileUseCases;
use super::social::SocialUseCases;

pub struct MessagingUseCases {
    pub send_message: SendMessage,
    pub list_threads: ListThreads,
    pub get_or_create_thread: GetOrCreateThread,
    pub get_thread: GetThread,
    pub list_messages: ListMessages,
    pub mark_read: MarkRead,
    pub get_total_unread_count: Arc<GetTotalUnreadCount>,
}

pub fn use_cases(
    pool: &PgPool,
    profile: &ProfileUseCases,
    social: &SocialUseCases,
    notifications: &NotificationsUseCases,
) -> MessagingUseCases {
    let messages = Arc::new(PgMessagingRepository::new(pool.clone()));
    let clock = Arc::new(SystemClock);
    let restriction = Arc::new(CheckSendRestriction::new(
        social.list_blocked_profile_ids.clone(),
        profile.get_visible_role.clone(),
        social.follows_approved.clone(),
    ));
    let present = Arc::new(PresentThreads::new(
        messages.clone(),
        profile.summarize_profiles.clone(),
    ));
    let total_unread = Arc::new(GetTotalUnreadCount::new(
        messages.clone(),
        profile.list_visible_profile_ids.clone(),
    ));
    MessagingUseCases {
        send_message: SendMessage::new(
            messages.clone(),
            profile.get_visible_profile.clone(),
            restriction.clone(),
            notifications.send_push.clone(),
            clock.clone(),
        ),
        list_threads: ListThreads::new(messages.clone(), present.clone(), total_unread.clone()),
        get_or_create_thread: GetOrCreateThread::new(
            messages.clone(),
            profile.get_visible_profile.clone(),
            restriction.clone(),
            present.clone(),
            clock.clone(),
        ),
        get_thread: GetThread::new(messages.clone(), present, restriction),
        list_messages: ListMessages::new(messages.clone(), profile.get_visible_profile.clone()),
        mark_read: MarkRead::new(messages, clock),
        get_total_unread_count: total_unread,
    }
}

pub fn service(messaging: MessagingUseCases) -> MessagingServiceServer<MessagingHandler> {
    MessagingServiceServer::new(MessagingHandler::new(
        messaging.send_message,
        messaging.list_threads,
        messaging.get_or_create_thread,
        messaging.get_thread,
        messaging.list_messages,
        messaging.mark_read,
        messaging.get_total_unread_count,
    ))
}
