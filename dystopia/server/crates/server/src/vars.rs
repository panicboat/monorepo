use std::str::FromStr;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum VarError {
    #[error("{0} is required")]
    Missing(&'static str),
    #[error("{key} must be {expected}, got `{value}`")]
    Invalid {
        key: &'static str,
        expected: &'static str,
        value: String,
    },
}

type Lookup = dyn Fn(&str) -> Option<String>;

pub struct Vars {
    get: Box<Lookup>,
}

impl Vars {
    pub fn new(get: impl Fn(&str) -> Option<String> + 'static) -> Vars {
        Vars { get: Box::new(get) }
    }

    pub fn required(&self, key: &'static str) -> Result<String, VarError> {
        self.optional(key).ok_or(VarError::Missing(key))
    }

    pub fn or(&self, key: &'static str, default: &str) -> String {
        self.optional(key).unwrap_or_else(|| default.to_string())
    }

    pub fn parsed_or<T: FromStr>(
        &self,
        key: &'static str,
        default: &str,
        expected: &'static str,
    ) -> Result<T, VarError> {
        let value = self.or(key, default);
        value.parse().map_err(|_| VarError::Invalid {
            key,
            expected,
            value,
        })
    }

    // Empty values count as unset so that `KEY=` falls back to the default instead of failing later.
    fn optional(&self, key: &str) -> Option<String> {
        (self.get)(key).filter(|value| !value.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::SocketAddr;

    fn vars(pairs: &'static [(&str, &str)]) -> Vars {
        Vars::new(|key| {
            let pair = pairs.iter().find(|(name, _)| *name == key);
            pair.map(|(_, value)| value.to_string())
        })
    }

    #[test]
    fn reads_a_required_value() {
        assert_eq!(vars(&[("KEY", "a")]).required("KEY"), Ok("a".to_string()));
    }

    #[test]
    fn refuses_a_required_value_that_is_absent_or_empty() {
        assert_eq!(vars(&[]).required("KEY"), Err(VarError::Missing("KEY")));
        assert_eq!(
            vars(&[("KEY", "")]).required("KEY"),
            Err(VarError::Missing("KEY"))
        );
    }

    #[test]
    fn falls_back_when_a_value_is_absent_or_empty() {
        assert_eq!(vars(&[]).or("KEY", "default"), "default");
        assert_eq!(vars(&[("KEY", "")]).or("KEY", "default"), "default");
        assert_eq!(vars(&[("KEY", "a")]).or("KEY", "default"), "a");
    }

    #[test]
    fn parses_a_value_or_its_default() {
        let read = |vars: Vars| vars.parsed_or::<SocketAddr>("KEY", "127.0.0.1:1", "an address");

        assert_eq!(read(vars(&[])), Ok("127.0.0.1:1".parse().unwrap()));
        assert_eq!(
            read(vars(&[("KEY", "127.0.0.1:2")])),
            Ok("127.0.0.1:2".parse().unwrap())
        );
    }

    #[test]
    fn refuses_a_value_that_does_not_parse() {
        let error = vars(&[("KEY", "nope")])
            .parsed_or::<SocketAddr>("KEY", "127.0.0.1:1", "a socket address")
            .unwrap_err();

        assert_eq!(
            error.to_string(),
            "KEY must be a socket address, got `nope`"
        );
    }
}
