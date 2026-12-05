// Lookups share one visibility rule, and sqlx 0.9 accepts only 'static SQL, so it is spliced with concat!.
macro_rules! visible_profiles {
    () => {
        "FROM profile.profiles WHERE disabled_at IS NULL \
         AND account_id IN (SELECT id FROM identity.accounts WHERE deactivated_at IS NULL)"
    };
}

macro_rules! visible_ids_of_account {
    () => {
        concat!("SELECT id ", visible_profiles!(), " AND account_id = $1")
    };
}

pub(crate) use {visible_ids_of_account, visible_profiles};
