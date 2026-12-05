use std::net::TcpListener;

use application::notifications::ports::PushTarget;
use domain::notifications::policies::PushMessage;
use hyper_util::client::legacy::connect::HttpConnector;
use testing::notifications::web_push_keys::{AUTH_SECRET, EC_PRIVATE_KEY_PEM, UA_PUBLIC};

use super::*;

#[tokio::test]
async fn names_the_cause_of_a_refused_connection_without_the_endpoint() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port().to_string();
    let endpoint = format!("http://127.0.0.1:{port}/push/abc");
    drop(listener);
    let sender = WebPushSender::with_connector(
        HttpConnector::new(),
        EC_PRIVATE_KEY_PEM,
        "https://dystopia.city".to_string(),
    )
    .unwrap();
    let delivery = PushDelivery {
        target: PushTarget {
            endpoint: endpoint.clone(),
            p256dh: UA_PUBLIC.to_string(),
            auth: AUTH_SECRET.to_string(),
        },
        message: PushMessage {
            title: "Dystopia".to_string(),
            body: "hello".to_string(),
            url: "/notifications".to_string(),
        },
    };

    let reason = sender
        .shared
        .send(&Url::parse(&endpoint).unwrap(), &delivery, Urgency::Normal)
        .await
        .unwrap_err();

    assert!(
        reason.starts_with("client error (Connect): tcp connect error: "),
        "{reason}"
    );
    assert!(reason.contains("refused"), "{reason}");
    for secret in [port.as_str(), "/push/abc", "vapid", "dystopia.city"] {
        assert!(!reason.contains(secret), "{reason}");
    }
}
