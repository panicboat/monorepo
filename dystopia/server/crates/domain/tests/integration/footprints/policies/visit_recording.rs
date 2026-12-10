use domain::footprints::policies::visit_recording;

#[test]
fn visit_recording_follows_the_rules_table() {
    let rows = [
        (true, false, true, true, false),
        (false, true, true, true, false),
        (false, false, false, true, false),
        (false, false, true, false, false),
        (false, false, true, true, true),
    ];

    for (is_self, blocked, records, visible, recorded) in rows {
        assert_eq!(
            visit_recording::decide(is_self, blocked, records, visible),
            recorded,
            "self={is_self} blocked={blocked} records={records} visible={visible}"
        );
    }
}
