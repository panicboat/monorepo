use domain::review::values::Stage;

#[test]
fn names_stages_both_ways() {
    for (stage, name) in [
        (Stage::Reservation, "reservation"),
        (Stage::Service, "service"),
        (Stage::Aftercare, "aftercare"),
    ] {
        assert_eq!(stage.as_str(), name);
        assert_eq!(Stage::parse(name), Some(stage));
    }
}

#[test]
fn parses_only_the_exact_names() {
    for name in ["", "Service", "SERVICE", " service", "karte"] {
        assert_eq!(Stage::parse(name), None, "{name:?}");
    }
}
