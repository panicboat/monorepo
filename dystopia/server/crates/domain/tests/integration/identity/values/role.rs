use domain::identity::values::Role;

#[test]
fn reads_guest_and_cast_codes() {
    assert_eq!(Role::from_code(1), Role::Guest);
    assert_eq!(Role::from_code(2), Role::Cast);
}

#[test]
fn reads_every_other_code_as_other() {
    for code in [0, 3, -1, i32::MAX] {
        assert_eq!(Role::from_code(code), Role::Other, "{code}");
    }
}
