use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::Command;

use serde_json::Value;

struct Rule {
    name: &'static str,
    workspace: &'static [&'static str],
    external: Option<&'static [&'static str]>,
}

const RULES: &[Rule] = &[
    Rule {
        name: "domain",
        workspace: &[],
        external: Some(&["chrono", "regex", "thiserror", "uuid"]),
    },
    Rule {
        name: "application",
        workspace: &["domain"],
        external: Some(&["async-trait", "chrono", "regex", "thiserror", "uuid"]),
    },
    Rule {
        name: "infrastructure",
        workspace: &["application", "domain"],
        external: None,
    },
    Rule {
        name: "presentation",
        workspace: &["application", "domain"],
        external: None,
    },
    Rule {
        name: "testing",
        workspace: &["application", "domain"],
        external: None,
    },
    Rule {
        name: "dystopia-server",
        workspace: &["application", "infrastructure", "presentation"],
        external: None,
    },
];

struct Dependency {
    name: String,
    kind: Option<String>,
    in_workspace: bool,
}

struct Package {
    name: String,
    dependencies: Vec<Dependency>,
}

impl Package {
    fn outside_tests(&self) -> impl Iterator<Item = &Dependency> {
        self.dependencies
            .iter()
            .filter(|dependency| dependency.kind.as_deref() != Some("dev"))
    }

    fn internal(&self) -> BTreeSet<&str> {
        self.outside_tests()
            .filter(|dependency| dependency.in_workspace)
            .map(|dependency| dependency.name.as_str())
            .collect()
    }

    fn external(&self) -> BTreeSet<&str> {
        self.outside_tests()
            .filter(|dependency| !dependency.in_workspace)
            .map(|dependency| dependency.name.as_str())
            .collect()
    }
}

fn workspace() -> BTreeMap<String, Package> {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.toml");
    // --offline keeps the check independent of the network and the registry index.
    let output = Command::new(env!("CARGO"))
        .args([
            "metadata",
            "--no-deps",
            "--offline",
            "--format-version",
            "1",
        ])
        .arg("--manifest-path")
        .arg(&manifest)
        .output()
        .expect("cargo runs");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let metadata: Value = serde_json::from_slice(&output.stdout).expect("cargo prints JSON");
    metadata["packages"]
        .as_array()
        .expect("the packages are listed")
        .iter()
        .map(|package| {
            let name = package["name"].as_str().expect("a package has a name");
            let dependencies = package["dependencies"]
                .as_array()
                .expect("the dependencies are listed")
                .iter()
                .map(|dependency| Dependency {
                    name: dependency["name"]
                        .as_str()
                        .expect("a dependency has a name")
                        .to_string(),
                    kind: dependency["kind"].as_str().map(str::to_string),
                    in_workspace: !dependency["path"].is_null(),
                })
                .collect();
            let package = Package {
                name: name.to_string(),
                dependencies,
            };
            (name.to_string(), package)
        })
        .collect()
}

fn package<'a>(workspace: &'a BTreeMap<String, Package>, name: &str) -> &'a Package {
    workspace
        .get(name)
        .unwrap_or_else(|| panic!("the workspace has no crate `{name}`"))
}

#[test]
fn domain_and_application_depend_only_on_the_allowed_crates() {
    let workspace = workspace();

    for rule in RULES {
        let Some(external) = rule.external else {
            continue;
        };
        let package = package(&workspace, rule.name);
        let allowed: BTreeSet<&str> = external.iter().copied().collect();

        let outside: Vec<_> = package.external().difference(&allowed).copied().collect();
        assert!(outside.is_empty(), "{} depends on {outside:?}", rule.name);
        let listed: BTreeSet<&str> = rule.workspace.iter().copied().collect();
        assert_eq!(package.internal(), listed, "{}", rule.name);
    }
}

#[test]
fn presentation_and_infrastructure_do_not_depend_on_each_other() {
    let workspace = workspace();

    for (from, to) in [
        ("presentation", "infrastructure"),
        ("infrastructure", "presentation"),
    ] {
        let kinds: Vec<_> = package(&workspace, from)
            .dependencies
            .iter()
            .filter(|dependency| dependency.name == to)
            .map(|dependency| dependency.kind.as_deref().unwrap_or("normal"))
            .collect();

        assert!(kinds.is_empty(), "{from} depends on {to} ({kinds:?})");
    }
}

#[test]
fn nothing_but_tests_depends_on_the_testing_crate() {
    let workspace = workspace();

    let offenders: Vec<_> = workspace
        .values()
        .flat_map(|package| {
            package
                .dependencies
                .iter()
                .filter(|dependency| dependency.name == "testing")
                .filter(|dependency| dependency.kind.as_deref() != Some("dev"))
                .map(|dependency| {
                    format!(
                        "{} ({})",
                        package.name,
                        dependency.kind.as_deref().unwrap_or("normal")
                    )
                })
        })
        .collect();

    assert!(offenders.is_empty(), "{offenders:?} depend on testing");
}

#[test]
fn every_crate_depends_on_exactly_the_workspace_crates_listed_for_it() {
    let workspace = workspace();

    let listed: BTreeSet<&str> = RULES.iter().map(|rule| rule.name).collect();
    let present: BTreeSet<&str> = workspace.keys().map(String::as_str).collect();
    assert_eq!(present, listed, "every crate of the workspace is listed");
    for rule in RULES {
        let expected: BTreeSet<&str> = rule.workspace.iter().copied().collect();
        assert_eq!(
            package(&workspace, rule.name).internal(),
            expected,
            "{}",
            rule.name
        );
    }
}
