use crate::review::values::ReviewRejection;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rating(i16);

impl Rating {
    pub fn new(value: i32) -> Result<Rating, ReviewRejection> {
        match value {
            1..=5 => Ok(Rating(value as i16)),
            _ => Err(ReviewRejection::RatingOutOfRange),
        }
    }

    pub fn value(&self) -> i16 {
        self.0
    }
}
