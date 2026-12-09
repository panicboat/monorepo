use std::fmt;

use uuid::Uuid;

use crate::shared::uuid_format;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct VisitId(Uuid);

impl VisitId {
    pub fn new(id: Uuid) -> VisitId {
        VisitId(id)
    }

    pub fn generate() -> VisitId {
        VisitId(Uuid::now_v7())
    }

    pub fn as_uuid(&self) -> Uuid {
        self.0
    }

    pub fn parse(value: &str) -> Option<VisitId> {
        uuid_format::parse(value).map(VisitId)
    }
}

impl fmt::Display for VisitId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}
