// sqlx 0.9 accepts only 'static SQL, so the shared parts are spliced with concat! instead of format!.
macro_rules! review_columns {
    () => {
        "id, author_account_id, author_profile_id, target_profile_id, rating, \
         last_occurred_on, last_activity_at, created_at, updated_at"
    };
}

// A NULL position reads the first page, so each scope keeps one static statement.
macro_rules! activity_page {
    ($column:literal) => {
        concat!(
            "SELECT ",
            review_columns!(),
            " FROM review.reviews WHERE ",
            $column,
            " = $1 AND ($2::timestamptz IS NULL OR (last_activity_at, id) < ($2, $3::uuid)) \
             ORDER BY last_activity_at DESC, id DESC LIMIT $4"
        )
    };
}

pub(crate) use {activity_page, review_columns};
