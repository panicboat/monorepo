use chrono::{DateTime, FixedOffset, NaiveDate, Utc};

const JAPAN: FixedOffset = match FixedOffset::east_opt(9 * 3600) {
    Some(offset) => offset,
    None => panic!("nine hours is a valid offset"),
};

pub fn japan_date(now: DateTime<Utc>) -> NaiveDate {
    now.with_timezone(&JAPAN).date_naive()
}
