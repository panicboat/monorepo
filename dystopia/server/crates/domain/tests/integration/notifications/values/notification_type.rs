use domain::notifications::values::NotificationType;

#[test]
fn names_types_both_ways() {
    for (kind, name) in [
        (NotificationType::Like, "like"),
        (NotificationType::Comment, "comment"),
        (NotificationType::Reply, "reply"),
        (NotificationType::FollowRequest, "follow_request"),
        (NotificationType::Follow, "follow"),
        (NotificationType::Mention, "mention"),
        (NotificationType::Quote, "quote"),
        (NotificationType::Message, "message"),
    ] {
        assert_eq!(kind.as_str(), name);
        assert_eq!(NotificationType::parse(name), Some(kind));
    }
}

#[test]
fn parses_only_the_exact_names() {
    for name in ["", "Like", "LIKE", " like", "follow-request", "footprint"] {
        assert_eq!(NotificationType::parse(name), None, "{name:?}");
    }
}
