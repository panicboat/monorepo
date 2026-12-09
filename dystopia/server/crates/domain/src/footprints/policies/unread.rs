use chrono::{DateTime, Utc};

pub fn is_unread(last_visited_at: DateTime<Utc>, last_read: Option<DateTime<Utc>>) -> bool {
    last_read.is_none_or(|last_read| last_visited_at > last_read)
}
