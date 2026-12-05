use domain::notifications::values::{NotificationType, Preferences};

const ALL_TYPES: [NotificationType; 8] = [
    NotificationType::Like,
    NotificationType::Comment,
    NotificationType::Reply,
    NotificationType::FollowRequest,
    NotificationType::Follow,
    NotificationType::Mention,
    NotificationType::Quote,
    NotificationType::Message,
];

#[test]
fn defaults_to_everything_on() {
    assert_eq!(
        Preferences::default(),
        Preferences {
            comment: true,
            like: true,
            reply: true,
            follow: true,
            mention: true,
            quote: true,
            message: true,
            footprint_unread_badge: true,
            footprints_record_my_visits: true,
        }
    );
    for kind in ALL_TYPES {
        assert!(Preferences::default().allows(kind), "{kind:?}");
    }
}

#[test]
fn allows_each_type_by_its_own_setting() {
    let on = Preferences::default();
    for (kind, preferences) in [
        (NotificationType::Like, Preferences { like: false, ..on }),
        (
            NotificationType::Comment,
            Preferences {
                comment: false,
                ..on
            },
        ),
        (NotificationType::Reply, Preferences { reply: false, ..on }),
        (
            NotificationType::Mention,
            Preferences {
                mention: false,
                ..on
            },
        ),
        (NotificationType::Quote, Preferences { quote: false, ..on }),
        (
            NotificationType::Message,
            Preferences {
                message: false,
                ..on
            },
        ),
    ] {
        for other in ALL_TYPES {
            assert_eq!(
                preferences.allows(other),
                other != kind,
                "{kind:?} {other:?}"
            );
        }
    }
}

#[test]
fn follow_setting_covers_follow_requests_and_follows() {
    let preferences = Preferences {
        follow: false,
        ..Preferences::default()
    };

    for kind in ALL_TYPES {
        let expected = !matches!(
            kind,
            NotificationType::Follow | NotificationType::FollowRequest
        );
        assert_eq!(preferences.allows(kind), expected, "{kind:?}");
    }
}

#[test]
fn footprint_settings_allow_every_type() {
    let preferences = Preferences {
        footprint_unread_badge: false,
        footprints_record_my_visits: false,
        ..Preferences::default()
    };

    for kind in ALL_TYPES {
        assert!(preferences.allows(kind), "{kind:?}");
    }
}
