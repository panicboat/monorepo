#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ReviewRejection {
    #[error("Unknown stage")]
    UnknownStage,
    #[error("Unknown outcome for the stage")]
    UnknownOutcome,
    #[error("Duplicate tags")]
    DuplicateTags,
    #[error("Unknown tag for the stage")]
    UnknownTag,
    #[error("Note too long")]
    NoteTooLong,
    #[error("Note required for this outcome")]
    NoteRequired,
    #[error("Occurred date must be YYYY-MM-DD")]
    InvalidDate,
    #[error("Occurred date is in the future")]
    FutureDate,
    #[error("Media only on the service stage")]
    MediaOnlyOnService,
    #[error("Too many media")]
    TooManyMedia,
    #[error("Invalid media id")]
    InvalidMediaId,
    #[error("Duplicate media")]
    DuplicateMedia,
    #[error("Unknown media type")]
    UnknownMediaType,
    #[error("Rating must be 1..5")]
    RatingOutOfRange,
    #[error("Not the author")]
    NotAuthor,
    #[error("Only media the acting profile uploaded can be attached")]
    MediaNotOwned,
    #[error("Only the writing profile can attach new media")]
    NewMediaByOtherProfile,
}
