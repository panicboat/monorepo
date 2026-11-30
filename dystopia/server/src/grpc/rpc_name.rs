use std::sync::LazyLock;

use regex::Regex;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RpcName {
    pub service: String,
    pub method: String,
}

impl RpcName {
    pub fn from_path(path: &str) -> RpcName {
        let path = path.strip_prefix('/').unwrap_or(path);
        let (service, method) = path.rsplit_once('/').unwrap_or(("", path));
        RpcName {
            service: underscore(service),
            method: underscore(method),
        }
    }
}

// The same word boundaries as ActiveSupport's underscore, which names the RPCs in the monolith's access log.
fn underscore(name: &str) -> String {
    static ACRONYM: LazyLock<Regex> =
        LazyLock::new(|| Regex::new("([A-Z]+)([A-Z][a-z])").expect("valid regex"));
    static WORD: LazyLock<Regex> =
        LazyLock::new(|| Regex::new("([a-z0-9])([A-Z])").expect("valid regex"));
    let name = ACRONYM.replace_all(name, "${1}_${2}");
    WORD.replace_all(&name, "${1}_${2}").to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(service: &str, method: &str) -> RpcName {
        RpcName {
            service: service.to_string(),
            method: method.to_string(),
        }
    }

    #[test]
    fn names_the_rpc_like_the_ruby_access_log() {
        assert_eq!(
            RpcName::from_path("/media.v1.MediaService/GetUploadUrl"),
            name("media.v1.media_service", "get_upload_url")
        );
        assert_eq!(
            RpcName::from_path("/a.v1.HTTPService/GetURLOfV2Item"),
            name("a.v1.http_service", "get_url_of_v2_item")
        );
    }

    #[test]
    fn keeps_a_path_without_a_service_as_the_method() {
        assert_eq!(RpcName::from_path("/health"), name("", "health"));
        assert_eq!(RpcName::from_path(""), name("", ""));
    }
}
