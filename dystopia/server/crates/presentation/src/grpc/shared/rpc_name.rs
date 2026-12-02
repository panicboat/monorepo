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
mod tests;
