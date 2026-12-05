use std::sync::atomic::Ordering;

use application::shared::Cursor;

use crate::notifications::support::{
    ACTOR, ACTOR_ACCOUNT, Fixture, RECIPIENT, SECOND_ACTOR, profile,
};

#[tokio::test]
async fn list_notifications_counts_and_lists_only_the_rows_of_shown_actors() {
    let fx = Fixture::new();
    fx.add_profile(ACTOR_ACCOUNT, ACTOR, "rin", "りん");
    fx.add_profile(ACTOR_ACCOUNT, SECOND_ACTOR, "mio", "みお");
    let shown = fx.notify(ACTOR, 1);
    fx.notify(SECOND_ACTOR, 2);
    fx.hide_profile(SECOND_ACTOR);

    let page = fx
        .list_notifications()
        .call(profile(RECIPIENT), 0, None)
        .await
        .unwrap();

    assert_eq!(page.unread_count, 1);
    assert_eq!(
        page.items
            .iter()
            .map(|view| view.notification.clone())
            .collect::<Vec<_>>(),
        vec![shown]
    );
}

#[tokio::test]
async fn list_notifications_presents_the_latest_actor() {
    let fx = Fixture::new();
    fx.add_profile(ACTOR_ACCOUNT, ACTOR, "rin", "りん");
    fx.notify(ACTOR, 1);

    let page = fx
        .list_notifications()
        .call(profile(RECIPIENT), 0, None)
        .await
        .unwrap();

    let actor = page.items[0].actor.clone().unwrap();
    assert_eq!(
        (actor.profile_id, actor.username, actor.display_name),
        (profile(ACTOR), "rin".to_string(), "りん".to_string())
    );
}

#[tokio::test]
async fn list_notifications_fills_the_page_past_hidden_actors_and_reports_no_more() {
    let fx = Fixture::new();
    fx.add_profile(ACTOR_ACCOUNT, ACTOR, "rin", "りん");
    fx.add_profile(ACTOR_ACCOUNT, SECOND_ACTOR, "mio", "みお");
    let shown = fx.notify(ACTOR, 1);
    fx.notify(SECOND_ACTOR, 60);
    fx.notify(SECOND_ACTOR, 120);
    fx.hide_profile(SECOND_ACTOR);

    let page = fx
        .list_notifications()
        .call(profile(RECIPIENT), 1, None)
        .await
        .unwrap();

    assert_eq!(
        (
            page.items
                .iter()
                .map(|view| view.notification.id)
                .collect::<Vec<_>>(),
            page.has_more,
            page.next_cursor
        ),
        (vec![shown.id], false, None)
    );
}

#[tokio::test]
async fn list_notifications_continues_from_the_last_row_when_more_remain() {
    let fx = Fixture::new();
    fx.add_profile(ACTOR_ACCOUNT, ACTOR, "rin", "りん");
    let newest = fx.notify(ACTOR, 1);
    let second = fx.notify(ACTOR, 2);
    let oldest = fx.notify(ACTOR, 3);

    let first_page = fx
        .list_notifications()
        .call(profile(RECIPIENT), 2, None)
        .await
        .unwrap();
    let next_page = fx
        .list_notifications()
        .call(profile(RECIPIENT), 2, first_page.next_cursor.clone())
        .await
        .unwrap();

    assert_eq!(
        (
            first_page
                .items
                .iter()
                .map(|view| view.notification.id)
                .collect::<Vec<_>>(),
            first_page.has_more,
            first_page.next_cursor
        ),
        (
            vec![newest.id, second.id],
            true,
            Some(Cursor::new(second.id.to_string()))
        )
    );
    assert_eq!(
        (
            next_page
                .items
                .iter()
                .map(|view| view.notification.id)
                .collect::<Vec<_>>(),
            next_page.has_more
        ),
        (vec![oldest.id], false)
    );
}

#[tokio::test]
async fn list_notifications_fails_with_port_when_the_lookup_fails() {
    let fx = Fixture::new();
    fx.notifications.erroring.store(true, Ordering::SeqCst);

    let error = fx
        .list_notifications()
        .call(profile(RECIPIENT), 0, None)
        .await
        .unwrap_err();

    assert_eq!(error.to_string(), "the connection closed");
}
