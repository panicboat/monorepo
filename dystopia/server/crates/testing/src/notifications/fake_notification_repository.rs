use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use application::notifications::ports::{Notification, NotificationRepository};
use application::shared::{Cursor, Listed, PortError};
use async_trait::async_trait;
use chrono::{DateTime, SubsecRound, Utc};
use domain::notifications::values::NotificationId;
use domain::profile::values::ProfileId;

// The cursor is the notification id, so a page resumes after the row it names and an unknown cursor reads from the top.
#[derive(Default)]
pub struct FakeNotificationRepository {
    rows: Mutex<Vec<Notification>>,
    pub erroring: AtomicBool,
}

impl FakeNotificationRepository {
    pub fn new() -> FakeNotificationRepository {
        FakeNotificationRepository::default()
    }

    pub fn insert(&self, notification: Notification) -> Notification {
        let stored = as_stored(notification);
        self.rows.lock().unwrap().push(stored.clone());
        stored
    }

    pub fn stored(&self, id: NotificationId) -> Option<Notification> {
        self.rows
            .lock()
            .unwrap()
            .iter()
            .find(|row| row.id == id)
            .cloned()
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
fn as_stored(mut notification: Notification) -> Notification {
    notification.latest_event_at = micros(notification.latest_event_at);
    notification.read_at = notification.read_at.map(micros);
    notification
}

#[async_trait]
impl NotificationRepository for FakeNotificationRepository {
    async fn list(
        &self,
        recipient: ProfileId,
        after: Option<&Cursor>,
        limit: u32,
    ) -> Result<Vec<Listed<Notification>>, PortError> {
        self.fail_if_erroring()?;
        let mut rows: Vec<Notification> = self
            .rows
            .lock()
            .unwrap()
            .iter()
            .filter(|row| row.recipient == recipient)
            .cloned()
            .collect();
        rows.sort_by(|a, b| {
            (b.latest_event_at, b.id.as_uuid()).cmp(&(a.latest_event_at, a.id.as_uuid()))
        });
        let start = after
            .and_then(|cursor| {
                rows.iter()
                    .position(|row| row.id.to_string() == cursor.as_str())
            })
            .map_or(0, |index| index + 1);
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

    async fn unread_actor_ids(&self, recipient: ProfileId) -> Result<Vec<ProfileId>, PortError> {
        self.fail_if_erroring()?;
        let mut actors = Vec::new();
        for row in self.rows.lock().unwrap().iter() {
            if row.recipient == recipient
                && row.read_at.is_none()
                && !actors.contains(&row.latest_actor)
            {
                actors.push(row.latest_actor);
            }
        }
        Ok(actors)
    }

    async fn count_unread(
        &self,
        recipient: ProfileId,
        actors: &[ProfileId],
    ) -> Result<i32, PortError> {
        self.fail_if_erroring()?;
        let count = self
            .rows
            .lock()
            .unwrap()
            .iter()
            .filter(|row| {
                row.recipient == recipient
                    && row.read_at.is_none()
                    && actors.contains(&row.latest_actor)
            })
            .count();
        Ok(count as i32)
    }

    async fn mark_read(
        &self,
        id: NotificationId,
        recipient: ProfileId,
        now: DateTime<Utc>,
    ) -> Result<bool, PortError> {
        self.fail_if_erroring()?;
        let mut rows = self.rows.lock().unwrap();
        let Some(row) = rows
            .iter_mut()
            .find(|row| row.id == id && row.recipient == recipient)
        else {
            return Ok(false);
        };
        row.read_at = Some(micros(now));
        Ok(true)
    }

    async fn mark_all_read(
        &self,
        recipient: ProfileId,
        now: DateTime<Utc>,
    ) -> Result<i32, PortError> {
        self.fail_if_erroring()?;
        let mut rows = self.rows.lock().unwrap();
        let mut marked = 0;
        for row in rows
            .iter_mut()
            .filter(|row| row.recipient == recipient && row.read_at.is_none())
        {
            row.read_at = Some(micros(now));
            marked += 1;
        }
        Ok(marked)
    }
}
