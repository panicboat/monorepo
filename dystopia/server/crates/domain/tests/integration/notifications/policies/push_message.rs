use domain::notifications::policies::{PushMessageInput, PushProfile, push_message};
use domain::notifications::values::NotificationType;
use domain::profile::values::ProfileId;

const ACTOR: &str = "0190a000-0000-7000-8000-000000000001";
const RECIPIENT: &str = "0190a000-0000-7000-8000-000000000002";
const OPEN: &str = "/notifications/open?profile=0190a000-0000-7000-8000-000000000002&to=";

fn profile(id: &str, username: Option<&str>, display_name: &str) -> PushProfile {
    PushProfile {
        id: ProfileId::parse(id).unwrap(),
        username: username.map(str::to_string),
        display_name: display_name.to_string(),
    }
}

fn input(kind: NotificationType) -> PushMessageInput {
    PushMessageInput {
        kind,
        actor: profile(ACTOR, Some("rin"), "りん"),
        recipient: profile(RECIPIENT, Some("yuna"), "ゆな"),
        shared_device: false,
        post_id: None,
        thread_id: None,
        excerpt: None,
    }
}

fn on_post(kind: NotificationType, post_id: &str, excerpt: Option<&str>) -> PushMessageInput {
    PushMessageInput {
        post_id: Some(post_id.to_string()),
        excerpt: excerpt.map(str::to_string),
        ..input(kind)
    }
}

fn direct_message(excerpt: &str) -> PushMessageInput {
    PushMessageInput {
        thread_id: Some("thread-1".to_string()),
        excerpt: Some(excerpt.to_string()),
        ..input(NotificationType::Message)
    }
}

#[test]
fn describes_each_kind_with_the_in_app_wording() {
    for (kind, body) in [
        (NotificationType::Like, "あなたの投稿にいいねしました"),
        (NotificationType::Comment, "あなたの投稿にコメントしました"),
        (NotificationType::Reply, "あなたのコメントに返信しました"),
        (NotificationType::Mention, "あなたをメンションしました"),
        (NotificationType::Quote, "あなたの投稿を引用しました"),
        (NotificationType::FollowRequest, "フォロー申請が届きました"),
        (NotificationType::Follow, "あなたをフォローしました"),
    ] {
        let message = push_message::build(on_post(kind, "post-1", None));

        assert_eq!(message.title, "りん", "{kind:?}");
        assert_eq!(message.body, body, "{kind:?}");
    }
}

#[test]
fn adds_the_text_after_the_action_for_comments_replies_mentions_and_quotes() {
    for (kind, excerpt, body) in [
        (
            NotificationType::Comment,
            "かわいい",
            "あなたの投稿にコメントしました：かわいい",
        ),
        (
            NotificationType::Reply,
            "ありがとう",
            "あなたのコメントに返信しました：ありがとう",
        ),
        (
            NotificationType::Mention,
            "@yuna またね",
            "あなたをメンションしました：@yuna またね",
        ),
        (
            NotificationType::Quote,
            "同感です",
            "あなたの投稿を引用しました：同感です",
        ),
    ] {
        assert_eq!(
            push_message::build(on_post(kind, "post-1", Some(excerpt))).body,
            body
        );
    }
}

#[test]
fn shows_only_the_text_of_a_direct_message() {
    assert_eq!(
        push_message::build(direct_message("明日空いてますか？")).body,
        "明日空いてますか？"
    );
}

#[test]
fn cuts_the_text_at_100_characters_with_an_ellipsis() {
    assert_eq!(
        push_message::build(direct_message(&"あ".repeat(100))).body,
        "あ".repeat(100)
    );
    assert_eq!(
        push_message::build(direct_message(&"あ".repeat(101))).body,
        format!("{}…", "あ".repeat(100))
    );
}

#[test]
fn puts_multi_line_text_on_one_line_and_drops_text_that_is_only_whitespace() {
    assert_eq!(
        push_message::build(on_post(
            NotificationType::Comment,
            "post-1",
            Some("一行目\n\n  二行目 ")
        ))
        .body,
        "あなたの投稿にコメントしました：一行目 二行目"
    );
    assert_eq!(
        push_message::build(on_post(NotificationType::Comment, "post-1", Some(" \n "))).body,
        "あなたの投稿にコメントしました"
    );
}

#[test]
fn excerpt_counts_characters_and_collapses_spaces() {
    let full_width = "あ".repeat(101);
    let mixed = format!("{}\n\t \u{0B}\u{0C}\r{}", "い".repeat(60), "う".repeat(60));

    assert_eq!(
        push_message::build(direct_message(&full_width)).body,
        format!("{}…", "あ".repeat(100))
    );
    assert_eq!(
        push_message::build(direct_message(&mixed)).body,
        format!("{} {}…", "い".repeat(60), "う".repeat(39))
    );
    assert_eq!(
        push_message::build(direct_message("a\u{3000}b \u{0}")).body,
        "a\u{3000}b"
    );
}

#[test]
fn names_the_receiving_profile_when_the_device_holds_more_than_one() {
    let message = push_message::build(PushMessageInput {
        shared_device: true,
        ..on_post(NotificationType::Like, "post-1", None)
    });

    assert_eq!(message.title, "りん → ゆな");
}

#[test]
fn opens_the_target_through_the_handoff_page_as_the_receiving_profile() {
    for (message_input, to) in [
        (
            on_post(NotificationType::Like, "post-1", None),
            "%2Fposts%2Fpost-1",
        ),
        (
            on_post(NotificationType::Mention, "post-2", None),
            "%2Fposts%2Fpost-2",
        ),
        (
            on_post(NotificationType::Quote, "post-3", None),
            "%2Fposts%2Fpost-3%3Ftab%3Dquotes",
        ),
        (
            input(NotificationType::FollowRequest),
            "%2Fu%2Fyuna%2Frequests",
        ),
        (input(NotificationType::Follow), "%2Fu%2Frin"),
        (direct_message("hi"), "%2Fmessages%2Fthread-1"),
    ] {
        assert_eq!(
            push_message::build(message_input).url,
            format!("{OPEN}{to}")
        );
    }
}

#[test]
fn opens_the_notification_list_when_the_target_cannot_be_addressed() {
    let nameless_recipient = PushMessageInput {
        recipient: profile(RECIPIENT, None, "ゆな"),
        ..input(NotificationType::FollowRequest)
    };
    let nameless_actor = PushMessageInput {
        actor: profile(ACTOR, None, "りん"),
        ..input(NotificationType::Follow)
    };

    for message_input in [
        nameless_recipient,
        nameless_actor,
        input(NotificationType::Like),
        input(NotificationType::Quote),
        input(NotificationType::Message),
    ] {
        assert_eq!(
            push_message::build(message_input).url,
            format!("{OPEN}%2Fnotifications")
        );
    }
}

#[test]
fn url_encodes_like_erb_url_encode() {
    let follow = PushMessageInput {
        actor: profile(ACTOR, Some("a b/日本~*_.-"), "りん"),
        ..input(NotificationType::Follow)
    };
    let quote = on_post(NotificationType::Quote, "p/1 2", None);
    let message = PushMessageInput {
        thread_id: Some("t+1&x=y".to_string()),
        ..input(NotificationType::Message)
    };

    assert_eq!(
        push_message::build(follow).url,
        format!("{OPEN}%2Fu%2Fa%2520b%252F%25E6%2597%25A5%25E6%259C%25AC%7E%252A_.-")
    );
    assert_eq!(
        push_message::build(quote).url,
        format!("{OPEN}%2Fposts%2Fp%252F1%25202%3Ftab%3Dquotes")
    );
    assert_eq!(
        push_message::build(message).url,
        format!("{OPEN}%2Fmessages%2Ft%252B1%2526x%253Dy")
    );
}
