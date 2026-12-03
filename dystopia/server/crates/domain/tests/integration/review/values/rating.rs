use domain::review::values::{Rating, ReviewRejection};

#[test]
fn accepts_one_to_five() {
    for value in 1..=5 {
        assert_eq!(Rating::new(value).unwrap().value(), value as i16);
    }
}

#[test]
fn rejects_values_outside_one_to_five() {
    for value in [0, 6, -1, i32::MAX, i32::MIN] {
        assert_eq!(
            Rating::new(value),
            Err(ReviewRejection::RatingOutOfRange),
            "{value}"
        );
    }
}
