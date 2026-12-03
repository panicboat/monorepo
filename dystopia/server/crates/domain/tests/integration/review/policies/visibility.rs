use std::collections::HashSet;

use domain::review::policies::{VisibilityFacts, visibility};

use super::{CAST, GUEST, VIEWER, profile, review};

fn ids(values: &[&str]) -> HashSet<domain::profile::values::ProfileId> {
    values.iter().map(|value| profile(value)).collect()
}

fn everyone() -> VisibilityFacts {
    VisibilityFacts {
        active: ids(&[GUEST, CAST, VIEWER]),
        reachable: ids(&[GUEST, CAST, VIEWER]),
        passable: ids(&[GUEST, CAST, VIEWER]),
        blocked: HashSet::new(),
    }
}

fn deactivate(facts: &mut VisibilityFacts, id: &str) {
    facts.active.remove(&profile(id));
    facts.reachable.remove(&profile(id));
}

fn lock(facts: &mut VisibilityFacts, id: &str) {
    facts.passable.remove(&profile(id));
}

fn block(facts: &mut VisibilityFacts, id: &str) {
    facts.blocked.insert(profile(id));
    facts.reachable.remove(&profile(id));
}

fn unreachable(facts: &mut VisibilityFacts, id: &str) {
    facts.reachable.remove(&profile(id));
}

#[test]
fn owner_shown_requires_reachable_and_passable_owner() {
    let viewer = profile(VIEWER);
    let cast = profile(CAST);
    assert!(visibility::owner_shown(viewer, cast, &everyone()));

    let mut locked = everyone();
    lock(&mut locked, CAST);
    assert!(!visibility::owner_shown(viewer, cast, &locked));

    let mut blocked = everyone();
    block(&mut blocked, CAST);
    assert!(!visibility::owner_shown(viewer, cast, &blocked));

    let mut inactive = everyone();
    deactivate(&mut inactive, CAST);
    assert!(!visibility::owner_shown(viewer, cast, &inactive));
}

#[test]
fn owner_shown_for_the_owner_itself() {
    let mut facts = everyone();
    lock(&mut facts, CAST);
    unreachable(&mut facts, CAST);

    assert!(visibility::owner_shown(
        profile(CAST),
        profile(CAST),
        &facts
    ));
}

#[test]
fn on_page_ignores_blocks_and_lock_for_page_owner() {
    let review = review();

    let mut cast_view = everyone();
    block(&mut cast_view, GUEST);
    lock(&mut cast_view, GUEST);
    assert!(visibility::on_page(
        profile(CAST),
        profile(CAST),
        &review,
        &cast_view
    ));

    let mut guest_view = everyone();
    block(&mut guest_view, CAST);
    lock(&mut guest_view, CAST);
    assert!(visibility::on_page(
        profile(GUEST),
        profile(GUEST),
        &review,
        &guest_view
    ));

    let mut inactive_target = everyone();
    deactivate(&mut inactive_target, CAST);
    assert!(visibility::on_page(
        profile(GUEST),
        profile(GUEST),
        &review,
        &inactive_target
    ));
}

#[test]
fn on_page_drops_review_whose_other_party_is_blocked() {
    let review = review();

    let mut author_blocked = everyone();
    block(&mut author_blocked, GUEST);
    assert!(!visibility::on_page(
        profile(VIEWER),
        profile(CAST),
        &review,
        &author_blocked
    ));

    let mut target_blocked = everyone();
    block(&mut target_blocked, CAST);
    assert!(!visibility::on_page(
        profile(VIEWER),
        profile(GUEST),
        &review,
        &target_blocked
    ));

    deactivate(&mut target_blocked, CAST);
    assert!(!visibility::on_page(
        profile(VIEWER),
        profile(GUEST),
        &review,
        &target_blocked
    ));
}

#[test]
fn on_page_drops_review_when_owner_is_not_shown() {
    let review = review();

    let mut locked = everyone();
    lock(&mut locked, CAST);
    assert!(!visibility::on_page(
        profile(VIEWER),
        profile(CAST),
        &review,
        &locked
    ));

    let mut unreached = everyone();
    unreachable(&mut unreached, GUEST);
    assert!(!visibility::on_page(
        profile(VIEWER),
        profile(GUEST),
        &review,
        &unreached
    ));
}

#[test]
fn target_page_keeps_review_regardless_of_author_state_and_lock() {
    let mut facts = everyone();
    deactivate(&mut facts, GUEST);
    lock(&mut facts, GUEST);

    assert!(visibility::on_page(
        profile(VIEWER),
        profile(CAST),
        &review(),
        &facts
    ));
}

#[test]
fn author_page_keeps_review_of_shown_target() {
    assert!(visibility::on_page(
        profile(VIEWER),
        profile(GUEST),
        &review(),
        &everyone()
    ));
}

#[test]
fn author_page_masks_inactive_target_but_keeps_review() {
    let mut facts = everyone();
    deactivate(&mut facts, CAST);

    assert!(visibility::on_page(
        profile(VIEWER),
        profile(GUEST),
        &review(),
        &facts
    ));
}

#[test]
fn author_page_drops_active_target_the_viewer_cannot_pass() {
    let mut facts = everyone();
    lock(&mut facts, CAST);

    assert!(!visibility::on_page(
        profile(VIEWER),
        profile(GUEST),
        &review(),
        &facts
    ));
}

#[test]
fn author_page_drops_active_target_the_viewer_cannot_reach() {
    let mut facts = everyone();
    unreachable(&mut facts, CAST);

    assert!(!visibility::on_page(
        profile(VIEWER),
        profile(GUEST),
        &review(),
        &facts
    ));
}

#[test]
fn in_recent_requires_active_reachable_passable_target_and_no_block() {
    let review = review();
    assert!(visibility::in_recent(&review, &everyone()));

    let mut inactive = everyone();
    deactivate(&mut inactive, CAST);
    assert!(!visibility::in_recent(&review, &inactive));

    let mut locked = everyone();
    lock(&mut locked, CAST);
    assert!(!visibility::in_recent(&review, &locked));

    let mut unreached = everyone();
    unreachable(&mut unreached, CAST);
    assert!(!visibility::in_recent(&review, &unreached));

    let mut target_blocked = everyone();
    block(&mut target_blocked, CAST);
    assert!(!visibility::in_recent(&review, &target_blocked));

    let mut author_blocked = everyone();
    block(&mut author_blocked, GUEST);
    assert!(!visibility::in_recent(&review, &author_blocked));
}

#[test]
fn in_recent_ignores_author_state_and_lock() {
    let mut facts = everyone();
    deactivate(&mut facts, GUEST);
    lock(&mut facts, GUEST);

    assert!(visibility::in_recent(&review(), &facts));
}

#[test]
fn readable_when_listed_on_either_partys_page() {
    let review = review();
    let viewer = profile(VIEWER);
    assert!(visibility::readable(viewer, &review, &everyone()));

    let mut only_author_page = everyone();
    deactivate(&mut only_author_page, CAST);
    assert!(visibility::readable(viewer, &review, &only_author_page));

    let mut only_target_page = everyone();
    lock(&mut only_target_page, GUEST);
    assert!(visibility::readable(viewer, &review, &only_target_page));
}

#[test]
fn readable_refuses_review_listed_on_no_page() {
    let review = review();
    let viewer = profile(VIEWER);

    let mut both_inactive = everyone();
    deactivate(&mut both_inactive, GUEST);
    deactivate(&mut both_inactive, CAST);
    assert!(!visibility::readable(viewer, &review, &both_inactive));

    let mut author_blocked = everyone();
    block(&mut author_blocked, GUEST);
    assert!(!visibility::readable(viewer, &review, &author_blocked));

    let mut target_locked = everyone();
    lock(&mut target_locked, CAST);
    assert!(!visibility::readable(viewer, &review, &target_locked));
}

#[test]
fn readable_for_active_target_cast_ignores_blocks_and_lock() {
    let mut facts = everyone();
    block(&mut facts, GUEST);
    lock(&mut facts, GUEST);

    assert!(visibility::readable(profile(CAST), &review(), &facts));
}
