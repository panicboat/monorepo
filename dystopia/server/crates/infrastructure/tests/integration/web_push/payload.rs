use domain::notifications::policies::PushMessage;
use infrastructure::web_push::payload;

#[test]
fn serializes_the_keys_in_order_with_ruby_json_generate_escapes() {
    let message = PushMessage {
        title: "a\"b\\c/d\n\t\u{7f}\u{2028}é\u{1}".to_string(),
        body: "あなたの投稿にいいねしました".to_string(),
        url: "/notifications/open?profile=p&to=%2Fposts%2F1".to_string(),
    };

    let json = payload::serialize(&message);

    let expected = "{\"title\":\"a\\\"b\\\\c/d\\n\\t\u{7f}\u{2028}é\\u0001\",\
                    \"body\":\"あなたの投稿にいいねしました\",\
                    \"url\":\"/notifications/open?profile=p&to=%2Fposts%2F1\"}";
    assert_eq!(json.as_bytes(), expected.as_bytes());
}
