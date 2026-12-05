use domain::notifications::values::PushEndpoint;

fn accepted(endpoint: &str) -> bool {
    PushEndpoint::parse(endpoint).is_some()
}

#[test]
fn accepts_the_known_push_services() {
    for endpoint in [
        "https://fcm.googleapis.com/fcm/send/device-1",
        "https://web.push.apple.com/QGx",
        "https://updates.push.services.mozilla.com/wpush/v2/gAAA",
        "https://api.push.apple.com/x",
        "https://eu.push.services.mozilla.com/x",
        "https://wns2-par02p.notify.windows.com/w/?token=BQYAAA%2B%3D",
    ] {
        assert!(accepted(endpoint), "{endpoint:?}");
    }
}

#[test]
fn keeps_the_endpoint_as_given() {
    let endpoint = "https://FCM.googleapis.com/fcm/send/device-1";

    assert_eq!(
        PushEndpoint::parse(endpoint).map(|parsed| parsed.as_str().to_string()),
        Some(endpoint.to_string())
    );
}

#[test]
fn rejects_an_endpoint_outside_the_known_push_services() {
    for endpoint in [
        "https://evil.example/a",
        "https://evil.example.com/x",
        "https://push.apple.com/x",
        "https://fcm.googleapis.com.evil.example/x",
        "https://evil.example/fcm.googleapis.com",
        "",
    ] {
        assert!(!accepted(endpoint), "{endpoint:?}");
    }
}

#[test]
fn endpoint_rejects_other_ports_userinfo_and_hosts() {
    assert!(!accepted("https://fcm.googleapis.com:8443/x"));
    assert!(!accepted("https://u:p@fcm.googleapis.com/x"));
    assert!(!accepted("https://evil.example.com/x"));
    assert!(!accepted("http://fcm.googleapis.com/x"));
    assert!(accepted("https://FCM.googleapis.com/x"));
}

#[test]
fn accepts_the_forms_ruby_reads_as_https_on_port_443() {
    for endpoint in [
        "HTTPS://fcm.googleapis.com/x",
        "https://fcm.googleapis.com:443/x",
        "https://fcm.googleapis.com",
        "https://fcm.googleapis.com?a",
        "https://fcm.googleapis.com/a?b?c/d#e",
        "https://fcm.googleapis.com/a%2F",
    ] {
        assert!(accepted(endpoint), "{endpoint:?}");
    }
}

#[test]
fn rejects_what_ruby_cannot_parse() {
    for endpoint in [
        "https://fcm.googleapis.com/a b",
        "https://fcm.googleapis.com/日本",
        "https://fcm.googleapis.com/a%zz",
        "https://fcm.googleapis.com/a#b#c",
        "https://fcm.googleapis.com/x|y",
        "https://fcm.googleapis.com\\x",
        " https://fcm.googleapis.com/x",
        "https://fcm.googleapis.com/x\n",
        "https://fcm.googleapis.com:443:443/x",
    ] {
        assert!(!accepted(endpoint), "{endpoint:?}");
    }
}

#[test]
fn rejects_ambiguous_authorities() {
    for endpoint in [
        "https://u@fcm.googleapis.com/x",
        "https://@fcm.googleapis.com/x",
        "https://fcm.googleapis.com:/x",
        "https://fcm.googleapis.com:0443/x",
        "https://[::1]/x",
        "https:fcm.googleapis.com/x",
        "https:///x",
    ] {
        assert!(!accepted(endpoint), "{endpoint:?}");
    }
}

#[test]
fn rejects_hosts_outside_letters_digits_dots_and_hyphens() {
    for endpoint in [
        "https://evil.example\\.push.apple.com/x",
        "https://a b.push.apple.com/x",
        "https://a\u{e9}.push.apple.com/x",
        "https://evil.example%2f.push.apple.com/x",
        "https://a!.push.apple.com/x",
        "https://a_b.push.apple.com/x",
    ] {
        assert!(!accepted(endpoint), "{endpoint:?}");
    }
}

#[test]
fn limits_the_endpoint_to_2048_characters() {
    let prefix = "https://fcm.googleapis.com/";
    let at_limit = format!("{prefix}{}", "a".repeat(2048 - prefix.len()));
    let over_limit = format!("{at_limit}a");

    assert!(accepted(&at_limit));
    assert!(!accepted(&over_limit));
}
