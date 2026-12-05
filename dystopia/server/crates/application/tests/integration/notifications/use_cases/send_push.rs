use std::collections::HashMap;
use std::sync::atomic::Ordering;

use application::notifications::ports::{DeliveryOutcome, Urgency};
use application::notifications::use_cases::SendPushInput;
use domain::notifications::values::{NotificationType, Preferences};

use crate::notifications::support::{
    ACTOR, ACTOR_ACCOUNT, Fixture, POST, RECIPIENT, RECIPIENT_ACCOUNT, SIBLING, endpoint, input,
    profile,
};

fn fixture() -> Fixture {
    let fx = Fixture::new();
    fx.add_profile(RECIPIENT_ACCOUNT, RECIPIENT, "yuna", "ゆな");
    fx.add_profile(RECIPIENT_ACCOUNT, SIBLING, "betsu", "別名");
    fx.add_profile(ACTOR_ACCOUNT, ACTOR, "rin", "りん");
    fx
}

fn endpoints(sent: &[(String, String, Urgency)]) -> Vec<String> {
    sent.iter()
        .map(|(endpoint, _, _)| endpoint.clone())
        .collect()
}

fn titles(fx: &Fixture) -> HashMap<String, String> {
    fx.sent()
        .into_iter()
        .map(|(endpoint, payload, _)| {
            let title = payload
                .strip_prefix("{\"title\":\"")
                .and_then(|rest| rest.split_once("\",\"body\""))
                .map(|(title, _)| title.to_string())
                .unwrap();
            (endpoint, title)
        })
        .collect()
}

fn bodies(fx: &Fixture) -> Vec<String> {
    fx.sent()
        .into_iter()
        .map(|(_, payload, _)| {
            payload
                .split_once("\"body\":\"")
                .and_then(|(_, rest)| rest.split_once("\",\"url\""))
                .map(|(body, _)| body.to_string())
                .unwrap()
        })
        .collect()
}

#[tokio::test]
async fn send_push_sends_to_every_device_of_the_recipient_and_to_no_one_else() {
    let fx = fixture();
    fx.subscribe(RECIPIENT_ACCOUNT, RECIPIENT, "phone").await;
    fx.subscribe(RECIPIENT_ACCOUNT, RECIPIENT, "laptop").await;
    fx.subscribe(ACTOR_ACCOUNT, ACTOR, "actor-phone").await;

    fx.send_push().call(input(NotificationType::Like)).await;

    let sent = fx.sent();
    assert_eq!(
        endpoints(&sent),
        vec![endpoint("phone"), endpoint("laptop")]
    );
    assert_eq!(
        sent[0].1,
        format!(
            "{{\"title\":\"りん\",\"body\":\"あなたの投稿にいいねしました\",\"url\":\"/notifications/open?profile={RECIPIENT}&to=%2Fposts%2F{POST}\"}}"
        )
    );
    assert!(
        sent.iter()
            .all(|(_, _, urgency)| *urgency == Urgency::Normal)
    );
}

#[tokio::test]
async fn send_push_sends_only_to_the_devices_of_the_recipient_profile() {
    let fx = fixture();
    fx.subscribe(RECIPIENT_ACCOUNT, RECIPIENT, "phone").await;
    fx.subscribe(RECIPIENT_ACCOUNT, SIBLING, "laptop").await;

    fx.send_push().call(input(NotificationType::Like)).await;

    assert_eq!(endpoints(&fx.sent()), vec![endpoint("phone")]);
}

#[tokio::test]
async fn send_push_sends_a_direct_message_urgently_with_its_text_and_thread() {
    let fx = fixture();
    fx.subscribe(RECIPIENT_ACCOUNT, RECIPIENT, "phone").await;

    fx.send_push()
        .call(SendPushInput {
            recipient: profile(RECIPIENT),
            kind: NotificationType::Message,
            actor: profile(ACTOR),
            post_id: None,
            thread_id: Some("thread-1".to_string()),
            excerpt: Some("明日空いてますか？".to_string()),
        })
        .await;

    assert_eq!(
        fx.sent(),
        vec![(
            endpoint("phone"),
            format!(
                "{{\"title\":\"りん\",\"body\":\"明日空いてますか？\",\"url\":\"/notifications/open?profile={RECIPIENT}&to=%2Fmessages%2Fthread-1\"}}"
            ),
            Urgency::High
        )]
    );
}

#[tokio::test]
async fn send_push_names_the_recipient_only_on_a_device_shared_by_several_profiles() {
    let fx = fixture();
    fx.subscribe(RECIPIENT_ACCOUNT, RECIPIENT, "shared").await;
    fx.subscribe(RECIPIENT_ACCOUNT, SIBLING, "shared").await;
    fx.subscribe(RECIPIENT_ACCOUNT, RECIPIENT, "single").await;

    fx.send_push().call(input(NotificationType::Like)).await;

    assert_eq!(
        titles(&fx),
        HashMap::from([
            (endpoint("shared"), "りん → ゆな".to_string()),
            (endpoint("single"), "りん".to_string()),
        ])
    );
}

#[tokio::test]
async fn send_push_does_not_name_the_recipient_when_the_other_profile_on_the_device_is_hidden() {
    let fx = fixture();
    fx.subscribe(RECIPIENT_ACCOUNT, RECIPIENT, "phone").await;
    fx.subscribe(RECIPIENT_ACCOUNT, SIBLING, "phone").await;
    fx.hide_profile(SIBLING);

    fx.send_push().call(input(NotificationType::Like)).await;

    assert_eq!(
        titles(&fx),
        HashMap::from([(endpoint("phone"), "りん".to_string())])
    );
}

#[tokio::test]
async fn send_push_skips_turned_off_kinds_and_uses_the_follow_setting_for_both_follow_kinds() {
    let fx = fixture();
    fx.subscribe(RECIPIENT_ACCOUNT, RECIPIENT, "phone").await;
    fx.preferences.insert(
        profile(RECIPIENT),
        Preferences {
            like: false,
            follow: false,
            ..Preferences::default()
        },
    );
    let send_push = fx.send_push();

    send_push.call(input(NotificationType::Like)).await;
    send_push.call(input(NotificationType::FollowRequest)).await;
    send_push.call(input(NotificationType::Follow)).await;
    send_push
        .call(SendPushInput {
            excerpt: Some("かわいい".to_string()),
            ..input(NotificationType::Comment)
        })
        .await;

    assert_eq!(
        bodies(&fx),
        vec!["あなたの投稿にコメントしました：かわいい".to_string()]
    );
}

#[tokio::test]
async fn send_push_sends_a_quote_according_to_the_quote_setting() {
    let fx = fixture();
    fx.subscribe(RECIPIENT_ACCOUNT, RECIPIENT, "phone").await;
    let quote = || SendPushInput {
        excerpt: Some("同感です".to_string()),
        ..input(NotificationType::Quote)
    };
    let send_push = fx.send_push();

    send_push.call(quote()).await;
    fx.preferences.insert(
        profile(RECIPIENT),
        Preferences {
            quote: false,
            ..Preferences::default()
        },
    );
    send_push.call(quote()).await;

    assert_eq!(
        bodies(&fx),
        vec!["あなたの投稿を引用しました：同感です".to_string()]
    );
}

#[tokio::test]
async fn send_push_sends_nothing_without_a_push_sender() {
    let fx = fixture();
    fx.subscribe(RECIPIENT_ACCOUNT, RECIPIENT, "phone").await;

    fx.send_push_with(None)
        .call(input(NotificationType::Like))
        .await;

    assert!(fx.sent().is_empty());
}

#[tokio::test]
async fn send_push_sends_nothing_from_a_hidden_actor() {
    let fx = fixture();
    fx.subscribe(RECIPIENT_ACCOUNT, RECIPIENT, "phone").await;
    fx.hide_profile(ACTOR);

    fx.send_push().call(input(NotificationType::Like)).await;

    assert!(fx.sent().is_empty());
}

#[tokio::test]
async fn send_push_sends_nothing_to_a_hidden_recipient() {
    let fx = fixture();
    fx.subscribe(RECIPIENT_ACCOUNT, RECIPIENT, "phone").await;
    fx.hide_profile(RECIPIENT);

    fx.send_push().call(input(NotificationType::Like)).await;

    assert!(fx.sent().is_empty());
}

#[tokio::test]
async fn send_push_drops_the_subscriptions_reported_gone_and_keeps_the_rest() {
    let fx = fixture();
    fx.subscribe(RECIPIENT_ACCOUNT, RECIPIENT, "phone").await;
    fx.subscribe(RECIPIENT_ACCOUNT, RECIPIENT, "laptop").await;
    fx.sender.answer(&endpoint("phone"), DeliveryOutcome::Gone);
    fx.sender
        .answer(&endpoint("laptop"), DeliveryOutcome::Failed);

    fx.send_push().call(input(NotificationType::Like)).await;

    assert_eq!(
        fx.subscribed_endpoints(RECIPIENT).await,
        vec![endpoint("laptop")]
    );
}

#[tokio::test]
async fn send_push_drops_the_rows_of_every_profile_of_the_account_on_a_gone_endpoint() {
    let fx = fixture();
    fx.subscribe(RECIPIENT_ACCOUNT, RECIPIENT, "phone").await;
    fx.subscribe(RECIPIENT_ACCOUNT, SIBLING, "phone").await;
    fx.sender.answer(&endpoint("phone"), DeliveryOutcome::Gone);

    fx.send_push().call(input(NotificationType::Like)).await;

    assert!(fx.subscribed_endpoints(RECIPIENT).await.is_empty());
    assert!(fx.subscribed_endpoints(SIBLING).await.is_empty());
}

#[tokio::test]
async fn send_push_returns_quietly_when_a_port_fails() {
    let fx = fixture();
    fx.subscribe(RECIPIENT_ACCOUNT, RECIPIENT, "phone").await;
    fx.subscriptions.erroring.store(true, Ordering::SeqCst);

    fx.send_push().call(input(NotificationType::Like)).await;

    assert!(fx.sent().is_empty());
}

#[tokio::test]
async fn send_push_returns_quietly_when_the_preferences_cannot_be_read() {
    let fx = fixture();
    fx.subscribe(RECIPIENT_ACCOUNT, RECIPIENT, "phone").await;
    fx.preferences.erroring.store(true, Ordering::SeqCst);

    fx.send_push().call(input(NotificationType::Like)).await;

    assert!(fx.sent().is_empty());
}

#[tokio::test]
async fn send_push_escapes_the_payload_like_ruby_json_generate() {
    let fx = Fixture::new();
    fx.add_profile(RECIPIENT_ACCOUNT, RECIPIENT, "yuna", "ゆな");
    fx.add_profile(ACTOR_ACCOUNT, ACTOR, "rin", "りん \"R\"");
    fx.subscribe(RECIPIENT_ACCOUNT, RECIPIENT, "phone").await;

    fx.send_push()
        .call(SendPushInput {
            excerpt: Some("say \"hi\" \\ \u{1} </b>".to_string()),
            ..input(NotificationType::Comment)
        })
        .await;

    assert_eq!(
        fx.sent()[0].1,
        format!(
            "{{\"title\":\"りん \\\"R\\\"\",\"body\":\"あなたの投稿にコメントしました：say \\\"hi\\\" \\\\ \\u0001 </b>\",\"url\":\"/notifications/open?profile={RECIPIENT}&to=%2Fposts%2F{POST}\"}}"
        )
    );
}
