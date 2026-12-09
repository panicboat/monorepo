use std::sync::Arc;

use application::notifications::use_cases::{
    ClaimPushEndpoint, ClaimPushEndpointError, GetPreferences, GetPreferencesError, GetPushConfig,
    GetPushSubscriptionStatus, GetPushSubscriptionStatusError, GetUnreadCount, GetUnreadCountError,
    ListNotifications, ListNotificationsError, MarkAllRead, MarkAllReadError, MarkRead,
    MarkReadError, RegisterPushSubscription, RegisterPushSubscriptionError,
    UnregisterPushSubscription, UnregisterPushSubscriptionError, UpdatePreferences,
    UpdatePreferencesError,
};
use application::shared::Cursor;
use async_trait::async_trait;
use domain::notifications::values::Preferences;
use tonic::{Request, Response, Status};

use crate::grpc::notifications::presenters::NotificationPresenter;
use crate::grpc::shared::caller::{acting_account, acting_profile};
use crate::grpc::shared::status::unexpected;
use crate::grpc::stub::notifications::v1 as pb;
use crate::grpc::stub::notifications::v1::notification_service_server::NotificationService;

const SERVICE: &str = "notifications.v1.notification_service";
const REGISTER_REFUSED: &str = "この端末の通知を登録できませんでした";

pub struct NotificationHandler {
    list_notifications: ListNotifications,
    get_unread_count: Arc<GetUnreadCount>,
    mark_read: MarkRead,
    mark_all_read: MarkAllRead,
    get_preferences: Arc<GetPreferences>,
    update_preferences: UpdatePreferences,
    get_push_config: GetPushConfig,
    register_push_subscription: RegisterPushSubscription,
    unregister_push_subscription: UnregisterPushSubscription,
    get_push_subscription_status: GetPushSubscriptionStatus,
    claim_push_endpoint: ClaimPushEndpoint,
}

impl NotificationHandler {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        list_notifications: ListNotifications,
        get_unread_count: Arc<GetUnreadCount>,
        mark_read: MarkRead,
        mark_all_read: MarkAllRead,
        get_preferences: Arc<GetPreferences>,
        update_preferences: UpdatePreferences,
        get_push_config: GetPushConfig,
        register_push_subscription: RegisterPushSubscription,
        unregister_push_subscription: UnregisterPushSubscription,
        get_push_subscription_status: GetPushSubscriptionStatus,
        claim_push_endpoint: ClaimPushEndpoint,
    ) -> NotificationHandler {
        NotificationHandler {
            list_notifications,
            get_unread_count,
            mark_read,
            mark_all_read,
            get_preferences,
            update_preferences,
            get_push_config,
            register_push_subscription,
            unregister_push_subscription,
            get_push_subscription_status,
            claim_push_endpoint,
        }
    }
}

#[async_trait]
impl NotificationService for NotificationHandler {
    async fn list_notifications(
        &self,
        request: Request<pb::ListNotificationsRequest>,
    ) -> Result<Response<pb::ListNotificationsResponse>, Status> {
        let acting = acting_profile(&request)?;
        let message = request.into_inner();
        let page = self
            .list_notifications
            .call(acting.profile, message.limit, cursor_from(message.cursor))
            .await
            .map_err(|error| match error {
                ListNotificationsError::Port(error) => unexpected(SERVICE, error),
            })?;
        Ok(Response::new(NotificationPresenter::list(&page)))
    }

    async fn get_unread_count(
        &self,
        request: Request<pb::GetUnreadCountRequest>,
    ) -> Result<Response<pb::GetUnreadCountResponse>, Status> {
        let acting = acting_profile(&request)?;
        let count =
            self.get_unread_count
                .call(acting.profile)
                .await
                .map_err(|error| match error {
                    GetUnreadCountError::Port(error) => unexpected(SERVICE, error),
                })?;
        Ok(Response::new(pb::GetUnreadCountResponse { count }))
    }

    async fn mark_read(
        &self,
        request: Request<pb::MarkReadRequest>,
    ) -> Result<Response<pb::MarkReadResponse>, Status> {
        let acting = acting_profile(&request)?;
        let message = request.into_inner();
        self.mark_read
            .call(acting.profile, &message.id)
            .await
            .map_err(|error| match error {
                MarkReadError::Port(error) => unexpected(SERVICE, error),
            })?;
        Ok(Response::new(pb::MarkReadResponse {}))
    }

    async fn mark_all_read(
        &self,
        request: Request<pb::MarkAllReadRequest>,
    ) -> Result<Response<pb::MarkAllReadResponse>, Status> {
        let acting = acting_profile(&request)?;
        let affected =
            self.mark_all_read
                .call(acting.profile)
                .await
                .map_err(|error| match error {
                    MarkAllReadError::Port(error) => unexpected(SERVICE, error),
                })?;
        Ok(Response::new(pb::MarkAllReadResponse { affected }))
    }

    async fn get_notification_preferences(
        &self,
        request: Request<pb::GetNotificationPreferencesRequest>,
    ) -> Result<Response<pb::GetNotificationPreferencesResponse>, Status> {
        let acting = acting_profile(&request)?;
        let preferences = self
            .get_preferences
            .call(acting.profile)
            .await
            .map_err(|error| match error {
                GetPreferencesError::Port(error) => unexpected(SERVICE, error),
            })?;
        Ok(Response::new(pb::GetNotificationPreferencesResponse {
            preferences: Some(NotificationPresenter::preferences(&preferences)),
        }))
    }

    async fn update_notification_preferences(
        &self,
        request: Request<pb::UpdateNotificationPreferencesRequest>,
    ) -> Result<Response<pb::UpdateNotificationPreferencesResponse>, Status> {
        let acting = acting_profile(&request)?;
        // Not read as all false: that would turn every notification off, and Ruby fails on a missing message too.
        let input = request
            .into_inner()
            .preferences
            .ok_or_else(|| unexpected(SERVICE, "the preferences are missing"))?;
        let preferences = self
            .update_preferences
            .call(acting.profile, preferences_from(input))
            .await
            .map_err(|error| match error {
                UpdatePreferencesError::Port(error) => unexpected(SERVICE, error),
            })?;
        Ok(Response::new(pb::UpdateNotificationPreferencesResponse {
            preferences: Some(NotificationPresenter::preferences(&preferences)),
        }))
    }

    async fn get_push_config(
        &self,
        request: Request<pb::GetPushConfigRequest>,
    ) -> Result<Response<pb::GetPushConfigResponse>, Status> {
        acting_account(&request)?;
        Ok(Response::new(pb::GetPushConfigResponse {
            vapid_public_key: self.get_push_config.call(),
        }))
    }

    async fn register_push_subscription(
        &self,
        request: Request<pb::RegisterPushSubscriptionRequest>,
    ) -> Result<Response<pb::RegisterPushSubscriptionResponse>, Status> {
        let acting = acting_profile(&request)?;
        let message = request.into_inner();
        self.register_push_subscription
            .call(
                acting.account,
                acting.profile,
                &message.endpoint,
                &message.p256dh,
                &message.auth,
            )
            .await
            .map_err(|error| match error {
                RegisterPushSubscriptionError::Invalid(_) => {
                    Status::invalid_argument(REGISTER_REFUSED)
                }
                RegisterPushSubscriptionError::Port(error) => unexpected(SERVICE, error),
            })?;
        Ok(Response::new(pb::RegisterPushSubscriptionResponse {}))
    }

    async fn unregister_push_subscription(
        &self,
        request: Request<pb::UnregisterPushSubscriptionRequest>,
    ) -> Result<Response<pb::UnregisterPushSubscriptionResponse>, Status> {
        let acting = acting_profile(&request)?;
        let message = request.into_inner();
        self.unregister_push_subscription
            .call(acting.profile, &message.endpoint)
            .await
            .map_err(|error| match error {
                UnregisterPushSubscriptionError::Port(error) => unexpected(SERVICE, error),
            })?;
        Ok(Response::new(pb::UnregisterPushSubscriptionResponse {}))
    }

    async fn get_push_subscription_status(
        &self,
        request: Request<pb::GetPushSubscriptionStatusRequest>,
    ) -> Result<Response<pb::GetPushSubscriptionStatusResponse>, Status> {
        let acting = acting_profile(&request)?;
        let message = request.into_inner();
        let subscribed = self
            .get_push_subscription_status
            .call(acting.profile, &message.endpoint)
            .await
            .map_err(|error| match error {
                GetPushSubscriptionStatusError::Port(error) => unexpected(SERVICE, error),
            })?;
        Ok(Response::new(pb::GetPushSubscriptionStatusResponse {
            subscribed,
        }))
    }

    async fn claim_push_endpoint(
        &self,
        request: Request<pb::ClaimPushEndpointRequest>,
    ) -> Result<Response<pb::ClaimPushEndpointResponse>, Status> {
        let account = acting_account(&request)?;
        let message = request.into_inner();
        self.claim_push_endpoint
            .call(account, &message.endpoint)
            .await
            .map_err(|error| match error {
                ClaimPushEndpointError::Port(error) => unexpected(SERVICE, error),
            })?;
        Ok(Response::new(pb::ClaimPushEndpointResponse {}))
    }
}

fn cursor_from(value: String) -> Option<Cursor> {
    (!value.is_empty()).then(|| Cursor::new(value))
}

fn preferences_from(input: pb::NotificationPreferences) -> Preferences {
    Preferences {
        comment: input.comment,
        like: input.like,
        reply: input.reply,
        follow: input.follow,
        mention: input.mention,
        quote: input.quote,
        message: input.message,
        footprint_unread_badge: input.footprint_unread_badge,
        footprints_record_my_visits: input.footprints_record_my_visits,
    }
}
