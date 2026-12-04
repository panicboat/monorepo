use domain::review::policies::{Disclosure, DisclosureFacts, disclosure};

use super::{AUTHOR_ACCOUNT, CAST, OTHER_GUEST, VIEWER, VIEWER_ACCOUNT, account, profile, review};

const SHOWN: Disclosure = Disclosure {
    author_shown: true,
    author_hidden: false,
    author_id_shown: true,
    media_shown: true,
};

fn open() -> DisclosureFacts {
    DisclosureFacts {
        author_active: true,
        author_private: false,
        author_passable: true,
        target_active: true,
    }
}

fn locked_author() -> DisclosureFacts {
    DisclosureFacts {
        author_private: true,
        author_passable: false,
        ..open()
    }
}

fn inactive_author() -> DisclosureFacts {
    DisclosureFacts {
        author_active: false,
        ..open()
    }
}

fn as_viewer(facts: DisclosureFacts) -> Disclosure {
    disclosure::decide(
        &review(),
        account(VIEWER_ACCOUNT),
        Some(profile(VIEWER)),
        facts,
    )
}

fn as_author_account(facts: DisclosureFacts) -> Disclosure {
    disclosure::decide(
        &review(),
        account(AUTHOR_ACCOUNT),
        Some(profile(OTHER_GUEST)),
        facts,
    )
}

fn as_author_account_without_profile(facts: DisclosureFacts) -> Disclosure {
    disclosure::decide(&review(), account(AUTHOR_ACCOUNT), None, facts)
}

fn as_target_cast(facts: DisclosureFacts) -> Disclosure {
    disclosure::decide(
        &review(),
        account(VIEWER_ACCOUNT),
        Some(profile(CAST)),
        facts,
    )
}

#[test]
fn disclosure_shows_unlocked_active_author_to_any_viewer() {
    assert_eq!(as_viewer(open()), SHOWN);
    assert_eq!(
        as_viewer(DisclosureFacts {
            author_passable: false,
            ..open()
        }),
        SHOWN
    );
}

#[test]
fn disclosure_masks_locked_author_from_unpassable_viewer() {
    assert_eq!(
        as_viewer(locked_author()),
        Disclosure {
            author_shown: false,
            author_hidden: true,
            author_id_shown: false,
            media_shown: false,
        }
    );
}

#[test]
fn disclosure_shows_locked_author_to_passable_viewer() {
    assert_eq!(
        as_viewer(DisclosureFacts {
            author_passable: true,
            ..locked_author()
        }),
        SHOWN
    );
}

#[test]
fn disclosure_shows_locked_author_to_author_account() {
    assert_eq!(as_author_account(locked_author()), SHOWN);
    assert_eq!(as_author_account_without_profile(locked_author()), SHOWN);
}

#[test]
fn disclosure_shows_locked_author_to_target_cast() {
    assert_eq!(as_target_cast(locked_author()), SHOWN);
}

#[test]
fn disclosure_masks_locked_author_from_write_response_of_another_account() {
    assert_eq!(
        disclosure::decide(&review(), account(VIEWER_ACCOUNT), None, locked_author()),
        Disclosure {
            author_shown: false,
            author_hidden: true,
            author_id_shown: false,
            media_shown: false,
        }
    );
}

#[test]
fn disclosure_prefers_inactive_over_locked() {
    assert_eq!(
        as_viewer(DisclosureFacts {
            author_active: false,
            ..locked_author()
        }),
        Disclosure {
            author_shown: false,
            author_hidden: false,
            author_id_shown: false,
            media_shown: false,
        }
    );
}

#[test]
fn inactive_author_id_and_media_only_to_author_account_and_target_cast() {
    let known = Disclosure {
        author_shown: false,
        author_hidden: false,
        author_id_shown: true,
        media_shown: true,
    };
    assert_eq!(as_author_account(inactive_author()), known);
    assert_eq!(as_author_account_without_profile(inactive_author()), known);
    assert_eq!(as_target_cast(inactive_author()), known);
    assert_eq!(
        as_viewer(inactive_author()),
        Disclosure {
            author_shown: false,
            author_hidden: false,
            author_id_shown: false,
            media_shown: false,
        }
    );
}

#[test]
fn media_only_to_author_account_when_target_inactive() {
    let inactive_target = DisclosureFacts {
        target_active: false,
        ..open()
    };
    assert_eq!(as_author_account(inactive_target), SHOWN);
    assert_eq!(as_author_account_without_profile(inactive_target), SHOWN);
    assert_eq!(
        as_viewer(inactive_target),
        Disclosure {
            media_shown: false,
            ..SHOWN
        }
    );
}
