use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use application::messaging::ports::{Message, MessagingRepository, Thread};
use application::shared::{Cursor, Listed, PortError};
use async_trait::async_trait;
use chrono::{DateTime, SubsecRound, Utc};
use domain::messaging::values::{MessageContent, MessageId, ThreadId, ThreadPair};
use domain::profile::values::ProfileId;

struct ReadState {
    thread: ThreadId,
    profile: ProfileId,
    last_read: Option<MessageId>,
}

#[derive(Default)]
struct State {
    threads: Vec<Thread>,
    messages: Vec<Message>,
    read_states: Vec<ReadState>,
}

impl State {
    // The cutoff is looked up by message id alone, as the SQL joins on the id.
    fn cutoff(&self, thread: ThreadId, profile: ProfileId) -> Option<DateTime<Utc>> {
        let last_read = self
            .read_states
            .iter()
            .find(|state| state.thread == thread && state.profile == profile)?
            .last_read?;
        self.messages
            .iter()
            .find(|message| message.id == last_read)
            .map(|message| message.created_at)
    }

    fn unread_in(
        &self,
        thread: ThreadId,
        profile: ProfileId,
        sender_allowed: impl Fn(ProfileId) -> bool,
    ) -> i32 {
        let cutoff = self.cutoff(thread, profile);
        let count = self
            .messages
            .iter()
            .filter(|message| message.thread_id == thread)
            .filter(|message| {
                message
                    .sender
                    .is_some_and(|sender| sender != profile && sender_allowed(sender))
            })
            .filter(|message| cutoff.is_none_or(|cutoff| message.created_at > cutoff))
            .count();
        count as i32
    }
}

#[derive(Default)]
pub struct FakeMessagingRepository {
    state: Mutex<State>,
    pub erroring: AtomicBool,
    pub insert_erroring: AtomicBool,
}

impl FakeMessagingRepository {
    pub fn new() -> FakeMessagingRepository {
        FakeMessagingRepository::default()
    }

    pub fn seed_thread(&self, thread: Thread) -> Thread {
        let stored = thread_as_stored(thread);
        self.state.lock().unwrap().threads.push(stored.clone());
        stored
    }

    pub fn seed_message(&self, message: Message) -> Message {
        let stored = message_as_stored(message);
        self.state.lock().unwrap().messages.push(stored.clone());
        stored
    }

    pub fn seed_read_state(
        &self,
        thread: ThreadId,
        profile: ProfileId,
        last_read: Option<MessageId>,
    ) {
        set_read_state(&mut self.state.lock().unwrap(), thread, profile, last_read);
    }

    pub fn stored_thread(&self, id: ThreadId) -> Option<Thread> {
        self.state
            .lock()
            .unwrap()
            .threads
            .iter()
            .find(|thread| thread.id == id)
            .cloned()
    }

    pub fn stored_messages(&self, thread: ThreadId) -> Vec<Message> {
        self.state
            .lock()
            .unwrap()
            .messages
            .iter()
            .filter(|message| message.thread_id == thread)
            .cloned()
            .collect()
    }

    pub fn stored_read_state(
        &self,
        thread: ThreadId,
        profile: ProfileId,
    ) -> Option<Option<MessageId>> {
        self.state
            .lock()
            .unwrap()
            .read_states
            .iter()
            .find(|state| state.thread == thread && state.profile == profile)
            .map(|state| state.last_read)
    }

    fn fail_if_erroring(&self) -> Result<(), PortError> {
        if self.erroring.load(Ordering::SeqCst) {
            return Err(PortError::new("the connection closed"));
        }
        Ok(())
    }
}

fn micros(time: DateTime<Utc>) -> DateTime<Utc> {
    time.trunc_subsecs(6)
}

// Postgres keeps microseconds, so the fake stores and answers with times cut to microseconds as well.
fn thread_as_stored(mut thread: Thread) -> Thread {
    thread.last_message_at = thread.last_message_at.map(micros);
    thread.created_at = micros(thread.created_at);
    thread
}

fn message_as_stored(mut message: Message) -> Message {
    message.created_at = micros(message.created_at);
    message
}

fn set_read_state(
    state: &mut State,
    thread: ThreadId,
    profile: ProfileId,
    last_read: Option<MessageId>,
) {
    match state
        .read_states
        .iter_mut()
        .find(|row| row.thread == thread && row.profile == profile)
    {
        Some(row) => row.last_read = last_read,
        None => state.read_states.push(ReadState {
            thread,
            profile,
            last_read,
        }),
    }
}

fn is_participant(thread: &Thread, profile: ProfileId) -> bool {
    thread.profile_a == Some(profile) || thread.profile_b == Some(profile)
}

// A cursor is the id of the last row of the previous page, and an unknown one reads as the first page.
fn start_after<T>(rows: &[T], after: Option<&Cursor>, cursor_of: impl Fn(&T) -> String) -> usize {
    after
        .and_then(|cursor| {
            rows.iter()
                .position(|row| cursor_of(row) == cursor.as_str())
        })
        .map_or(0, |index| index + 1)
}

#[async_trait]
impl MessagingRepository for FakeMessagingRepository {
    async fn upsert_thread(
        &self,
        pair: ThreadPair,
        now: DateTime<Utc>,
    ) -> Result<Thread, PortError> {
        self.fail_if_erroring()?;
        let mut state = self.state.lock().unwrap();
        if let Some(existing) = state.threads.iter().find(|thread| {
            thread.profile_a == Some(pair.profile_a()) && thread.profile_b == Some(pair.profile_b())
        }) {
            return Ok(existing.clone());
        }
        let created = thread_as_stored(Thread {
            id: ThreadId::generate(),
            profile_a: Some(pair.profile_a()),
            profile_b: Some(pair.profile_b()),
            last_message_at: None,
            created_at: now,
        });
        state.threads.push(created.clone());
        Ok(created)
    }

    async fn find_thread(&self, id: ThreadId) -> Result<Option<Thread>, PortError> {
        self.fail_if_erroring()?;
        Ok(self.stored_thread(id))
    }

    async fn insert_message(
        &self,
        thread: ThreadId,
        sender: ProfileId,
        content: &MessageContent,
        now: DateTime<Utc>,
    ) -> Result<Message, PortError> {
        self.fail_if_erroring()?;
        if self.insert_erroring.load(Ordering::SeqCst) {
            return Err(PortError::new("the connection closed"));
        }
        let stored = message_as_stored(Message {
            id: MessageId::generate(),
            thread_id: thread,
            sender: Some(sender),
            content: content.as_str().to_string(),
            created_at: now,
        });
        let mut state = self.state.lock().unwrap();
        state.messages.push(stored.clone());
        if let Some(row) = state.threads.iter_mut().find(|row| row.id == thread) {
            row.last_message_at = Some(stored.created_at);
        }
        Ok(stored)
    }

    async fn last_message(&self, thread: ThreadId) -> Result<Option<Message>, PortError> {
        self.fail_if_erroring()?;
        Ok(self
            .stored_messages(thread)
            .into_iter()
            .max_by_key(|message| (message.created_at, message.id.as_uuid())))
    }

    async fn unread_count(&self, thread: ThreadId, profile: ProfileId) -> Result<i32, PortError> {
        self.fail_if_erroring()?;
        Ok(self
            .state
            .lock()
            .unwrap()
            .unread_in(thread, profile, |_| true))
    }

    async fn list_threads(
        &self,
        profile: ProfileId,
        after: Option<&Cursor>,
        limit: u32,
    ) -> Result<Vec<Listed<Thread>>, PortError> {
        self.fail_if_erroring()?;
        let mut rows: Vec<Thread> = self
            .state
            .lock()
            .unwrap()
            .threads
            .iter()
            .filter(|thread| is_participant(thread, profile))
            .cloned()
            .collect();
        // Option orders None first, so the descending sort puts threads without a message last.
        rows.sort_by(|a, b| {
            (b.last_message_at, b.id.as_uuid()).cmp(&(a.last_message_at, a.id.as_uuid()))
        });
        let start = start_after(&rows, after, |row| row.id.to_string());
        Ok(rows
            .into_iter()
            .skip(start)
            .take(limit as usize)
            .map(|row| Listed {
                cursor: Cursor::new(row.id.to_string()),
                item: row,
            })
            .collect())
    }

    async fn list_messages(
        &self,
        thread: ThreadId,
        after: Option<&Cursor>,
        limit: u32,
    ) -> Result<Vec<Listed<Message>>, PortError> {
        self.fail_if_erroring()?;
        let mut rows = self.stored_messages(thread);
        rows.sort_by_key(|row| std::cmp::Reverse((row.created_at, row.id.as_uuid())));
        let start = start_after(&rows, after, |row| row.id.to_string());
        Ok(rows
            .into_iter()
            .skip(start)
            .take(limit as usize)
            .map(|row| Listed {
                cursor: Cursor::new(row.id.to_string()),
                item: row,
            })
            .collect())
    }

    async fn message_in_thread(
        &self,
        thread: ThreadId,
        message: MessageId,
    ) -> Result<bool, PortError> {
        self.fail_if_erroring()?;
        Ok(self
            .stored_messages(thread)
            .iter()
            .any(|row| row.id == message))
    }

    async fn upsert_read_state(
        &self,
        thread: ThreadId,
        profile: ProfileId,
        last_read: Option<MessageId>,
        _now: DateTime<Utc>,
    ) -> Result<(), PortError> {
        self.fail_if_erroring()?;
        set_read_state(&mut self.state.lock().unwrap(), thread, profile, last_read);
        Ok(())
    }

    async fn counterpart_ids(&self, profile: ProfileId) -> Result<Vec<ProfileId>, PortError> {
        self.fail_if_erroring()?;
        let mut counterparts = Vec::new();
        for thread in self.state.lock().unwrap().threads.iter() {
            let other = if thread.profile_a == Some(profile) {
                thread.profile_b
            } else if thread.profile_b == Some(profile) {
                thread.profile_a
            } else {
                None
            };
            if let Some(other) = other
                && !counterparts.contains(&other)
            {
                counterparts.push(other);
            }
        }
        Ok(counterparts)
    }

    async fn total_unread_count(
        &self,
        profile: ProfileId,
        senders: &[ProfileId],
    ) -> Result<i32, PortError> {
        self.fail_if_erroring()?;
        let state = self.state.lock().unwrap();
        Ok(state
            .threads
            .iter()
            .filter(|thread| is_participant(thread, profile))
            .map(|thread| state.unread_in(thread.id, profile, |sender| senders.contains(&sender)))
            .sum())
    }
}
