//! A PLATFORM REGISTRY THAT CANNOT BE READ stops the collection: taken for
//! an empty one, its hypervisors would leave the inventory without a word.

use std::path::Path;
use std::process::{Command, Output};

fn collect(root: &Path) -> Output {
    let mut c = Command::new(env!("CARGO_BIN_EXE_aoex-estm"));
    for k in ["AO_RUN_ID", "AO_SESSION", "AO_USER", "AO_TEST_SANDBOX"] {
        c.env_remove(k);
    }
    c.args(["collect", "node"])
        .env("AO_DATA", root.join("data"))
        .env("AO_HOME", root.join("home"))
        .env("HOME", root.join("home"))
        .env("AO_USERS_FILE", root.join("no-accounts.toml"))
        .env("ESTM_COMPILED", "1")
        .env("PATH", root.join("no-programs"))
        .output()
        .expect("run aoex-estm")
}

// tests: collect node
#[test]
fn a_registry_that_cannot_be_read_stops_the_collection() {
    let root = std::env::temp_dir().join(format!("estm-registry-{}", std::process::id()));
    let store = root.join("data/estm");
    std::fs::create_dir_all(&store).unwrap();
    std::fs::create_dir_all(root.join("home")).unwrap();
    std::fs::write(store.join("platforms.yaml"), "platforms: [ {").unwrap();
    let o = collect(&root);
    let said = String::from_utf8_lossy(&o.stderr).into_owned();
    let files: Vec<_> = walk(&store);
    let _ = std::fs::remove_dir_all(&root);
    assert_eq!(o.status.code(), Some(3), "{said}");
    assert!(said.contains("platforms.yaml"), "{said}");
    assert_eq!(files, ["platforms.yaml"], "nothing is written over the last collection");
}

fn walk(d: &Path) -> Vec<String> {
    let mut v = Vec::new();
    for e in std::fs::read_dir(d).unwrap().flatten() {
        if e.path().is_dir() {
            v.extend(walk(&e.path()));
        } else if !e.file_name().to_string_lossy().ends_with(".lock") {
            v.push(e.file_name().to_string_lossy().into_owned());
        }
    }
    v
}
