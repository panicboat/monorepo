use domain::review::values::ReviewRejection;

#[test]
fn uses_the_ruby_messages() {
    let cases = [
        (ReviewRejection::UnknownStage, "Unknown stage"),
        (
            ReviewRejection::UnknownOutcome,
            "Unknown outcome for the stage",
        ),
        (ReviewRejection::DuplicateTags, "Duplicate tags"),
        (ReviewRejection::UnknownTag, "Unknown tag for the stage"),
        (ReviewRejection::NoteTooLong, "Note too long"),
        (
            ReviewRejection::NoteRequired,
            "Note required for this outcome",
        ),
        (
            ReviewRejection::InvalidDate,
            "Occurred date must be YYYY-MM-DD",
        ),
        (
            ReviewRejection::FutureDate,
            "Occurred date is in the future",
        ),
        (
            ReviewRejection::MediaOnlyOnService,
            "Media only on the service stage",
        ),
        (ReviewRejection::TooManyMedia, "Too many media"),
        (ReviewRejection::InvalidMediaId, "Invalid media id"),
        (ReviewRejection::DuplicateMedia, "Duplicate media"),
        (ReviewRejection::UnknownMediaType, "Unknown media type"),
        (ReviewRejection::RatingOutOfRange, "Rating must be 1..5"),
        (ReviewRejection::NotAuthor, "Not the author"),
        (
            ReviewRejection::MediaNotOwned,
            "Only media the acting profile uploaded can be attached",
        ),
        (
            ReviewRejection::NewMediaByOtherProfile,
            "Only the writing profile can attach new media",
        ),
    ];

    for (rejection, message) in cases {
        assert_eq!(rejection.to_string(), message);
    }
}
