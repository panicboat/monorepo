// Lookups share one visibility rule, and sqlx 0.9 accepts only 'static SQL, so it is spliced with concat!.
macro_rules! visible_profiles {
    () => {
        "FROM profile.profiles WHERE disabled_at IS NULL \
         AND account_id IN (SELECT id FROM identity.accounts WHERE deactivated_at IS NULL)"
    };
}

pub(crate) use visible_profiles;
