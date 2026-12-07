use crate::profile::values::ProfileId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ThreadPair {
    profile_a: ProfileId,
    profile_b: ProfileId,
}

impl ThreadPair {
    // Compared as bytes, which sorts like the lowercase text Ruby's minmax compares.
    pub fn new(a: ProfileId, b: ProfileId) -> ThreadPair {
        if a.as_uuid() <= b.as_uuid() {
            ThreadPair {
                profile_a: a,
                profile_b: b,
            }
        } else {
            ThreadPair {
                profile_a: b,
                profile_b: a,
            }
        }
    }

    pub fn profile_a(&self) -> ProfileId {
        self.profile_a
    }

    pub fn profile_b(&self) -> ProfileId {
        self.profile_b
    }
}
