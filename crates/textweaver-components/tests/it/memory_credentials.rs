//! No test may reach the system's credential store. A test build uses a
//! store in memory from its first instruction, with the system store
//! compiled out (`memory-credentials`, `credentials::system_store_in_build`).
//! Here: this program is such a build, and every crate of the workspace
//! whose tests can reach credentials (it depends on this crate or on the
//! app) switches the feature on in its dev-dependencies, so a new crate
//! that forgets fails this test instead of touching a real secret.

use std::path::{Path, PathBuf};

use textweaver_components::credentials;

/// The crates whose code can reach the credential store.
const REACHING: [&str; 2] = ["textweaver-components", "textweaver-app"];

/// The feature that makes the memory store the only one.
const FEATURE: &str = "memory-credentials";

#[test]
fn this_test_program_cannot_reach_the_system_store() {
    assert!(!credentials::system_store_in_build());
    assert!(credentials::has_store(), "the memory store, with no call");
    assert_eq!(credentials::gh_token(), None, "tests never run gh");
}

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("the workspace folder")
        .to_path_buf()
}

/// Every package manifest of the workspace: each crate folder and xtask.
fn manifests() -> Vec<PathBuf> {
    let root = workspace_root();
    let mut out: Vec<PathBuf> = std::fs::read_dir(root.join("crates"))
        .expect("the crates folder")
        .filter_map(Result::ok)
        .map(|e| e.path().join("Cargo.toml"))
        .filter(|p| p.is_file())
        .collect();
    out.push(root.join("xtask").join("Cargo.toml"));
    out.sort();
    out
}

/// The names in every normal dependency table of `doc`, target ones too.
fn normal_dependencies(doc: &toml::Table) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    let mut add = |t: Option<&toml::Value>| {
        if let Some(t) = t.and_then(toml::Value::as_table) {
            names.extend(t.keys().cloned());
        }
    };
    add(doc.get("dependencies"));
    if let Some(targets) = doc.get("target").and_then(toml::Value::as_table) {
        for t in targets.values() {
            add(t.get("dependencies"));
        }
    }
    names
}

/// True when the dev-dependencies of `doc` switch the memory store on.
fn tests_use_memory(doc: &toml::Table) -> bool {
    doc.get("dev-dependencies")
        .and_then(|d| d.get("textweaver-components"))
        .and_then(|c| c.get("features"))
        .and_then(toml::Value::as_array)
        .is_some_and(|f| f.iter().any(|v| v.as_str() == Some(FEATURE)))
}

#[test]
fn every_crate_whose_tests_reach_credentials_uses_the_memory_store() {
    let mut missing = Vec::new();
    let mut checked = 0;
    for path in manifests() {
        let text = std::fs::read_to_string(&path).expect("a manifest");
        let doc: toml::Table = toml::from_str(&text).expect("a manifest in TOML");
        let name = doc
            .get("package")
            .and_then(|p| p.get("name"))
            .and_then(toml::Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let deps = normal_dependencies(&doc);
        let reaches = name == REACHING[0] || REACHING.iter().any(|r| deps.iter().any(|d| d == r));
        if !reaches {
            continue;
        }
        checked += 1;
        if !tests_use_memory(&doc) {
            missing.push(name);
        }
    }
    assert!(checked >= 5, "the crates were found: {checked}");
    assert!(
        missing.is_empty(),
        "Fail: these crates' tests could reach the system credential store; add \
         textweaver-components with features = [\"{FEATURE}\"] to their \
         dev-dependencies: {missing:?}"
    );
}
