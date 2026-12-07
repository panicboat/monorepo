use std::fmt::Display;
use std::sync::Arc;

use application::messaging::use_cases::{
    GetOrCreateThread, GetOrCreateThreadError, GetThread, GetThreadError, GetTotalUnreadCount,
    GetTotalUnreadCountError, ListMessages, ListMessagesError, ListThreads, ListThreadsError,
    MarkRead, MarkReadError, SendMessage, SendMessageError, SendMessageInput,
};
use application::shared::Cursor;
use async_trait::async_trait;
use tonic::{Code, Request, Response, Status};

use crate::grpc::messaging::presenters::MessagingPresenter;
use crate::grpc::shared::caller::acting_profile;
use crate::grpc::shared::status::{status_with_reason, unexpected};
use crate::grpc::stub::messaging::v1 as pb;
use crate::grpc::stub::messaging::v1::messaging_service_server::MessagingService;

const SERVICE: &str = "messaging.v1.messaging_service";
const FOLLOW_REQUIRED_REASON: &str = "follow_required";

pub struct MessagingHandler {
    send_message: SendMessage,
    list_threads: ListThreads,
    get_or_create_thread: GetOrCreateThread,
    get_thread: GetThread,
    list_messages: ListMessages,
    mark_read: MarkRead,
    get_total_unread_count: Arc<GetTotalUnreadCount>,
}

impl MessagingHandler {
    pub fn new(
        send_message: SendMessage,
        list_threads: ListThreads,
        get_or_create_thread: GetOrCreateThread,
        get_thread: GetThread,
        list_messages: ListMessages,
        mark_read: MarkRead,
        get_total_unread_count: Arc<GetTotalUnreadCount>,
    ) -> MessagingHandler {
        MessagingHandler {
            send_message,
            list_threads,
            get_or_create_thread,
            get_thread,
            list_messages,
            mark_read,
            get_total_unread_count,
        }
    }
}

#[async_trait]
impl MessagingService for MessagingHandler {
    async fn send_message(
        &self,
        request: Request<pb::SendMessageRequest>,
    ) -> Result<Response<pb::SendMessageResponse>, Status> {
        let acting = acting_profile(&request)?;
        let message = request.into_inner();
        let sent = self
            .send_message
            .call(SendMessageInput {
                sender: acting.profile,
                content: message.content,
                thread_id: non_empty(message.thread_id),
                recipient: non_empty(message.recipient_profile_id),
            })
            .await
            .map_err(|error| match error {
                SendMessageError::EmptyContent | SendMessageError::RecipientUnresolved(_) => {
                    Status::invalid_argument(error.to_string())
                }
                SendMessageError::SelfMessage => Status::failed_precondition(error.to_string()),
                SendMessageError::FollowRequired => follow_required(&error),
                SendMessageError::Blocked | SendMessageError::ThreadMembership => {
                    Status::permission_denied(error.to_string())
                }
                SendMessageError::ThreadNotFound => Status::not_found(error.to_string()),
                SendMessageError::Port(error) => unexpected(SERVICE, error),
            })?;
        Ok(Response::new(MessagingPresenter::sent(&sent)))
    }

    async fn list_threads(
        &self,
        request: Request<pb::ListThreadsRequest>,
    ) -> Result<Response<pb::ListThreadsResponse>, Status> {
        let acting = acting_profile(&request)?;
        let message = request.into_inner();
        let page = self
            .list_threads
            .call(acting.profile, message.limit, cursor_from(message.cursor))
            .await
            .map_err(|error| match error {
                ListThreadsError::Port(error) => unexpected(SERVICE, error),
            })?;
        Ok(Response::new(MessagingPresenter::threads(&page)))
    }

    async fn get_or_create_thread(
        &self,
        request: Request<pb::GetOrCreateThreadRequest>,
    ) -> Result<Response<pb::GetOrCreateThreadResponse>, Status> {
        let acting = acting_profile(&request)?;
        let message = request.into_inner();
        let view = self
            .get_or_create_thread
            .call(acting.profile, &message.recipient_profile_id)
            .await
            .map_err(|error| match error {
                GetOrCreateThreadError::RecipientUnresolved(_) => {
                    Status::invalid_argument(error.to_string())
                }
                GetOrCreateThreadError::SelfMessage => {
                    Status::failed_precondition(error.to_string())
                }
                GetOrCreateThreadError::FollowRequired => follow_required(&error),
                GetOrCreateThreadError::Blocked => Status::permission_denied(error.to_string()),
                GetOrCreateThreadError::Port(error) => unexpected(SERVICE, error),
            })?;
        Ok(Response::new(pb::GetOrCreateThreadResponse {
            thread: Some(MessagingPresenter::thread(&view)),
        }))
    }

    async fn get_thread(
        &self,
        request: Request<pb::GetThreadRequest>,
    ) -> Result<Response<pb::GetThreadResponse>, Status> {
        let acting = acting_profile(&request)?;
        let message = request.into_inner();
        let detail = self
            .get_thread
            .call(&message.thread_id, acting.profile)
            .await
            .map_err(|error| match error {
                GetThreadError::ThreadNotFound => Status::not_found(error.to_string()),
                GetThreadError::Forbidden => Status::permission_denied(error.to_string()),
                GetThreadError::Port(error) => unexpected(SERVICE, error),
            })?;
        Ok(Response::new(MessagingPresenter::detail(&detail)))
    }

    async fn list_messages(
        &self,
        request: Request<pb::ListMessagesRequest>,
    ) -> Result<Response<pb::ListMessagesResponse>, Status> {
        let acting = acting_profile(&request)?;
        let message = request.into_inner();
        let page = self
            .list_messages
            .call(
                &message.thread_id,
                acting.profile,
                message.limit,
                cursor_from(message.cursor),
            )
            .await
            .map_err(|error| match error {
                ListMessagesError::ThreadNotFound => Status::not_found(error.to_string()),
                ListMessagesError::Forbidden => Status::permission_denied(error.to_string()),
                ListMessagesError::Port(error) => unexpected(SERVICE, error),
            })?;
        Ok(Response::new(MessagingPresenter::messages(&page)))
    }

    async fn mark_read(
        &self,
        request: Request<pb::MarkReadRequest>,
    ) -> Result<Response<pb::MarkReadResponse>, Status> {
        let acting = acting_profile(&request)?;
        let message = request.into_inner();
        self.mark_read
            .call(&message.thread_id, acting.profile, &message.message_id)
            .await
            .map_err(|error| match error {
                MarkReadError::ThreadNotFound => Status::not_found(error.to_string()),
                MarkReadError::Forbidden => Status::permission_denied(error.to_string()),
                MarkReadError::MessageNotInThread => Status::invalid_argument(error.to_string()),
                MarkReadError::Port(error) => unexpected(SERVICE, error),
            })?;
        Ok(Response::new(pb::MarkReadResponse {}))
    }

    async fn get_total_unread_count(
        &self,
        request: Request<pb::GetTotalUnreadCountRequest>,
    ) -> Result<Response<pb::GetTotalUnreadCountResponse>, Status> {
        let acting = acting_profile(&request)?;
        let count = self
            .get_total_unread_count
            .call(acting.profile)
            .await
            .map_err(|error| match error {
                GetTotalUnreadCountError::Port(error) => unexpected(SERVICE, error),
            })?;
        Ok(Response::new(pb::GetTotalUnreadCountResponse { count }))
    }
}

fn follow_required(error: &impl Display) -> Status {
    status_with_reason(
        Code::FailedPrecondition,
        &error.to_string(),
        FOLLOW_REQUIRED_REASON,
    )
}

fn non_empty(value: String) -> Option<String> {
    (!value.is_empty()).then_some(value)
}

fn cursor_from(value: String) -> Option<Cursor> {
    (!value.is_empty()).then(|| Cursor::new(value))
}
