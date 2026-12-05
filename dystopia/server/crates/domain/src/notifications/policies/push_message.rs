use std::sync::LazyLock;

use regex::Regex;

use crate::notifications::values::NotificationType;
use crate::profile::values::ProfileId;

const EXCERPT_LIMIT: usize = 100;
// FALLBACK: Open the notification list when the target cannot be addressed.
const FALLBACK_PATH: &str = "/notifications";

// Not \s: Rust's \s is Unicode-aware, Ruby's matches only ASCII whitespace and keeps U+3000.
static WHITESPACE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[ \t\r\n\x0B\x0C]+").expect("valid regex"));

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PushProfile {
    pub id: ProfileId,
    pub username: Option<String>,
    pub display_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PushMessageInput {
    pub kind: NotificationType,
    pub actor: PushProfile,
    pub recipient: PushProfile,
    pub shared_device: bool,
    pub post_id: Option<String>,
    pub thread_id: Option<String>,
    pub excerpt: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PushMessage {
    pub title: String,
    pub body: String,
    pub url: String,
}

pub fn build(input: PushMessageInput) -> PushMessage {
    let title = if input.shared_device {
        format!(
            "{} → {}",
            input.actor.display_name, input.recipient.display_name
        )
    } else {
        input.actor.display_name.clone()
    };
    let url = format!(
        "/notifications/open?profile={}&to={}",
        query_encode(&input.recipient.id.to_string()),
        query_encode(&path(&input))
    );
    PushMessage {
        title,
        body: body(input.kind, input.excerpt.as_deref()),
        url,
    }
}

fn body(kind: NotificationType, excerpt: Option<&str>) -> String {
    let text = shorten(excerpt.unwrap_or_default());
    let Some(action) = action(kind) else {
        return text;
    };
    if text.is_empty() {
        action.to_string()
    } else {
        format!("{action}：{text}")
    }
}

fn action(kind: NotificationType) -> Option<&'static str> {
    match kind {
        NotificationType::Like => Some("あなたの投稿にいいねしました"),
        NotificationType::Comment => Some("あなたの投稿にコメントしました"),
        NotificationType::Reply => Some("あなたのコメントに返信しました"),
        NotificationType::Mention => Some("あなたをメンションしました"),
        NotificationType::Quote => Some("あなたの投稿を引用しました"),
        NotificationType::FollowRequest => Some("フォロー申請が届きました"),
        NotificationType::Follow => Some("あなたをフォローしました"),
        NotificationType::Message => None,
    }
}

fn shorten(excerpt: &str) -> String {
    let collapsed = WHITESPACE.replace_all(excerpt, " ");
    // Ruby's String#strip also removes NUL at both ends.
    let text = collapsed.trim_matches([' ', '\0']);
    if text.chars().count() > EXCERPT_LIMIT {
        format!("{}…", text.chars().take(EXCERPT_LIMIT).collect::<String>())
    } else {
        text.to_string()
    }
}

fn path(input: &PushMessageInput) -> String {
    let target = match input.kind {
        NotificationType::Like
        | NotificationType::Comment
        | NotificationType::Reply
        | NotificationType::Mention => input
            .post_id
            .as_deref()
            .map(|post| format!("/posts/{}", path_encode(post))),
        NotificationType::Quote => input
            .post_id
            .as_deref()
            .map(|post| format!("/posts/{}?tab=quotes", path_encode(post))),
        NotificationType::FollowRequest => input
            .recipient
            .username
            .as_deref()
            .map(|username| format!("/u/{}/requests", path_encode(username))),
        NotificationType::Follow => input
            .actor
            .username
            .as_deref()
            .map(|username| format!("/u/{}", path_encode(username))),
        NotificationType::Message => input
            .thread_id
            .as_deref()
            .map(|thread| format!("/messages/{}", path_encode(thread))),
    };
    target.unwrap_or_else(|| FALLBACK_PATH.to_string())
}

fn path_encode(value: &str) -> String {
    percent_encode(value, b"-._~", "%20")
}

fn query_encode(value: &str) -> String {
    percent_encode(value, b"*-._", "+")
}

fn percent_encode(value: &str, unreserved: &[u8], space: &str) -> String {
    value
        .bytes()
        .map(|byte| match byte {
            b' ' => space.to_string(),
            _ if byte.is_ascii_alphanumeric() || unreserved.contains(&byte) => {
                char::from(byte).to_string()
            }
            _ => format!("%{byte:02X}"),
        })
        .collect()
}
