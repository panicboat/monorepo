use std::sync::LazyLock;

use regex::Regex;

// The server POSTs to the endpoint, so only known push services are accepted to keep requests away from internal hosts.
const ALLOWED_HOSTS: [&str; 3] = [
    "fcm.googleapis.com",
    "web.push.apple.com",
    "updates.push.services.mozilla.com",
];
const ALLOWED_HOST_SUFFIXES: [&str; 3] = [
    ".push.apple.com",
    ".push.services.mozilla.com",
    ".notify.windows.com",
];
const MAX_LENGTH: usize = 2048;
const SCHEME: &str = "https://";

static HOST: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\A[A-Za-z0-9.-]+\z").expect("valid regex"));
static PATH_QUERY_FRAGMENT: LazyLock<Regex> = LazyLock::new(|| {
    let chars = r"(?:[A-Za-z0-9\-._~!$&'()*+,;=:@/?]|%[0-9A-Fa-f]{2})*";
    Regex::new(&format!(r"\A(?:[/?]{chars})?(?:#{chars})?\z")).expect("valid regex")
});

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PushEndpoint(String);

impl PushEndpoint {
    // Not the url crate: domain takes no URL dependency, so any form Ruby's URI.parse might read differently is refused.
    pub fn parse(value: &str) -> Option<PushEndpoint> {
        if value.chars().count() > MAX_LENGTH {
            return None;
        }
        let after_scheme = value
            .get(..SCHEME.len())
            .filter(|scheme| scheme.eq_ignore_ascii_case(SCHEME))
            .map(|_| &value[SCHEME.len()..])?;
        let authority_end = after_scheme
            .find(['/', '?', '#'])
            .unwrap_or(after_scheme.len());
        let (authority, rest) = after_scheme.split_at(authority_end);
        // Any '@' is refused, including the empty userinfo Ruby reads as none.
        if authority.contains('@') {
            return None;
        }
        let host = match authority.split_once(':') {
            Some((host, "443")) => host,
            Some(_) => return None,
            None => authority,
        };
        (HOST.is_match(host)
            && PATH_QUERY_FRAGMENT.is_match(rest)
            && allowed_host(&host.to_ascii_lowercase()))
        .then(|| PushEndpoint(value.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

fn allowed_host(host: &str) -> bool {
    ALLOWED_HOSTS.contains(&host)
        || ALLOWED_HOST_SUFFIXES
            .iter()
            .any(|suffix| host.ends_with(suffix))
}
