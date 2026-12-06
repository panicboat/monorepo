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
    // The value is left out of the message because it is a secret.
    #[error("{key} must be {expected}")]
    InvalidSecret {
        key: &'static str,
        expected: &'static str,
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
    pub fn optional(&self, key: &str) -> Option<String> {
        (self.get)(key).filter(|value| !value.is_empty())
    }
}

#[cfg(test)]
mod tests;
