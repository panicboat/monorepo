use chrono::{NaiveDate, TimeZone, Utc};
use domain::shared::japan_date;

#[test]
fn japan_date_turns_at_15_utc() {
    let before = Utc.with_ymd_and_hms(2026, 11, 30, 14, 59, 59).unwrap();
    let at = Utc.with_ymd_and_hms(2026, 11, 30, 15, 0, 0).unwrap();

    assert_eq!(
        japan_date(before),
        NaiveDate::from_ymd_opt(2026, 11, 30).unwrap()
    );
    assert_eq!(
        japan_date(at),
        NaiveDate::from_ymd_opt(2026, 12, 1).unwrap()
    );
}
