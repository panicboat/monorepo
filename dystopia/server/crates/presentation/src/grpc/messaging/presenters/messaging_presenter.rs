use application::messaging::ports::Message;
use application::messaging::use_cases::{
    MessagePage, ThreadDetail, ThreadPage, ThreadSendRestriction, ThreadView,
};
use application::shared::Cursor;
use domain::profile::values::ProfileId;

use crate::grpc::profile::presenters::ProfileSummaryPresenter;
use crate::grpc::shared::timestamp::protobuf_timestamp;
use crate::grpc::stub::messaging::v1 as pb;

pub struct MessagingPresenter;

impl MessagingPresenter {
    pub fn message(message: &Message, hidden_sender: Option<ProfileId>) -> pb::Message {
        let sender = message
            .sender
            .filter(|sender| Some(*sender) != hidden_sender);
        pb::Message {
            id: message.id.to_string(),
            thread_id: message.thread_id.to_string(),
            // FALLBACK: proto3 strings carry no absence, so a purged or hidden sender is an empty id.
            sender_profile_id: sender.map(|sender| sender.to_string()).unwrap_or_default(),
            content: message.content.clone(),
            created_at: Some(protobuf_timestamp(message.created_at)),
        }
    }

    pub fn thread(view: &ThreadView) -> pb::Thread {
        pb::Thread {
            id: view.thread.id.to_string(),
            counterpart: view
                .counterpart
                .as_ref()
                .map(ProfileSummaryPresenter::summary),
            last_message: view
                .last_message
                .as_ref()
                .map(|message| MessagingPresenter::message(message, view.hidden_sender)),
            unread_count: view.unread_count,
            last_message_at: view.thread.last_message_at.map(protobuf_timestamp),
        }
    }

    pub fn sent(message: &Message) -> pb::SendMessageResponse {
        pb::SendMessageResponse {
            message: Some(MessagingPresenter::message(message, None)),
            thread_id: message.thread_id.to_string(),
        }
    }

    pub fn threads(page: &ThreadPage) -> pb::ListThreadsResponse {
        pb::ListThreadsResponse {
            threads: page
                .threads
                .iter()
                .map(MessagingPresenter::thread)
                .collect(),
            next_cursor: next_cursor(page.next_cursor.as_ref()),
            has_more: page.has_more,
            total_unread_count: page.total_unread_count,
        }
    }

    pub fn detail(detail: &ThreadDetail) -> pb::GetThreadResponse {
        pb::GetThreadResponse {
            thread: Some(MessagingPresenter::thread(&detail.view)),
            send_restriction: MessagingPresenter::send_restriction(detail.send_restriction) as i32,
        }
    }

    pub fn messages(page: &MessagePage) -> pb::ListMessagesResponse {
        pb::ListMessagesResponse {
            messages: page
                .messages
                .iter()
                .map(|message| MessagingPresenter::message(message, page.hidden_sender))
                .collect(),
            next_cursor: next_cursor(page.next_cursor.as_ref()),
            has_more: page.has_more,
        }
    }

    fn send_restriction(restriction: Option<ThreadSendRestriction>) -> pb::SendRestriction {
        match restriction {
            None => pb::SendRestriction::None,
            Some(ThreadSendRestriction::FollowRequired) => pb::SendRestriction::FollowRequired,
            Some(ThreadSendRestriction::Blocked) => pb::SendRestriction::Blocked,
            Some(ThreadSendRestriction::CounterpartUnavailable) => {
                pb::SendRestriction::CounterpartUnavailable
            }
        }
    }
}

fn next_cursor(cursor: Option<&Cursor>) -> String {
    cursor.map_or_else(String::new, |cursor| cursor.as_str().to_string())
}
