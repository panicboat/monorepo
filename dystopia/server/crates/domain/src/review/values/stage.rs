#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Stage {
    Reservation,
    Service,
    Aftercare,
}

impl Stage {
    pub fn as_str(&self) -> &'static str {
        match self {
            Stage::Reservation => "reservation",
            Stage::Service => "service",
            Stage::Aftercare => "aftercare",
        }
    }

    pub fn parse(name: &str) -> Option<Stage> {
        match name {
            "reservation" => Some(Stage::Reservation),
            "service" => Some(Stage::Service),
            "aftercare" => Some(Stage::Aftercare),
            _ => None,
        }
    }

    pub fn outcomes(&self) -> &'static [&'static str] {
        match self {
            Stage::Reservation => &[
                "inquiry_only",
                "booked",
                "cancelled_by_cast",
                "cast_no_show",
                "other",
            ],
            Stage::Service => &["satisfied", "completed_with_issues", "ended_early", "other"],
            Stage::Aftercare => &[
                "closed_without_issues",
                "next_booking_inquiry",
                "inquiry_handled",
                "trouble_occurred",
                "trouble_resolved",
                "other",
            ],
        }
    }

    pub fn tags(&self) -> &'static [&'static str] {
        match self {
            Stage::Reservation => &[
                "quick_reply",
                "slow_reply",
                "clear_conditions",
                "condition_mismatch",
                "rescheduled",
                "polite_response",
            ],
            Stage::Service => &[
                "punctual",
                "late",
                "as_pictured",
                "not_as_pictured",
                "attentive",
                "unagreed_charge",
            ],
            Stage::Aftercare => &[
                "polite_contact",
                "excessive_contact",
                "condition_change_request",
                "resolved",
            ],
        }
    }

    pub fn note_required_outcomes(&self) -> &'static [&'static str] {
        match self {
            Stage::Reservation => &["cast_no_show"],
            Stage::Service => &["ended_early"],
            Stage::Aftercare => &["trouble_occurred"],
        }
    }
}
