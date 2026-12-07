use domain::messaging::values::ThreadPair;
use domain::profile::values::ProfileId;

const LOW: &str = "0190a000-0000-7000-8000-000000000001";
const MIDDLE: &str = "9f90a000-0000-7000-8000-000000000002";
const HIGH: &str = "a090a000-0000-7000-8000-000000000003";
const OTHER: &str = "0190a000-0000-7000-8000-000000000004";

fn profile(id: &str) -> ProfileId {
    ProfileId::parse(id).unwrap()
}

#[test]
fn thread_pair_orders_like_ruby_minmax() {
    for (first, second) in [(LOW, HIGH), (MIDDLE, HIGH), (LOW, MIDDLE)] {
        for (a, b) in [(first, second), (second, first)] {
            let pair = ThreadPair::new(profile(a), profile(b));

            assert_eq!(pair.profile_a(), profile(first), "{a} {b}");
            assert_eq!(pair.profile_b(), profile(second), "{a} {b}");
        }
    }
}

#[test]
fn thread_pair_orders_by_the_lowercase_text_even_when_given_uppercase() {
    let pair = ThreadPair::new(profile(&HIGH.to_uppercase()), profile(&LOW.to_uppercase()));

    assert_eq!(pair.profile_a(), profile(LOW));
    assert_eq!(pair.profile_b(), profile(HIGH));
}

#[test]
fn counterpart_of_a_participant_is_the_other_one() {
    let pair = ThreadPair::new(profile(HIGH), profile(LOW));

    assert_eq!(pair.counterpart_of(profile(LOW)), Some(profile(HIGH)));
    assert_eq!(pair.counterpart_of(profile(HIGH)), Some(profile(LOW)));
}

#[test]
fn counterpart_of_a_stranger_is_none() {
    let pair = ThreadPair::new(profile(HIGH), profile(LOW));

    assert_eq!(pair.counterpart_of(profile(OTHER)), None);
}
