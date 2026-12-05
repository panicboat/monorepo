use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use application::notifications::ports::{
    DeliveryOutcome, PushDelivery, PushSender, PushTarget, Urgency,
};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use domain::notifications::policies::PushMessage;
use hyper_util::client::legacy::connect::HttpConnector;
use infrastructure::web_push::WebPushSender;
use serde_json::Value;
use testing::notifications::web_push_keys::{
    AUTH_SECRET, EC_PRIVATE_KEY_PEM, PUBLIC_KEY, UA_PUBLIC,
};

const PAYLOAD: &str = r#"{"title":"Dystopia","body":"hello","url":"/notifications"}"#;
// The salt, the record size, the key length and the sender key, then the padding delimiter and the tag.
const ENCRYPTION_OVERHEAD: usize = 16 + 4 + 1 + 65 + 1 + 16;

struct Request {
    request_line: String,
    headers: HashMap<String, String>,
    body: Vec<u8>,
}

fn read_request(stream: &mut impl Read) -> Request {
    let mut raw = Vec::new();
    let mut buffer = [0u8; 4096];
    let header_end = loop {
        let read = stream.read(&mut buffer).unwrap();
        assert!(read > 0, "the connection closed before the headers ended");
        raw.extend_from_slice(&buffer[..read]);
        if let Some(position) = raw.windows(4).position(|window| window == b"\r\n\r\n") {
            break position;
        }
    };
    let head = String::from_utf8(raw[..header_end].to_vec()).unwrap();
    let mut lines = head.split("\r\n");
    let request_line = lines.next().unwrap().to_string();
    let headers: HashMap<String, String> = lines
        .map(|line| {
            let (name, value) = line.split_once(':').unwrap();
            (name.trim().to_ascii_lowercase(), value.trim().to_string())
        })
        .collect();
    let length: usize = headers["content-length"].parse().unwrap();
    let mut body = raw[header_end + 4..].to_vec();
    while body.len() < length {
        let read = stream.read(&mut buffer).unwrap();
        assert!(read > 0, "the connection closed before the body ended");
        body.extend_from_slice(&buffer[..read]);
    }
    Request {
        request_line,
        headers,
        body,
    }
}

fn push_service(status: u16) -> (String, mpsc::Receiver<Request>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let endpoint = format!("http://{}/push/abc", listener.local_addr().unwrap());
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let request = read_request(&mut stream);
        write!(
            stream,
            "HTTP/1.1 {status} Status\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"
        )
        .unwrap();
        sender.send(request).unwrap();
    });
    (endpoint, receiver)
}

fn silent_push_service() -> (String, mpsc::Sender<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let endpoint = format!("http://{}/push/abc", listener.local_addr().unwrap());
    let (release, released) = mpsc::channel::<()>();
    std::thread::spawn(move || {
        let (_stream, _) = listener.accept().unwrap();
        // SILENT: the test drops the sender to let the connection go.
        let _ = released.recv_timeout(Duration::from_secs(30));
    });
    (endpoint, release)
}

fn closed_endpoint() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    format!("http://{}/push/abc", listener.local_addr().unwrap())
}

fn sender() -> WebPushSender<HttpConnector> {
    WebPushSender::with_connector(
        HttpConnector::new(),
        EC_PRIVATE_KEY_PEM,
        "https://dystopia.city".to_string(),
    )
    .unwrap()
}

fn delivery(endpoint: &str) -> PushDelivery {
    PushDelivery {
        target: PushTarget {
            endpoint: endpoint.to_string(),
            p256dh: UA_PUBLIC.to_string(),
            auth: AUTH_SECRET.to_string(),
        },
        message: PushMessage {
            title: "Dystopia".to_string(),
            body: "hello".to_string(),
            url: "/notifications".to_string(),
        },
    }
}

fn claims(authorization: &str) -> Value {
    let token = authorization
        .strip_prefix("vapid t=")
        .and_then(|rest| rest.split_once(", k="))
        .map(|(token, _)| token)
        .unwrap();
    let payload = token.split('.').nth(1).unwrap();
    serde_json::from_slice(&URL_SAFE_NO_PAD.decode(payload).unwrap()).unwrap()
}

#[tokio::test]
async fn sends_the_web_push_headers() {
    let (endpoint, requests) = push_service(201);
    let sender = sender();

    let outcomes = sender
        .deliver_all(vec![delivery(&endpoint)], Urgency::High)
        .await;

    assert_eq!(outcomes, vec![DeliveryOutcome::Delivered]);
    assert_eq!(sender.public_key(), PUBLIC_KEY);
    let request = requests.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(request.request_line, "POST /push/abc HTTP/1.1");
    assert_eq!(request.headers["content-encoding"], "aes128gcm");
    assert_eq!(request.headers["content-type"], "application/octet-stream");
    assert_eq!(request.headers["ttl"], "86400");
    assert_eq!(request.headers["urgency"], "high");
    let authorization = &request.headers["authorization"];
    assert!(
        authorization.ends_with(&format!(", k={PUBLIC_KEY}")),
        "{authorization}"
    );
    let claims = claims(authorization);
    assert_eq!(claims["aud"], "http://127.0.0.1");
    assert_eq!(claims["sub"], "https://dystopia.city");
    let expires_in = claims["exp"].as_i64().unwrap() - chrono::Utc::now().timestamp();
    assert!(
        (12 * 60 * 60 - 60..=12 * 60 * 60).contains(&expires_in),
        "{expires_in}"
    );
    let length = PAYLOAD.len() + ENCRYPTION_OVERHEAD;
    assert_eq!(request.headers["content-length"], length.to_string());
    assert_eq!(request.body.len(), length);
}

#[tokio::test]
async fn sends_the_normal_urgency() {
    let (endpoint, requests) = push_service(201);

    sender()
        .deliver_all(vec![delivery(&endpoint)], Urgency::Normal)
        .await;

    let request = requests.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(request.headers["urgency"], "normal");
}

#[tokio::test]
async fn maps_404_and_410_to_gone_and_others_to_failed() {
    let (not_found, _a) = push_service(404);
    let (gone, _b) = push_service(410);
    let (server_error, _c) = push_service(500);
    let (unauthorized, _d) = push_service(401);
    let (created, _e) = push_service(201);
    let (ok, _f) = push_service(200);
    let mut unreadable_key = delivery(&closed_endpoint());
    unreadable_key.target.p256dh = "BAAA".to_string();

    let outcomes = sender()
        .deliver_all(
            vec![
                delivery(&not_found),
                delivery(&gone),
                delivery(&server_error),
                delivery(&unauthorized),
                delivery(&created),
                delivery(&closed_endpoint()),
                unreadable_key,
                delivery("not a url"),
                delivery(&ok),
            ],
            Urgency::Normal,
        )
        .await;

    assert_eq!(
        outcomes,
        vec![
            DeliveryOutcome::Gone,
            DeliveryOutcome::Gone,
            DeliveryOutcome::Failed,
            DeliveryOutcome::Failed,
            DeliveryOutcome::Delivered,
            DeliveryOutcome::Failed,
            DeliveryOutcome::Failed,
            DeliveryOutcome::Failed,
            DeliveryOutcome::Delivered,
        ]
    );
}

#[tokio::test]
async fn times_out_after_three_seconds() {
    let (endpoint, release) = silent_push_service();
    let started = Instant::now();

    let outcomes = sender()
        .deliver_all(vec![delivery(&endpoint)], Urgency::Normal)
        .await;

    let elapsed = started.elapsed();
    assert_eq!(outcomes, vec![DeliveryOutcome::Failed]);
    assert!(
        (Duration::from_secs(3)..Duration::from_secs(4)).contains(&elapsed),
        "{elapsed:?}"
    );
    drop(release);
}

#[test]
fn rejects_an_unreadable_vapid_key() {
    assert!(WebPushSender::new("not a pem", "https://dystopia.city".to_string()).is_err());
    assert!(WebPushSender::new(EC_PRIVATE_KEY_PEM, "https://dystopia.city".to_string()).is_ok());
}
