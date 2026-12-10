use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use application::footprints::ports::{FootprintsRepository, Visit};
use application::shared::{Cursor, Listed, PortError};
use async_trait::async_trait;
use chrono::{DateTime, SubsecRound, Utc};
use domain::footprints::policies::unread;
use domain::footprints::values::VisitId;
use domain::profile::values::ProfileId;

#[derive(Default)]
struct State {
    visits: Vec<Visit>,
    read_states: Vec<(ProfileId, DateTime<Utc>)>,
}

#[derive(Default)]
pub struct FakeFootprintsRepository {
    state: Mutex<State>,
    pub erroring: AtomicBool,
}

impl FakeFootprintsRepository {
    pub fn new() -> FakeFootprintsRepository {
        FakeFootprintsRepository::default()
    }

    pub fn seed_visit(&self, visit: Visit) -> Visit {
        let stored = visit_as_stored(visit);
        self.state.lock().unwrap().visits.push(stored.clone());
        stored
    }

    pub fn seed_read_state(&self, profile: ProfileId, last_read_visit_at: DateTime<Utc>) {
        set_read_state(&mut self.state.lock().unwrap(), profile, last_read_visit_at);
    }

    pub fn stored_visit(&self, visitor: ProfileId, visited: ProfileId) -> Option<Visit> {
        self.state
            .lock()
            .unwrap()
            .visits
            .iter()
            .find(|visit| visit.visitor == visitor && visit.visited == visited)
            .cloned()
    }

    pub fn stored_visit_count(&self) -> usize {
        self.state.lock().unwrap().visits.len()
    }

    pub fn stored_read_state(&self, profile: ProfileId) -> Option<DateTime<Utc>> {
        self.state
            .lock()
            .unwrap()
            .read_states
            .iter()
            .find(|(owner, _)| *owner == profile)
            .map(|(_, last_read_visit_at)| *last_read_visit_at)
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
fn visit_as_stored(mut visit: Visit) -> Visit {
    visit.last_visited_at = micros(visit.last_visited_at);
    visit
}

fn set_read_state(state: &mut State, profile: ProfileId, last_read_visit_at: DateTime<Utc>) {
    let stored = micros(last_read_visit_at);
    match state
        .read_states
        .iter_mut()
        .find(|(owner, _)| *owner == profile)
    {
        Some(row) => row.1 = stored,
        None => state.read_states.push((profile, stored)),
    }
}

// A cursor is the id of the last row of the previous page, and an unknown one reads as the first page.
fn start_after(rows: &[Visit], after: Option<&Cursor>) -> usize {
    after
        .and_then(|cursor| {
            rows.iter()
                .position(|row| row.id.to_string() == cursor.as_str())
        })
        .map_or(0, |index| index + 1)
}

#[async_trait]
impl FootprintsRepository for FakeFootprintsRepository {
    async fn upsert_visit(
        &self,
        visitor: ProfileId,
        visited: ProfileId,
        now: DateTime<Utc>,
    ) -> Result<(), PortError> {
        self.fail_if_erroring()?;
        let mut state = self.state.lock().unwrap();
        if let Some(existing) = state
            .visits
            .iter_mut()
            .find(|visit| visit.visitor == visitor && visit.visited == visited)
        {
            existing.last_visited_at = micros(now);
            existing.visit_count += 1;
            return Ok(());
        }
        state.visits.push(visit_as_stored(Visit {
            id: VisitId::generate(),
            visitor,
            visited,
            last_visited_at: now,
            visit_count: 1,
        }));
        Ok(())
    }

    async fn list_for_visited(
        &self,
        visited: ProfileId,
        after: Option<&Cursor>,
        limit: u32,
        excluded_visitors: &[ProfileId],
    ) -> Result<Vec<Listed<Visit>>, PortError> {
        self.fail_if_erroring()?;
        let mut rows: Vec<Visit> = self
            .state
            .lock()
            .unwrap()
            .visits
            .iter()
            .filter(|visit| visit.visited == visited)
            .filter(|visit| !excluded_visitors.contains(&visit.visitor))
            .cloned()
            .collect();
        rows.sort_by_key(|row| std::cmp::Reverse((row.last_visited_at, row.id.as_uuid())));
        let start = start_after(&rows, after);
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

    async fn unread_visitor_ids(&self, profile: ProfileId) -> Result<Vec<ProfileId>, PortError> {
        self.fail_if_erroring()?;
        let last_read = self.stored_read_state(profile);
        Ok(self
            .state
            .lock()
            .unwrap()
            .visits
            .iter()
            .filter(|visit| visit.visited == profile)
            .filter(|visit| unread::is_unread(visit.last_visited_at, last_read))
            .map(|visit| visit.visitor)
            .collect())
    }

    async fn last_read_at(&self, profile: ProfileId) -> Result<Option<DateTime<Utc>>, PortError> {
        self.fail_if_erroring()?;
        Ok(self.stored_read_state(profile))
    }

    async fn mark_read(&self, profile: ProfileId, now: DateTime<Utc>) -> Result<(), PortError> {
        self.fail_if_erroring()?;
        set_read_state(&mut self.state.lock().unwrap(), profile, now);
        Ok(())
    }
}
