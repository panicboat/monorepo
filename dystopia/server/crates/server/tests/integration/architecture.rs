use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use regex::Regex;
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

struct Layout {
    name: &'static str,
    has_entry_directory: bool,
    roles: Option<&'static [&'static str]>,
}

// server wires every domain together, so the domain rules do not apply to it.
const LAYOUTS: &[Layout] = &[
    Layout {
        name: "domain",
        has_entry_directory: false,
        roles: Some(&["entities", "values", "policies"]),
    },
    Layout {
        name: "application",
        has_entry_directory: false,
        roles: Some(&["use_cases", "ports"]),
    },
    Layout {
        name: "infrastructure",
        has_entry_directory: true,
        roles: None,
    },
    Layout {
        name: "presentation",
        has_entry_directory: true,
        roles: Some(&["handlers", "presenters"]),
    },
    Layout {
        name: "testing",
        has_entry_directory: false,
        roles: None,
    },
];

const NOT_DOMAINS: &[&str] = &["shared", "stub"];

struct Source {
    path: String,
    text: String,
}

struct Placement<'a> {
    layout: &'static Layout,
    entry: Option<&'a str>,
    domain: &'a str,
    inside: Vec<&'a str>,
}

fn place(path: &str) -> Option<Placement<'_>> {
    let components: Vec<&str> = path.split('/').collect();
    let ["crates", name, "src", rest @ ..] = components.as_slice() else {
        return None;
    };
    let layout = LAYOUTS.iter().find(|layout| layout.name == *name)?;
    let (entry, rest) = if layout.has_entry_directory {
        let (entry, rest) = rest.split_first()?;
        (Some(*entry), rest)
    } else {
        (None, rest)
    };
    let (domain, inside) = rest.split_first()?;
    if inside.is_empty() || is_file_module(&components[..components.len() - inside.len()]) {
        return None;
    }
    Some(Placement {
        layout,
        entry,
        domain,
        inside: inside.to_vec(),
    })
}

// `<name>/` beside `<name>.rs` holds that file's child modules, such as its `tests.rs`, not a domain.
fn is_file_module(directory: &[&str]) -> bool {
    workspace_root()
        .join(format!("{}.rs", directory.join("/")))
        .is_file()
}

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("the workspace exists")
}

fn collect_sources(directory: &Path, root: &Path, sources: &mut Vec<Source>) {
    let mut paths: Vec<_> = fs::read_dir(directory)
        .expect("the directory is readable")
        .map(|entry| entry.expect("the entry is readable").path())
        .collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            // The generated stubs are not hand-written, so the source rules skip them.
            if path.file_name() != Some(OsStr::new("stub")) {
                collect_sources(&path, root, sources);
            }
        } else if path.extension() == Some(OsStr::new("rs")) {
            let relative: Vec<_> = path
                .strip_prefix(root)
                .expect("the file is under the workspace")
                .components()
                .map(|component| component.as_os_str().to_string_lossy())
                .collect();
            sources.push(Source {
                path: relative.join("/"),
                text: fs::read_to_string(&path).expect("the source is UTF-8"),
            });
        }
    }
}

fn sources() -> Vec<Source> {
    let root = workspace_root();
    let mut crates: Vec<_> = fs::read_dir(root.join("crates"))
        .expect("the crates are listed")
        .map(|entry| entry.expect("the entry is readable").path())
        .collect();
    crates.sort();
    let mut sources = Vec::new();
    for krate in crates {
        let src = krate.join("src");
        if src.is_dir() {
            collect_sources(&src, &root, &mut sources);
        }
    }
    sources
}

fn domain_names(sources: &[Source]) -> BTreeSet<String> {
    sources
        .iter()
        .filter_map(|source| place(&source.path))
        .map(|placement| placement.domain)
        .filter(|domain| !NOT_DOMAINS.contains(domain))
        .map(str::to_string)
        .collect()
}

fn tree() -> (Vec<Source>, BTreeSet<String>) {
    let sources = sources();
    assert!(!sources.is_empty(), "no source file was found");
    let domains = domain_names(&sources);
    assert!(domains.len() >= 2, "domains found: {domains:?}");
    (sources, domains)
}

fn scan(sources: &[Source], check: impl Fn(&Source) -> Vec<String>) -> Vec<String> {
    sources.iter().flat_map(check).collect()
}

fn uses_other_domains(path: &str, text: &str, domains: &BTreeSet<String>) -> Vec<String> {
    let Some(placement) = place(path) else {
        return Vec::new();
    };
    if NOT_DOMAINS.contains(&placement.domain) {
        return Vec::new();
    }
    let others: Vec<&str> = domains
        .iter()
        .map(String::as_str)
        .filter(|name| *name != placement.domain)
        .collect();
    if others.is_empty() {
        return Vec::new();
    }
    // A bare path match misses grouped imports such as `media::{use_cases::X, ports::Y}`.
    let pattern = format!(
        r"\b(?:{})::(?:(?:ports|entities)\b|\{{[^{{}};]*\b(?:ports|entities)\b)",
        others.join("|")
    );
    Regex::new(&pattern)
        .expect("the pattern is valid")
        .find_iter(text)
        .map(|found| format!("{path}: {}", found.as_str()))
        .collect()
}

fn writes_outside_own_schema(path: &str, text: &str) -> Vec<String> {
    let Some(placement) = place(path) else {
        return Vec::new();
    };
    if placement.layout.name != "infrastructure"
        || placement.entry != Some("postgres")
        || NOT_DOMAINS.contains(&placement.domain)
    {
        return Vec::new();
    }
    // Upper case only: lower case also matches Rust identifiers and prose.
    let blank = r"(?:\s|\\)+";
    let locks = Regex::new(&format!(
        r"\b(?:FOR|DO){blank}(?:NO{blank}KEY{blank})?UPDATE\b"
    ))
    .expect("the pattern is valid");
    let writes = Regex::new(&format!(
        r"\b(?:INSERT{blank}INTO|UPDATE|DELETE{blank}FROM){blank}(?:ONLY{blank})?([^\s\\(]+)"
    ))
    .expect("the pattern is valid");
    let text = locks.replace_all(text, " ");
    let own = format!("{}.", placement.domain);
    writes
        .captures_iter(&text)
        .map(|captures| captures[1].to_string())
        .filter(|table| !table.starts_with(&own))
        .map(|table| format!("{path}: writes {table}"))
        .collect()
}

fn unknown_role_directory(path: &str) -> Vec<String> {
    let Some(placement) = place(path) else {
        return Vec::new();
    };
    let Some(roles) = placement.layout.roles else {
        return Vec::new();
    };
    if NOT_DOMAINS.contains(&placement.domain) {
        return Vec::new();
    }
    match placement.inside.as_slice() {
        [role, _, ..] if !roles.contains(role) => vec![format!(
            "{path}: `{role}` is not a role directory of {}",
            placement.layout.name
        )],
        _ => Vec::new(),
    }
}

fn reads_the_clock(path: &str, text: &str) -> Vec<String> {
    let components: Vec<&str> = path.split('/').collect();
    let ["crates", "domain" | "application", "src", ..] = components.as_slice() else {
        return Vec::new();
    };
    Regex::new(r"\bUtc::now\b")
        .expect("the pattern is valid")
        .find_iter(text)
        .map(|found| format!("{path}: {}", found.as_str()))
        .collect()
}

fn names(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|name| name.to_string()).collect()
}

#[test]
fn no_domain_uses_another_domains_ports_or_entities() {
    let (sources, domains) = tree();

    let violations = scan(&sources, |source| {
        uses_other_domains(&source.path, &source.text, &domains)
    });
    assert!(violations.is_empty(), "{violations:#?}");

    let known = names(&["media", "profile"]);
    let path = "crates/application/src/media/use_cases/register_media.rs";
    for text in [
        "use application::profile::ports::CallerProfiles;",
        "use domain::profile::entities::Profile;",
        "use application::profile::{use_cases::ResolveCaller, ports::CallerProfiles};",
    ] {
        assert!(!uses_other_domains(path, text, &known).is_empty(), "{text}");
    }
    for text in [
        "use domain::profile::values::ProfileId;",
        "use application::profile::use_cases::ResolveCaller;",
        "use crate::media::ports::MediaStorage;",
    ] {
        assert!(uses_other_domains(path, text, &known).is_empty(), "{text}");
    }
    let shared = "crates/application/src/shared/clock.rs";
    assert!(uses_other_domains(shared, "use crate::profile::ports::X;", &known).is_empty());
    let file_tests = "crates/infrastructure/src/web_push/web_push_sender/tests.rs";
    assert!(
        uses_other_domains(file_tests, "use application::profile::ports::X;", &known).is_empty()
    );
}

#[test]
fn postgres_writes_touch_only_own_schema() {
    let (sources, _) = tree();
    assert!(
        sources.iter().any(|source| source
            .path
            .starts_with("crates/infrastructure/src/postgres/")),
        "no postgres source was found"
    );

    let violations = scan(&sources, |source| {
        writes_outside_own_schema(&source.path, &source.text)
    });
    assert!(violations.is_empty(), "{violations:#?}");

    let path = "crates/infrastructure/src/postgres/media/media_repository.rs";
    for text in [
        r#"sqlx::query("UPDATE profile.profiles SET disabled_at = now()")"#,
        r#"sqlx::query("INSERT INTO identity.accounts (id) VALUES ($1)")"#,
        r#"sqlx::query("DELETE FROM profile.profiles WHERE id = $1")"#,
        r#"concat!("INSERT INTO ", table!(), " (id) VALUES ($1)")"#,
        "\"INSERT INTO \\\n         profile.profiles (id)\"",
    ] {
        assert!(!writes_outside_own_schema(path, text).is_empty(), "{text}");
    }
    for text in [
        r#"sqlx::query("UPDATE media.files SET size_bytes = $2 WHERE id = $1")"#,
        r#"sqlx::query("DELETE FROM media.files WHERE id = $1")"#,
        r#"sqlx::query("INSERT INTO media.files (id) VALUES ($1) ON CONFLICT (id) DO UPDATE SET id = $1")"#,
        r#"sqlx::query("SELECT id FROM profile.profiles WHERE id = $1 FOR UPDATE")"#,
        r#"sqlx::query("SELECT id FROM profile.profiles WHERE id = $1 FOR NO KEY UPDATE")"#,
    ] {
        assert!(writes_outside_own_schema(path, text).is_empty(), "{text}");
    }
}

#[test]
fn role_directories_are_known() {
    let (sources, _) = tree();

    let violations = scan(&sources, |source| unknown_role_directory(&source.path));
    assert!(violations.is_empty(), "{violations:#?}");

    for path in [
        "crates/domain/src/media/services/media_service.rs",
        "crates/application/src/media/helpers/helper.rs",
        "crates/presentation/src/grpc/media/services/media_service.rs",
    ] {
        assert!(!unknown_role_directory(path).is_empty(), "{path}");
    }
    for path in [
        "crates/domain/src/media/mod.rs",
        "crates/domain/src/media/entities/media.rs",
        "crates/domain/src/shared/uuid_format/tests.rs",
        "crates/application/src/media/ports/media_storage.rs",
        "crates/presentation/src/grpc/media/handlers/media_handler.rs",
        "crates/presentation/src/grpc/shared/status/tests.rs",
        "crates/infrastructure/src/postgres/media/media_repository.rs",
    ] {
        assert!(unknown_role_directory(path).is_empty(), "{path}");
    }
}

#[test]
fn domain_and_application_do_not_read_the_clock() {
    let (sources, _) = tree();

    let violations = scan(&sources, |source| {
        reads_the_clock(&source.path, &source.text)
    });
    assert!(violations.is_empty(), "{violations:#?}");

    for (path, text) in [
        (
            "crates/domain/src/media/entities/media.rs",
            "let created_at = Utc::now();",
        ),
        (
            "crates/application/src/media/use_cases/register_media.rs",
            "let created_at = chrono::Utc::now();",
        ),
        (
            "crates/domain/src/lib.rs",
            "let created_at = created_at.unwrap_or_else(Utc::now);",
        ),
    ] {
        assert!(!reads_the_clock(path, text).is_empty(), "{path}: {text}");
    }
    for (path, text) in [
        (
            "crates/application/src/media/use_cases/register_media.rs",
            "let created_at = self.clock.now();",
        ),
        (
            "crates/infrastructure/src/system/clock.rs",
            "let now = Utc::now();",
        ),
    ] {
        assert!(reads_the_clock(path, text).is_empty(), "{path}: {text}");
    }
}
