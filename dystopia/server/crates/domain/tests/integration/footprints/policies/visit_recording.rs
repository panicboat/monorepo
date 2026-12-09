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

#[test]
fn visit_recording_needs_every_condition_to_hold() {
    for bits in 0..16_u8 {
        let is_self = bits & 1 != 0;
        let blocked = bits & 2 != 0;
        let records = bits & 4 != 0;
        let visible = bits & 8 != 0;

        assert_eq!(
            visit_recording::decide(is_self, blocked, records, visible),
            !is_self && !blocked && records && visible,
            "self={is_self} blocked={blocked} records={records} visible={visible}"
        );
    }
}
