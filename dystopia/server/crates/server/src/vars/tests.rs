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

#[test]
fn reads_an_optional_value_as_unset_when_absent_or_empty() {
    assert_eq!(vars(&[]).optional("KEY"), None);
    assert_eq!(vars(&[("KEY", "")]).optional("KEY"), None);
    assert_eq!(vars(&[("KEY", "a")]).optional("KEY"), Some("a".to_string()));
}

#[test]
fn leaves_the_value_of_an_invalid_secret_out_of_the_message() {
    let error = VarError::InvalidSecret {
        key: "KEY",
        expected: "a key",
    };

    assert_eq!(error.to_string(), "KEY must be a key");
}
